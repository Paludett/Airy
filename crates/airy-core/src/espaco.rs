//! Helpers de medição e a varredura de Downloads. Os caches e limpezas de
//! sistema (específicos de cada SO) vêm de `Plataforma`.

use crate::listas::EXT_DOWNLOAD;
use crate::model::{Item, Risco, Secao};
use crate::platform::{arquivo, Plataforma};
use crate::scan::Token;
use crate::util::*;
use std::path::PathBuf;
use std::time::Duration;
use walkdir::WalkDir;

const MIN_BYTES: u64 = 1024 * 1024; // ignora o que tiver menos de 1 MB

/// Adiciona um item somando o tamanho de vários caminhos.
/// `comandos = None` → gera "limpar conteúdo" para cada caminho.
#[allow(clippy::too_many_arguments)]
pub fn add<'a>(
    plat: &dyn Plataforma,
    itens: &'a mut Vec<Item>,
    secao: Secao,
    nome: &str,
    caminhos: Vec<Option<PathBuf>>,
    risco: Risco,
    nota: &str,
    comandos: Option<Vec<String>>,
) -> Option<&'a mut Item> {
    let caminhos: Vec<PathBuf> = caminhos
        .into_iter()
        .flatten()
        .filter(|p| p.exists())
        .collect();
    if caminhos.is_empty() {
        return None;
    }
    let total: u64 = caminhos.iter().map(|p| tamanho(p)).sum();
    if total < MIN_BYTES {
        return None;
    }
    let detalhe = match caminhos.len() {
        1 => caminhos[0].display().to_string(),
        n => format!("{} (+{} pastas)", caminhos[0].display(), n - 1),
    };
    let so_conteudo = caminhos.iter().any(|p| p.is_dir());
    let comandos = comandos.unwrap_or_else(|| {
        caminhos
            .iter()
            .map(|p| plat.cmd_limpar_conteudo(p))
            .collect()
    });
    itens.push(Item {
        secao,
        nome: nome.to_string(),
        detalhe,
        tamanho: Some(total),
        risco,
        nota: nota.to_string(),
        comandos,
        caminhos,
        so_conteudo,
        acao_admin: None,
        bloqueio: None,
        bloqueado: None,
        mantido: None,
        uso_meses: None,
        steam: None,
        launcher: None,
    });
    itens.last_mut()
}

/// Pasta Downloads do usuário, se existir.
pub fn pasta_downloads(plat: &dyn Plataforma) -> Option<PathBuf> {
    plat.pasta_usuario()
        .map(|p| p.join("Downloads"))
        .filter(|p| p.is_dir())
}

/// Instaladores/compactados antigos e qualquer coisa muito pesada na pasta Downloads.
pub fn varrer_downloads(
    plat: &dyn Plataforma,
    min_pesado: u64,
    dias_antigo: u64,
    token: &Token,
) -> Vec<Item> {
    varrer_downloads_com(plat, min_pesado, dias_antigo, token, &|_| {})
}

/// Como `varrer_downloads`, chamando `ao_achar` a cada item assim que ele é achado.
pub fn varrer_downloads_com(
    plat: &dyn Plataforma,
    min_pesado: u64,
    dias_antigo: u64,
    token: &Token,
    ao_achar: &dyn Fn(&Item),
) -> Vec<Item> {
    let Some(dir) = pasta_downloads(plat) else {
        return Vec::new();
    };
    let antigo = Duration::from_secs(dias_antigo * 24 * 3600);
    let mut it = Vec::new();

    for e in WalkDir::new(&dir)
        .max_depth(2)
        .into_iter()
        .filter_entry(|e| !pular_dir(e))
        .filter_map(Result::ok)
    {
        if token.cancelado() {
            break;
        }
        if !e.file_type().is_file() || crate::denylist::casa(e.path()).is_some() {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        if arquivo::placeholder_nuvem(&meta) {
            continue;
        }
        let tam = meta.len();
        let ext = e
            .path()
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_lowercase();
        let idade = meta
            .modified()
            .ok()
            .and_then(|m| m.elapsed().ok())
            .unwrap_or_default();

        let instalador_velho =
            EXT_DOWNLOAD.contains(&ext.as_str()) && idade >= antigo && tam >= 20 * 1024 * 1024;
        let pesado = tam >= min_pesado;
        if !(instalador_velho || pesado) {
            continue;
        }
        let dias = idade.as_secs() / 86_400;
        let nota = if instalador_velho {
            format!("Instalador/compactado de {} dias atrás.", dias)
        } else {
            format!("Arquivo pesado, modificado há {} dias.", dias)
        };
        let item = Item {
            secao: Secao::Downloads,
            nome: e.file_name().to_string_lossy().into_owned(),
            detalhe: e.path().display().to_string(),
            tamanho: Some(tam),
            risco: Risco::Revisar,
            nota,
            comandos: vec![plat.cmd_remover(e.path())],
            caminhos: vec![e.path().to_path_buf()],
            so_conteudo: false,
            acao_admin: None,
            bloqueio: None,
            bloqueado: None,
            mantido: None,
            uso_meses: None,
            steam: None,
            launcher: None,
        };
        ao_achar(&item);
        it.push(item);
    }
    it
}

/// Deixa o item `nome` só como comando (sem caminhos): a #32 nunca o executa.
/// Para a Lixeira: mandá-la para a lixeira não faz sentido e esvaziar não é regenerável.
/// Cache global de ferramenta de dev: aparece só se a pasta existir, com o
/// tamanho medido e o comando oficial (sem `caminhos`; o app não executa nada).
pub fn add_so_comando(
    plat: &dyn Plataforma,
    itens: &mut Vec<Item>,
    secao: Secao,
    nome: &str,
    caminhos: Vec<Option<PathBuf>>,
    nota: &str,
    comando: &str,
) {
    add(
        plat,
        itens,
        secao,
        nome,
        caminhos,
        Risco::Seguro,
        nota,
        Some(vec![comando.into()]),
    );
    so_comando(itens, nome);
}

pub fn so_comando(itens: &mut [Item], nome: &str) {
    for i in itens.iter_mut().filter(|i| i.nome == nome) {
        i.caminhos.clear();
        i.so_conteudo = false;
    }
}
