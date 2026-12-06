use limpa_core::config::Config;
use limpa_core::model::Secao;
use limpa_core::platform;
use limpa_core::scan::{escanear as core_escanear, Evento, Opcoes, Token};
use tauri::ipc::Channel;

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
/// O `Token` do core já existe; o cancelamento (#38) é só guardá-lo e chamar `cancelar()`.
#[tauri::command]
async fn escanear(opcoes: Opcoes, canal: Channel<Evento>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let repassa = std::thread::spawn(move || {
            for e in rx {
                let _ = canal.send(e);
            }
        });
        core_escanear(&opcoes, Some(&tx), &Token::novo());
        drop(tx);
        let _ = repassa.join();
    })
    .await
    .map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            opcoes_atuais,
            ler_config,
            salvar_config,
            secoes,
            escanear
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
