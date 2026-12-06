//! Tudo que é específico de sistema operacional fica aqui, atrás do trait `Plataforma`.

use crate::model::Item;
use crate::programas::{AppLoja, ProgramaInstalado};
use std::path::{Path, PathBuf};

pub mod linux;
pub mod windows;

/// `Sync` porque as etapas da varredura rodam em paralelo (rayon).
pub trait Plataforma: Sync {
    fn nome(&self) -> &'static str;
    /// `false` quando ainda não existe implementação real para este sistema.
    fn suportada(&self) -> bool {
        true
    }
    fn is_admin(&self) -> bool;
    fn nome_maquina(&self) -> String;
    fn data_hora(&self) -> String;
    /// Pasta pessoal do usuário (base da varredura de projetos e Downloads).
    fn pasta_usuario(&self) -> Option<PathBuf>;
    /// Nomes de pastas (em minúsculas) que a varredura de projetos nunca atravessa.
    fn pastas_protegidas(&self) -> &'static [&'static str];
    fn programas_instalados(&self) -> Vec<ProgramaInstalado>;
    fn apps_loja(&self) -> Vec<AppLoja>;
    fn caches_conhecidos(&self) -> Vec<Item>;
    fn limpezas_sistema(&self) -> Vec<Item>;
    /// Comando (texto do script de limpeza) que apaga o caminho inteiro.
    fn cmd_remover(&self, p: &Path) -> String;
    /// Comando que apaga só o conteúdo da pasta, mantendo a pasta.
    fn cmd_limpar_conteudo(&self, p: &Path) -> String;
    fn cmd_desinstalar(&self, p: &ProgramaInstalado) -> Vec<String>;
    fn cmd_remover_app_loja(&self, nome: &str) -> String;
}

/// Plataforma sem implementação ainda (Linux/macOS: issues próprias). Não acha nada.
pub struct SemSuporte;

impl Plataforma for SemSuporte {
    fn nome(&self) -> &'static str {
        "sem suporte"
    }
    fn suportada(&self) -> bool {
        false
    }
    fn is_admin(&self) -> bool {
        false
    }
    fn nome_maquina(&self) -> String {
        "este PC".into()
    }
    fn data_hora(&self) -> String {
        "data desconhecida".into()
    }
    fn pasta_usuario(&self) -> Option<PathBuf> {
        None
    }
    fn pastas_protegidas(&self) -> &'static [&'static str] {
        &[]
    }
    fn programas_instalados(&self) -> Vec<ProgramaInstalado> {
        Vec::new()
    }
    fn apps_loja(&self) -> Vec<AppLoja> {
        Vec::new()
    }
    fn caches_conhecidos(&self) -> Vec<Item> {
        Vec::new()
    }
    fn limpezas_sistema(&self) -> Vec<Item> {
        Vec::new()
    }
    fn cmd_remover(&self, _: &Path) -> String {
        String::new()
    }
    fn cmd_limpar_conteudo(&self, _: &Path) -> String {
        String::new()
    }
    fn cmd_desinstalar(&self, _: &ProgramaInstalado) -> Vec<String> {
        Vec::new()
    }
    fn cmd_remover_app_loja(&self, _: &str) -> String {
        String::new()
    }
}

/// Plataforma do sistema em que o programa está rodando.
pub fn atual() -> Box<dyn Plataforma> {
    if cfg!(windows) {
        Box::new(windows::Windows)
    } else if cfg!(target_os = "linux") {
        Box::new(linux::Linux::new())
    } else {
        Box::new(SemSuporte)
    }
}
