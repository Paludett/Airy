use limpa_core::model::Secao;
use limpa_core::scan::{escanear as core_escanear, Evento, Opcoes, Token};
use tauri::ipc::Channel;

#[tauri::command]
fn opcoes_padrao() -> Opcoes {
    Opcoes::default()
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
        .invoke_handler(tauri::generate_handler![opcoes_padrao, secoes, escanear])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
