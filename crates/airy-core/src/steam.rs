//! Pastas órfãs da Steam (#79): `common/<jogo>`, `workshop/content/<appid>` e
//! `shadercache/<appid>` de jogos que não estão mais instalados em NENHUMA biblioteca.
//! Só lê arquivos; a Steam em si, `.acf`, `libraryfolders.vdf` e `userdata` nunca entram
//! (a denylist #73 também os recusa). A pasta da Steam vem da plataforma.

use crate::espaco::add;
use crate::model::{Item, Risco, Secao};
use crate::platform::Plataforma;
use crate::processos::Bloqueio;
use keyvalues_parser::{Parser, Vdf};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const BLOQUEIO: Bloqueio = Bloqueio::new(
    "Steam",
    &["steam", "steamwebhelper", "steamwebhelper.sh", "steam_osx"],
);

/// Pastas de `common` que não são jogos.
const IGNORADAS: &[&str] = &["steamworks shared", "steam controller configs"];

fn ler_vdf(p: &Path) -> Option<Vdf<'static>> {
    let txt = fs::read_to_string(p).ok()?;
    let vdf = Parser::new().parse(&txt).ok()?;
    Some(Vdf::from(vdf).into_owned())
}

/// Pasta da Steam + as bibliotecas de `steamapps/libraryfolders.vdf` (só as que existem).
pub fn bibliotecas(steam: &Path) -> Vec<PathBuf> {
    let mut v = vec![steam.to_path_buf()];
    if let Some(vdf) = ler_vdf(&steam.join("steamapps/libraryfolders.vdf")) {
        if let Some(obj) = vdf.value.get_obj() {
            for entrada in obj.values().flatten() {
                let caminho = entrada
                    .get_obj()
                    .and_then(|o| o.get("path")?.first()?.get_str());
                if let Some(p) = caminho.map(PathBuf::from) {
                    if !v.contains(&p) && p.join("steamapps").is_dir() {
                        v.push(p);
                    }
                }
            }
        }
    }
    v
}

struct Instalado {
    /// `installdir` em minúsculas.
    dirs: HashSet<String>,
    /// appids com `appmanifest_<appid>.acf`.
    ids: HashSet<String>,
}

