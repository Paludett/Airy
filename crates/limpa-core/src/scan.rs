//! API de varredura da interface: `escanear(opcoes)` devolve os itens e emite
//! eventos de progresso por um canal. Não imprime nada.

use crate::config::Config;
use crate::model::Item;
use crate::platform::vhdx;
use crate::platform::{self, Plataforma};
use crate::protegidos::Protegidos;
use crate::{docker, espaco, programas, projetos};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

const MB: u64 = 1024 * 1024;

/// Token de cancelamento: clone e chame `cancelar()` de outra thread.
#[derive(Clone, Default)]
pub struct Token(Arc<AtomicBool>);

impl Token {
    pub fn novo() -> Self {
        Self::default()
    }
    pub fn cancelar(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn cancelado(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Opcoes {
    pub sem_projetos: bool,
    /// Tamanho mínimo (bytes) para listar um programa como "grande".
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub min_programa: u64,
    /// Tamanho mínimo (bytes) para listar um arquivo como gigante.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub min_gigante: u64,
    /// Tamanho mínimo (bytes) para procurar duplicatas.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub min_duplicado: u64,
}

impl Default for Opcoes {
    fn default() -> Self {
        Self {
            sem_projetos: false,
            min_programa: 500 * MB,
            min_gigante: 1024 * MB,
            min_duplicado: MB,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "tipo", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Evento {
    /// Uma etapa começou (`itens: None`) ou terminou (`itens: Some(n)`).
    Progresso {
        etapa: &'static str,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        itens: Option<usize>,
    },
    ItemEncontrado(Item),
    /// Última mensagem; `cancelado` indica varredura interrompida.
    Fim {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        total: usize,
        cancelado: bool,
    },
}

/// Etapa: recebe o token e um `ao_achar` (itens já emitidos na hora, sem filtro de protegidos
/// aplicado por ela) e devolve só os itens que NÃO passou por `ao_achar`.
type Etapa<'a> = (
    &'static str,
    Box<dyn Fn(&Token, &(dyn Fn(&Item) + Sync)) -> Vec<Item> + Send + Sync + 'a>,
);

/// Varre a máquina atual. `eventos` é opcional; `token` cancela entre/dentro das etapas.
pub fn escanear(opcoes: &Opcoes, eventos: Option<&Sender<Evento>>, token: &Token) -> Vec<Item> {
    let plat = platform::atual();
    escanear_com(&*plat, opcoes, eventos, token)
}

pub fn escanear_com(
    plat: &dyn Plataforma,
    o: &Opcoes,
    eventos: Option<&Sender<Evento>>,
    token: &Token,
) -> Vec<Item> {
    let cfg = Config::carregar(plat);
    let meses = cfg.meses_projeto_parado;
    let mut etapas: Vec<Etapa> = vec![
        (
            "Lendo programas instalados",
            Box::new(move |_, _| {
                programas::itens_win32(plat, &plat.programas_instalados(), o.min_programa)
            }),
        ),
        (
            "Lendo apps da Microsoft Store",
            Box::new(move |_, _| programas::itens_appx(plat)),
        ),
        (
            "Medindo caches e temporários",
            Box::new(move |_, _| {
                let mut v = plat.caches_conhecidos();
                v.extend(crate::ferramentas::itens_ide(plat));
                if v.iter().any(|i| i.bloqueio.is_some()) {
                    let processos = plat.processos();
                    for i in &mut v {
                        i.bloqueado = i.bloqueio.and_then(|b| b.aviso(&processos));
                    }
                }
                let d = docker::itens(plat.docker_df().as_deref());
                if !d.is_empty() {
                    // o Docker respondeu: evita contar a pasta do Desktop em dobro
                    v.retain(|i| i.nome != docker::NOME_DESKTOP);
                }
                v.extend(d);
                let vh = plat.discos_vhdx();
                if vh.iter().any(|x| x.distro.is_none()) {
                    // o VHDX do Docker vira item próprio: não contar a pasta em dobro
                    v.retain(|i| i.nome != vhdx::NOME_DOCKER);
                }
                v.extend(vhdx::itens(&vh));
                v
            }),
        ),
        (
            "Verificando limpezas do sistema",
            Box::new(move |_, _| plat.limpezas_sistema()),
        ),
        (
            "Listando o que inicia com o sistema",
            Box::new(move |_, _| crate::autoinicio::itens(&plat.autoinicio())),
        ),
        (
            "Olhando a pasta Downloads",
            Box::new(move |t, ao| {
                espaco::varrer_downloads_com(plat, 500 * MB, 30, t, ao);
                Vec::new()
            }),
        ),
    ];
    if !o.sem_projetos {
        etapas.push((
            "Varrendo a pasta do usuário (projetos e arquivos gigantes)",
            Box::new(move |t, ao| {
                let r = projetos::varrer_com_limiar(
                    plat,
                    o.min_gigante,
                    espaco::pasta_downloads(plat),
                    t,
                    meses,
                    ao,
                );
                let mut v = r.gigantes;
                // Varredura cancelada = lista de projetos incompleta: não sugere toolchain.
                if !t.cancelado() {
                    v.extend(crate::ferramentas::itens_rustup(plat, &r.canais_rust));
                }
                v
            }),
        ));
    }

    if !o.sem_projetos {
        etapas.push((
            "Procurando arquivos duplicados",
            Box::new(move |t, ao| {
                crate::duplicados::varrer_com(plat, o.min_duplicado, t, ao);
                Vec::new()
            }),
        ));
    }

    // Protegidos nunca saem (invariante): filtra antes de emitir eventos e de devolver.
    let home = plat.pasta_usuario();
    let prot = Protegidos::de(&cfg);
    let oculto = |i: &Item| prot.protegido(i) || cfg.ignorado(i, home.as_deref());
    let emitir = |e: Evento| {
        if let Some(tx) = eventos {
            let _ = tx.send(e);
        }
    };

    // Etapas em paralelo; `collect` mantém a ordem, então o resultado é determinístico.
    let por_etapa: Vec<Vec<Item>> = etapas
        .par_iter()
        .map(|(nome, f)| {
            if token.cancelado() {
                return Vec::new();
            }
            emitir(Evento::Progresso {
                etapa: nome,
                itens: None,
            });
            // Itens achados durante a etapa saem na hora (protegidos filtrados antes).
            let achados = Mutex::new(Vec::new());
            let ao_achar = |i: &Item| {
                if !oculto(i) {
                    emitir(Evento::ItemEncontrado(i.clone()));
                    achados.lock().unwrap().push(i.clone());
                }
            };
            let resto = f(token, &ao_achar);
            let mut v = achados.into_inner().unwrap();
            v.sort_by_key(|i| {
                i.secao == crate::model::Secao::Projetos && i.risco != crate::model::Risco::Seguro
            });
            for i in resto {
                if !oculto(&i) {
                    emitir(Evento::ItemEncontrado(i.clone()));
                    v.push(i);
                }
            }
            emitir(Evento::Progresso {
                etapa: nome,
                itens: Some(v.len()),
            });
            v
        })
        .collect();

    let itens: Vec<Item> = por_etapa.into_iter().flatten().collect();
    emitir(Evento::Fim {
        total: itens.len(),
        cancelado: token.cancelado(),
    });
    itens
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::model::{Risco, Secao};
    use crate::platform::SemSuporte;
    use crate::programas::{AppLoja, ProgramaInstalado};
    use std::fs;
    use std::path::{Path, PathBuf};

    /// Perfil falso: aponta `pasta_usuario` para um diretório temporário.
    struct Falsa(PathBuf);

    impl Plataforma for Falsa {
        fn nome(&self) -> &'static str {
            "falsa"
        }
        fn is_admin(&self) -> bool {
            false
        }
        fn nome_maquina(&self) -> String {
            "teste".into()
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
        fn programas_instalados(&self) -> Vec<ProgramaInstalado> {
            Vec::new()
        }
        fn apps_loja(&self) -> Vec<AppLoja> {
            Vec::new()
        }
        fn processos(&self) -> Result<Vec<String>, String> {
            Ok(vec!["firefox-bin".into()])
        }
        fn caches_conhecidos(&self) -> Vec<Item> {
            vec![Item {
                secao: Secao::Caches,
                nome: "cache falso".into(),
                bloqueio: Some(crate::processos::Bloqueio::new(
                    "Firefox",
                    &["firefox", "firefox-bin"],
                )),
                detalhe: String::new(),
                tamanho: Some(1),
                risco: Risco::Seguro,
                nota: String::new(),
                comandos: vec![],
                caminhos: vec![],
                so_conteudo: false,
                acao_admin: None,
                bloqueado: None,
                mantido: None,
                uso_meses: None,
                steam: None,
                launcher: None,
            }]
        }
        fn limpezas_sistema(&self) -> Vec<Item> {
            Vec::new()
        }
        fn cmd_remover(&self, p: &Path) -> String {
            format!("rm {}", p.display())
        }
        fn cmd_limpar_conteudo(&self, p: &Path) -> String {
            format!("clean {}", p.display())
        }
        fn cmd_desinstalar(&self, _: &ProgramaInstalado) -> Vec<String> {
            Vec::new()
        }
        fn docker_df(&self) -> Option<String> {
            None
        }
        fn elevar(&self, _: &str, _: &[&str], _: std::time::Duration) -> Result<(), String> {
            Err("fake".into())
        }
        fn cmd_remover_app_loja(&self, _: &str) -> String {
            String::new()
        }
    }

    fn perfil() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("proj");
        fs::create_dir_all(proj.join("node_modules")).unwrap();
        fs::write(
            proj.join("node_modules/lib.bin"),
            vec![0u8; 11 * 1024 * 1024],
        )
        .unwrap();
        d
    }

    fn opcoes() -> Opcoes {
        Opcoes::default()
    }

    #[test]
    fn varredura_avisa_qual_app_fechar_no_evento() {
        let d = tempfile::tempdir().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let itens = escanear_com(
            &Falsa(d.path().into()),
            &opcoes(),
            Some(&tx),
            &Token::novo(),
        );
        let aviso = Some("Feche Firefox para limpar");
        assert_eq!(
            itens
                .iter()
                .find(|i| i.nome == "cache falso")
                .unwrap()
                .bloqueado
                .as_deref(),
            aviso
        );
        assert!(rx
            .try_iter()
            .any(|e| matches!(e, Evento::ItemEncontrado(i) if i.bloqueado.as_deref() == aviso)));
    }

    #[test]
    fn emite_eventos_e_acha_itens() {
        let d = perfil();
        let (tx, rx) = std::sync::mpsc::channel();
        let itens = escanear_com(
            &Falsa(d.path().into()),
            &opcoes(),
            Some(&tx),
            &Token::novo(),
        );
        drop(tx);
        let evs: Vec<Evento> = rx.iter().collect();

        assert!(itens.iter().any(|i| i.secao == Secao::Projetos));
        assert!(itens.iter().any(|i| i.nome == "cache falso"));
        let achados = evs
            .iter()
            .filter(|e| matches!(e, Evento::ItemEncontrado(_)))
            .count();
        assert_eq!(achados, itens.len());
        let inicios = evs
            .iter()
            .filter(|e| matches!(e, Evento::Progresso { itens: None, .. }))
            .count();
        let fins = evs
            .iter()
            .filter(|e| matches!(e, Evento::Progresso { itens: Some(_), .. }))
            .count();
        assert_eq!((inicios, fins), (8, 8));
        assert!(matches!(
            evs.last(),
            Some(Evento::Fim { cancelado: false, total }) if *total == itens.len()
        ));
    }

    #[test]
    fn projetos_ordenados_por_atividade_e_limiar_configuravel() {
        let d = tempfile::tempdir().unwrap();
        let plat = Falsa(d.path().into());
        for (nome, dias, mb) in [("ativo", 2, 13), ("parado", 125, 11)] {
            let projeto = d.path().join(nome);
            fs::create_dir_all(projeto.join("node_modules")).unwrap();
            fs::File::create(projeto.join("node_modules/lib.bin"))
                .unwrap()
                .set_len(mb * 1024 * 1024)
                .unwrap();
            fs::File::create(projeto.join("fonte.js"))
                .unwrap()
                .set_modified(
                    std::time::SystemTime::now()
                        - std::time::Duration::from_secs(dias * 86400 + 60),
                )
                .unwrap();
        }
        let varrer = || {
            escanear_com(&plat, &opcoes(), None, &Token::novo())
                .into_iter()
                .filter(|i| i.secao == Secao::Projetos)
                .collect::<Vec<_>>()
        };
        let itens = varrer();
        assert_eq!(itens.len(), 2);
        assert!(itens[0].nota.contains("parado há 4 meses"));
        assert_eq!(itens[0].risco, Risco::Seguro);
        assert!(itens[1].nota.contains("mexido há 2 dias"));
        assert_eq!(itens[1].risco, Risco::Revisar);
        assert_eq!(
            crate::relatorio::por_secao(&itens)[&Secao::Projetos][0].nome,
            itens[0].nome
        );

        Config {
            meses_projeto_parado: 5,
            ..Config::default()
        }
        .salvar(&plat)
        .unwrap();
        assert!(varrer().iter().all(|i| i.risco == Risco::Revisar));
    }

    #[test]
    fn artefato_na_raiz_do_perfil_tem_atividade_desconhecida() {
        let d = tempfile::tempdir().unwrap();
        let artefato = d.path().join("node_modules");
        fs::create_dir(&artefato).unwrap();
        fs::File::create(artefato.join("lib.bin"))
            .unwrap()
            .set_len(11 * 1024 * 1024)
            .unwrap();
        fs::write(d.path().join("fonte.js"), "").unwrap();

        let itens = escanear_com(&Falsa(d.path().into()), &opcoes(), None, &Token::novo());
        let projeto = itens.iter().find(|i| i.secao == Secao::Projetos).unwrap();
        assert_eq!(projeto.caminhos, vec![artefato]);
        assert_eq!(projeto.risco, Risco::Revisar);
        assert!(projeto.nota.contains("atividade desconhecida"));
    }

    #[test]
    fn reconhece_os_novos_artefatos_em_perfil_falso() {
        let d = tempfile::tempdir().unwrap();
        for (projeto, marcador, artefatos) in [
            ("dotnet", "App.csproj", &["bin", "obj"][..]),
            ("flutter", "pubspec.yaml", &["build"][..]),
            ("unity", "ProjectSettings", &["Library", "Temp"][..]),
            (
                "unreal",
                "Game.uproject",
                &["Intermediate", "DerivedDataCache"][..],
            ),
        ] {
            let raiz = d.path().join(projeto);
            fs::create_dir(&raiz).unwrap();
            if marcador == "ProjectSettings" {
                fs::create_dir(raiz.join(marcador)).unwrap();
            } else {
                fs::write(raiz.join(marcador), "").unwrap();
            }
            for artefato in artefatos {
                let pasta = raiz.join(artefato);
                fs::create_dir(&pasta).unwrap();
                fs::File::create(pasta.join("gerado.bin"))
                    .unwrap()
                    .set_len(11 * 1024 * 1024)
                    .unwrap();
            }
        }
        let itens = escanear_com(&Falsa(d.path().into()), &opcoes(), None, &Token::novo());
        assert_eq!(
            itens.iter().filter(|i| i.secao == Secao::Projetos).count(),
            7
        );
    }

    #[test]
    fn sem_projetos_pula_etapa() {
        let d = perfil();
        let o = Opcoes {
            sem_projetos: true,
            ..opcoes()
        };
        let itens = escanear_com(&Falsa(d.path().into()), &o, None, &Token::novo());
        assert!(!itens.iter().any(|i| i.secao == Secao::Projetos));
    }

    #[test]
    fn cancelado_nao_varre() {
        let d = perfil();
        let t = Token::novo();
        t.cancelar();
        let (tx, rx) = std::sync::mpsc::channel();
        let itens = escanear_com(&Falsa(d.path().into()), &opcoes(), Some(&tx), &t);
        drop(tx);
        assert!(itens.is_empty());
        assert!(matches!(
            rx.iter().last(),
            Some(Evento::Fim {
                cancelado: true,
                ..
            })
        ));
    }

    #[test]
    fn plataforma_sem_suporte_nao_acha_nada() {
        assert!(escanear_com(&SemSuporte, &opcoes(), None, &Token::novo()).is_empty());
    }

    fn item(secao: Secao, nome: &str) -> Item {
        Item {
            secao,
            nome: nome.into(),
            detalhe: String::new(),
            tamanho: Some(1),
            risco: Risco::Revisar,
            nota: String::new(),
            comandos: vec![],
            caminhos: vec![],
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
    fn protegidos_embutidos_por_categoria() {
        let d = tempfile::tempdir().unwrap();
        let p = Protegidos::carregar(&Falsa(d.path().into()));
        for (s, n) in [
            (Secao::ProgramasGrandes, "NVIDIA Graphics Driver"),
            (Secao::ProgramasGrandes, "Realtek Audio"),
            (Secao::ProgramasGrandes, "Intel(R) Wireless"),
            (
                Secao::ProgramasGrandes,
                "Microsoft Visual C++ 2015 Redistributable",
            ),
            (Secao::ProgramasGrandes, "Microsoft .NET Runtime 8"),
            (Secao::ProgramasGrandes, "Steam"),
            (Secao::AppsStore, "Microsoft.DesktopAppInstaller"),
            (Secao::Bloatware, "NitroSense"),
            (Secao::Bloatware, "PredatorSense"),
        ] {
            assert!(p.protegido(&item(s, n)), "{n} deveria ser protegido");
        }
        assert!(!p.protegido(&item(Secao::Bloatware, "McAfee LiveSafe")));
    }

    #[test]
    fn config_local_estende_e_filtra_no_escanear() {
        let d = perfil();
        let cfg = d.path().join(".limpa-pc");
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("config.json"), r#"{"protegidos":["cache falso"]}"#).unwrap();
        let itens = escanear_com(&Falsa(d.path().into()), &opcoes(), None, &Token::novo());
        assert!(!itens.iter().any(|i| i.nome == "cache falso"));
        assert!(itens.iter().any(|i| i.secao == Secao::Projetos));
    }

    #[test]
    fn varredura_nunca_sugere_caminho_da_denylist() {
        let d = perfil();
        let mb3 = || vec![0u8; 3 * 1024 * 1024];
        fs::write(d.path().join("places.sqlite"), mb3()).unwrap();
        fs::create_dir_all(d.path().join(".ssh")).unwrap();
        fs::write(d.path().join(".ssh/grande.bin"), mb3()).unwrap();
        // pacote npm `cookies` não conta: este projeto continua sugerido
        let ok = d.path().join("web/node_modules");
        fs::create_dir_all(ok.join("cookies")).unwrap();
        fs::write(ok.join("cookies/a.bin"), vec![0u8; 11 * 1024 * 1024]).unwrap();
        // projeto com pasta protegida fora de node_modules: não é sugerido
        let alvo = d.path().join("app/target");
        fs::create_dir_all(alvo.join("IndexedDB")).unwrap();
        fs::write(d.path().join("app/Cargo.toml"), "").unwrap();
        fs::write(alvo.join("a.bin"), vec![0u8; 11 * 1024 * 1024]).unwrap();
        fs::write(d.path().join("ok.bin"), mb3()).unwrap();
        let o = Opcoes {
            min_gigante: 2 * 1024 * 1024,
            ..opcoes()
        };
        let itens = escanear_com(&Falsa(d.path().into()), &o, None, &Token::novo());
        assert!(itens.iter().any(|i| i.nome == "ok.bin"));
        assert!(!itens
            .iter()
            .any(|i| i.nome == "places.sqlite" || i.nome == "grande.bin"));
        assert!(!itens
            .iter()
            .any(|i| Path::new(&i.detalhe).ends_with(Path::new("app").join("target"))));
        assert!(itens
            .iter()
            .any(|i| Path::new(&i.detalhe).ends_with(Path::new("web").join("node_modules"))));
    }

    #[test]
    fn pastas_ignoradas_valem_para_toda_a_varredura() {
        let d = perfil();
        fs::write(d.path().join("outro.bin"), vec![0u8; 3 * 1024 * 1024]).unwrap();
        fs::write(d.path().join("gigante.bin"), vec![0u8; 3 * 1024 * 1024]).unwrap();
        let o = Opcoes {
            min_gigante: 2 * 1024 * 1024,
            ..opcoes()
        };
        let plat = Falsa(d.path().into());
        let tem = |itens: &[Item], s: Secao| itens.iter().any(|i| i.secao == s);
        let antes = escanear_com(&plat, &o, None, &Token::novo());
        assert!(tem(&antes, Secao::Projetos) && tem(&antes, Secao::Gigantes));

        let cfg = d.path().join(".limpa-pc");
        fs::create_dir_all(&cfg).unwrap();
        let json = format!(
            r#"{{"pastas_ignoradas":[{:?},{:?}]}}"#,
            "~/PROJ",
            d.path().join("gigante.bin").to_string_lossy()
        );
        fs::write(cfg.join("config.json"), json).unwrap();
        let depois = escanear_com(&plat, &o, None, &Token::novo());
        assert!(!tem(&depois, Secao::Projetos), "projeto ignorado");
        assert!(!depois.iter().any(|i| i.nome == "gigante.bin"));
        assert!(depois.iter().any(|i| i.nome == "outro.bin"));
        assert!(depois.iter().any(|i| i.nome == "cache falso"));
    }

    #[test]
    fn config_antiga_le_com_defaults_e_salva() {
        let d = tempfile::tempdir().unwrap();
        let plat = Falsa(d.path().into());
        let cfg = d.path().join(".limpa-pc");
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("config.json"), r#"{"protegidos":["x"]}"#).unwrap();
        let mut c = Config::carregar(&plat);
        assert_eq!(
            (c.protegidos.len(), c.tema.as_str(), c.modo_seguro),
            (1, "auto", false)
        );
        c.tema = "escuro".into();
        c.min_gigante = Some(5);
        c.salvar(&plat).unwrap();
        assert_eq!(Config::carregar(&plat), c);
        assert_eq!(c.opcoes().min_gigante, 5);
        assert_eq!(c.meses_projeto_parado, 3);
    }

    #[test]
    fn config_invalida_nao_quebra() {
        let d = perfil();
        let cfg = d.path().join(".limpa-pc");
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("config.json"), "{lixo").unwrap();
        let itens = escanear_com(&Falsa(d.path().into()), &opcoes(), None, &Token::novo());
        assert!(itens.iter().any(|i| i.nome == "cache falso"));
    }
}
