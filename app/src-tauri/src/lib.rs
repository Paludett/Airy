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
    antivirus: Mutex<Token>,
}

/// Nome do antivírus disponível ("Defender"/"ClamAV"); `None` = a interface esconde o botão.
#[tauri::command]
fn antivirus_disponivel() -> Option<String> {
    platform::atual()
        .scanner_antivirus()
        .map(|s| s.nome().into())
}

/// Verifica com o antivírus o executável de UM item de autoinício "Revisar" (só leitura:
/// nada é removido nem posto em quarentena). A interface manda só o id; o backend acha o
/// arquivo e revalida que existe.
#[tauri::command]
async fn verificar_antivirus(id: String, canc: State<'_, Cancelamento>) -> Result<String, String> {
    let token = Token::novo();
    *canc.antivirus.lock().map_err(|e| e.to_string())? = token.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let plat = platform::atual();
        let scanner = plat
            .scanner_antivirus()
            .ok_or("nenhum antivírus disponível")?;
        let arq = limpa_core::antivirus::arquivo_do_item(&plat.autoinicio(), &id)?;
        let v = scanner.verificar(&arq, limpa_core::antivirus::LIMITE, &token);
        Ok(limpa_core::antivirus::texto(scanner.nome(), &v))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancelar_antivirus(canc: State<'_, Cancelamento>) {
    if let Ok(t) = canc.antivirus.lock() {
        t.cancelar();
    }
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
        processos: &|| plat.processos(),
        gog: &|| plat.pastas_gog(),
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

/// Diálogo nativo de pasta; `None` = cancelado.
#[tauri::command]
async fn escolher_pasta(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let p =
        tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
            .await
            .ok()??;
    p.into_path().ok().map(|p| p.display().to_string())
}

/// Confirmação nativa de sobrescrita (window.confirm não funciona no webview do Tauri).
/// `true` = o usuário escolheu "Sobrescrever".
#[tauri::command]
async fn confirmar_sobrescrever(app: tauri::AppHandle, detalhe: String) -> bool {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .message(format!("{detalhe}\n\nSobrescrever?"))
            .title("Arquivos já existem")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Sobrescrever".into(),
                "Cancelar".into(),
            ))
            .blocking_show()
    })
    .await
    .unwrap_or(false)
}

/// Exporta relatório HTML + script (#35) dos itens da Sessão do backend. Só escreve os dois
/// nomes fixos numa pasta existente; se já existirem, erro "ja_existe: ..." até a interface
/// confirmar com `sobrescrever`. Nada é executado. Devolve os caminhos gravados.
#[tauri::command]
fn exportar_relatorio(
    pasta: String,
    sobrescrever: bool,
    sessao: State<'_, Mutex<Sessao>>,
) -> Result<Vec<String>, String> {
    let itens = sessao.lock().map_err(|e| e.to_string())?.itens();
    let plat = platform::atual();
    limpa_core::relatorio::exportar(
        &itens,
        &*plat,
        std::path::Path::new(&pasta),
        plat.is_admin(),
        sobrescrever,
    )
    .map(|v| v.iter().map(|p| p.display().to_string()).collect())
    .map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("ja_existe: {e}"),
        _ => e.to_string(),
    })
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            antivirus_disponivel,
            verificar_antivirus,
            cancelar_antivirus,
            listar_historico,
            aviso_permissao,
            escolher_pasta,
            confirmar_sobrescrever,
            exportar_relatorio
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
