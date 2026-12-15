//! Execução da limpeza (RF-07). A parte perigosa do projeto: o backend revalida TODO caminho.
//!
//! Regras (a interface nunca é confiável; ela só manda ids, ver `planejar::Sessao`):
//! - o caminho canônico tem que estar DENTRO de uma raiz da allowlist (`Plataforma::raizes_limpeza`);
//! - nunca remove a pasta do usuário (nem um ancestral dela);
//! - denylist (`denylist`): nunca remove (nem algo que contenha) sessão de navegador, chaves, Steam etc.;
//! - a própria raiz só é aceita em item `so_conteudo` (o conteúdo sai, a pasta fica);
//! - link simbólico nunca é seguido: sai o link (Lixeira ou definitivo, conforme a escolha), nunca o alvo;
//!   conteúdo é listado sem atravessar links;
//! - raiz da allowlist que é link/junction é recusada (política explícita: não aceita redirecionamento);
//! - validação e remoção falam do mesmo objeto: a identidade (dispositivo+inode e a do pai, em Unix)
//!   e o caminho canônico são conferidos de novo imediatamente antes de cada remoção;
//! - destino: Lixeira, ou exclusão definitiva só com `Destino::Definitivo` E confirmação extra;
//! - erro num item (ou caminho) não interrompe os outros.
//!
//! A remoção real fica atrás do trait `Remocao` para os testes nunca tocarem a lixeira real.
//! Brecha residual: a conferência acima estreita a janela entre validar e remover, mas não a
//! elimina (a `trash` e o `std::fs` recebem caminhos, não handles). No Windows a identidade é só o
//! caminho canônico; remoção relativa a handle fica como evolução.

use crate::admin::{AcaoAdmin, Elevacao};
use crate::planejar::{Destino, ItemPlano};
use crate::scan::Token;
use crate::util::tamanho;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub trait Remocao {
    fn lixeira(&self, p: &Path) -> Result<(), String>;
    fn definitivo(&self, p: &Path) -> Result<(), String>;
}

/// Remoção de verdade: crate `trash` e `std::fs`.
pub struct RemocaoReal;

impl Remocao for RemocaoReal {
    fn lixeira(&self, p: &Path) -> Result<(), String> {
        trash::delete(p).map_err(|e| e.to_string())
    }
    fn definitivo(&self, p: &Path) -> Result<(), String> {
        let m = fs::symlink_metadata(p).map_err(|e| e.to_string())?;
        let r = if m.is_dir() {
            fs::remove_dir_all(p) // não segue links de dentro
        } else {
            fs::remove_file(p).or_else(|e| {
                // link de pasta no Windows só sai com remove_dir
                if m.file_type().is_symlink() {
                    fs::remove_dir(p)
                } else {
                    Err(e)
                }
            })
        };
        r.map_err(|e| e.to_string())
    }
}

pub struct Ambiente<'a> {
    pub raizes: &'a [PathBuf],
    pub usuario: Option<&'a Path>,
    pub rem: &'a dyn Remocao,
    pub elevar: &'a dyn Elevacao,
    pub processos: &'a dyn Fn() -> Result<Vec<String>, String>,
    /// Pastas de jogos GOG registradas agora (`None`: registro ilegível).
    pub gog: &'a dyn Fn() -> Option<Vec<PathBuf>>,
}

/// Elevação que sempre recusa: para quem não executa ações de administrador (e testes).
pub struct Recusa;

