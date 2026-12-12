//! Programas instalados (registro do Windows) e apps da Microsoft Store.

use crate::listas::*;
use crate::model::{Item, Risco, Secao};
use crate::platform::Plataforma;
use crate::util::tamanho;
use std::path::Path;

pub struct ProgramaInstalado {
    pub nome: String,
    pub fabricante: String,
    pub tamanho: Option<u64>,
    pub uninstall: String,
    pub quiet_uninstall: String,
}

/// Última execução de um executável (caminho em minúsculas) em segundos Unix.
pub struct UsoPrograma {
    pub caminho: String,
    pub quando: u64,
}

const MES: u64 = 30 * 24 * 3600;
const GENERICAS: [&str; 6] = [
    "microsoft",
    "windows",
    "the",
    "corporation",
    "inc",
    "update",
];

/// Meses desde o uso mais recente de um executável cujo caminho contém uma palavra
/// significativa do nome do programa. Heurística conservadora: na dúvida, casa mais
/// (parece usado), nunca menos. `None` = sem dados.
fn meses_sem_uso(nome: &str, usos: &[UsoPrograma], agora: u64) -> Option<u32> {
    let nome = nome.to_lowercase();
    let palavras: Vec<&str> = nome
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.len() >= 4 && !GENERICAS.contains(w))
        .collect();
    let ultimo = usos
        .iter()
        .filter(|u| palavras.iter().any(|w| u.caminho.contains(w)))
        .map(|u| u.quando)
        .max()?;
    Some((agora.saturating_sub(ultimo) / MES) as u32)
}

enum Classe {
    Manter,
    Bloat(&'static str),
    Fabricante,
    Normal,
}

fn classificar(p: &ProgramaInstalado) -> Classe {
    let nome = p.nome.to_lowercase();
    let fab = p.fabricante.to_lowercase();
    if WIN32_MANTER.iter().any(|m| nome.contains(m)) {
        return Classe::Manter;
    }
    if let Some((_, nota)) = WIN32_BLOAT.iter().find(|(m, _)| nome.contains(m)) {
        return Classe::Bloat(nota);
    }
    if WIN32_FABRICANTE_REVISAR.iter().any(|f| fab.starts_with(f)) {
        return Classe::Fabricante;
    }
    Classe::Normal
}

/// Converte os programas em itens do relatório.
pub fn itens_win32(
    plat: &dyn Plataforma,
    programas: &[ProgramaInstalado],
    min_grande: u64,
) -> Vec<Item> {
    let mut itens = Vec::new();
    let usos = plat.usos_programas();
    let agora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for p in programas {
        let (secao, risco, nota) = match classificar(p) {
            Classe::Manter => continue,
            Classe::Bloat(nota) => (Secao::Bloatware, Risco::Revisar, nota.to_string()),
            Classe::Fabricante => (
                Secao::Bloatware,
                Risco::Revisar,
                "Utilitário da fabricante. Confira antes: se ele controla modo desempenho/ventoinhas, MANTENHA.".to_string(),
            ),
            Classe::Normal => {
                if p.tamanho.unwrap_or(0) >= min_grande {
                    (Secao::ProgramasGrandes, Risco::Info, String::new())
                } else {
                    continue;
                }
            }
        };
        itens.push(Item {
            secao,
            nome: p.nome.clone(),
            detalhe: p.fabricante.clone(),
            tamanho: p.tamanho,
            risco,
            nota,
            comandos: plat.cmd_desinstalar(p),
            caminhos: Vec::new(),
            so_conteudo: false,
            acao_admin: None,
            bloqueio: None,
            bloqueado: None,
            mantido: None,
            uso_meses: meses_sem_uso(&p.nome, &usos, agora),
            steam: None,
            launcher: None,
        });
    }
    itens
}

/// App da Microsoft Store já lido pela plataforma. `removivel` é `false` para
/// frameworks, apps não removíveis e componentes do sistema.
pub struct AppLoja {
    pub nome: String,
    pub local: String,
    pub removivel: bool,
}

pub fn itens_appx(plat: &dyn Plataforma) -> Vec<Item> {
    let mut itens = Vec::new();
    for app in plat.apps_loja() {
        if !app.removivel {
            continue;
        }
        let nome = app.nome.to_lowercase();
        if APPX_MANTER.iter().any(|m| nome.starts_with(m)) {
            continue;
        }
        let (risco, nota) =
            if let Some((_, n)) = APPX_BLOAT.iter().find(|(m, _)| nome.starts_with(m)) {
                (Risco::Seguro, *n)
            } else if let Some((_, n)) = APPX_REVISAR.iter().find(|(m, _)| nome.starts_with(m)) {
                (Risco::Revisar, *n)
            } else {
                continue;
            };
        let tam = Some(app.local.as_str())
            .filter(|l| !l.is_empty())
            .map(|l| tamanho(Path::new(l)));
        itens.push(Item {
            secao: Secao::AppsStore,
            nome: app.nome.clone(),
            detalhe: app.local.clone(),
            tamanho: tam,
            risco,
            nota: nota.to_string(),
            comandos: vec![plat.cmd_remover_app_loja(&app.nome)],
            caminhos: Vec::new(),
            so_conteudo: false,
            acao_admin: None,
            bloqueio: None,
            bloqueado: None,
            mantido: None,
            uso_meses: None,
            steam: None,
            launcher: None,
        });
    }
    itens
}

#[cfg(test)]
mod testes {
    use super::*;

    fn uso(c: &str, quando: u64) -> UsoPrograma {
        UsoPrograma {
            caminho: c.into(),
            quando,
        }
    }

    #[test]
    fn meses_sem_uso_pega_o_mais_recente_e_sem_dados_e_none() {
        let agora = 100 * MES;
        let usos = [
            uso(
                r"c:\program files\mozilla firefox\firefox.exe",
                agora - 7 * MES,
            ),
            uso(
                r"c:\program files\mozilla firefox\updater.exe",
                agora - 3 * MES - 5,
            ),
            uso(r"c:\outro\app.exe", agora),
        ];
        assert_eq!(meses_sem_uso("Mozilla Firefox 120", &usos, agora), Some(3));
        assert_eq!(meses_sem_uso("Programa Desconhecido", &usos, agora), None);
        assert_eq!(meses_sem_uso("Microsoft Windows", &usos, agora), None);
    }
}
