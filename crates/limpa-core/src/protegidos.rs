//! Filtro de itens protegidos: lista embutida (`listas.rs`) + extras do usuário
//! em `<pasta do usuário>/.limpa-pc/config.json`:
//! `{ "protegidos": ["meu programa", "c:\\tools\\x"] }` (texto em minúsculas, "contém").

use crate::config::Config;
use crate::listas::{APPX_MANTER, WIN32_MANTER};
use crate::model::{Item, Secao};
use crate::platform::Plataforma;

pub struct Protegidos {
    extras: Vec<String>,
}

impl Protegidos {
    /// Config ausente ou inválida = só a lista embutida (nunca falha a varredura).
    pub fn carregar(plat: &dyn Plataforma) -> Self {
        Self::de(&Config::carregar(plat))
    }

    pub fn de(cfg: &Config) -> Self {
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
