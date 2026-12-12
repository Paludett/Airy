//! Histórico de limpezas (#36): JSON Lines local em `<pasta do usuário>/.limpa-pc/historico.jsonl`.
//! Só append, nunca rede. Falha ao gravar vira aviso e nunca desfaz a limpeza.
//! Leitura tolerante: linha corrompida é pulada. A interface só pede `listar` com filtro;
//! o caminho do arquivo é sempre do backend.

use crate::limpar::Resumo;
use crate::planejar::{Destino, ItemPlano};
use crate::platform::Plataforma;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Registro {
    /// Segundos desde 1970 (UTC).
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub quando: u64,
    pub nome: String,
    /// Vazio em ação de administrador (sem caminho): vale o `nome`.
    pub caminhos: Vec<String>,
    pub destino: Destino,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub recuperado: u64,
    pub admin: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Filtro {
    /// Inclusive, segundos UTC.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub desde: Option<u64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ate: Option<u64>,
    /// "Contém" (sem diferenciar maiúsculas) no caminho ou, sem caminho, no nome.
    pub texto: Option<String>,
}

pub fn caminho_historico(plat: &dyn Plataforma) -> Option<PathBuf> {
    plat.pasta_usuario()
        .map(|p| p.join(".limpa-pc").join("historico.jsonl"))
}

fn agora() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Grava só os itens com `ok`. `Err` = aviso para mostrar; a limpeza já aconteceu.
pub fn registrar(
    arquivo: Option<&std::path::Path>,
    plano: &[ItemPlano],
    resumo: &Resumo,
) -> Result<(), String> {
    let feitos: Vec<&_> = resumo.itens.iter().filter(|r| r.ok).collect();
    if feitos.is_empty() {
        return Ok(());
    }
    let arq = arquivo.ok_or("pasta do usuário não encontrada")?;
    let quando = agora();
    let mut texto = String::new();
    for r in feitos {
        let caminhos = plano
            .iter()
            .find(|p| p.id == r.id)
            .map(|p| {
                p.caminhos
                    .iter()
                    .map(|c| c.to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        let reg = Registro {
            quando,
            nome: r.nome.clone(),
            caminhos,
            destino: r.destino,
            recuperado: r.recuperado,
            admin: r.admin,
        };
        texto += &serde_json::to_string(&reg).map_err(|e| e.to_string())?;
        texto.push('\n');
    }
    let grava = || -> std::io::Result<()> {
        if let Some(dir) = arq.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(arq)?;
        f.write_all(texto.as_bytes())
    };
    grava().map_err(|e| format!("histórico não gravado: {e}"))
}

/// Mais recente primeiro. Arquivo ausente = vazio; linha inválida é pulada.
pub fn listar(arquivo: Option<&std::path::Path>, f: &Filtro) -> Vec<Registro> {
    let texto = arquivo
        .and_then(|a| std::fs::read(a).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let busca = f.texto.as_deref().map(str::to_lowercase);
    let mut v: Vec<Registro> = texto
        .lines()
        .filter_map(|l| serde_json::from_str::<Registro>(l).ok())
        .filter(|r| f.desde.is_none_or(|d| r.quando >= d) && f.ate.is_none_or(|a| r.quando <= a))
        .filter(|r| {
            busca.as_ref().is_none_or(|b| {
                if r.caminhos.is_empty() {
                    r.nome.to_lowercase().contains(b)
                } else {
                    r.caminhos.iter().any(|c| c.to_lowercase().contains(b))
                }
            })
        })
        .collect();
    v.reverse();
    v
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::limpar::ResultadoItem;

    fn plano(id: &str, caminho: &str) -> ItemPlano {
        ItemPlano {
            id: id.into(),
            nome: id.into(),
            caminhos: if caminho.is_empty() {
                vec![]
            } else {
                vec![caminho.into()]
            },
            destino: Destino::Lixeira,
            tamanho: Some(1),
            so_comando: false,
            admin: caminho.is_empty(),
            acao_admin: None,
            bloqueio: None,
            so_conteudo: false,
            comandos: vec![],
            mantido: None,
            steam: None,
            launcher: None,
        }
    }
    fn res(id: &str, ok: bool) -> ResultadoItem {
        ResultadoItem {
            id: id.into(),
            nome: id.into(),
            ok,
            erro: None,
            recuperado: 5,
            destino: Destino::Lixeira,
            admin: false,
        }
    }

    #[test]
    fn grava_so_ok_acumula_e_filtra_pulando_linha_corrompida() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("sub").join("h.jsonl");
        let p = [
            plano("a", "/x/Cache"),
            plano("b", "/y/fora"),
            plano("Admin", ""),
        ];
        let r = Resumo {
            itens: vec![res("a", true), res("b", false), res("Admin", true)],
            recuperado: 10,
            aviso: None,
        };
        registrar(Some(&a), &p, &r).unwrap();
        std::fs::OpenOptions::new()
            .append(true)
            .open(&a)
            .unwrap()
            .write_all(b"{lixo\n")
            .unwrap();
        registrar(
            Some(&a),
            &p[..1],
            &Resumo {
                itens: vec![res("a", true)],
                recuperado: 5,
                aviso: None,
            },
        )
        .unwrap();
        let tudo = listar(Some(&a), &Filtro::default());
        assert_eq!(tudo.len(), 3, "b (falhou) fora; linha ruim pulada");
        let t = |s: &str| Filtro {
            texto: Some(s.into()),
            ..Default::default()
        };
        assert_eq!(listar(Some(&a), &t("CACHE")).len(), 2);
        assert_eq!(
            listar(Some(&a), &t("admin")).len(),
            1,
            "sem caminho usa o nome"
        );
        let futuro = Filtro {
            desde: Some(agora() + 100),
            ..Default::default()
        };
        assert!(listar(Some(&a), &futuro).is_empty());
    }

    #[test]
    fn falha_ao_gravar_e_erro_e_ausente_lista_vazia() {
        let d = tempfile::tempdir().unwrap();
        let ocupado = d.path().join("arq");
        std::fs::write(&ocupado, b"x").unwrap();
        let r = Resumo {
            itens: vec![res("a", true)],
            recuperado: 5,
            aviso: None,
        };
        // pai do arquivo é um arquivo comum: não dá para criar
        assert!(registrar(Some(&ocupado.join("h.jsonl")), &[plano("a", "/x")], &r).is_err());
        assert!(listar(Some(&d.path().join("nada")), &Filtro::default()).is_empty());
    }
}
