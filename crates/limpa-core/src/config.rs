//! Configuração do usuário em `<pasta do usuário>/.limpa-pc/config.json`.
//! Todo campo tem `default`, então arquivos antigos (só `protegidos`) continuam valendo.

use crate::model::Item;
use crate::platform::Plataforma;
use crate::scan::Opcoes;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct Config {
    /// Textos em minúsculas ("contém") que nunca viram sugestão.
    pub protegidos: Vec<String>,
    /// Pastas que a varredura inteira (projetos, downloads, gigantes, caches) ignora.
    pub pastas_ignoradas: Vec<String>,
    /// Limiar (bytes) de programa grande; `None` = padrão do core.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub min_programa: Option<u64>,
    /// Limiar (bytes) de arquivo gigante; `None` = padrão do core.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub min_gigante: Option<u64>,
    /// Só a opção persistida; o comportamento é da #34.
    pub modo_seguro: bool,
    /// "auto" (segue o sistema), "claro" ou "escuro".
    pub tema: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            protegidos: Vec::new(),
            pastas_ignoradas: Vec::new(),
            min_programa: None,
            min_gigante: None,
            modo_seguro: false,
            tema: "auto".into(),
        }
    }
}

pub fn caminho_config(plat: &dyn Plataforma) -> Option<PathBuf> {
    plat.pasta_usuario()
        .map(|p| p.join(".limpa-pc").join("config.json"))
}

impl Config {
    /// Ausente ou inválida = padrão (nunca falha a varredura).
    pub fn carregar(plat: &dyn Plataforma) -> Self {
        caminho_config(plat)
            .and_then(|c| std::fs::read_to_string(c).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn salvar(&self, plat: &dyn Plataforma) -> Result<(), String> {
        let c = caminho_config(plat).ok_or("pasta do usuário não encontrada")?;
        if let Some(dir) = c.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(c, json).map_err(|e| e.to_string())
    }

    /// Opções de varredura com os limiares da config.
    pub fn opcoes(&self) -> Opcoes {
        let p = Opcoes::default();
        Opcoes {
            min_programa: self.min_programa.unwrap_or(p.min_programa),
            min_gigante: self.min_gigante.unwrap_or(p.min_gigante),
            ..p
        }
    }

    /// Item dentro de uma pasta ignorada (compara por componentes, sem diferenciar maiúsculas).
    /// `~` no começo vira a pasta do usuário (`home`).
    pub fn ignorado(&self, i: &Item, home: Option<&Path>) -> bool {
        let det = i.detalhe.to_lowercase();
        self.pastas_ignoradas
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .map(|p| match (p.strip_prefix('~'), home) {
                (Some(resto), Some(h)) if resto.is_empty() || resto.starts_with(['/', '\\']) => {
                    format!("{}{}", h.display(), resto)
                }
                _ => p.to_string(),
            })
            .any(|p| Path::new(&det).starts_with(p.to_lowercase()))
    }
}
