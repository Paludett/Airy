//! Pastas órfãs de jogos Epic e GOG (#80): subpasta da pasta de jogos que nenhum manifesto
//! (Epic: `*.item`, `InstallLocation`) nem entrada de registro (GOG: `path`) aponta.
//! Só lê; o registro do GOG é lido por `platform/windows.rs` e chega aqui como lista de caminhos.
//! Uma pasta que o usuário MOVEU de lugar também "parece desinstalada": por isso é sempre
//! Revisar, vai para a Lixeira e a nota avisa. `C:\XboxGames` e `WindowsApps` nunca entram.

use crate::espaco::add;
use crate::model::{Item, Risco, Secao};
use crate::platform::Plataforma;
use crate::processos::Bloqueio;
use std::fs;
use std::path::{Path, PathBuf};

pub const BLOQUEIO_EPIC: Bloqueio = Bloqueio::new(
    "Epic Games Launcher",
    &["epicgameslauncher", "epicwebhelper"],
);
pub const BLOQUEIO_GOG: Bloqueio =
    Bloqueio::new("GOG Galaxy", &["galaxyclient", "galaxyclient helper"]);

/// Subpastas que não são jogos.
const IGNORADAS: &[&str] = &[
    "launcher",
    "epic online services",
    "directxredist",
    ".egstore",
];

/// Qual launcher decide se a pasta ainda é de um jogo instalado (revalidado ao apagar).
#[derive(Clone, Debug, PartialEq)]
pub enum Origem {
    /// Pasta dos manifestos `*.item`.
    Epic(PathBuf),
    Gog,
}

/// Comparação sem caixa e sem diferença entre `/` e `\`, sem barra final.
fn chave(p: &Path) -> String {
    p.to_string_lossy()
        .to_lowercase()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_string()
}

/// Nunca tocamos nas pastas da Microsoft Store/Xbox, nem por engano de configuração.
fn proibido(p: &Path) -> bool {
    chave(p)
        .split('/')
        .any(|c| c == "windowsapps" || c == "xboxgames")
}

/// `InstallLocation` de todos os manifestos `*.item` da pasta.
pub fn epic_instalados(manifestos: &Path) -> Vec<PathBuf> {
    fs::read_dir(manifestos)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| {
            let v: serde_json::Value = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
            Some(PathBuf::from(v.get("InstallLocation")?.as_str()?))
        })
        .collect()
}

/// A pasta é (ou contém) uma instalação registrada.
fn registrada(p: &Path, instalados: &[PathBuf]) -> bool {
    let k = chave(p);
    instalados.iter().any(|i| {
        let ik = chave(i);
        ik == k || ik.starts_with(&format!("{k}/"))
    })
}

/// Subpastas de `jogos` que nenhum caminho de `instalados` cobre.
pub fn orfaos(jogos: &Path, instalados: &[PathBuf]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(jogos)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| {
            let n = chave(p);
            let n = n.rsplit('/').next().unwrap_or_default();
            !IGNORADAS.contains(&n) && !proibido(p) && !registrada(p, instalados)
        })
        .collect();
    v.sort();
    v
}

/// Revalida na hora de apagar: `true` se o jogo voltou a ter registro. Na dúvida (pasta de
/// manifestos ou registro ilegível, caminho proibido) também `true`: não apaga.
pub fn instalado_agora(p: &Path, origem: &Origem, gog: &dyn Fn() -> Option<Vec<PathBuf>>) -> bool {
    if proibido(p) {
        return true;
    }
    match origem {
        Origem::Epic(m) => !m.is_dir() || registrada(p, &epic_instalados(m)),
        Origem::Gog => gog().is_none_or(|g| registrada(p, &g)),
    }
}

fn itens_de(
    plat: &dyn Plataforma,
    launcher: &str,
    bloqueio: Bloqueio,
    origem: &Origem,
    orfaos: Vec<PathBuf>,
) -> Vec<Item> {
    let raizes = plat.raizes_limpeza();
    let mut it = Vec::new();
    for p in orfaos {
        if !raizes.iter().any(|r| p.starts_with(r)) {
            continue;
        }
        let jogo = p.file_name().unwrap_or_default().to_string_lossy();
        if let Some(item) = add(
            plat,
            &mut it,
            Secao::Caches,
            &format!("{launcher} órfã: {jogo}"),
            vec![Some(p.clone())],
            Risco::Revisar,
            &format!(
                "Sobra de jogo desinstalado do {launcher}. Se você MOVEU a pasta do jogo, ela também \
                 parece desinstalada: confira antes. Vai para a Lixeira; feche o launcher antes."
            ),
            Some(vec![plat.cmd_remover(&p)]),
        ) {
            item.so_conteudo = false;
            item.bloqueio = Some(bloqueio);
            item.launcher = Some(origem.clone());
        }
    }
    it
}

