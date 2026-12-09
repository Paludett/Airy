//! Denylist de caminhos sensíveis (#73): vale DENTRO das raízes permitidas e é revalidada em
//! `limpar::validar`, igual à allowlist. Também filtra a varredura de projetos/gigantes.
//!
//! Recusa o caminho que É um destes nomes, ou que CONTÉM um deles (descendente). Comparação
//! sem diferenciar maiúsculas, por componente de caminho (nunca por substring).

use std::path::{Component, Path};
use walkdir::WalkDir;

/// Componente isolado, em qualquer ponto do caminho.
const NOMES: &[&str] = &[
    // sessão de navegador/Electron
    "cookies",
    "login data",
    "local storage",
    "indexeddb",
    "places.sqlite",
    // chaves
    ".ssh",
    ".gnupg",
    // Steam
    "userdata",
    "libraryfolders.vdf",
    // Windows
    "windowsapps",
    "xboxgames",
    "winsxs",
];

/// Sequências de componentes consecutivos, em qualquer ponto do caminho.
const SEQUENCIAS: &[&[&str]] = &[
    &["library", "keychains"],
    &["library", "mobile documents"], // a exclusão propaga para o iCloud
    &["windows", "installer"],
    &["programdata", "package cache"],
    &["softwaredistribution", "datastore"],
];

/// Só a pasta inteira: subpastas de cache específicas continuam permitidas.
const PASTA_INTEIRA: &[&[&str]] = &[&["library", "containers"], &["library", "group containers"]];

fn partes(p: &Path) -> Vec<String> {
    p.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect()
}

/// Devolve o que casou, ou `None`. Só olha o próprio caminho (nenhum descendente).
pub fn casa(p: &Path) -> Option<String> {
    let c = partes(p);
    for n in &c {
        if NOMES.contains(&n.as_str()) || (n.starts_with("appmanifest_") && n.ends_with(".acf")) {
            return Some(n.clone());
        }
    }
    for s in SEQUENCIAS {
        if c.windows(s.len())
            .any(|w| w.iter().zip(*s).all(|(a, b)| a == b))
        {
            return Some(s.join("/"));
        }
    }
    for s in PASTA_INTEIRA {
        if c.ends_with(&s.iter().map(|x| x.to_string()).collect::<Vec<_>>()) {
            return Some(s.join("/"));
        }
    }
    None
}

/// Código de pacote (npm/pip) nunca é dado sensível: `node_modules/cookies` é só uma dependência.
fn pacotes(n: &std::ffi::OsStr) -> bool {
    let n = n.to_string_lossy().to_lowercase();
    n == "node_modules" || n == "site-packages"
}

/// Como `casa`, mas também olha tudo que está dentro de `p` (sem seguir links).
/// ponytail: percorre a árvore inteira; indexar/cachear só se ficar lento em pastas enormes.
pub fn casa_fundo(p: &Path) -> Option<String> {
    casa(p).or_else(|| {
        // o filter_entry não vê a própria raiz (min_depth 1): `node_modules` direto também vale
        if p.file_name().is_some_and(pacotes) {
            return None;
        }
        WalkDir::new(p)
            .follow_links(false)
            .min_depth(1)
            .into_iter()
            .filter_entry(|e| !e.file_type().is_dir() || !pacotes(e.file_name()))
            .filter_map(Result::ok)
            .find_map(|e| casa(e.path()))
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;

    #[test]
    fn casa_cada_grupo_sem_diferenciar_maiusculas() {
        for p in [
            "/h/.config/google-chrome/Default/Cookies",
            "/h/x/LOGIN DATA",
            "/h/x/Local Storage/leveldb",
            "/h/x/IndexedDB",
            "/h/.mozilla/p/places.sqlite",
            "/h/.ssh/id_rsa",
            "/h/.gnupg",
            "/h/Library/Keychains",
            "/h/Library/Mobile Documents/com~apple~CloudDocs",
            "/s/steam/userdata/1",
            "/s/steam/steamapps/appmanifest_730.acf",
            "/s/steam/steamapps/libraryfolders.vdf",
            "C:/Program Files/WindowsApps/x",
            "C:/XboxGames/jogo",
            "C:/Windows/Installer/a.msi",
            "C:/ProgramData/Package Cache/x",
            "C:/Windows/SoftwareDistribution/DataStore/x",
            "C:/Windows/WinSxS",
            "/h/Library/Containers",
            "/h/Library/Group Containers",
        ] {
            assert!(casa(Path::new(p)).is_some(), "{p}");
        }
    }

    #[test]
    fn permite_o_resto_e_subpastas_de_containers() {
        for p in [
            "/h/.cache/pip",
            "/h/cookies_app/x", // componente diferente, não substring
            "/h/Library/Containers/com.x/Data/Library/Caches",
            "/h/Library/Caches",
            "/h/Windows/Temp",
            "/s/steam/steamapps/common/jogo",
        ] {
            assert_eq!(casa(Path::new(p)), None, "{p}");
        }
    }

    #[test]
    fn fundo_acha_descendente() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("perfil/Default");
        fs::create_dir_all(&sub).unwrap();
        assert_eq!(casa_fundo(&d.path().join("perfil")), None);
        fs::write(sub.join("Cookies"), "x").unwrap();
        assert!(casa_fundo(&d.path().join("perfil")).is_some());
    }

    #[test]
    fn fundo_nao_desce_em_pacotes() {
        let d = tempfile::tempdir().unwrap();
        for s in ["node_modules/cookies", "venv/lib/site-packages/cookies"] {
            fs::create_dir_all(d.path().join("proj").join(s)).unwrap();
        }
        assert_eq!(casa_fundo(&d.path().join("proj")), None);
        // o caminho direto continua recusado
        assert!(casa(&d.path().join("proj/node_modules/cookies")).is_some());
    }
}
