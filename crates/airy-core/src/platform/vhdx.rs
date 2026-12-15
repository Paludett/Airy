//! VHDX do WSL e do Docker Desktop: só os itens de comando (compactação guiada).
//! Quem lê o registro e mede os arquivos é a `Plataforma`; aqui ficam o parser e a
//! montagem dos itens. O app nunca executa nada disso, os comandos só vão no script.
//! Nunca sugere `--set-sparse true` (risco de corrupção, microsoft/WSL#13075).

use super::windows::{ps_escapar_duplas, ps_exe, ps_str};
use crate::model::{Item, Risco, Secao};
use crate::util::humano;
use std::path::PathBuf;

/// Nome do item de pasta do Windows que este módulo substitui quando acha o VHDX do Docker.
pub const NOME_DOCKER: &str = "Dados do Docker Desktop";
const ARQUIVO_WSL: &str = "ext4.vhdx";

/// Um disco virtual já medido pela plataforma. `distro: None` = Docker Desktop.
#[derive(Clone, Debug)]
pub struct DiscoVhdx {
    pub distro: Option<String>,
    pub arquivo: PathBuf,
    pub tamanho: u64,
    pub esparso: bool,
}

/// Entradas de `HKCU\...\Lxss\*` (`DistributionName`, `BasePath`) -> (distro, caminho do ext4.vhdx).
/// Ignora entradas vazias e as distros internas do Docker (`docker-desktop*`, tratadas à parte).
pub fn parse_lxss(entradas: &[(String, String)]) -> Vec<(String, String)> {
    entradas
        .iter()
        .filter_map(|(nome, base)| {
            let nome = nome.trim();
            let base = base
                .trim()
                .trim_start_matches(r"\\?\")
                .trim_end_matches('\\');
            if nome.is_empty()
                || base.is_empty()
                || nome.to_lowercase().starts_with("docker-desktop")
            {
                return None;
            }
            Some((nome.to_string(), format!(r"{base}\{ARQUIVO_WSL}")))
        })
        .collect()
}

/// DiskPart interpreta seu próprio texto depois de o PowerShell avaliar o literal.
fn diskpart(arq: &str) -> String {
    if arq.contains(['"', '\u{2028}', '\u{2029}']) || arq.chars().any(char::is_control) {
        return "# Caminho incompatível com DiskPart. Confira o disco manualmente.".into();
    }
    let q = ps_escapar_duplas(arq);
    format!(
        "\"select vdisk file=`\"{q}`\"`nattach vdisk readonly`ncompact vdisk`ndetach vdisk\" | & {}   # PowerShell como administrador",
        ps_exe("diskpart.exe")
    )
}

fn optimize(arq: &str) -> String {
    format!(
        "# alternativa com Hyper-V: Optimize-VHD -Path {} -Mode Full",
        ps_str(arq)
    )
}

/// Um item só de comando por VHDX.
pub fn itens(discos: &[DiscoVhdx]) -> Vec<Item> {
    discos.iter().map(item).collect()
}

fn item(d: &DiscoVhdx) -> Item {
    let arq = d.arquivo.display().to_string();
    let mut cmd: Vec<String> = Vec::new();
    let wsl = ps_exe("wsl.exe");
    let (nome, nota) = match &d.distro {
        Some(dist) => {
            let q = ps_str(dist);
            if dist.contains('"') || dist.chars().any(char::is_control) {
                cmd.push("# Confira esta distro pelo WSL antes de compactar.".into());
            } else {
                if d.esparso {
                    cmd.push(format!(
                    "& {wsl} --manage {q} --set-sparse false   # só depois compacte; nunca ative o modo esparso"
                ));
                }
                cmd.push(format!(
                "# opcional, dentro da distro (devolve blocos livres): & {wsl} -d {q} -u root -- fstrim -av"
            ));
            }
            cmd.push(format!("& {wsl} --shutdown"));
            cmd.push(diskpart(&arq));
            cmd.push(optimize(&arq));
            (
                format!("Disco virtual do WSL ({dist})"),
                if d.esparso {
                    "Apagar arquivos no Linux não devolve espaço ao Windows. Este disco é esparso: \
                     é preciso --set-sparse false antes de compactar."
                } else {
                    "Apagar arquivos no Linux não devolve espaço ao Windows; compactar devolve. \
                     Faça backup antes e feche tudo que usa o WSL."
                },
            )
        }
        None => {
            cmd.push("# feche o Docker Desktop (Quit Docker Desktop)".into());
            cmd.push(format!("& {wsl} --shutdown"));
            cmd.push(diskpart(&arq));
            cmd.push(optimize(&arq));
            (
                "Disco virtual do Docker Desktop".to_string(),
                "Só cresce, mesmo depois de limpar imagens. Limpe pelo Docker primeiro, depois compacte.",
            )
        }
    };
    Item {
        secao: Secao::Sistema,
        nome,
        detalhe: format!("{arq} ({})", humano(d.tamanho)),
        tamanho: Some(d.tamanho),
        risco: Risco::Revisar,
        nota: nota.into(),
        comandos: cmd,
        caminhos: Vec::new(),
        so_conteudo: false,
        acao_admin: None,
        bloqueio: None,
        bloqueado: None,
        mantido: None,
        uso_meses: None,
        steam: None,
        launcher: None,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn s(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn parse_registro_falso() {
        let r = parse_lxss(&[
            s(
                "Ubuntu",
                r"\\?\C:\Users\x\AppData\Local\Packages\U\LocalState",
            ),
            s("Debian", r"C:\wsl\debian\"),
            s(
                "docker-desktop",
                r"C:\Users\x\AppData\Local\Docker\wsl\main",
            ),
            s("", r"C:\vazio"),
            s("SemBase", "  "),
        ]);
        assert_eq!(
            r,
            vec![
                s(
                    "Ubuntu",
                    r"C:\Users\x\AppData\Local\Packages\U\LocalState\ext4.vhdx"
                ),
                s("Debian", r"C:\wsl\debian\ext4.vhdx"),
            ]
        );
    }

    fn disco(distro: Option<&str>, esparso: bool) -> DiscoVhdx {
        DiscoVhdx {
            distro: distro.map(Into::into),
            arquivo: PathBuf::from(r"C:\d\x.vhdx"),
            tamanho: 40_000_000_000,
            esparso,
        }
    }

    #[test]
    fn wsl_comandos_na_ordem() {
        let it = itens(&[disco(Some("Ubuntu"), false)]);
        let c = &it[0].comandos;
        let pos = |t: &str| c.iter().position(|x| x.contains(t)).unwrap();
        assert!(pos("fstrim") < pos("--shutdown") && pos("--shutdown") < pos("compact vdisk"));
        assert!(!c.join("\n").contains("--compact"));
        assert!(it[0].caminhos.is_empty() && it[0].acao_admin.is_none());
        assert_eq!(
            (it[0].risco, it[0].tamanho),
            (Risco::Revisar, Some(40_000_000_000))
        );
    }

    #[test]
    fn esparso_manda_desligar_e_nunca_ligar() {
        for e in [false, true] {
            for d in [Some("Ubuntu"), None] {
                let it = itens(&[disco(d, e)]);
                let t = it[0].comandos.join("\n");
                assert!(!t.contains("--set-sparse true"));
                let tem = t.contains("--set-sparse false");
                assert_eq!(tem, e && d.is_some());
            }
        }
        let c = &itens(&[disco(Some("U"), true)])[0].comandos;
        assert!(c[0].contains("--set-sparse false"));
    }

    #[test]
    fn diskpart_escapa_o_caminho_e_recusa_delimitadores_da_entrada() {
        let comando = diskpart(r"C:\wsl\a“”„$`.vhdx");
        assert!(comando.contains(r"C:\wsl\a`“`”`„`$``.vhdx"));
        for arq in ["C:\\wsl\\a\".vhdx", "C:\\wsl\\a\r\nb.vhdx"] {
            assert!(diskpart(arq).starts_with('#'));
        }
    }

    #[test]
    fn docker_sem_distro() {
        let it = itens(&[disco(None, false)]);
        let t = it[0].comandos.join("\n");
        assert!(t.contains("compact vdisk") && t.contains("Optimize-VHD"));
        assert!(!t.contains("--manage"));
    }
}
