//! Filtro de itens protegidos: lista embutida (`listas.rs`) + extras do usuário
//! em `<pasta do usuário>/.limpa-pc/config.json`:
//! `{ "protegidos": ["meu programa", "c:\\tools\\x"] }` (texto em minúsculas, "contém").

use crate::listas::{APPX_MANTER, WIN32_MANTER};
use crate::model::{Item, Secao};
use crate::platform::Plataforma;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize, Default)]
struct Config {
    #[serde(default)]
    protegidos: Vec<String>,
}

pub struct Protegidos {
    extras: Vec<String>,
}

pub fn caminho_config(plat: &dyn Plataforma) -> Option<PathBuf> {
    plat.pasta_usuario()
        .map(|p| p.join(".limpa-pc").join("config.json"))
}

impl Protegidos {
    /// Config ausente ou inválida = só a lista embutida (nunca falha a varredura).
    pub fn carregar(plat: &dyn Plataforma) -> Self {
        let cfg: Config = caminho_config(plat)
            .and_then(|c| std::fs::read_to_string(c).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            extras: cfg
                .protegidos
                .iter()
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
        }
    }

    pub fn protegido(&self, i: &Item) -> bool {
        let nome = i.nome.to_lowercase();
        let embutido = match i.secao {
            Secao::Bloatware | Secao::ProgramasGrandes => {
                WIN32_MANTER.iter().any(|m| nome.contains(m))
            }
            Secao::AppsStore => APPX_MANTER.iter().any(|m| nome.starts_with(m)),
            _ => false,
        };
        let detalhe = i.detalhe.to_lowercase();
        embutido
            || self
                .extras
                .iter()
                .any(|e| nome.contains(e) || detalhe.contains(e))
    }
}
