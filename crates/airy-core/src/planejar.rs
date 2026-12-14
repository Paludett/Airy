//! Dry-run da limpeza (RF-06). Só leitura: nada aqui toca o disco além de ler.
//!
//! O backend é a fonte da verdade: a `Sessao` guarda os itens da última varredura e a
//! interface só manda ids. Id desconhecido é erro; caminho vindo da interface nunca é usado.

use crate::model::{Item, Risco, Secao};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Id estável do item: `secao|nome|detalhe` (mesma regra de `chaveItem` na interface).
pub fn chave(i: &Item) -> String {
    format!("{:?}|{}|{}", i.secao, i.nome, i.detalhe)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Destino {
    Lixeira,
    Definitivo,
}

/// Regra do destino: Lixeira por padrão. Definitivo só para o que se recria sozinho:
/// Caches e Projetos (node_modules, target...) com `Risco::Seguro`.
pub fn destino(i: &Item) -> Destino {
    if matches!(i.secao, Secao::Caches | Secao::Projetos) && i.risco == Risco::Seguro {
        Destino::Definitivo
    } else {
        Destino::Lixeira
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ItemPlano {
    pub id: String,
    pub nome: String,
    #[cfg_attr(feature = "ts", ts(type = "string[]"))]
    pub caminhos: Vec<PathBuf>,
    pub destino: Destino,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub tamanho: Option<u64>,
    /// Item sem caminhos: só mostra o comando, nunca é executado pelo app.
    pub so_comando: bool,
    /// Precisa de administrador: o app eleva só nesta ação (UAC/pkexec).
    pub admin: bool,
    /// Só o backend sabe qual ação; a interface nunca vê nem manda.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub acao_admin: Option<crate::admin::AcaoAdmin>,
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub bloqueio: Option<crate::processos::Bloqueio>,
    /// Pasta cujo CONTEÚDO é apagado (a pasta fica). `false`: o próprio caminho é removido.
    pub so_conteudo: bool,
    pub comandos: Vec<String>,
    /// Duplicados: cópia que precisa continuar existindo (revalidada na execução).
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub mantido: Option<PathBuf>,
    /// Steam órfã: pasta principal da Steam (revalidada na execução).
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub steam: Option<PathBuf>,
    /// Epic/GOG órfã: origem revalidada na execução.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub launcher: Option<crate::launchers::Origem>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Plano {
    pub itens: Vec<ItemPlano>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub total: u64,
}

#[derive(Default)]
pub struct Sessao {
    itens: HashMap<String, Item>,
    /// Ids cobertos pelo último dry-run visto. A #32 exige `plano_cobre` antes de executar.
    plano_visto: HashSet<String>,
    /// Arquivo do histórico (#36), definido pelo backend; `None` = sem pasta do usuário.
    historico: Option<PathBuf>,
}

impl Sessao {
    pub fn definir_historico(&mut self, arquivo: Option<PathBuf>) {
        self.historico = arquivo;
    }

    /// Nova varredura: troca os itens e invalida qualquer dry-run anterior.
    pub fn substituir(&mut self, itens: &[Item]) {
        self.itens = itens.iter().map(|i| (chave(i), i.clone())).collect();
        self.plano_visto.clear();
    }

    /// Itens da última varredura (a exportação usa estes, nunca itens vindos da interface).
    pub fn itens(&self) -> Vec<Item> {
        let mut v: Vec<Item> = self.itens.values().cloned().collect();
        v.sort_by_key(chave); // ordem estável: mesmo relatório a cada exportação
        v
    }

    fn montar(&self, ids: &[String]) -> Result<Vec<ItemPlano>, String> {
        let mut vistos = HashSet::new();
        let mut itens = Vec::new();
        for id in ids {
            if !vistos.insert(id.clone()) {
                continue;
            }
            let i = self
                .itens
                .get(id)
                .ok_or_else(|| format!("id desconhecido: {id}"))?;
            itens.push(ItemPlano {
                id: id.clone(),
                nome: i.nome.clone(),
                caminhos: i.caminhos.clone(),
                destino: destino(i),
                tamanho: i.tamanho,
                so_comando: i.caminhos.is_empty() && i.acao_admin.is_none(),
                admin: i.acao_admin.is_some(),
                acao_admin: i.acao_admin,
                bloqueio: i.bloqueio,
                so_conteudo: i.so_conteudo,
                comandos: i.comandos.clone(),
                mantido: i.mantido.clone(),
                steam: i.steam.clone(),
                launcher: i.launcher.clone(),
            });
        }
        // Seleção cruzada: apagar a cópia que outro item selecionado precisa manter.
        for a in &itens {
            for b in itens.iter().filter(|b| b.id != a.id) {
                if let Some(m) = b
                    .mantido
                    .as_ref()
                    .filter(|m| a.caminhos.iter().any(|c| m.starts_with(c)))
                {
                    return Err(format!(
                        "recusado: \"{}\" apagaria {}, a cópia que \"{}\" mantém",
                        a.nome,
                        m.display(),
                        b.nome
                    ));
                }
            }
        }
        Ok(itens)
    }

    /// Dry-run: resolve ids no backend, devolve o plano e marca estes ids como vistos.
    pub fn planejar(&mut self, ids: &[String]) -> Result<Plano, String> {
        let itens = self.montar(ids)?;
        let total = itens.iter().filter_map(|i| i.tamanho).sum();
        self.plano_visto = itens.iter().map(|i| i.id.clone()).collect();
        Ok(Plano { itens, total })
    }

    /// Executa (#32). Recusa sem dry-run prévio dos mesmos ids; só usa caminhos guardados no
    /// backend. O dry-run é consumido: para limpar de novo é preciso planejar de novo.
    pub fn executar_limpeza(
        &mut self,
        ids: &[String],
        confirmou_definitivo: bool,
        amb: &crate::limpar::Ambiente,
        config: Option<&std::path::Path>,
    ) -> Result<crate::limpar::Resumo, String> {
        self.executar_limpeza_cancelavel(
            ids,
            confirmou_definitivo,
            amb,
            config,
            &crate::scan::Token::novo(),
        )
    }

    /// Como `executar_limpeza`, cancelável (#38). O histórico grava só o que foi feito.
    pub fn executar_limpeza_cancelavel(
        &mut self,
        ids: &[String],
        confirmou_definitivo: bool,
        amb: &crate::limpar::Ambiente,
        config: Option<&std::path::Path>,
        token: &crate::scan::Token,
    ) -> Result<crate::limpar::Resumo, String> {
        // Modo seguro (#34): relê a config do disco antes de tocar a sessão.
        crate::config::exigir_modo_normal_em(config)?;
        if !self.plano_cobre(ids) {
            return Err("recusado: faça o dry-run (planejar_limpeza) destes itens antes".into());
        }
        let itens = self.montar(ids)?;
        self.plano_visto.clear();
        let mut resumo =
            crate::limpar::executar_cancelavel(&itens, confirmou_definitivo, amb, token);
        resumo.aviso =
            crate::historico::registrar(self.historico.as_deref(), &itens, &resumo).err();
        // Item limpo some da sessão: não pode mais ser planejado. Com erro, continua.
        for r in resumo.itens.iter().filter(|r| r.ok) {
            self.itens.remove(&r.id);
        }
        Ok(resumo)
    }

    /// `true` se todos os ids passaram pelo último dry-run da sessão (para a #32).
    pub fn plano_cobre(&self, ids: &[String]) -> bool {
        !ids.is_empty() && ids.iter().all(|i| self.plano_visto.contains(i))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;

    fn item(secao: Secao, nome: &str, risco: Risco, caminhos: Vec<PathBuf>) -> Item {
        Item {
            secao,
            nome: nome.into(),
            detalhe: "d".into(),
            tamanho: Some(10),
            risco,
            nota: String::new(),
            comandos: vec!["cmd".into()],
            caminhos,
            so_conteudo: false,
            acao_admin: None,
            bloqueio: None,
            bloqueado: None,
            mantido: None,
            uso_meses: None,
            steam: None,
            launcher: None,
        }
    }

    #[test]
    fn cache_revalida_processo_aberto_depois_da_varredura() {
        use crate::limpar::{Ambiente, Recusa, RemocaoReal};
        use crate::processos::Bloqueio;
        use std::cell::Cell;

        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("cache");
        fs::write(&cache, b"dados").unwrap();
        let mut cache_item = item(
            Secao::Caches,
            "Cache do Chrome",
            Risco::Seguro,
            vec![cache.clone()],
        );
        cache_item.bloqueio = Some(Bloqueio::new("Chrome", &["chrome"]));
        let ids = [chave(&cache_item)];
        let aberto = Cell::new(false);
        let listar = || {
            Ok(if aberto.get() {
                vec!["CHROME.EXE".into()]
            } else {
                vec![]
            })
        };
        let amb = Ambiente {
            raizes: &[d.path().to_path_buf()],
            usuario: None,
            rem: &RemocaoReal,
            elevar: &Recusa,
            processos: &listar,
            gog: &|| None,
        };
        let mut sessao = Sessao::default();
        sessao.substituir(&[cache_item]);
        sessao.planejar(&ids).unwrap();
        aberto.set(true);

        let resumo = sessao.executar_limpeza(&ids, true, &amb, None).unwrap();
        assert!(!resumo.itens[0].ok);
        assert_eq!(
            resumo.itens[0].erro.as_deref(),
            Some("Feche Chrome para limpar")
        );
        assert_eq!(resumo.recuperado, 0);
        assert_eq!(fs::read(&cache).unwrap(), b"dados");

        aberto.set(false);
        sessao.planejar(&ids).unwrap();
        let resumo = sessao.executar_limpeza(&ids, true, &amb, None).unwrap();
        assert!(resumo.itens[0].ok);
        assert!(!cache.exists());
    }

    #[test]
    fn recusa_selecao_que_apaga_a_copia_mantida_de_outro_item() {
        let mantida = PathBuf::from("/x/a");
        let mut dup = item(
            Secao::Duplicados,
            "dup",
            Risco::Revisar,
            vec!["/x/b".into()],
        );
        dup.mantido = Some(mantida.clone());
        let mut down = item(Secao::Downloads, "a", Risco::Revisar, vec![mantida]);
        down.detalhe = "outro".into();
        let ids = [chave(&dup), chave(&down)];
        let mut s = Sessao::default();
        s.substituir(&[dup.clone(), down]);
        let e = s.planejar(&ids).unwrap_err();
        assert!(e.contains("recusado"), "{e}");
        assert!(s.planejar(&ids[..1]).is_ok());
        // pasta que contém a cópia mantida também é recusada
        let mut pasta = item(Secao::Downloads, "pasta", Risco::Revisar, vec!["/x".into()]);
        pasta.detalhe = "pasta".into();
        let ids = [chave(&dup), chave(&pasta)];
        s.substituir(&[dup, pasta]);
        assert!(s.planejar(&ids).unwrap_err().contains("recusado"));
    }

    #[test]
    fn destino_so_definitivo_para_regeneravel() {
        let c = |s, r| destino(&item(s, "x", r, vec![]));
        assert_eq!(c(Secao::Caches, Risco::Seguro), Destino::Definitivo);
        assert_eq!(c(Secao::Projetos, Risco::Seguro), Destino::Definitivo);
        assert_eq!(c(Secao::Caches, Risco::Cuidado), Destino::Lixeira);
        assert_eq!(c(Secao::Downloads, Risco::Seguro), Destino::Lixeira);
        assert_eq!(c(Secao::Gigantes, Risco::Info), Destino::Lixeira);
    }

    #[test]
    fn dry_run_nao_altera_arquivos_e_resolve_ids() {
        let d = tempfile::tempdir().unwrap();
        let arq = d.path().join("a.bin");
        let pasta = d.path().join("node_modules");
        fs::create_dir(&pasta).unwrap();
        fs::write(&arq, b"dados").unwrap();
        fs::write(pasta.join("l.js"), b"x").unwrap();

        let a = item(Secao::Downloads, "a", Risco::Revisar, vec![arq.clone()]);
        let n = item(Secao::Projetos, "n", Risco::Seguro, vec![pasta.clone()]);
        let p = item(Secao::Bloatware, "prog", Risco::Revisar, vec![]);
        let mut s = Sessao::default();
        s.substituir(&[a.clone(), n.clone(), p.clone()]);
        let ids: Vec<String> = [&a, &n, &p].iter().map(|i| chave(i)).collect();
        assert!(!s.plano_cobre(&ids));

        let plano = s.planejar(&ids).unwrap();
        assert_eq!(plano.total, 30);
        assert_eq!(plano.itens[0].destino, Destino::Lixeira);
        assert_eq!(plano.itens[1].destino, Destino::Definitivo);
        assert!(plano.itens[2].so_comando && plano.itens[2].caminhos.is_empty());
        assert!(s.plano_cobre(&ids));

        assert_eq!(fs::read(&arq).unwrap(), b"dados");
        assert!(pasta.join("l.js").exists());
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 2);
    }

    #[test]
    fn plano_distingue_conteudo_de_pasta() {
        let d = tempfile::tempdir().unwrap();
        let tmp = d.path().join("tmp");
        fs::create_dir(&tmp).unwrap();
        fs::write(tmp.join("a"), vec![0u8; 2 * 1024 * 1024]).unwrap();
        let arq = d.path().join("memory.dmp");
        fs::write(&arq, vec![0u8; 2 * 1024 * 1024]).unwrap();
        let mut itens = Vec::new();
        let mut novo = |nome: &str, p: &std::path::Path| {
            crate::espaco::add(
                &crate::platform::SemSuporte,
                &mut itens,
                Secao::Caches,
                nome,
                vec![Some(p.to_path_buf())],
                Risco::Seguro,
                "",
                None,
            );
        };
        novo("pasta", &tmp);
        novo("arquivo", &arq);
        let mut s = Sessao::default();
        s.substituir(&itens);
        let ids: Vec<String> = itens.iter().map(chave).collect();
        let p = s.planejar(&ids).unwrap();
        assert!(p.itens[0].so_conteudo, "pasta: só o conteúdo");
        assert!(!p.itens[1].so_conteudo, "arquivo: o próprio caminho");
        assert!(tmp.is_dir() && arq.is_file());
    }

    #[test]
    fn executar_sem_dry_run_recusa_e_consome_plano() {
        use crate::limpar::{Ambiente, Recusa, RemocaoReal};
        let d = tempfile::tempdir().unwrap();
        let arq = d.path().canonicalize().unwrap().join("a.bin");
        fs::write(&arq, b"x").unwrap();
        let a = item(Secao::Caches, "a", Risco::Seguro, vec![arq.clone()]);
        let id = vec![chave(&a)];
        let mut s = Sessao::default();
        s.substituir(&[a]);
        // raízes vazias: mesmo com dry-run, nada é executado (e RemocaoReal nunca é chamada)
        let amb = Ambiente {
            raizes: &[],
            usuario: None,
            rem: &RemocaoReal,
            elevar: &Recusa,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        assert!(
            s.executar_limpeza(&id, true, &amb, None).is_err(),
            "sem dry-run"
        );
        s.planejar(&id).unwrap();
        let r = s.executar_limpeza(&id, true, &amb, None).unwrap();
        assert!(!r.itens[0].ok && arq.exists());
        assert!(
            s.executar_limpeza(&id, true, &amb, None).is_err(),
            "plano consumido"
        );
    }

    #[test]
    fn item_executado_com_sucesso_sai_da_sessao_e_com_erro_fica() {
        use crate::limpar::{Ambiente, Recusa, Remocao};
        use std::path::Path;
        struct Rem; // fake: nunca toca a lixeira real
        impl Remocao for Rem {
            fn lixeira(&self, p: &Path) -> Result<(), String> {
                fs::remove_file(p).map_err(|e| e.to_string())
            }
            fn definitivo(&self, p: &Path) -> Result<(), String> {
                self.lixeira(p)
            }
        }
        let d = tempfile::tempdir().unwrap();
        let r = d.path().canonicalize().unwrap();
        let (dentro, fora) = (r.join("raiz"), r.join("fora"));
        fs::create_dir(&dentro).unwrap();
        fs::create_dir(&fora).unwrap();
        let (bom, ruim) = (dentro.join("bom.bin"), fora.join("ruim.bin"));
        fs::write(&bom, b"x").unwrap();
        fs::write(&ruim, b"x").unwrap();
        let a = item(Secao::Downloads, "bom", Risco::Revisar, vec![bom.clone()]);
        let b = item(Secao::Downloads, "ruim", Risco::Revisar, vec![ruim.clone()]);
        let ids = vec![chave(&a), chave(&b)];
        let mut s = Sessao::default();
        s.substituir(&[a, b]);
        s.planejar(&ids).unwrap();
        let raizes = [dentro];
        let amb = Ambiente {
            raizes: &raizes,
            usuario: None,
            rem: &Rem,
            elevar: &Recusa,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        let res = s.executar_limpeza(&ids, false, &amb, None).unwrap();
        assert!(res.itens[0].ok && !res.itens[1].ok && !bom.exists() && ruim.exists());
        assert!(s.planejar(&ids[..1]).is_err(), "item ok saiu da sessão");
        assert!(s.planejar(&ids[1..]).is_ok(), "item com erro continua");
    }

    #[test]
    fn modo_seguro_recusa_executar_mesmo_com_dry_run_e_nada_some() {
        use crate::limpar::{Ambiente, Recusa, Remocao};
        use std::cell::Cell;
        use std::path::Path;
        struct Rem(Cell<u32>);
        impl Remocao for Rem {
            fn lixeira(&self, _: &Path) -> Result<(), String> {
                self.0.set(self.0.get() + 1);
                Ok(())
            }
            fn definitivo(&self, p: &Path) -> Result<(), String> {
                self.lixeira(p)
            }
        }
        let d = tempfile::tempdir().unwrap();
        let r = d.path().canonicalize().unwrap();
        let arq = r.join("a.bin");
        fs::write(&arq, b"x").unwrap();
        let cfg = r.join("config.json");
        let a = item(Secao::Caches, "a", Risco::Seguro, vec![arq.clone()]);
        let id = vec![chave(&a)];
        let mut s = Sessao::default();
        s.substituir(&[a]);
        s.planejar(&id).unwrap(); // dry-run segue valendo
        let rem = Rem(Cell::new(0));
        let raizes = [r.clone()];
        let amb = Ambiente {
            raizes: &raizes,
            usuario: None,
            rem: &rem,
            elevar: &Recusa,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        fs::write(&cfg, r#"{"modo_seguro": true}"#).unwrap();
        let e = s.executar_limpeza(&id, true, &amb, Some(&cfg)).unwrap_err();
        assert!(e.contains("modo seguro"), "{e}");
        assert_eq!(rem.0.get(), 0);
        assert!(arq.exists());
        assert!(s.plano_cobre(&id), "sessão intocada");
        // config inválida: falha fechada
        fs::write(&cfg, "{lixo").unwrap();
        assert!(s.executar_limpeza(&id, true, &amb, Some(&cfg)).is_err());
        assert_eq!(rem.0.get(), 0);
        // desligado no disco (relido): executa
        fs::write(&cfg, r#"{"modo_seguro": false}"#).unwrap();
        let res = s.executar_limpeza(&id, true, &amb, Some(&cfg)).unwrap();
        assert!(res.itens[0].ok);
        assert_eq!(rem.0.get(), 1);
    }

    #[test]
    fn id_desconhecido_e_erro_e_nova_varredura_invalida_plano() {
        let a = item(Secao::Caches, "a", Risco::Seguro, vec![]);
        let mut s = Sessao::default();
        let id = chave(&a);
        s.substituir(std::slice::from_ref(&a));
        assert!(s.planejar(&["Caches|x|/etc".into()]).is_err());
        assert!(
            !s.plano_cobre(std::slice::from_ref(&id)),
            "erro não marca visto"
        );
        s.planejar(std::slice::from_ref(&id)).unwrap();
        assert!(s.plano_cobre(std::slice::from_ref(&id)));
        assert!(!s.plano_cobre(&[id.clone(), "outro".into()]));
        s.substituir(&[a]);
        assert!(!s.plano_cobre(&[id]));
    }

    #[test]
    fn admin_exige_dry_run_e_nao_expoe_acao() {
        use crate::admin::{AcaoAdmin, Elevacao};
        use crate::limpar::{Ambiente, RemocaoReal};
        use std::cell::Cell;
        struct E(Cell<u32>);
        impl Elevacao for E {
            fn rodar(&self, _: AcaoAdmin) -> Result<(), String> {
                self.0.set(self.0.get() + 1);
                Ok(())
            }
        }
        let mut j = item(Secao::Sistema, "journal", Risco::Seguro, vec![]);
        j.acao_admin = Some(AcaoAdmin::VacuumJournal);
        let id = vec![chave(&j)];
        let mut s = Sessao::default();
        s.substituir(&[j]);
        let e = E(Cell::new(0));
        let amb = Ambiente {
            raizes: &[],
            usuario: None,
            rem: &RemocaoReal,
            elevar: &e,
            processos: &|| Ok(Vec::new()),
            gog: &|| None,
        };
        assert!(s.executar_limpeza(&id, false, &amb, None).is_err());
        assert_eq!(e.0.get(), 0, "sem dry-run nunca eleva");
        let p = s.planejar(&id).unwrap();
        assert!(p.itens[0].admin && !p.itens[0].so_comando);
        assert!(!serde_json::to_string(&p).unwrap().contains("VacuumJournal"));
        let r = s.executar_limpeza(&id, false, &amb, None).unwrap();
        assert!(r.itens[0].ok && r.itens[0].admin && e.0.get() == 1);
    }
}
