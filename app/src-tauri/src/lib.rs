use limpa_core::admin::ElevacaoReal;
use limpa_core::config::Config;
use limpa_core::historico::{self, Filtro, Registro};
use limpa_core::limpar::{Ambiente, RemocaoReal, Resumo};
use limpa_core::model::Secao;
use limpa_core::planejar::{Plano, Sessao};
use limpa_core::platform;
use limpa_core::scan::{escanear as core_escanear, Evento, Opcoes, Token};
use std::sync::Mutex;
use tauri::ipc::Channel;
use tauri::State;

/// Tokens de cancelamento (#38) da varredura e da limpeza em andamento.
#[derive(Default)]
struct Cancelamento {
    varredura: Mutex<Token>,
    limpeza: Mutex<Token>,
}

/// Opções de varredura com os limiares da config salva.
#[tauri::command]
fn opcoes_atuais() -> Opcoes {
    Config::carregar(&*platform::atual()).opcoes()
}

#[tauri::command]
fn ler_config() -> Config {
    Config::carregar(&*platform::atual())
}

#[tauri::command]
fn salvar_config(config: Config) -> Result<(), String> {
    config.salvar(&*platform::atual())
}

/// Seções na ordem do core, com o título do core.
#[tauri::command]
fn secoes() -> Vec<(Secao, &'static str)> {
    Secao::TODAS.iter().map(|s| (*s, s.titulo())).collect()
}

/// Varre a máquina no core, fora da thread da UI, e repassa cada evento ao `canal`.
/// O token fica guardado em `Cancelamento` para `cancelar_varredura`.
#[tauri::command]
async fn escanear(
    opcoes: Opcoes,
    canal: Channel<Evento>,
    sessao: State<'_, Mutex<Sessao>>,
    canc: State<'_, Cancelamento>,
) -> Result<(), String> {
    let token = Token::novo();
    *canc.varredura.lock().map_err(|e| e.to_string())? = token.clone();
    let itens = tauri::async_runtime::spawn_blocking(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let repassa = std::thread::spawn(move || {
            for e in rx {
                let _ = canal.send(e);
            }
        });
        let itens = core_escanear(&opcoes, Some(&tx), &token);
        drop(tx);
        let _ = repassa.join();
        itens
    })
    .await
    .map_err(|e| e.to_string())?;
    // O backend guarda os itens: a interface só manda ids depois.
    sessao.lock().map_err(|e| e.to_string())?.substituir(&itens);
    Ok(())
}

/// Cancela a varredura em andamento (no-op se não houver).
#[tauri::command]
fn cancelar_varredura(canc: State<'_, Cancelamento>) {
    if let Ok(t) = canc.varredura.lock() {
        t.cancelar();
    }
}

/// Cancela a limpeza em andamento: vale só entre itens; o item atual termina.
#[tauri::command]
fn cancelar_limpeza(canc: State<'_, Cancelamento>) {
    if let Ok(t) = canc.limpeza.lock() {
        t.cancelar();
    }
}

/// Dry-run (RF-06): só leitura. Resolve os ids nos itens da última varredura; id
/// desconhecido é erro. Marca os ids como vistos para a execução (#32) conferir.
#[tauri::command]
fn planejar_limpeza(ids: Vec<String>, sessao: State<'_, Mutex<Sessao>>) -> Result<Plano, String> {
    sessao.lock().map_err(|e| e.to_string())?.planejar(&ids)
}

/// Executa a limpeza (#32). Só ids: caminhos vêm da sessão do backend, revalidados contra a
/// allowlist da plataforma. Sem dry-run prévio dos mesmos ids, recusa. Item Definitivo só é
/// apagado de vez com `confirmou_definitivo`; sem ela, vai para a Lixeira.
#[tauri::command]
async fn executar_limpeza(
    ids: Vec<String>,
    confirmou_definitivo: bool,
    sessao: State<'_, Mutex<Sessao>>,
    canc: State<'_, Cancelamento>,
) -> Result<Resumo, String> {
    let token = Token::novo();
    *canc.limpeza.lock().map_err(|e| e.to_string())? = token.clone();
    let plat = platform::atual();
    let raizes = plat.raizes_limpeza();
    let usuario = plat.pasta_usuario();
    let amb = Ambiente {
        raizes: &raizes,
        usuario: usuario.as_deref(),
        rem: &RemocaoReal,
        elevar: &ElevacaoReal(&*plat),
    };
    let mut s = sessao.lock().map_err(|e| e.to_string())?;
    s.definir_historico(historico::caminho_historico(&*plat));
    s.executar_limpeza_cancelavel(
        &ids,
        confirmou_definitivo,
        &amb,
        limpa_core::config::caminho_config(&*plat).as_deref(),
        &token,
    )
}

/// Lista o histórico (#36). A interface só manda o filtro; o caminho do arquivo é do backend.
#[tauri::command]
fn listar_historico(filtro: Filtro) -> Vec<Registro> {
    let arq = historico::caminho_historico(&*platform::atual());
    historico::listar(arq.as_deref(), &filtro)
}

/// Orientação quando falta permissão do sistema (macOS: Acesso Total ao Disco); `None` = ok.
#[tauri::command]
fn aviso_permissao() -> Option<String> {
    platform::atual().orientacao_permissao()
}

pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(Sessao::default()))
        .manage(Cancelamento::default())
        .invoke_handler(tauri::generate_handler![
            opcoes_atuais,
            ler_config,
            salvar_config,
            secoes,
            escanear,
            planejar_limpeza,
            executar_limpeza,
            cancelar_varredura,
            cancelar_limpeza,
            listar_historico,
            aviso_permissao
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
