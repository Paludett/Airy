//! Backups de iPhone/iPad (MobileSync) e snapshots locais do Time Machine (#87).
//! Backups: um item por backup (Cuidado, Lixeira), nome do aparelho e data do `Info.plist`
//! (XML; backup criptografado/binário cai no nome da pasta). Snapshots: SÓ comando, o app
//! nunca roda `tmutil` para apagar (listar é a única chamada, via `Plataforma`).

use crate::espaco::add;
use crate::model::{Item, Risco, Secao};
use crate::platform::Plataforma;
use crate::processos::Bloqueio;
use std::fs;
use std::path::{Path, PathBuf};

pub const BLOQUEIO_APPLE: Bloqueio = Bloqueio::new(
    "iTunes ou Apple Devices",
    &[
        "itunes",
        "applemobiledeviceservice",
        "apple devices",
        "appledevices",
        "applemobiledevicehelper",
    ],
);

/// Texto do primeiro `<tag>` logo depois de `<key>chave</key>`.
fn valor(xml: &str, chave: &str, tag: &str) -> Option<String> {
    let depois = xml.split_once(&format!("<key>{chave}</key>"))?.1;
    let ini = format!("<{tag}>");
    let corpo = depois.split_once(&ini)?.1;
    let v = corpo.split_once(&format!("</{tag}>"))?.0.trim();
    // só aceita se a tag vem antes da próxima chave (senão o valor é de outra entrada)
    let prox_chave = depois.find("<key>").unwrap_or(usize::MAX);
    if depois.find(&ini)? > prox_chave {
        return None;
    }
    Some(
        v.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&"),
    )
}

/// `(nome do aparelho, data dd/mm/aaaa)` do `Info.plist` em XML.
pub fn info_plist(xml: &str) -> (Option<String>, Option<String>) {
    let nome = valor(xml, "Device Name", "string").filter(|n| !n.is_empty());
    let data = valor(xml, "Last Backup Date", "date").and_then(|d| {
        let (a, resto) = d.get(..10)?.split_once('-')?;
        let (m, dia) = resto.split_once('-')?;
        Some(format!("{dia}/{m}/{a}"))
    });
    (nome, data)
}

/// Um item por subpasta de `pasta` que tem `Info.plist`.
pub fn itens_backups(plat: &dyn Plataforma, pastas: &[PathBuf]) -> Vec<Item> {
    let raizes = plat.raizes_limpeza();
    let mut it = Vec::new();
    for pasta in pastas {
        let mut subs: Vec<PathBuf> = fs::read_dir(pasta)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .filter(|p| p.join("Info.plist").is_file() && raizes.iter().any(|r| p.starts_with(r)))
            .collect();
        subs.sort();
        for p in subs {
            let (nome, data) = fs::read_to_string(p.join("Info.plist"))
                .map(|x| info_plist(&x))
                .unwrap_or((None, None));
            let aparelho = nome.unwrap_or_else(|| nome_pasta(&p));
            let quando = data.map_or(String::new(), |d| format!(" ({d})"));
            if let Some(item) = add(
                plat,
                &mut it,
                Secao::Caches,
                &format!("Backup de iPhone/iPad: {aparelho}{quando}"),
                vec![Some(p.clone())],
                Risco::Cuidado,
                "Pode ser a única cópia das fotos e dados do aparelho. Confira a data antes. \
                 Vai para a Lixeira; feche iTunes/Apple Devices/Finder antes.",
                Some(vec![plat.cmd_remover(&p)]),
            ) {
                item.so_conteudo = false;
                item.bloqueio = Some(BLOQUEIO_APPLE);
            }
        }
    }
    it
}

fn nome_pasta(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Nomes (`com.apple.TimeMachine.<data>.local`) da saída de `tmutil listlocalsnapshots /`.
pub fn snapshots(saida: &str) -> Vec<String> {
    saida
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("com.apple.TimeMachine.") && l.ends_with(".local"))
        .map(String::from)
        .collect()
}

/// Item só de comando (sem caminho, sem ação): o app nunca apaga snapshot.
pub fn item_snapshots(saida: &str) -> Option<Item> {
    let s = snapshots(saida);
    if s.is_empty() {
        return None;
    }
    Some(Item {
        secao: Secao::Sistema,
        nome: format!("Snapshots locais do Time Machine ({})", s.len()),
        detalhe: s.join(", "),
        tamanho: None,
        risco: Risco::Cuidado,
        nota: "Podem ser a única cópia recente de um arquivo. O macOS também os apaga sozinho \
               quando falta espaço. O app não executa isto: rode no Terminal se quiser."
            .into(),
        comandos: vec!["sudo tmutil thinlocalsnapshots / 10000000000 4".into()],
        caminhos: Vec::new(),
        so_conteudo: false,
        acao_admin: None,
        bloqueio: None,
        bloqueado: None,
        mantido: None,
        uso_meses: None,
        steam: None,
        launcher: None,
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::platform::macos::MacOs;

    const PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Device Name</key>
<string>iPhone do Zé &amp; Cia</string>
<key>Last Backup Date</key>
<date>2024-03-09T14:05:00Z</date>
</dict></plist>"#;

    #[test]
    fn le_nome_e_data() {
        assert_eq!(
            info_plist(PLIST),
            (Some("iPhone do Zé & Cia".into()), Some("09/03/2024".into()))
        );
        assert_eq!(info_plist("bplist00\u{1}"), (None, None));
        // valor de outra chave não vale
        assert_eq!(
            info_plist("<key>Device Name</key><key>X</key><string>y</string>").0,
            None
        );
    }

    #[test]
    fn um_item_por_backup_com_nome_e_data() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().to_path_buf();
        let pasta = home.join("Library/Application Support/MobileSync/Backup");
        for (id, plist) in [("aaa", PLIST), ("bbb", "bplist00")] {
            let b = pasta.join(id);
            fs::create_dir_all(&b).unwrap();
            fs::write(b.join("Info.plist"), plist).unwrap();
            fs::write(b.join("dados"), vec![0u8; 2 * 1024 * 1024]).unwrap();
        }
        fs::create_dir_all(pasta.join("sem-plist")).unwrap(); // não é backup
        let plat = MacOs::de_teste(&home);
        let it = itens_backups(&plat, std::slice::from_ref(&pasta));
        assert_eq!(it.len(), 2);
        assert_eq!(
            it[0].nome,
            "Backup de iPhone/iPad: iPhone do Zé & Cia (09/03/2024)"
        );
        assert_eq!(it[1].nome, "Backup de iPhone/iPad: bbb");
        assert!(it.iter().all(|i| i.risco == Risco::Cuidado
            && i.caminhos.len() == 1
            && !i.so_conteudo
            && i.bloqueio.is_some()));
        assert!(it[0].caminhos[0].starts_with(&pasta));
    }

    #[test]
    fn snapshots_so_comando() {
        let saida = "Snapshots for disk /:\ncom.apple.TimeMachine.2024-03-09-140500.local\n\
                     com.apple.TimeMachine.2024-03-10-020000.local\n";
        assert_eq!(snapshots(saida).len(), 2);
        let i = item_snapshots(saida).unwrap();
        assert!(i.caminhos.is_empty() && i.acao_admin.is_none());
        assert!(i.comandos[0].starts_with("sudo tmutil thinlocalsnapshots /"));
        assert!(item_snapshots("Snapshots for disk /:\n").is_none());
    }
}
