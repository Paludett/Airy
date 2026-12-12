//! Arquivos duplicados na pasta do usuário: tamanho → identidade → xxh3 (4 KiB) → BLAKE3 →
//! comparação byte a byte. Só o que passa por tudo vira sugestão.

use crate::model::{Item, Risco, Secao};
use crate::platform::arquivo;
use crate::platform::Plataforma;
use crate::scan::Token;
use crate::util::{humano, pular_dir};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

const PARCIAL: usize = 4096;
const MAX_PROFUNDIDADE: usize = 9;

struct Arq {
    caminho: PathBuf,
    mtime: SystemTime,
}

fn hash_parcial(p: &Path) -> io::Result<u64> {
    let mut buf = [0u8; PARCIAL];
    let mut f = File::open(p)?;
    let mut n = 0;
    while n < PARCIAL {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(xxhash_rust::xxh3::xxh3_64(&buf[..n]))
}

fn hash_completo(p: &Path, token: &Token) -> io::Result<[u8; 32]> {
    let mut h = blake3::Hasher::new();
    let mut f = File::open(p)?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if token.cancelado() {
            return Err(io::Error::other("cancelado"));
        }
        match f.read(&mut buf)? {
            0 => return Ok(*h.finalize().as_bytes()),
            k => {
                h.update(&buf[..k]);
            }
        }
    }
}

pub(crate) fn iguais(a: &Path, b: &Path, token: &Token) -> io::Result<bool> {
    let (mut fa, mut fb) = (File::open(a)?, File::open(b)?);
    let (mut ba, mut bb) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        if token.cancelado() {
            return Err(io::Error::other("cancelado"));
        }
        let n = fa.read(&mut ba)?;
        if n == 0 {
            return Ok(fb.read(&mut bb)? == 0);
        }
        fb.read_exact(&mut bb[..n])
            .map_err(|_| io::ErrorKind::UnexpectedEof)?;
        if ba[..n] != bb[..n] {
            return Ok(false);
        }
    }
}

/// Separa `grupo` em classes de conteúdo idêntico (byte a byte contra o representante).
fn classes(grupo: Vec<Arq>, token: &Token) -> Vec<Vec<Arq>> {
    let mut out: Vec<Vec<Arq>> = Vec::new();
    'arq: for a in grupo {
        for c in &mut out {
            if iguais(&c[0].caminho, &a.caminho, token).unwrap_or(false) {
                c.push(a);
                continue 'arq;
            }
        }
        out.push(vec![a]);
    }
    out
}

fn agrupar<K: std::hash::Hash + Eq>(
    v: Vec<Arq>,
    chave: impl Fn(&Arq) -> Option<K>,
) -> Vec<Vec<Arq>> {
    let mut m: HashMap<K, Vec<Arq>> = HashMap::new();
    for a in v {
        if let Some(k) = chave(&a) {
            m.entry(k).or_default().push(a);
        }
    }
    m.into_values().filter(|g| g.len() > 1).collect()
}

