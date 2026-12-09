//! Varre a pasta do usuário atrás de pastas de projeto regeneráveis
//! (node_modules, target, build...) e de arquivos gigantes.

use crate::model::{Item, Risco, Secao};
use crate::platform::arquivo;
use crate::platform::Plataforma;
use crate::scan::Token;
use crate::util::{pular_dir, tamanho};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const MAX_PROFUNDIDADE: usize = 9;
const MAX_GIGANTES: usize = 30;

/// Se a pasta for um artefato regenerável, devolve (tipo, nota).
fn detectar(dir: &Path) -> Option<(&'static str, &'static str)> {
    let nome = dir.file_name()?.to_str()?.to_lowercase();
    let pai = dir.parent()?;
    let tem = |f: &str| pai.join(f).exists();
    match nome.as_str() {
        "node_modules" => Some(("node_modules", "Recrie com npm install / pnpm install.")),
        "target" if tem("Cargo.toml") => Some((
            "Rust target/",
            "Recrie com cargo build (ou rode cargo clean).",
        )),
        "target" if tem("pom.xml") => Some(("Maven target/", "Recrie com mvn package.")),
        "build" if tem("build.gradle") || tem("build.gradle.kts") => {
            Some(("Gradle build/", "Recrie com gradle build."))
        }
        ".gradle" if tem("build.gradle") || tem("build.gradle.kts") || tem("settings.gradle") => {
            Some(("Gradle .gradle/", "Cache local do projeto Gradle."))
        }
        ".next" if tem("package.json") => Some(("Next.js .next/", "Recrie com next build/dev.")),
        ".venv" | "venv" if dir.join("pyvenv.cfg").exists() => Some((
            "Python venv",
            "Recrie com python -m venv e pip install -r requirements.txt.",
        )),
        "__pycache__" => None, // pequeno demais pra valer a pena
        _ => None,
    }
}

pub struct Resultado {
    pub projetos: Vec<Item>,
    pub gigantes: Vec<Item>,
}

pub fn varrer(
    plat: &dyn Plataforma,
    min_gigante: u64,
    ignorar: Option<PathBuf>,
    token: &Token,
) -> Resultado {
    varrer_com(plat, min_gigante, ignorar, token, &|_| {})
}

/// Como `varrer`, chamando `ao_achar_projeto` a cada projeto achado.
/// Gigantes só saem no fim (são ordenados e truncados).
pub fn varrer_com(
    plat: &dyn Plataforma,
    min_gigante: u64,
    ignorar: Option<PathBuf>,
    token: &Token,
    ao_achar_projeto: &dyn Fn(&Item),
) -> Resultado {
    let mut projetos = Vec::new();
    let mut gigantes: Vec<Item> = Vec::new();

    let Some(perfil) = plat.pasta_usuario() else {
        return Resultado { projetos, gigantes };
    };

    let mut it = WalkDir::new(&perfil)
        .follow_links(false)
        .max_depth(MAX_PROFUNDIDADE)
        .into_iter();
    while let Some(entrada) = it.next() {
        if token.cancelado() {
            break;
        }
        let Ok(e) = entrada else { continue };
        let caminho = e.path();

        if e.file_type().is_dir() {
            if e.depth() == 0 {
                continue;
            }
            if pular_dir(&e) || crate::denylist::casa(caminho).is_some() {
                it.skip_current_dir();
                continue;
            }
            if let Some((tipo, nota)) = detectar(caminho) {
                if crate::denylist::casa_fundo(caminho).is_some() {
                    it.skip_current_dir();
                    continue;
                }
                let tam = tamanho(caminho);
                if tam >= 10 * 1024 * 1024 {
                    let item = Item {
                        secao: Secao::Projetos,
                        nome: format!(
                            "{} em {}",
                            tipo,
                            caminho
                                .parent()
                                .and_then(|p| p.file_name())
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        ),
                        detalhe: caminho.display().to_string(),
                        tamanho: Some(tam),
                        risco: Risco::Seguro,
                        nota: nota.to_string(),
                        comandos: vec![plat.cmd_remover(caminho)],
                        caminhos: vec![caminho.to_path_buf()],
                        so_conteudo: false,
                        acao_admin: None,
                        bloqueio: None,
                        bloqueado: None,
                    };
                    ao_achar_projeto(&item);
                    projetos.push(item);
                }
                it.skip_current_dir();
                continue;
            }
            let nome = e.file_name().to_string_lossy().to_lowercase();
            let em_downloads = ignorar.as_deref().is_some_and(|d| caminho == d);
            let oculta_ferramenta = nome.starts_with('.') && !matches!(nome.as_str(), ".venv");
            if em_downloads
                || oculta_ferramenta
                || (e.depth() == 1 && plat.pastas_protegidas().contains(&nome.as_str()))
            {
                it.skip_current_dir();
            }
            continue;
        }

        if e.file_type().is_file() {
            let Ok(meta) = e.metadata() else { continue };
            if !arquivo::placeholder_nuvem(&meta)
                && meta.len() >= min_gigante
                && crate::denylist::casa(caminho).is_none()
            {
                gigantes.push(Item {
                    secao: Secao::Gigantes,
                    nome: e.file_name().to_string_lossy().into_owned(),
                    detalhe: caminho.display().to_string(),
                    tamanho: Some(meta.len()),
                    risco: Risco::Info,
                    nota: "Só apague se tiver certeza do que é (pode ser VM, backup, jogo...)."
                        .into(),
                    comandos: vec![plat.cmd_remover(caminho)],
                    caminhos: vec![caminho.to_path_buf()],
                    so_conteudo: false,
                    acao_admin: None,
                    bloqueio: None,
                    bloqueado: None,
                });
            }
        }
    }

    gigantes.sort_by_key(|g| std::cmp::Reverse(g.tamanho));
    gigantes.truncate(MAX_GIGANTES);
    Resultado { projetos, gigantes }
}