fn instalados(bibliotecas: &[PathBuf]) -> Instalado {
    let mut r = Instalado {
        dirs: HashSet::new(),
        ids: HashSet::new(),
    };
    for lib in bibliotecas {
        for e in fs::read_dir(lib.join("steamapps"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let nome = e.file_name().to_string_lossy().to_lowercase();
            let Some(id) = nome
                .strip_prefix("appmanifest_")
                .and_then(|n| n.strip_suffix(".acf"))
            else {
                continue;
            };
            r.ids.insert(id.to_string());
            let dir = ler_vdf(&e.path()).and_then(|v| {
                let o = v.value.get_obj()?;
                Some(o.get("installdir")?.first()?.get_str()?.to_lowercase())
            });
            if let Some(d) = dir {
                r.dirs.insert(d);
            }
        }
    }
    r
}

fn nome_min(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn subpastas(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

/// Pastas órfãs, uma lista por biblioteca (na ordem de `bibliotecas`).
pub fn orfaos(steam: &Path) -> Vec<PathBuf> {
    let libs = bibliotecas(steam);
    let inst = instalados(&libs);
    let mut out = Vec::new();
    for lib in &libs {
        let sa = lib.join("steamapps");
        let jogos = subpastas(&sa.join("common")).into_iter().filter(|p| {
            let n = nome_min(p);
            !IGNORADAS.contains(&n.as_str()) && !inst.dirs.contains(&n)
        });
        let por_id = ["workshop/content", "shadercache"]
            .iter()
            .flat_map(|d| subpastas(&sa.join(d)))
            .filter(|p| !inst.ids.contains(&nome_min(p)));
        out.extend(jogos.chain(por_id));
    }
    out
}

/// Raízes de limpeza (allowlist) das pastas acima, em todas as bibliotecas.
pub fn raizes(steam: &Path) -> Vec<PathBuf> {
    bibliotecas(steam)
        .iter()
        .flat_map(|l| {
            ["common", "workshop/content", "shadercache"]
                .map(|d| crate::util::real(&l.join("steamapps").join(d)))
        })
        .collect()
}

/// Revalida na hora de apagar, a partir da pasta PRINCIPAL da Steam e de todas as
/// bibliotecas: `true` se o jogo voltou a ter manifesto em qualquer uma. Na dúvida (pasta
/// da Steam ilegível, caminho que não é `common/<jogo>`, `workshop/content/<id>` ou
/// `shadercache/<id>`) também `true`: não apaga.
pub fn instalado_agora(p: &Path, steam: &Path) -> bool {
    if !steam.join("steamapps").is_dir() {
        return true;
    }
    let pai = p.parent().map(nome_min).unwrap_or_default();
    let avo = p
        .parent()
        .and_then(Path::parent)
        .map(nome_min)
        .unwrap_or_default();
    let por_dir = match (pai.as_str(), avo.as_str()) {
        ("common", "steamapps") => true,
        ("content", "workshop") | ("shadercache", "steamapps") => false,
        _ => return true,
    };
    let inst = instalados(&bibliotecas(steam));
    if por_dir {
        inst.dirs.contains(&nome_min(p))
    } else {
        inst.ids.contains(&nome_min(p))
    }
}

/// Itens de limpeza (um por pasta órfã, para a Lixeira) dentro da allowlist da plataforma.
pub fn itens(plat: &dyn Plataforma, steam: &Path) -> Vec<Item> {
    let raizes = plat.raizes_limpeza();
    let mut it = Vec::new();
    for p in orfaos(steam) {
        if !crate::util::dentro_de(&raizes, &p) {
            continue;
        }
        let jogo = p.file_name().unwrap_or_default().to_string_lossy();
        let onde = match p.parent().and_then(|x| x.file_name()) {
            Some(n) if n == "common" => "jogo desinstalado",
            Some(n) if n == "content" => "workshop de jogo desinstalado",
            _ => "shader cache de jogo desinstalado",
        };
        if let Some(item) = add(
            plat,
            &mut it,
            Secao::Caches,
            &format!("Steam órfã: {jogo}"),
            vec![Some(p.clone())],
            Risco::Revisar,
            &format!("Sobra de {onde}. Vai para a Lixeira; feche o Steam antes."),
            Some(vec![plat.cmd_remover(&p)]),
        ) {
            item.so_conteudo = false;
            item.bloqueio = Some(BLOQUEIO);
            item.steam = Some(steam.to_path_buf());
        }
    }
    it
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;

    fn enche(p: &Path) {
        fs::create_dir_all(p).unwrap();
        fs::write(p.join("x.bin"), vec![0u8; 2 * 1024 * 1024]).unwrap();
    }

    pub(crate) fn acf(lib: &Path, id: &str, dir: &str) {
        let sa = lib.join("steamapps");
        fs::create_dir_all(&sa).unwrap();
        fs::write(
            sa.join(format!("appmanifest_{id}.acf")),
            format!("\"AppState\"\n{{\n\t\"appid\"\t\"{id}\"\n\t\"installdir\"\t\"{dir}\"\n}}\n"),
        )
        .unwrap();
    }

    /// Duas bibliotecas: `steam` (principal) e `lib2`. Devolve (steam, lib2).
    pub(crate) fn cena(raiz: &Path) -> (PathBuf, PathBuf) {
        let (steam, lib2) = (raiz.join("Steam"), raiz.join("jogos/SteamLibrary"));
        fs::create_dir_all(lib2.join("steamapps")).unwrap();
        let vdf = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\"{}\"\n\t}}\n}}\n",
            // como a Steam grava: barra invertida escapada (caminhos do Windows)
            steam.display().to_string().replace('\\', "\\\\"),
            lib2.display().to_string().replace('\\', "\\\\")
        );
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::write(steam.join("steamapps/libraryfolders.vdf"), &vdf).unwrap();
        fs::write(lib2.join("steamapps/libraryfolders.vdf"), &vdf).unwrap();
        // instalados: JogoA (principal), JogoB (lib2, pasta com outra caixa)
        acf(&steam, "1", "JogoA");
        acf(&lib2, "2", "JogoB");
        enche(&steam.join("steamapps/common/JogoA"));
        enche(&steam.join("steamapps/common/jogob")); // instalado na OUTRA biblioteca
        enche(&steam.join("steamapps/common/Velho")); // órfão
        enche(&lib2.join("steamapps/common/JogoB"));
        enche(&lib2.join("steamapps/common/Velho2")); // órfão na lib2
        enche(&steam.join("steamapps/common/Steamworks Shared"));
        enche(&steam.join("steamapps/workshop/content/1")); // appid instalado
        enche(&steam.join("steamapps/workshop/content/99")); // órfão
        enche(&steam.join("steamapps/shadercache/2")); // instalado na lib2
        enche(&lib2.join("steamapps/shadercache/77")); // órfão
        (steam, lib2)
    }

    fn nomes(v: &[PathBuf]) -> Vec<String> {
        v.iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn orfaos_em_duas_bibliotecas_sem_marcar_jogo_instalado_em_outra() {
        let d = tempfile::tempdir().unwrap();
        let (steam, lib2) = cena(d.path());
        let o = orfaos(&steam);
        assert_eq!(nomes(&o), ["Velho", "99", "Velho2", "77"]);
        assert!(o[0].starts_with(steam.join("steamapps/common")));
        assert!(o[2].starts_with(lib2.join("steamapps/common")));
        assert!(!o.contains(&steam) && !o.contains(&lib2));
    }

    #[test]
    fn revalida_a_partir_da_principal_com_todas_as_bibliotecas() {
        let d = tempfile::tempdir().unwrap();
        let (steam, lib2) = cena(d.path());
        let velho = steam.join("steamapps/common/Velho");
        let velho2 = lib2.join("steamapps/common/Velho2"); // órfão em biblioteca secundária
        assert!(!instalado_agora(&velho, &steam));
        assert!(!instalado_agora(&velho2, &steam), "secundária é apagável");
        assert!(instalado_agora(
            &steam.join("steamapps/common/JogoA"),
            &steam
        ));
        // jogo reaparece em OUTRA biblioteca depois da varredura
        acf(&lib2, "5", "VELHO");
        assert!(instalado_agora(&velho, &steam));
        acf(&steam, "6", "velho2");
        assert!(instalado_agora(&velho2, &steam));
        assert!(!instalado_agora(
            &steam.join("steamapps/workshop/content/99"),
            &steam
        ));
        acf(&lib2, "99", "Qualquer");
        assert!(instalado_agora(
            &steam.join("steamapps/workshop/content/99"),
            &steam
        ));
        // forma desconhecida ou Steam ilegível: na dúvida, não apaga
        assert!(instalado_agora(&steam.join("outra/coisa"), &steam));
        assert!(instalado_agora(&velho, &d.path().join("nao-existe")));
    }

    #[test]
    fn raizes_cobrem_todas_as_bibliotecas() {
        let d = tempfile::tempdir().unwrap();
        let (steam, lib2) = cena(d.path());
        let r = raizes(&steam);
        // a allowlist é resolvida (macOS: /var -> /private/var; Windows: sem prefixo \\?\)
        let real = crate::util::real;
        assert!(r.contains(&real(&lib2.join("steamapps/common"))));
        assert!(r.contains(&real(&steam.join("steamapps/shadercache"))));
    }
}
