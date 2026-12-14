//! Toolchains, SDKs e caches de IDEs antigos (#85): rustup, JetBrains, VS Code e Android.
//! Só lê. Caminhos que variam por sistema (JetBrains, VS Code) vêm de `Plataforma::pastas_ide`.

use crate::espaco::{add, so_comando};
use crate::model::{Item, Risco, Secao};
use crate::platform::Plataforma;
use crate::processos::Bloqueio;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const BLOQUEIO_JETBRAINS: Bloqueio = Bloqueio::new(
    "a IDE JetBrains",
    &[
        "idea",
        "idea64",
        "pycharm",
        "pycharm64",
        "webstorm",
        "webstorm64",
        "clion",
        "clion64",
        "goland",
        "goland64",
        "rider",
        "rider64",
        "phpstorm",
        "phpstorm64",
        "rubymine",
        "rubymine64",
        "datagrip",
        "datagrip64",
        "rustrover",
        "rustrover64",
        "studio",
        "studio64",
    ],
);

pub const BLOQUEIO_VSCODE: Bloqueio = Bloqueio::new(
    "o VS Code",
    &["code", "code-insiders", "codium", "vscodium"],
);

/// Pastas de IDE que mudam de um sistema para outro.
#[derive(Default, Debug)]
pub struct PastasIde {
    /// Onde ficam as pastas `<Produto><versão>` com os caches do JetBrains.
    pub jetbrains: Option<PathBuf>,
    /// `User/workspaceStorage` do VS Code (e variantes).
    pub vscode: Vec<PathBuf>,
}

/// Só nomes que não escapam do comando de shell/PowerShell.
fn nome_seguro(n: &str) -> bool {
    !n.is_empty()
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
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

fn nome_de(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// ---------- rustup ----------

/// Canal pedido por `rust-toolchain(.toml)` na pasta do projeto, se houver.
pub fn canal_rust(dir: &Path) -> Option<String> {
    let txt = ["rust-toolchain.toml", "rust-toolchain"]
        .iter()
        .find_map(|f| fs::read_to_string(dir.join(f)).ok())?;
    let canal = txt
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "channel").then(|| v.trim().trim_matches(['"', '\'']).to_string())
        })
        // formato antigo: o arquivo é só o nome do canal
        .or_else(|| {
            txt.lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#') && !l.contains(['[', '=']))
                .map(String::from)
        })?;
    (!canal.is_empty()).then_some(canal)
}

/// `true` se a pasta de toolchain (`stable-x86_64-...`) atende ao nome pedido (`stable`,
/// `1.75`, `nightly-2024-01-01`, ou o nome completo). Na dúvida, atende (não sugere).
fn atende(toolchain: &str, pedido: &str) -> bool {
    let t = toolchain.to_lowercase();
    let p = pedido.to_lowercase();
    t == p
        || t.strip_prefix(&p)
            .is_some_and(|r| r.starts_with(['-', '.']))
}

/// Toolchains instaladas que nem são a padrão, nem têm `override`, nem são pedidas por
/// algum projeto (`canais`). Só comando: `rustup toolchain uninstall`.
pub fn rustup(plat: &dyn Plataforma, rustup_home: &Path, canais: &[String]) -> Vec<Item> {
    let mut em_uso: Vec<String> = canais.to_vec();
    if let Ok(cfg) = fs::read_to_string(rustup_home.join("settings.toml")) {
        let mut secao = "";
        for l in cfg.lines().map(str::trim) {
            if l.starts_with('[') {
                secao = l;
            } else if let Some((k, v)) = l.rsplit_once('=') {
                let v = v.trim().trim_matches(['"', '\'']).to_string();
                if (secao == "[overrides]") || k.trim() == "default_toolchain" {
                    em_uso.push(v);
                }
            }
        }
    }
    let mut it = Vec::new();
    for p in subpastas(&rustup_home.join("toolchains")) {
        let tc = nome_de(&p);
        if !nome_seguro(&tc) || em_uso.iter().any(|u| atende(&tc, u)) {
            continue;
        }
        let cmd = format!("rustup toolchain uninstall {tc}");
        add(
            plat,
            &mut it,
            Secao::Caches,
            &format!("Toolchain do Rust: {tc}"),
            vec![Some(p)],
            Risco::Revisar,
            "Nenhum projeto achado usa esta toolchain e ela não é a padrão. Confira antes: o comando a remove.",
            Some(vec![cmd]),
        );
    }
    let nomes: Vec<_> = it.iter().map(|i| i.nome.clone()).collect();
    for n in nomes {
        so_comando(&mut it, &n);
    }
    it
}

