use crate::platform::arquivo;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Tamanho de um arquivo ou soma recursiva de uma pasta.
/// Não segue symlinks/junctions (evita loops e contar a mesma coisa duas vezes).
/// Placeholders de nuvem valem 0 (não ocupam disco) e cada hardlink conta uma vez.
/// Caminho com links resolvidos (ou o próprio, se não der). Raízes de biblioteca (Steam, Epic, GOG)
/// podem ser links do usuário: a allowlist já nasce real, que é o que o core de limpeza exige.
pub fn real(p: &Path) -> PathBuf {
    dunce::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// `p` está dentro de alguma raiz, tal como veio ou com o pai resolvido (o link da própria
/// entrada não é seguido).
pub fn dentro_de(raizes: &[PathBuf], p: &Path) -> bool {
    let resolvido = match (p.parent(), p.file_name()) {
        (Some(pai), Some(n)) => real(pai).join(n),
        _ => p.to_path_buf(),
    };
    raizes
        .iter()
        .any(|r| p.starts_with(r) || resolvido.starts_with(r))
}

pub fn tamanho(caminho: &Path) -> u64 {
    let meta = match std::fs::symlink_metadata(caminho) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if meta.is_file() {
        return if arquivo::placeholder_nuvem(&meta) {
            0
        } else {
            meta.len()
        };
    }
    if !meta.is_dir() {
        return 0;
    }
    let mut vistos = HashSet::new();
    WalkDir::new(caminho)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !pular_dir(e))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .filter(|m| !arquivo::placeholder_nuvem(m))
        .filter(|m| arquivo::identidade(m).is_none_or(|id| vistos.insert(id)))
        .map(|m| m.len())
        .sum()
}

/// Pasta que a varredura não atravessa: placeholder de nuvem (dataless) ou montagem remota.
pub fn pular_dir(e: &walkdir::DirEntry) -> bool {
    e.depth() > 0
        && e.file_type().is_dir()
        && (e.metadata().is_ok_and(|m| arquivo::placeholder_nuvem(&m))
            || arquivo::em_montagem_remota(e.path()))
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn hardlink_conta_uma_vez() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a"), vec![0u8; 1000]).unwrap();
        std::fs::hard_link(d.path().join("a"), d.path().join("b")).unwrap();
        std::fs::write(d.path().join("c"), vec![0u8; 10]).unwrap();
        assert_eq!(tamanho(d.path()), 1010);
    }
}
