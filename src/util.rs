use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use walkdir::WalkDir;

/// Tamanho de um arquivo ou soma recursiva de uma pasta.
/// Não segue symlinks/junctions (evita loops e contar a mesma coisa duas vezes).
pub fn tamanho(caminho: &Path) -> u64 {
    let meta = match std::fs::symlink_metadata(caminho) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    WalkDir::new(caminho)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub fn humano(bytes: u64) -> String {
    const UNIDADES: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut valor = bytes as f64;
    let mut i = 0;
    while valor >= 1024.0 && i < UNIDADES.len() - 1 {
        valor /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", bytes, UNIDADES[0])
    } else {
        format!("{:.1} {}", valor, UNIDADES[i])
    }
}

pub fn humano_opt(bytes: Option<u64>) -> String {
    bytes.map(humano).unwrap_or_else(|| "?".to_string())
}

/// Lê uma variável de ambiente como caminho.
pub fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

/// String entre aspas simples no PowerShell (aspas internas são duplicadas).
pub fn ps_str(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn ps_path(p: &Path) -> String {
    ps_str(&p.display().to_string())
}

/// Apaga o CONTEÚDO de uma pasta, mantendo a pasta.
pub fn cmd_limpar_conteudo(p: &Path) -> String {
    format!(
        "Get-ChildItem -LiteralPath {} -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue",
        ps_path(p)
    )
}

/// Apaga a pasta/arquivo inteiro.
pub fn cmd_remover(p: &Path) -> String {
    format!("Remove-Item -LiteralPath {} -Recurse -Force", ps_path(p))
}

/// Detecta se o terminal está rodando como administrador.
/// `net session` só funciona com privilégio elevado.
pub fn is_admin() -> bool {
    if !cfg!(windows) {
        return false;
    }
    Command::new("net")
        .arg("session")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn truncar(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

pub fn escapar_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