// ---------- JetBrains ----------

/// `IntelliJIdea2024.1` -> ("IntelliJIdea", [2024, 1]).
fn produto_versao(nome: &str) -> Option<(&str, Vec<u32>)> {
    let i = nome.find(|c: char| c.is_ascii_digit())?;
    let (produto, ver) = nome.split_at(i);
    let v: Option<Vec<u32>> = ver.split('.').map(|n| n.parse().ok()).collect();
    let v = v.filter(|v| v.len() >= 2)?;
    (!produto.is_empty()).then_some((produto, v))
}

/// Pastas de versões antigas, quando existe uma mais nova do MESMO produto.
pub fn jetbrains(plat: &dyn Plataforma, base: &Path) -> Vec<Item> {
    let pastas = subpastas(base);
    let mut novas: HashMap<String, Vec<u32>> = HashMap::new();
    for p in &pastas {
        if let Some((prod, v)) = produto_versao(&nome_de(p)) {
            let atual = novas.entry(prod.to_string()).or_default();
            if v > *atual {
                *atual = v;
            }
        }
    }
    let mut it = Vec::new();
    for p in pastas {
        let nome = nome_de(&p);
        let Some((prod, v)) = produto_versao(&nome) else {
            continue;
        };
        if v >= novas[prod] {
            continue;
        }
        if let Some(i) = add(
            plat,
            &mut it,
            Secao::Caches,
            &format!("Cache antigo do JetBrains: {nome}"),
            vec![Some(p.clone())],
            Risco::Seguro,
            "Versão antiga da IDE: existe uma mais nova do mesmo produto. A IDE recria o que precisar.",
            Some(vec![plat.cmd_remover(&p)]),
        ) {
            i.so_conteudo = false;
            i.bloqueio = Some(BLOQUEIO_JETBRAINS);
        }
    }
    it
}

// ---------- VS Code ----------

fn decodifica(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Pasta que o `workspace.json` aponta; `None` se não for um `file://` local legível.
fn origem(ws: &Path) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(ws).ok()?).ok()?;
    let uri = v.get("folder").or_else(|| v.get("workspace"))?.as_str()?;
    // só `file:///` (host vazio): UNC e `file://host/...` não são caminhos locais
    let p = decodifica(uri.strip_prefix("file://")?)?;
    if !p.starts_with('/') {
        return None;
    }
    // Windows: `file:///c:/x` -> `/c:/x`
    let p = if cfg!(windows) {
        p.strip_prefix('/').unwrap_or(&p).to_string()
    } else {
        p
    };
    Some(PathBuf::from(p)).filter(|p| p.is_absolute())
}

/// Órfã: a origem sumiu MAS o pai imediato existe (pendrive/disco de rede fora não conta).
fn orfa(ws: &Path) -> bool {
    origem(ws).is_some_and(|o| !o.exists() && o.parent().is_some_and(Path::exists))
}

/// `workspaceStorage/<hash>` cuja pasta de origem não existe mais (um item só, na Lixeira).
pub fn vscode(plat: &dyn Plataforma, storages: &[PathBuf]) -> Vec<Item> {
    let orfas: Vec<Option<PathBuf>> = storages
        .iter()
        .flat_map(|s| subpastas(s))
        .filter(|p| orfa(&p.join("workspace.json")))
        .map(Some)
        .collect();
    let mut it = Vec::new();
    if let Some(i) = add(
        plat,
        &mut it,
        Secao::Caches,
        "Dados do VS Code de pastas que não existem mais",
        orfas,
        Risco::Seguro,
        "Cache de workspaces cuja pasta foi apagada ou movida.",
        None,
    ) {
        i.so_conteudo = false;
        i.bloqueio = Some(BLOQUEIO_VSCODE);
        i.comandos = i.caminhos.iter().map(|p| plat.cmd_remover(p)).collect();
    }
    it
}

// ---------- Android ----------