/// Órfãs do Epic: `jogos` é a pasta padrão (`Program Files\Epic Games`).
pub fn itens_epic(plat: &dyn Plataforma, manifestos: &Path, jogos: &Path) -> Vec<Item> {
    if !manifestos.is_dir() {
        return Vec::new(); // sem manifestos legíveis tudo pareceria órfão
    }
    let o = orfaos(jogos, &epic_instalados(manifestos));
    itens_de(
        plat,
        "Epic",
        BLOQUEIO_EPIC,
        &Origem::Epic(manifestos.to_path_buf()),
        o,
    )
}

/// Órfãs do GOG: `registrados` vem do registro (`None` = ilegível, nada é sugerido).
pub fn itens_gog(
    plat: &dyn Plataforma,
    registrados: Option<Vec<PathBuf>>,
    jogos: &Path,
) -> Vec<Item> {
    let Some(r) = registrados else {
        return Vec::new();
    };
    itens_de(plat, "GOG", BLOQUEIO_GOG, &Origem::Gog, orfaos(jogos, &r))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn enche(p: &Path) {
        fs::create_dir_all(p).unwrap();
        fs::write(p.join("x.bin"), vec![0u8; 2 * 1024 * 1024]).unwrap();
    }

    fn item(m: &Path, nome: &str, loc: &Path) {
        fs::create_dir_all(m).unwrap();
        let j = serde_json::json!({"InstallLocation": loc.display().to_string(), "x": 1});
        fs::write(m.join(format!("{nome}.item")), j.to_string()).unwrap();
    }

    fn nomes(v: &[PathBuf]) -> Vec<String> {
        v.iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn epic_so_pasta_sem_manifesto_e_ignora_launcher_e_manifesto_ruim() {
        let d = tempfile::tempdir().unwrap();
        let (m, j) = (d.path().join("Manifests"), d.path().join("Epic Games"));
        for n in ["Fortnite", "Velho", "Launcher", "DirectXRedist"] {
            enche(&j.join(n));
        }
        item(&m, "a", &j.join("fortnite")); // caixa diferente
        fs::write(m.join("quebrado.item"), "{nao e json").unwrap();
        fs::write(m.join("outro.txt"), "{}").unwrap();
        let inst = epic_instalados(&m);
        assert_eq!(inst.len(), 1);
        assert_eq!(nomes(&orfaos(&j, &inst)), ["Velho"]);
    }

    #[test]
    fn pasta_que_contem_instalacao_registrada_nao_e_orfa() {
        let d = tempfile::tempdir().unwrap();
        let j = d.path().join("jogos");
        enche(&j.join("Studio/Jogo"));
        assert!(orfaos(&j, &[j.join("Studio").join("Jogo")]).is_empty());
    }

    #[test]
    fn xbox_e_windowsapps_nunca_entram() {
        let d = tempfile::tempdir().unwrap();
        enche(&d.path().join("WindowsApps/App"));
        enche(&d.path().join("XboxGames/Halo"));
        assert!(orfaos(&d.path().join("WindowsApps"), &[]).is_empty());
        assert!(orfaos(&d.path().join("XboxGames"), &[]).is_empty());
        let nada = || Some(vec![]);
        assert!(instalado_agora(
            &d.path().join("XboxGames/Halo"),
            &Origem::Gog,
            &nada
        ));
    }

    #[test]
    fn revalida_epic_e_gog_e_na_duvida_recusa() {
        let d = tempfile::tempdir().unwrap();
        let (m, j) = (d.path().join("Manifests"), d.path().join("Epic Games"));
        fs::create_dir_all(&m).unwrap();
        let velho = j.join("Velho");
        let epic = Origem::Epic(m.clone());
        let nada = || Some(vec![]);
        assert!(!instalado_agora(&velho, &epic, &nada));
        item(&m, "v", &velho); // voltou
        assert!(instalado_agora(&velho, &epic, &nada));
        assert!(instalado_agora(
            &velho,
            &Origem::Epic(d.path().join("sumiu")),
            &nada
        ));
        let g = j.join("Gog");
        assert!(!instalado_agora(&g, &Origem::Gog, &nada));
        let volta = || Some(vec![g.clone()]);
        assert!(instalado_agora(&g, &Origem::Gog, &volta));
        assert!(instalado_agora(&g, &Origem::Gog, &|| None)); // registro ilegível
    }
}
