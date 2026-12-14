//! Varre a pasta do usuário atrás de pastas de projeto regeneráveis
//! (node_modules, target, build...) e de arquivos gigantes.

use crate::model::{Item, Risco, Secao};
use crate::platform::arquivo;
use crate::platform::Plataforma;
use crate::scan::Token;
use crate::util::{pular_dir, tamanho};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

const MAX_PROFUNDIDADE: usize = 9;
const MAX_GIGANTES: usize = 30;
const DIA: u64 = 86_400;
const MES: u64 = 30 * DIA;

fn tem_extensao(pasta: &Path, extensao: &str) -> bool {
    fs::read_dir(pasta).is_ok_and(|entradas| {
        entradas.flatten().any(|e| {
            e.file_type().is_ok_and(|t| t.is_file())
                && e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(extensao))
        })
    })
}

/// Se a pasta for um artefato regenerável, devolve (tipo, nota).
pub(crate) fn detectar(dir: &Path) -> Option<(&'static str, &'static str)> {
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
        "bin" | "obj" if tem_extensao(pai, "csproj") => {
            Some((".NET bin/obj", "Recrie com dotnet build."))
        }
        "build" if pai.join("pubspec.yaml").is_file() => {
            Some(("Flutter build/", "Recrie com flutter build."))
        }
        "library" | "temp" if pai.join("ProjectSettings").is_dir() => {
            Some(("Unity Library/Temp", "A Unity recria ao abrir o projeto."))
        }
        "intermediate" | "deriveddatacache" if tem_extensao(pai, "uproject") => Some((
            "Unreal Intermediate/DerivedDataCache",
            "A Unreal recria ao abrir ou compilar o projeto.",
        )),
        "__pycache__" => None, // pequeno demais pra valer a pena
        _ => None,
    }
}

fn ultimo_commit(raiz: &Path, perfil: &Path) -> Option<SystemTime> {
    let repo = raiz
        .ancestors()
        .take_while(|p| p.starts_with(perfil))
        .find(|p| p.join(".git").exists())?;
    let saida = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["log", "-1", "--no-show-signature", "--format=%ct"])
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let segundos = std::str::from_utf8(&saida.stdout)
        .ok()?
        .trim()
        .parse()
        .ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(segundos))
}

fn atividade(raiz: &Path, perfil: &Path, token: &Token) -> Option<SystemTime> {
    if raiz == perfil {
        return None;
    }
    let fontes = WalkDir::new(raiz)
        .follow_links(false)
        // Limite simples para não percorrer árvores de fontes muito profundas.
        .max_depth(6)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || (!pular_dir(e)
                    && crate::denylist::casa(e.path()).is_none()
                    && e.file_name() != ".git"
                    && (!e.file_type().is_dir() || detectar(e.path()).is_none()))
        })
        .take_while(|_| !token.cancelado())
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max();
    if token.cancelado() {
        return fontes;
    }
    fontes.max(ultimo_commit(raiz, perfil))
}

fn classificar(atividade: Option<SystemTime>, agora: SystemTime, meses: u32) -> (Risco, String) {
    let Some(atividade) = atividade else {
        return (Risco::Revisar, "Última atividade desconhecida.".into());
    };
    let segundos = agora
        .duration_since(atividade)
        .unwrap_or_default()
        .as_secs();
    if segundos > u64::from(meses) * MES {
        let idade = segundos / MES;
        let unidade = if idade == 1 { "mês" } else { "meses" };
        (Risco::Seguro, format!("parado há {idade} {unidade}."))
    } else {
        let idade = segundos / DIA;
        let unidade = if idade == 1 { "dia" } else { "dias" };
        (Risco::Revisar, format!("mexido há {idade} {unidade}."))
    }
}

pub struct Resultado {
    pub projetos: Vec<Item>,
    pub gigantes: Vec<Item>,
    /// Canais de `rust-toolchain(.toml)` de TODOS os projetos achados (mesmo sem `target`).
    pub canais_rust: Vec<String>,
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
    let meses = crate::config::Config::carregar(plat).meses_projeto_parado;
    varrer_com_limiar(plat, min_gigante, ignorar, token, meses, ao_achar_projeto)
}

pub(crate) fn varrer_com_limiar(
    plat: &dyn Plataforma,
    min_gigante: u64,
    ignorar: Option<PathBuf>,
    token: &Token,
    meses: u32,
    ao_achar_projeto: &dyn Fn(&Item),
) -> Resultado {
    let agora = SystemTime::now();
    let mut atividades = HashMap::new();
    let mut projetos = Vec::new();
    let mut gigantes: Vec<Item> = Vec::new();
    let mut canais_rust: Vec<String> = Vec::new();

    let Some(perfil) = plat.pasta_usuario() else {
        return Resultado {
            projetos,
            gigantes,
            canais_rust,
        };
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
            canais_rust.extend(crate::ferramentas::canal_rust(caminho));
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
                    let raiz = caminho.parent().expect("artefato detectado tem pasta pai");
                    let ultima = *atividades
                        .entry(raiz.to_path_buf())
                        .or_insert_with(|| atividade(raiz, &perfil, token));
                    if token.cancelado() {
                        break;
                    }
                    let (risco, idade) = classificar(ultima, agora, meses);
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
                        risco,
                        nota: format!("{idade} {nota}"),
                        comandos: vec![plat.cmd_remover(caminho)],
                        caminhos: vec![caminho.to_path_buf()],
                        so_conteudo: false,
                        acao_admin: None,
                        bloqueio: None,
                        bloqueado: None,
                        mantido: None,
                        uso_meses: None,
                        steam: None,
                        launcher: None,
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
                    mantido: None,
                    uso_meses: None,
                    steam: None,
                    launcher: None,
                });
            }
        }
    }

    projetos.sort_by_key(|i| i.risco != Risco::Seguro);
    gigantes.sort_by_key(|g| std::cmp::Reverse(g.tamanho));
    gigantes.truncate(MAX_GIGANTES);
    Resultado {
        projetos,
        gigantes,
        canais_rust,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn atividade_usa_o_mais_recente_entre_commit_e_fonte() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let raiz = d.path().join("projeto");
        fs::create_dir(&raiz).unwrap();
        let git = |args: &[&str]| {
            let saida = Command::new("git")
                .arg("-C")
                .arg(&raiz)
                .env("GIT_AUTHOR_DATE", "2024-01-02T00:00:00Z")
                .env("GIT_COMMITTER_DATE", "2024-01-02T00:00:00Z")
                .args([
                    "-c",
                    "user.name=Teste",
                    "-c",
                    "user.email=teste@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(
                saida.status.success(),
                "{}",
                String::from_utf8_lossy(&saida.stderr)
            );
        };
        git(&["init"]);
        git(&["commit", "--allow-empty", "-m", "teste"]);
        let commit = SystemTime::UNIX_EPOCH + Duration::from_secs(1_704_153_600);
        let fonte = fs::File::create(raiz.join("fonte.js")).unwrap();
        fonte
            .set_modified(commit - Duration::from_secs(DIA))
            .unwrap();
        assert_eq!(atividade(&raiz, d.path(), &Token::novo()), Some(commit));
        let depois = commit + Duration::from_secs(DIA);
        fonte.set_modified(depois).unwrap();
        assert_eq!(atividade(&raiz, d.path(), &Token::novo()), Some(depois));
    }
}
