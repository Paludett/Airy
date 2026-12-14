//! Configuração do usuário em `<pasta do usuário>/.airy/config.json`.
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
    /// Limiar (bytes) de arquivo duplicado; `None` = padrão do core (1 MiB).
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub min_duplicado: Option<u64>,
    /// Só varredura e relatório: executar limpeza é recusado (`exigir_modo_normal`).
    pub modo_seguro: bool,
    /// "auto" (segue o sistema), "claro" ou "escuro".
    pub tema: String,
    /// "auto" (idioma do sistema), "pt-BR" ou "en".
    pub idioma: String,
    /// Meses de 30 dias sem atividade para considerar um projeto parado.
    pub meses_projeto_parado: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            protegidos: Vec::new(),
            pastas_ignoradas: Vec::new(),
            min_programa: None,
            min_gigante: None,
            min_duplicado: None,
            modo_seguro: false,
            tema: "auto".into(),
            idioma: "auto".into(),
            meses_projeto_parado: 3,
        }
    }
}

/// Pasta de dados do usuário (`~/.airy`). Na primeira chamada migra a antiga `~/.limpa-pc`.
pub fn pasta_dados(plat: &dyn Plataforma) -> Option<PathBuf> {
    let home = plat.pasta_usuario()?;
    migrar_pasta_antiga(&home);
    Some(home.join(".airy"))
}

/// Se `.limpa-pc` existe e `.airy` não, copia `config.json` e `historico.jsonl` (mantém a antiga).
/// Falha silenciosa: sem a migração o app só começa com dados vazios.
pub fn migrar_pasta_antiga(home: &Path) {
    let (antiga, nova) = (home.join(".limpa-pc"), home.join(".airy"));
    if !antiga.is_dir() || nova.exists() || std::fs::create_dir(&nova).is_err() {
        return;
    }
    for nome in ["config.json", "historico.jsonl"] {
        let _ = std::fs::copy(antiga.join(nome), nova.join(nome));
    }
}

pub fn caminho_config(plat: &dyn Plataforma) -> Option<PathBuf> {
    pasta_dados(plat).map(|p| p.join("config.json"))
}

/// Guarda de qualquer comando que apague ou eleve (#34). Relê o disco a cada chamada.
/// Falha fechada: config existente mas ilegível/inválida recusa. Ausente = modo normal.
pub fn exigir_modo_normal(plat: &dyn Plataforma) -> Result<(), String> {
    exigir_modo_normal_em(caminho_config(plat).as_deref())
}

pub fn exigir_modo_normal_em(arquivo: Option<&Path>) -> Result<(), String> {
    let Some(c) = arquivo else { return Ok(()) };
    let txt = match std::fs::read_to_string(c) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(format!(
                "recusado: não foi possível ler a configuração ({e})"
            ))
        }
    };
    match serde_json::from_str::<Config>(&txt) {
        Ok(cfg) if !cfg.modo_seguro => Ok(()),
        Ok(_) => Err("recusado: modo seguro ativo (só varredura e relatório). Desative em Configurações para limpar".into()),
        Err(_) => Err("recusado: configuração inválida; não dá para confirmar que o modo seguro está desligado".into()),
    }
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
            min_duplicado: self.min_duplicado.unwrap_or(p.min_duplicado),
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

#[cfg(test)]
mod testes_idioma {
    use super::Config;

    #[test]
    fn config_antiga_sem_idioma_vira_auto() {
        let c: Config = serde_json::from_str(r#"{"protegidos":["x"]}"#).unwrap();
        assert_eq!(c.idioma, "auto");
    }
}

#[cfg(test)]
mod migracao {
    #[test]
    fn migra_pasta_antiga_uma_vez() {
        let d = tempfile::tempdir().unwrap();
        let antiga = d.path().join(".limpa-pc");
        std::fs::create_dir(&antiga).unwrap();
        std::fs::write(antiga.join("config.json"), "{}").unwrap();
        std::fs::write(antiga.join("historico.jsonl"), "h\n").unwrap();
        super::migrar_pasta_antiga(d.path());
        let nova = d.path().join(".airy");
        assert_eq!(
            std::fs::read_to_string(nova.join("historico.jsonl")).unwrap(),
            "h\n"
        );
        assert!(nova.join("config.json").exists() && antiga.exists());
        std::fs::write(nova.join("config.json"), "novo").unwrap();
        super::migrar_pasta_antiga(d.path());
        assert_eq!(
            std::fs::read_to_string(nova.join("config.json")).unwrap(),
            "novo"
        );
    }
}