/// `~/.android`: `cache` é seguro; cada AVD só informa (tem dados do emulador).
pub fn android(plat: &dyn Plataforma, dir: &Path) -> Vec<Item> {
    let mut it = Vec::new();
    add(
        plat,
        &mut it,
        Secao::Caches,
        "Cache do Android (~/.android/cache)",
        vec![Some(dir.join("cache"))],
        Risco::Seguro,
        "Recriado pelas ferramentas do Android.",
        None,
    );
    for p in subpastas(&dir.join("avd")) {
        let Some(avd) = nome_de(&p).strip_suffix(".avd").map(String::from) else {
            continue;
        };
        if !nome_seguro(&avd) {
            continue;
        }
        let nome = format!("Emulador Android: {avd}");
        add(
            plat,
            &mut it,
            Secao::Caches,
            &nome,
            vec![Some(p)],
            Risco::Revisar,
            "Tem dados do emulador (apps, arquivos). Só apague se não usa mais.",
            Some(vec![format!("avdmanager delete avd -n {avd}")]),
        );
        so_comando(&mut it, &nome);
    }
    it
}

// ---------- entradas para a varredura ----------

/// JetBrains, VS Code e Android do perfil da plataforma.
pub fn itens_ide(plat: &dyn Plataforma) -> Vec<Item> {
    let pastas = plat.pastas_ide();
    let mut v = Vec::new();
    if let Some(b) = pastas.jetbrains {
        v.extend(jetbrains(plat, &b));
    }
    v.extend(vscode(plat, &pastas.vscode));
    if let Some(h) = plat.pasta_usuario() {
        v.extend(android(plat, &h.join(".android")));
    }
    v
}