/// Acha os grupos de duplicatas e chama `ao_achar` a cada item.
pub fn varrer_com(
    plat: &dyn Plataforma,
    min: u64,
    token: &Token,
    ao_achar: &(dyn Fn(&Item) + Sync),
) -> Vec<Item> {
    let Some(perfil) = plat.pasta_usuario() else {
        return Vec::new();
    };
    let downloads = crate::espaco::pasta_downloads(plat);
    let min = min.max(1);

    // 1-3: enumerar (sem placeholders) e colapsar hardlinks.
    let mut por_tamanho: HashMap<u64, Vec<Arq>> = HashMap::new();
    let mut ids = std::collections::HashSet::new();
    let mut it = WalkDir::new(&perfil)
        .follow_links(false)
        .max_depth(MAX_PROFUNDIDADE)
        .into_iter();
    while let Some(e) = it.next() {
        if token.cancelado() {
            return Vec::new();
        }
        let Ok(e) = e else { continue };
        let p = e.path();
        if e.file_type().is_dir() {
            let nome = e.file_name().to_string_lossy().to_lowercase();
            if e.depth() > 0
                && (pular_dir(&e)
                    || crate::denylist::casa(p).is_some()
                    || nome.starts_with('.')
                    || crate::projetos::detectar(p).is_some()
                    || (e.depth() == 1 && plat.pastas_protegidas().contains(&nome.as_str())))
            {
                it.skip_current_dir();
            }
            continue;
        }
        if !e.file_type().is_file() || crate::denylist::casa(p).is_some() {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        if arquivo::placeholder_nuvem(&meta) || meta.len() < min {
            continue;
        }
        if arquivo::identidade(&meta).is_some_and(|id| !ids.insert(id)) {
            continue;
        }
        por_tamanho.entry(meta.len()).or_default().push(Arq {
            caminho: p.to_path_buf(),
            mtime: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        });
    }

    let mut itens = Vec::new();
    for (tam, grupo) in por_tamanho {
        if grupo.len() < 2 {
            continue;
        }
        // 4-5: hash parcial e completo; 6: byte a byte.
        for g in agrupar(grupo, |a| hash_parcial(&a.caminho).ok()) {
            for g in agrupar(g, |a| hash_completo(&a.caminho, token).ok()) {
                if token.cancelado() {
                    return itens;
                }
                for c in classes(g, token).into_iter().filter(|c| c.len() > 1) {
                    let item = montar(plat, tam, c, downloads.as_deref());
                    ao_achar(&item);
                    itens.push(item);
                }
            }
        }
    }
    itens.sort_by_key(|i| (std::cmp::Reverse(i.tamanho), i.detalhe.clone()));
    itens
}

fn montar(plat: &dyn Plataforma, tam: u64, mut c: Vec<Arq>, downloads: Option<&Path>) -> Item {
    // Fica a cópia fora de Downloads; empate: a mais antiga, depois o caminho (determinístico).
    c.sort_by(|a, b| {
        let em = |x: &Arq| downloads.is_some_and(|d| x.caminho.starts_with(d));
        (em(a), a.mtime, &a.caminho).cmp(&(em(b), b.mtime, &b.caminho))
    });
    let mantido = c.remove(0).caminho;
    let n = c.len() as u64;
    let mut nota = format!(
        "{} cópias iguais; fica a cópia em {}. Vão para a Lixeira.",
        n + 1,
        mantido.display()
    );
    if plat.nome() == "macos" {
        nota.push_str(" No macOS o ganho real pode ser menor (clones APFS).");
    }
    Item {
        secao: Secao::Duplicados,
        nome: mantido
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        detalhe: mantido.display().to_string(),
        tamanho: Some(tam * n),
        risco: Risco::Revisar,
        nota: format!("{} cada. {nota}", humano(tam)),
        comandos: c.iter().map(|a| plat.cmd_remover(&a.caminho)).collect(),
        caminhos: c.into_iter().map(|a| a.caminho).collect(),
        so_conteudo: false,
        acao_admin: None,
        bloqueio: None,
        bloqueado: None,
        mantido: Some(mantido),
        uso_meses: None,
        steam: None,
        launcher: None,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::scan::Token;
    use std::fs;

    struct Falsa(PathBuf);
    impl crate::platform::Plataforma for Falsa {
        fn nome(&self) -> &'static str {
            "falsa"
        }
        fn is_admin(&self) -> bool {
            false
        }
        fn nome_maquina(&self) -> String {
            "t".into()
        }
        fn data_hora(&self) -> String {
            "agora".into()
        }
        fn pasta_usuario(&self) -> Option<PathBuf> {
            Some(self.0.clone())
        }
        fn pastas_protegidas(&self) -> &'static [&'static str] {
            &[]
        }
        fn raizes_limpeza(&self) -> Vec<PathBuf> {
            vec![self.0.clone()]
        }
        fn programas_instalados(&self) -> Vec<crate::programas::ProgramaInstalado> {
            Vec::new()
        }
        fn apps_loja(&self) -> Vec<crate::programas::AppLoja> {
            Vec::new()
        }
        fn processos(&self) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn caches_conhecidos(&self) -> Vec<Item> {
            Vec::new()
        }
        fn limpezas_sistema(&self) -> Vec<Item> {
            Vec::new()
        }
        fn cmd_remover(&self, p: &Path) -> String {
            format!("rm {}", p.display())
        }
        fn cmd_remover_app_loja(&self, _: &str) -> String {
            String::new()
        }
        fn cmd_limpar_conteudo(&self, _: &Path) -> String {
            String::new()
        }
        fn cmd_desinstalar(&self, _: &crate::programas::ProgramaInstalado) -> Vec<String> {
            Vec::new()
        }
        fn docker_df(&self) -> Option<String> {
            None
        }
        fn elevar(&self, _: &str, _: &[&str], _: std::time::Duration) -> Result<(), String> {
            Err("sem suporte".into())
        }
    }

    fn achar(d: &Path) -> Vec<Item> {
        varrer_com(&Falsa(d.into()), 1024, &Token::novo(), &|_| {})
    }

    #[test]
    fn acha_iguais_e_ignora_mesmo_tamanho_diferente() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        fs::create_dir_all(r.join("Downloads")).unwrap();
        fs::create_dir_all(r.join("Docs")).unwrap();
        let a = vec![7u8; 5000];
        let mut b = a.clone();
        *b.last_mut().unwrap() = 8; // mesmo tamanho, difere no fim (hash parcial igual)
        fs::write(r.join("Docs/a.bin"), &a).unwrap();
        fs::write(r.join("Downloads/a-copia.bin"), &a).unwrap();
        fs::write(r.join("Docs/b.bin"), &b).unwrap();
        let itens = achar(r);
        assert_eq!(itens.len(), 1);
        let i = &itens[0];
        assert_eq!(i.tamanho, Some(5000));
        assert_eq!(i.risco, Risco::Revisar);
        // fica a de fora de Downloads; a outra vai
        assert_eq!(i.mantido.as_deref(), Some(r.join("Docs/a.bin").as_path()));
        assert_eq!(i.caminhos, vec![r.join("Downloads/a-copia.bin")]);
    }

    #[cfg(unix)]
    #[test]
    fn hardlink_nao_e_duplicata() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a"), vec![1u8; 5000]).unwrap();
        fs::hard_link(d.path().join("a"), d.path().join("b")).unwrap();
        assert!(achar(d.path()).is_empty());
    }

    #[test]
    fn abaixo_do_minimo_e_cancelado_nao_acham() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a"), vec![1u8; 500]).unwrap();
        fs::write(d.path().join("b"), vec![1u8; 500]).unwrap();
        assert!(achar(d.path()).is_empty());
        fs::write(d.path().join("c"), vec![1u8; 5000]).unwrap();
        fs::write(d.path().join("d"), vec![1u8; 5000]).unwrap();
        let t = Token::novo();
        t.cancelar();
        assert!(varrer_com(&Falsa(d.path().into()), 1024, &t, &|_| {}).is_empty());
    }
}
