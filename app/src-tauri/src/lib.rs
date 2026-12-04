use limpa_core::model::Item;
use limpa_core::scan::{escanear, Opcoes, Token};

#[tauri::command]
fn opcoes_padrao() -> Opcoes {
    Opcoes::default()
}

/// Varre a máquina no core. Roda fora da thread da UI.
#[tauri::command]
async fn varrer(opcoes: Opcoes) -> Result<Vec<Item>, String> {
    tauri::async_runtime::spawn_blocking(move || escanear(&opcoes, None, &Token::novo()))
        .await
        .map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![opcoes_padrao, varrer])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