/// Toolchains do rustup sem uso nos `canais` dos projetos achados pela varredura.
pub fn itens_rustup(plat: &dyn Plataforma, canais: &[String]) -> Vec<Item> {
    plat.pasta_usuario()
        .map(|h| rustup(plat, &h.join(".rustup"), canais))
        .unwrap_or_default()
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::platform::SemSuporte;

    fn enche(p: &Path) {
        fs::create_dir_all(p).unwrap();
        fs::write(p.join("x.bin"), vec![0u8; 2 * 1024 * 1024]).unwrap();
    }

    fn nomes(v: &[Item]) -> Vec<&str> {
        v.iter().map(|i| i.nome.as_str()).collect()
    }

    #[test]
    fn rustup_poupa_padrao_override_e_toolchain_de_projeto() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        for t in [
            "stable-x86_64-unknown-linux-gnu",
            "nightly-2024-01-01-x86_64-unknown-linux-gnu",
            "1.75.0-x86_64-unknown-linux-gnu",
            "1.60.0-x86_64-unknown-linux-gnu",
            "beta-x86_64-unknown-linux-gnu",
            "1.70.0-x86_64-unknown-linux-gnu",
        ] {
            enche(&h.join("toolchains").join(t));
        }
        fs::write(
            h.join("settings.toml"),
            "default_toolchain = \"stable-x86_64-unknown-linux-gnu\"\n[overrides]\n\"/tmp/a\" = \"1.70.0-x86_64-unknown-linux-gnu\"\n",
        )
        .unwrap();
        let canais = vec!["nightly-2024-01-01".to_string(), "1.75".to_string()];
        let it = rustup(&SemSuporte, h, &canais);
        assert_eq!(
            nomes(&it),
            [
                "Toolchain do Rust: 1.60.0-x86_64-unknown-linux-gnu",
                "Toolchain do Rust: beta-x86_64-unknown-linux-gnu"
            ]
        );
        for i in &it {
            assert!(i.caminhos.is_empty() && i.risco == Risco::Revisar);
            assert!(i.comandos[0].starts_with("rustup toolchain uninstall "));
        }
        // a pasta nunca é tocada
        assert!(h
            .join("toolchains/beta-x86_64-unknown-linux-gnu/x.bin")
            .exists());
    }

    #[test]
    fn canal_do_projeto_toml_e_formato_antigo() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        let b = d.path().join("b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(
            a.join("rust-toolchain.toml"),
            "[toolchain]\nchannel = \"1.75.0\"\ncomponents = [\"clippy\"]\n",
        )
        .unwrap();
        fs::write(b.join("rust-toolchain"), "nightly-2024-01-01\n").unwrap();
        assert_eq!(canal_rust(&a).as_deref(), Some("1.75.0"));
        assert_eq!(canal_rust(&b).as_deref(), Some("nightly-2024-01-01"));
        assert_eq!(canal_rust(d.path()), None);
    }

    #[test]
    fn jetbrains_so_versoes_antigas_do_mesmo_produto() {
        let d = tempfile::tempdir().unwrap();
        for n in [
            "IntelliJIdea2023.3",
            "IntelliJIdea2024.1",
            "IntelliJIdea2024.1.2",
            "PyCharm2023.1",
            "Rider2024.2",
            "Rider2024.10",
            "consentOptions",
        ] {
            enche(&d.path().join(n));
        }
        let it = jetbrains(&SemSuporte, d.path());
        assert_eq!(
            nomes(&it),
            [
                "Cache antigo do JetBrains: IntelliJIdea2023.3",
                "Cache antigo do JetBrains: IntelliJIdea2024.1",
                "Cache antigo do JetBrains: Rider2024.2"
            ]
        );
        for i in &it {
            assert!(i.bloqueio.is_some() && !i.so_conteudo && i.risco == Risco::Seguro);
        }
        // versão atual de cada produto nunca aparece
        assert!(!it.iter().any(|i| i.caminhos[0].ends_with("PyCharm2023.1")
            || i.caminhos[0].ends_with("IntelliJIdea2024.1.2")
            || i.caminhos[0].ends_with("Rider2024.10")));
    }

    #[test]
    fn vscode_so_quando_a_pasta_de_origem_sumiu() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("User/workspaceStorage");
        let viva = d.path().join("projeto vivo");
        fs::create_dir_all(&viva).unwrap();
        // Como o VS Code grava: `file:///home/a` ou `file:///c%3A/Users/a` (sempre `/`).
        let uri = |p: &Path| {
            let s = p.display().to_string().replace('\\', "/");
            let s = s.replace(' ', "%20").replacen(':', "%3A", 1);
            format!("file:///{}", s.trim_start_matches('/'))
        };
        let escreve = |hash: &str, json: String| {
            enche(&ws.join(hash));
            fs::write(ws.join(hash).join("workspace.json"), json).unwrap();
        };
        let json = |k: &str, v: String| format!("{{\"{k}\":\"{v}\"}}");
        escreve("viva", json("folder", uri(&viva)));
        escreve("morta", json("folder", uri(&d.path().join("sumiu"))));
        escreve(
            "morta-ws",
            json("workspace", uri(&d.path().join("sumiu.code-workspace"))),
        );
        escreve(
            "remota",
            json("folder", "vscode-remote://ssh-remote+x/home/a".into()),
        );
        escreve("unc", json("folder", "file://servidor/share/x".into()));
        escreve(
            "relativo",
            json(
                "folder",
                "file:///../../sumiu".replacen("file:///", "file://", 1),
            ),
        );
        escreve(
            "sem-pai",
            json("folder", uri(&d.path().join("usb-fora/projeto"))),
        );
        enche(&ws.join("sem-json"));
        let it = vscode(&SemSuporte, std::slice::from_ref(&ws));
        assert_eq!(it.len(), 1);
        let i = &it[0];
        assert!(i.bloqueio.is_some() && !i.so_conteudo);
        let mut c: Vec<_> = i.caminhos.iter().map(|p| nome_de(p)).collect();
        c.sort();
        assert_eq!(c, ["morta", "morta-ws"]);
        assert!(ws.join("viva/x.bin").exists());
    }

    #[test]
    fn android_cache_seguro_e_avd_so_informativo() {
        let d = tempfile::tempdir().unwrap();
        enche(&d.path().join("cache"));
        enche(&d.path().join("avd/Pixel_7.avd"));
        enche(&d.path().join("avd/Pixel_7.ini.d")); // não é AVD
        let it = android(&SemSuporte, d.path());
        assert_eq!(
            nomes(&it),
            [
                "Cache do Android (~/.android/cache)",
                "Emulador Android: Pixel_7"
            ]
        );
        assert!(it[0].risco == Risco::Seguro && it[0].caminhos == [d.path().join("cache")]);
        assert!(it[1].risco == Risco::Revisar && it[1].caminhos.is_empty());
        assert_eq!(it[1].comandos, ["avdmanager delete avd -n Pixel_7"]);
    }
}