impl Elevacao for Recusa {
    fn rodar(&self, _: AcaoAdmin) -> Result<(), String> {
        Err("elevação indisponível".into())
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ResultadoItem {
    pub id: String,
    pub nome: String,
    pub ok: bool,
    pub erro: Option<String>,
    /// Bytes que saíram do lugar de origem (medido antes e conferido depois).
    /// Na Lixeira o espaço só volta ao disco quando ela for esvaziada.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub recuperado: u64,
    pub destino: Destino,
    /// Rodou (ou tentou) como ação de administrador.
    pub admin: bool,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Resumo {
    pub itens: Vec<ResultadoItem>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub recuperado: u64,
    /// Problema ao gravar o histórico (#36); a limpeza não é afetada.
    pub aviso: Option<String>,
}

/// Identidade de uma entrada (e do pai), para detectar troca entre validar e remover.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Identidade {
    link: bool,
    #[cfg(unix)]
    ids: (u64, u64, u64, u64),
}

fn identidade(p: &Path) -> io::Result<Identidade> {
    let m = fs::symlink_metadata(p)?;
    #[cfg(unix)]
    let ids = {
        use std::os::unix::fs::MetadataExt;
        let pai = fs::symlink_metadata(p.parent().unwrap_or(Path::new("/")))?;
        (m.dev(), m.ino(), pai.dev(), pai.ino())
    };
    Ok(Identidade {
        link: m.file_type().is_symlink(),
        #[cfg(unix)]
        ids,
    })
}

/// Alvo validado: caminho canônico + identidade no momento da validação.
struct Alvo {
    caminho: PathBuf,
    id: Identidade,
}

/// Canônico do alvo e se ele é um link. Link: canonicaliza só o pai (o link em si não é seguido).
fn alvo(p: &Path) -> io::Result<Alvo> {
    let id = identidade(p)?;
    let caminho = if id.link {
        let nome = p
            .file_name()
            .ok_or_else(|| io::Error::other("caminho sem nome"))?;
        p.parent()
            .unwrap_or(Path::new("/"))
            .canonicalize()?
            .join(nome)
    } else {
        p.canonicalize()?
    };
    Ok(Alvo { caminho, id })
}

/// Confere que o alvo ainda é o mesmo objeto validado; senão recusa.
fn conferir(p: &Path, a: &Alvo) -> Result<(), String> {
    let agora = alvo(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if agora.caminho != a.caminho || agora.id != a.id {
        return Err(format!(
            "recusado: {} mudou depois da validação",
            a.caminho.display()
        ));
    }
    Ok(())
}

/// Raiz da allowlist canônica; recusa raiz que é link/junction (redirecionável).
fn raiz_estavel(r: &Path) -> Option<PathBuf> {
    if fs::symlink_metadata(r).ok()?.file_type().is_symlink() {
        return None;
    }
    r.canonicalize().ok()
}

/// Valida um caminho contra a allowlist.
fn validar(p: &Path, so_conteudo: bool, amb: &Ambiente) -> Result<Alvo, String> {
    if !p.is_absolute() {
        return Err(format!("caminho não absoluto: {}", p.display()));
    }
    let al = alvo(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let (a, link) = (&al.caminho, al.id.link);
    if let Some(u) = amb.usuario.and_then(|u| u.canonicalize().ok()) {
        if u.starts_with(a) {
            return Err(format!(
                "recusado: {} é a pasta do usuário (ou contém ela)",
                a.display()
            ));
        }
    }
    let raiz = amb
        .raizes
        .iter()
        .filter_map(|r| raiz_estavel(r))
        .find(|r| a.starts_with(r))
        .ok_or_else(|| format!("recusado: {} está fora da allowlist", a.display()))?;
    let so_filhos = so_conteudo && !link && a.is_dir();
    if *a == raiz && !so_filhos {
        return Err(format!("recusado: {} é a própria raiz", a.display()));
    }
    // "só conteúdo": a pasta fica, cada filho é checado (fundo) em `executar_caminho`.
    let proibido = if so_filhos {
        crate::denylist::casa(a)
    } else {
        crate::denylist::casa_fundo(a)
    };
    if let Some(m) = proibido {
        return Err(negado(a, &m));
    }
    Ok(al)
}

fn negado(p: &Path, m: &str) -> String {
    format!(
        "recusado: {} é ou contém um caminho protegido ({m})",
        p.display()
    )
}

/// Remove uma entrada já validada, depois de conferir que ainda é o mesmo objeto.
/// Link: sai só o link (a entrada em si, nunca o alvo), respeitando Lixeira/definitivo.
fn remover(a: &Alvo, d: Destino, amb: &Ambiente) -> Result<(), String> {
    conferir(&a.caminho, a)?;
    match d {
        Destino::Lixeira => amb.rem.lixeira(&a.caminho),
        Destino::Definitivo => amb.rem.definitivo(&a.caminho),
    }
}

fn executar_caminho(p: &Path, so_conteudo: bool, d: Destino, amb: &Ambiente) -> Result<(), String> {
    let al = validar(p, so_conteudo, amb)?;
    let a = &al.caminho;
    if !(so_conteudo && !al.id.link && a.is_dir()) {
        return remover(&al, d, amb);
    }
    let mut falhas = Vec::new();
    for e in fs::read_dir(a).map_err(|e| e.to_string())? {
        let r = e.map_err(|e| e.to_string()).and_then(|e| {
            let c = e.path();
            // a pasta (e quem a contém) não pode ter sido trocada desde a validação
            conferir(a, &al)?;
            if let Some(m) = crate::denylist::casa_fundo(&c) {
                return Err(negado(&c, &m));
            }
            let filho = alvo(&c).map_err(|e| e.to_string())?;
            // o filho tem de continuar dentro da pasta validada (nome sem componentes de link)
            if filho.caminho.parent() != Some(a.as_path()) {
                return Err(format!("recusado: {} saiu da pasta validada", c.display()));
            }
            remover(&filho, d, amb)
        });
        if let Err(m) = r {
            falhas.push(m);
        }
    }
    match falhas.first() {
        None => Ok(()),
        Some(m) => Err(format!(
            "{} falha(s) em {}; ex.: {m}",
            falhas.len(),
            a.display()
        )),
    }
}

/// Executa os itens do plano. `confirmou_definitivo=false`: itens Definitivo vão para a Lixeira.
pub fn executar(itens: &[ItemPlano], confirmou_definitivo: bool, amb: &Ambiente) -> Resumo {
    executar_cancelavel(itens, confirmou_definitivo, amb, &Token::novo())
}

/// Como `executar`, com cancelamento (#38). O token só é checado ENTRE itens: o item em
/// andamento (inclusive ação de administrador) termina; os não iniciados voltam `ok=false`
/// com erro "cancelado" e nada é tocado neles.
pub fn executar_cancelavel(
    itens: &[ItemPlano],
    confirmou_definitivo: bool,
    amb: &Ambiente,
    token: &Token,
) -> Resumo {
    let mut out = Vec::new();
    let mut processos = None;
    for i in itens {
        if token.cancelado() {
            out.push(ResultadoItem {
                id: i.id.clone(),
                nome: i.nome.clone(),
                ok: false,
                erro: Some("cancelado".into()),
                recuperado: 0,
                destino: i.destino,
                admin: i.acao_admin.is_some(),
            });
            continue;
        }
        let d = if i.destino == Destino::Definitivo && confirmou_definitivo {
            Destino::Definitivo
        } else {
            Destino::Lixeira
        };
        let mut r = ResultadoItem {
            id: i.id.clone(),
            nome: i.nome.clone(),
            ok: true,
            erro: None,
            recuperado: 0,
            destino: d,
            admin: i.acao_admin.is_some(),
        };
        let aviso = i
            .bloqueio
            .and_then(|b| b.aviso(processos.get_or_insert_with(amb.processos)));
        if let Some(aviso) = aviso {
            r.ok = false;
            r.erro = Some(aviso);
            out.push(r);
            continue;
        }
        if i.so_comando {
            r.ok = false;
            r.erro = Some("só comando: o app não executa, rode o comando mostrado".into());
        }
        // Duplicados: a cópia mantida tem de existir, não pode estar entre as apagadas e ainda
        // precisa ter o conteúdo das outras (pode ter sido editada depois da varredura).
        if let Some(m) = &i.mantido {
            let ok = m.is_file()
                && !i.caminhos.contains(m)
                && i.caminhos.iter().all(|c| {
                    let tam = |p: &Path| fs::symlink_metadata(p).ok().map(|x| x.len());
                    tam(c).is_some()
                        && tam(c) == tam(m)
                        && crate::duplicados::iguais(m, c, token).unwrap_or(false)
                });
            if !ok {
                r.ok = false;
                r.erro = Some("a cópia mantida mudou ou sumiu: nada foi apagado".into());
                out.push(r);
                continue;
            }
        }
        // Steam órfã: o jogo pode ter sido reinstalado depois da varredura.
        let voltou = i.steam.as_ref().is_some_and(|s| {
            i.caminhos
                .iter()
                .any(|c| crate::steam::instalado_agora(c, s))
        });
        if voltou {
            r.ok = false;
            r.erro = Some("o jogo voltou a estar instalado na Steam: nada foi apagado".into());
            out.push(r);
            continue;
        }
        // Epic/GOG órfã: idem.
        if i.launcher.as_ref().is_some_and(|o| {
            i.caminhos
                .iter()
                .any(|c| crate::launchers::instalado_agora(c, o, amb.gog))
        }) {
            r.ok = false;
            r.erro = Some("o jogo voltou a estar instalado no launcher: nada foi apagado".into());
            out.push(r);
            continue;
        }
        let mut erros = Vec::new();
        // Ação de administrador: só as do enum fechado, e no lugar dos caminhos.
        let caminhos: &[PathBuf] = if i.acao_admin.is_some() {
            &[]
        } else {
            &i.caminhos
        };
        let medidos = if i.acao_admin.is_some() {
            &i.caminhos[..]
        } else {
            &[]
        };
        let antes_admin: u64 = medidos.iter().map(|c| tamanho(c)).sum();
        if let Some(a) = i.acao_admin {
            match amb.elevar.rodar(a) {
                Ok(()) => {
                    let depois: u64 = medidos.iter().map(|c| tamanho(c)).sum();
                    r.recuperado += antes_admin.saturating_sub(depois);
                }
                Err(e) => erros.push(format!("precisa de administrador: {e}")),
            }
        }
        for c in caminhos {
            let antes = tamanho(c);
            if let Err(e) = executar_caminho(c, i.so_conteudo, d, amb) {
                erros.push(e);
            }
            r.recuperado += antes.saturating_sub(tamanho(c));
        }
        if !erros.is_empty() {
            r.ok = false;
            r.erro = Some(erros.join("; "));
        }
        out.push(r);
    }
    let recuperado = out.iter().map(|r| r.recuperado).sum();
    Resumo {
        itens: out,
        recuperado,
        aviso: None,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::cell::RefCell;

    /// Fake: lixeira = mover para uma pasta de teste; nunca toca a lixeira real.
    struct Fake {
        lixo: PathBuf,
        chamadas: RefCell<Vec<(&'static str, PathBuf)>>,
    }
    impl Remocao for Fake {
        fn lixeira(&self, p: &Path) -> Result<(), String> {
            self.chamadas.borrow_mut().push(("lixeira", p.into()));
            let n = self.chamadas.borrow().len();
            fs::rename(p, self.lixo.join(n.to_string())).map_err(|e| e.to_string())
        }
        fn definitivo(&self, p: &Path) -> Result<(), String> {
            self.chamadas.borrow_mut().push(("definitivo", p.into()));
            RemocaoReal.definitivo(p)
        }
    }

    struct Cena {
        _d: tempfile::TempDir,
        home: PathBuf,
        sis: PathBuf,
        fora: PathBuf,
        fake: Fake,
        elev: Elev,
    }
    /// Fake de elevação: guarda o que foi pedido e devolve o resultado combinado.
    struct Elev {
        pedidas: RefCell<Vec<AcaoAdmin>>,
        resp: RefCell<Result<(), String>>,
    }
    impl Elevacao for Elev {
        fn rodar(&self, a: AcaoAdmin) -> Result<(), String> {
            self.pedidas.borrow_mut().push(a);
            self.resp.borrow().clone()
        }
    }
    fn cena() -> Cena {
        let d = tempfile::tempdir().unwrap();
        let r = d.path().canonicalize().unwrap();
        let (home, sis, fora, lixo) = (
            r.join("home"),
            r.join("sis"),
            r.join("fora"),
            r.join("lixo"),
        );
        for p in [&home, &sis, &fora, &lixo] {
            fs::create_dir(p).unwrap();
        }
        let fake = Fake {
            lixo,
            chamadas: RefCell::new(vec![]),
        };
        Cena {
            _d: d,
            home,
            sis,
            fora,
            fake,
            elev: Elev {
                pedidas: RefCell::new(vec![]),
                resp: RefCell::new(Ok(())),
            },
        }
    }
    impl Cena {
        fn run(&self, itens: &[ItemPlano], conf: bool) -> Resumo {
            let raizes = [self.home.clone(), self.sis.clone()];
            let amb = Ambiente {
                raizes: &raizes,
                usuario: Some(&self.home),
                rem: &self.fake,
                elevar: &self.elev,
                processos: &|| Ok(Vec::new()),
                gog: &|| None,
            };
            executar(itens, conf, &amb)
        }
    }
    fn plano(id: &str, caminhos: Vec<PathBuf>, destino: Destino, so_conteudo: bool) -> ItemPlano {
        ItemPlano {
            id: id.into(),
            nome: id.into(),
            so_comando: caminhos.is_empty(),
            admin: false,
            acao_admin: None,
            bloqueio: None,
            caminhos,
            destino,
            tamanho: None,
            so_conteudo,
            comandos: vec![],
            mantido: None,
            steam: None,
            launcher: None,
        }
    }

    #[test]
    fn steam_orfa_de_biblioteca_secundaria_sai_e_jogo_que_volta_e_recusado() {
        let c = cena();
        let (steam, lib2) = crate::steam::testes::cena(&c.home);
        let velho2 = lib2.join("steamapps/common/Velho2");
        let mut p = plano("s", vec![velho2.clone()], Destino::Lixeira, false);
        p.steam = Some(steam.clone());
        let r = c.run(&[p.clone()], false);
        assert!(r.itens[0].ok, "{:?}", r.itens[0].erro);
        assert!(c.fake.chamadas.borrow().iter().any(|(_, x)| x == &velho2));
        // reaparece em OUTRA biblioteca depois da varredura: nada é apagado
        let velho = steam.join("steamapps/common/Velho");
        crate::steam::testes::acf(&lib2, "8", "velho");
        let mut p = plano("s2", vec![velho.clone()], Destino::Lixeira, false);
        p.steam = Some(steam);
        let r = c.run(&[p], false);
        assert!(!r.itens[0].ok);
        assert!(c.fake.chamadas.borrow().iter().all(|(_, x)| x != &velho));
    }

    #[test]
    fn epic_orfa_sai_e_jogo_que_volta_a_ter_manifesto_e_recusado() {
        let c = cena();
        let m = c.home.join("Manifests");
        fs::create_dir_all(&m).unwrap();
        let velho = c.home.join("Epic Games/Velho");
        fs::create_dir_all(&velho).unwrap();
        fs::write(velho.join("a.bin"), b"x").unwrap();
        let mut p = plano("e", vec![velho.clone()], Destino::Lixeira, false);
        p.launcher = Some(crate::launchers::Origem::Epic(m.clone()));
        let r = c.run(&[p.clone()], false);
        assert!(r.itens[0].ok, "{:?}", r.itens[0].erro);
        assert!(c.fake.chamadas.borrow().iter().any(|(_, x)| x == &velho));
        let outro = c.home.join("Epic Games/Volta");
        fs::create_dir_all(&outro).unwrap();
        let j = format!("{{\"InstallLocation\": {:?}}}", outro.display().to_string());
        fs::write(m.join("v.item"), j).unwrap();
        let mut p = plano("e2", vec![outro.clone()], Destino::Lixeira, false);
        p.launcher = Some(crate::launchers::Origem::Epic(m));
        let r = c.run(&[p], false);
        assert!(!r.itens[0].ok);
        assert!(c.fake.chamadas.borrow().iter().all(|(_, x)| x != &outro));
    }

    #[test]
    fn duplicado_recusa_se_a_copia_mantida_sumiu() {
        let c = cena();
        let (a, b) = (c.home.join("a"), c.home.join("b"));
        fs::write(&a, b"x").unwrap();
        fs::write(&b, b"x").unwrap();
        let mut p = plano("dup", vec![b.clone()], Destino::Lixeira, false);
        p.mantido = Some(a.clone());
        fs::remove_file(&a).unwrap();
        let r = c.run(&[p.clone()], false);
        assert!(!r.itens[0].ok);
        assert!(b.exists());
        // mantida entre as apagadas: também recusa
        p.mantido = Some(b.clone());
        assert!(!c.run(&[p], false).itens[0].ok);
        assert!(b.exists());
    }

    #[test]
    fn duplicado_recusa_se_a_copia_mantida_foi_editada() {
        let c = cena();
        let (a, b) = (c.home.join("a"), c.home.join("b"));
        fs::write(&a, b"xx").unwrap();
        fs::write(&b, b"xx").unwrap();
        let mut p = plano("dup", vec![b.clone()], Destino::Lixeira, false);
        p.mantido = Some(a.clone());
        fs::write(&a, b"yy").unwrap(); // mesmo tamanho, conteúdo novo
        assert!(!c.run(&[p.clone()], false).itens[0].ok);
        assert!(b.exists());
        fs::write(&a, b"xx").unwrap();
        assert!(c.run(&[p], false).itens[0].ok);
        assert!(!b.exists());
    }

    #[test]
    fn lista_processos_uma_vez_por_execucao_e_so_se_necessario() {
        use crate::processos::Bloqueio;
        use std::cell::Cell;

        let c = cena();
        let consultas = Cell::new(0);
        let amb = Ambiente {
            raizes: std::slice::from_ref(&c.home),
            usuario: Some(&c.home),
            rem: &c.fake,
            elevar: &c.elev,
            processos: &|| {
                consultas.set(consultas.get() + 1);
                Ok(vec!["chrome.exe".into()])
            },
            gog: &|| None,
        };
        let comum = c.home.join("temporario");
        fs::write(&comum, b"dados").unwrap();
        let resumo = executar(
            &[plano("comum", vec![comum], Destino::Lixeira, false)],
            false,
            &amb,
        );
        assert!(resumo.itens[0].ok);
        assert_eq!(consultas.get(), 0);

        let caches = ["cache", "shader-cache"].map(|id| {
            let arq = c.home.join(id);
            fs::write(&arq, b"dados").unwrap();
            let mut item = plano(id, vec![arq], Destino::Lixeira, false);
            item.bloqueio = Some(Bloqueio::new("Chrome", &["chrome"]));
            item
        });
        let resumo = executar(&caches, false, &amb);
        assert!(resumo
            .itens
            .iter()
            .all(|i| i.erro.as_deref() == Some("Feche Chrome para limpar")));
        assert!(caches.iter().all(|i| i.caminhos[0].exists()));
        assert_eq!(consultas.get(), 1);
    }

    #[test]
    fn fora_da_allowlist_recusado() {
        let c = cena();
        let f = c.fora.join("a.txt");
        fs::write(&f, "x").unwrap();
        let r = c.run(
            &[plano("a", vec![f.clone()], Destino::Lixeira, false)],
            false,
        );
        assert!(!r.itens[0].ok);
        assert!(r.itens[0].erro.as_ref().unwrap().contains("allowlist"));
        assert!(f.exists() && c.fake.chamadas.borrow().is_empty());
        // `..` que escapa da raiz também cai fora depois do canonicalize
        let esc = c.home.join("..").join("fora").join("a.txt");
        let r = c.run(&[plano("b", vec![esc], Destino::Lixeira, false)], false);
        assert!(!r.itens[0].ok && f.exists());
    }

    #[test]
    fn raiz_e_pasta_do_usuario_recusadas() {
        let c = cena();
        fs::write(c.home.join("a"), "x").unwrap();
        fs::write(c.sis.join("b"), "x").unwrap();
        for (p, so) in [(&c.home, false), (&c.home, true), (&c.sis, false)] {
            let r = c.run(
                &[plano("r", vec![p.clone()], Destino::Definitivo, so)],
                true,
            );
            assert!(!r.itens[0].ok, "{p:?} so_conteudo={so}");
        }
        // ancestral da pasta do usuário
        let pai = c.home.parent().unwrap().to_path_buf();
        let r = c.run(&[plano("p", vec![pai], Destino::Lixeira, true)], false);
        assert!(!r.itens[0].ok);
        assert!(c.home.join("a").exists() && c.sis.join("b").exists());
        assert!(c.fake.chamadas.borrow().is_empty());
    }

    #[test]
    fn projeto_com_pacote_cookies_e_limpo() {
        let c = cena();
        let nm = c.home.join("proj/node_modules");
        fs::create_dir_all(nm.join("cookies")).unwrap();
        fs::write(nm.join("cookies/index.js"), "x").unwrap();
        let r = c.run(
            &[plano("p", vec![nm.clone()], Destino::Definitivo, false)],
            true,
        );
        assert!(r.itens[0].ok, "{:?}", r.itens[0].erro);
        assert!(!nm.exists());
    }

    #[test]
    fn denylist_recusa_mesmo_dentro_da_raiz() {
        let c = cena();
        // o próprio item, e item que contém um protegido
        let ssh = c.home.join(".ssh");
        fs::create_dir(&ssh).unwrap();
        fs::write(ssh.join("id"), "k").unwrap();
        let perfil = c.home.join("chrome/Default");
        fs::create_dir_all(&perfil).unwrap();
        fs::write(perfil.join("Cookies"), "x").unwrap();
        fs::write(perfil.join("Cache"), "x").unwrap();
        for p in [ssh.clone(), c.home.join("chrome")] {
            let r = c.run(&[plano("d", vec![p], Destino::Definitivo, false)], true);
            assert!(!r.itens[0].ok);
            assert!(r.itens[0].erro.as_ref().unwrap().contains("protegido"));
        }
        assert!(ssh.join("id").exists() && perfil.join("Cookies").exists());
        // "só conteúdo": filho protegido fica, os outros saem
        fs::write(c.sis.join("lixo.tmp"), "x").unwrap();
        fs::create_dir(c.sis.join("IndexedDB")).unwrap();
        let r = c.run(
            &[plano("t", vec![c.sis.clone()], Destino::Definitivo, true)],
            true,
        );
        assert!(!r.itens[0].ok);
        assert!(c.sis.join("IndexedDB").exists() && !c.sis.join("lixo.tmp").exists());
        assert!(c
            .fake
            .chamadas
            .borrow()
            .iter()
            .all(|(_, p)| !p.ends_with("IndexedDB")));
    }

    #[test]
    #[cfg(unix)]
    fn symlink_para_fora_nao_e_seguido() {
        let c = cena();
        let alvo = c.fora.join("preciosa");
        fs::create_dir(&alvo).unwrap();
        fs::write(alvo.join("f"), "x").unwrap();
        // 1) item é o próprio link: some o link, o alvo fica
        let l = c.home.join("link");
        std::os::unix::fs::symlink(&alvo, &l).unwrap();
        let r = c.run(
            &[plano("l", vec![l.clone()], Destino::Definitivo, false)],
            true,
        );
        assert!(r.itens[0].ok, "{:?}", r.itens[0].erro);
        assert!(fs::symlink_metadata(&l).is_err() && alvo.join("f").exists());
        // 2) link dentro de pasta so_conteudo: some o link, o alvo fica
        let pasta = c.sis.join("tmp");
        fs::create_dir(&pasta).unwrap();
        fs::write(pasta.join("x"), "1").unwrap();
        std::os::unix::fs::symlink(&alvo, pasta.join("l2")).unwrap();
        let r = c.run(
            &[plano("t", vec![pasta.clone()], Destino::Definitivo, true)],
            true,
        );
        assert!(r.itens[0].ok, "{:?}", r.itens[0].erro);
        assert!(alvo.join("f").exists());
        assert_eq!(fs::read_dir(&pasta).unwrap().count(), 0);
        // 3) caminho que passa por link para fora: o canônico cai fora
        let l3 = c.home.join("l3");
        std::os::unix::fs::symlink(&c.fora, &l3).unwrap();
        let r = c.run(
            &[plano(
                "v",
                vec![l3.join("preciosa")],
                Destino::Definitivo,
                false,
            )],
            true,
        );
        assert!(!r.itens[0].ok && alvo.join("f").exists());
    }

    #[test]
    #[cfg(unix)]
    fn symlink_com_lixeira_vai_para_a_lixeira_e_o_alvo_fica() {
        let c = cena();
        let alvo = c.fora.join("preciosa");
        fs::create_dir(&alvo).unwrap();
        fs::write(alvo.join("f"), "x").unwrap();
        let l = c.home.join("link");
        std::os::unix::fs::symlink(&alvo, &l).unwrap();
        let r = c.run(
            &[plano("l", vec![l.clone()], Destino::Lixeira, false)],
            false,
        );
        assert!(r.itens[0].ok, "{:?}", r.itens[0].erro);
        assert_eq!(r.itens[0].destino, Destino::Lixeira);
        assert_eq!(*c.fake.chamadas.borrow(), vec![("lixeira", l.clone())]);
        // o link foi movido (não apagado) e o alvo está intacto
        assert!(fs::symlink_metadata(&l).is_err());
        let movido = c.fake.lixo.join("1");
        assert!(fs::symlink_metadata(&movido)
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(alvo.join("f").exists());
    }

    #[test]
    #[cfg(unix)]
    fn troca_do_pai_por_link_depois_de_validar_nao_atinge_o_destino_novo() {
        let c = cena();
        // fora/pasta tem arquivos homônimos: se a troca fosse seguida, eles sairiam
        let pasta = c.sis.join("pasta");
        fs::create_dir(&pasta).unwrap();
        for n in ["a", "b", "c"] {
            fs::write(pasta.join(n), "1").unwrap();
        }
        let alheia = c.fora.join("alheia");
        fs::create_dir(&alheia).unwrap();
        for n in ["a", "b", "c"] {
            fs::write(alheia.join(n), "x").unwrap();
        }
        // a primeira remoção troca a pasta validada por um link para a pasta alheia
        struct Troca<'a>(&'a Cena, RefCell<bool>, PathBuf, PathBuf);
        impl Remocao for Troca<'_> {
            fn lixeira(&self, p: &Path) -> Result<(), String> {
                self.0.fake.lixeira(p)?;
                if !self.1.replace(true) {
                    fs::rename(&self.2, self.2.with_file_name("pasta.velha")).unwrap();
                    std::os::unix::fs::symlink(&self.3, &self.2).unwrap();
                }
                Ok(())
            }
            fn definitivo(&self, p: &Path) -> Result<(), String> {
                self.0.fake.definitivo(p)
            }
        }
        let troca = Troca(&c, RefCell::new(false), pasta.clone(), alheia.clone());
        let raizes = [c.home.clone(), c.sis.clone()];
        let amb = Ambiente {
            raizes: &raizes,
            usuario: Some(&c.home),
            rem: &troca,
            elevar: &c.elev,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        let r = executar(
            &[plano("t", vec![pasta.clone()], Destino::Lixeira, true)],
            false,
            &amb,
        );
        assert!(!r.itens[0].ok);
        assert!(r.itens[0]
            .erro
            .as_ref()
            .unwrap()
            .contains("mudou depois da validação"));
        // só um filho saiu (antes da troca); nada da pasta alheia foi tocado
        assert_eq!(c.fake.chamadas.borrow().len(), 1);
        assert_eq!(fs::read_dir(&alheia).unwrap().count(), 3);
    }

    #[test]
    #[cfg(unix)]
    fn conferir_recusa_alvo_trocado_por_outro_objeto() {
        let c = cena();
        let p = c.home.join("x");
        fs::create_dir(&p).unwrap();
        let al = alvo(&p).unwrap();
        assert!(conferir(&p, &al).is_ok());
        fs::remove_dir(&p).unwrap();
        fs::create_dir(&p).unwrap(); // mesmo caminho, outro inode (ou nem sempre: troca por link)
        fs::remove_dir(&p).unwrap();
        std::os::unix::fs::symlink(&c.fora, &p).unwrap();
        assert!(conferir(&p, &al).is_err());
    }

    #[test]
    #[cfg(unix)]
    fn raiz_redirecionada_por_link_e_recusada() {
        let c = cena();
        let alvo = c.fora.join("tmp");
        fs::create_dir(&alvo).unwrap();
        fs::write(alvo.join("f"), "x").unwrap();
        // a "raiz" é um link para fora: o novo destino não é aceito
        let raiz_link = c.home.join("raiz");
        std::os::unix::fs::symlink(&c.fora, &raiz_link).unwrap();
        let raizes = [raiz_link.clone()];
        let amb = Ambiente {
            raizes: &raizes,
            usuario: Some(&c.home),
            rem: &c.fake,
            elevar: &c.elev,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        let r = executar(
            &[plano(
                "r",
                vec![raiz_link.join("tmp")],
                Destino::Definitivo,
                true,
            )],
            true,
            &amb,
        );
        assert!(!r.itens[0].ok);
        assert!(alvo.join("f").exists());
    }

    #[test]
    fn denylist_forte_em_subarvore_de_pacote_recusa() {
        let c = cena();
        let nm = c.home.join("proj/node_modules");
        fs::create_dir_all(nm.join("dep/.ssh")).unwrap();
        fs::write(nm.join("dep/.ssh/id"), "k").unwrap();
        // node_modules como raiz do item também é inspecionado
        let r = c.run(
            &[plano("p", vec![nm.clone()], Destino::Definitivo, false)],
            true,
        );
        assert!(!r.itens[0].ok);
        assert!(r.itens[0].erro.as_ref().unwrap().contains("protegido"));
        assert!(nm.join("dep/.ssh/id").exists());
    }

    #[test]
    #[cfg(unix)]
    fn falha_de_inspecao_impede_remover_a_arvore() {
        use std::os::unix::fs::PermissionsExt;
        let c = cena();
        let pasta = c.home.join("proj/b");
        fs::create_dir_all(&pasta).unwrap();
        fs::write(pasta.join("f"), "x").unwrap();
        fs::set_permissions(&pasta, fs::Permissions::from_mode(0o000)).unwrap();
        let ilegivel = fs::read_dir(&pasta).is_err(); // root ignora permissões
        let r = c.run(
            &[plano(
                "p",
                vec![c.home.join("proj")],
                Destino::Definitivo,
                false,
            )],
            true,
        );
        fs::set_permissions(&pasta, fs::Permissions::from_mode(0o755)).unwrap();
        if ilegivel {
            assert!(!r.itens[0].ok);
            assert!(pasta.join("f").exists());
        }
    }

    #[test]
    #[cfg(unix)]
    fn biblioteca_steam_que_e_symlink_continua_limpavel() {
        let c = cena();
        let (steam, lib2) = crate::steam::testes::cena(&c.sis);
        // biblioteca movida para outro disco: o caminho do vdf é um link para a pasta real
        let real = c.fora.join("SteamLibrary");
        fs::rename(&lib2, &real).unwrap();
        std::os::unix::fs::symlink(&real, &lib2).unwrap();
        let raizes: Vec<PathBuf> = crate::steam::raizes(&steam);
        // a allowlist já nasce real: o core (que recusa raiz-link) aceita
        assert!(raizes.contains(&real.join("steamapps/common")));
        let velho = lib2.join("steamapps/common/Velho2");
        assert!(crate::util::dentro_de(&raizes, &velho));
        let amb = Ambiente {
            raizes: &raizes,
            usuario: Some(&c.home),
            rem: &c.fake,
            elevar: &c.elev,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        let r = executar(
            &[plano("s", vec![velho.clone()], Destino::Lixeira, false)],
            false,
            &amb,
        );
        assert!(r.itens[0].ok, "{:?}", r.itens[0].erro);
        assert!(!real.join("steamapps/common/Velho2").exists());
        assert!(real.join("steamapps/common/JogoB").exists());
    }

    #[test]
    fn so_conteudo_mantem_a_pasta_e_arquivo_sai_inteiro() {
        let c = cena();
        fs::write(c.sis.join("a"), vec![0u8; 100]).unwrap();
        fs::create_dir(c.sis.join("sub")).unwrap();
        fs::write(c.sis.join("sub").join("b"), vec![0u8; 50]).unwrap();
        let arq = c.home.join("memory.dmp");
        fs::write(&arq, vec![0u8; 10]).unwrap();
        let r = c.run(
            &[
                plano("pasta", vec![c.sis.clone()], Destino::Lixeira, true),
                plano("arq", vec![arq.clone()], Destino::Lixeira, false),
            ],
            false,
        );
        assert!(r.itens.iter().all(|i| i.ok), "{r:?}");
        assert!(c.sis.is_dir() && fs::read_dir(&c.sis).unwrap().count() == 0);
        assert!(!arq.exists());
        assert_eq!(r.itens[0].recuperado, 150);
        assert_eq!(r.recuperado, 160);
    }

    #[test]
    fn definitivo_so_com_confirmacao() {
        let c = cena();
        let (a, b) = (c.home.join("node_modules"), c.home.join("target"));
        for p in [&a, &b] {
            fs::create_dir(p).unwrap();
            fs::write(p.join("f"), "x").unwrap();
        }
        let r = c.run(&[plano("a", vec![a], Destino::Definitivo, false)], false);
        assert_eq!(
            r.itens[0].destino,
            Destino::Lixeira,
            "sem confirmação cai para Lixeira"
        );
        let r = c.run(&[plano("b", vec![b], Destino::Definitivo, false)], true);
        assert_eq!(r.itens[0].destino, Destino::Definitivo);
        let ch: Vec<_> = c.fake.chamadas.borrow().iter().map(|x| x.0).collect();
        assert_eq!(ch, ["lixeira", "definitivo"]);
        // confirmação não promove item de destino Lixeira
        let d = c.home.join("d.bin");
        fs::write(&d, "x").unwrap();
        c.run(&[plano("d", vec![d], Destino::Lixeira, false)], true);
        assert_eq!(c.fake.chamadas.borrow().last().unwrap().0, "lixeira");
    }

    #[test]
    fn erro_isolado_nao_para_os_outros_e_so_comando_nao_executa() {
        let c = cena();
        let (ok1, ok2) = (c.home.join("1"), c.home.join("2"));
        fs::write(&ok1, "x").unwrap();
        fs::write(&ok2, "x").unwrap();
        let ruim = c.fora.join("z");
        fs::write(&ruim, "x").unwrap();
        let r = c.run(
            &[
                plano("1", vec![ok1.clone()], Destino::Lixeira, false),
                plano("ruim", vec![ruim.clone()], Destino::Lixeira, false),
                plano("cmd", vec![], Destino::Lixeira, false),
                plano("2", vec![ok2.clone()], Destino::Lixeira, false),
            ],
            false,
        );
        let oks: Vec<_> = r.itens.iter().map(|i| i.ok).collect();
        assert_eq!(oks, [true, false, false, true]);
        assert!(!ok1.exists() && !ok2.exists() && ruim.exists());
        assert!(r.itens[2].erro.as_ref().unwrap().contains("só comando"));
        assert_eq!(r.recuperado, 2);
    }

    #[test]
    fn acao_admin_eleva_so_o_enum_e_erro_fica_no_item() {
        let c = cena();
        let (a, b, d) = (c.home.join("a"), c.home.join("b"), c.home.join("d"));
        fs::write(&a, "x").unwrap();
        fs::write(&b, "x").unwrap();
        fs::write(&d, "x").unwrap();
        let mut j = plano("j", vec![], Destino::Lixeira, false);
        j.acao_admin = Some(AcaoAdmin::VacuumJournal);
        j.so_comando = false;
        let mut k = plano("k", vec![d.clone()], Destino::Lixeira, false);
        k.acao_admin = Some(AcaoAdmin::DesativarHibernacao); // caminhos ignorados
        k.so_comando = false;
        let r = c.run(
            &[
                j.clone(),
                plano("a", vec![a.clone()], Destino::Lixeira, false),
            ],
            false,
        );
        assert!(r.itens.iter().all(|i| i.ok), "{r:?}");
        assert_eq!(*c.elev.pedidas.borrow(), [AcaoAdmin::VacuumJournal]);
        assert!(!a.exists());
        // cancelamento: erro só daquele item, os outros seguem; caminhos do item admin intactos
        *c.elev.resp.borrow_mut() = Err("UAC cancelado".into());
        let r = c.run(
            &[k, j, plano("b", vec![b.clone()], Destino::Lixeira, false)],
            false,
        );
        let oks: Vec<_> = r.itens.iter().map(|i| i.ok).collect();
        assert_eq!(oks, [false, false, true]);
        assert!(r.itens[0].erro.as_ref().unwrap().contains("administrador"));
        assert!(r.itens[0].erro.as_ref().unwrap().contains("UAC cancelado"));
        assert!(d.exists() && !b.exists());
        // item sem acao_admin e sem caminhos (Docker, desinstalar) nunca eleva
        let n = c.elev.pedidas.borrow().len();
        c.run(&[plano("docker", vec![], Destino::Lixeira, false)], false);
        assert_eq!(c.elev.pedidas.borrow().len(), n);
    }

    #[test]
    fn cancelar_entre_itens_deixa_o_resto_intacto() {
        let c = cena();
        let (a, b, d) = (c.home.join("a"), c.home.join("b"), c.home.join("d"));
        for p in [&a, &b, &d] {
            fs::write(p, "x").unwrap();
        }
        /// Remoção que cancela o token logo após concluir o 1º item.
        struct Cancela<'a>(&'a Fake, Token);
        impl Remocao for Cancela<'_> {
            fn lixeira(&self, p: &Path) -> Result<(), String> {
                let r = self.0.lixeira(p);
                self.1.cancelar();
                r
            }
            fn definitivo(&self, p: &Path) -> Result<(), String> {
                self.0.definitivo(p)
            }
        }
        let t = Token::novo();
        let rem = Cancela(&c.fake, t.clone());
        let raizes = [c.home.clone(), c.sis.clone()];
        let amb = Ambiente {
            raizes: &raizes,
            usuario: Some(&c.home),
            rem: &rem,
            elevar: &c.elev,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        let itens: Vec<_> = [("a", &a), ("b", &b), ("d", &d)]
            .iter()
            .map(|(n, p)| plano(n, vec![(*p).clone()], Destino::Lixeira, false))
            .collect();
        let r = executar_cancelavel(&itens, false, &amb, &t);
        let oks: Vec<_> = r.itens.iter().map(|i| i.ok).collect();
        assert_eq!(oks, [true, false, false]);
        assert_eq!(r.itens[1].erro.as_deref(), Some("cancelado"));
        assert_eq!(r.itens[2].erro.as_deref(), Some("cancelado"));
        assert!(!a.exists() && b.exists() && d.exists());
        assert_eq!(c.fake.chamadas.borrow().len(), 1);
    }
}
