//! Verificação opcional de um arquivo de autoinício com o antivírus do sistema (#84).
//! Só leitura: Defender sempre com `-DisableRemediation`, ClamAV sem `--remove`/`--move`.
//! O app nunca apaga nem põe em quarentena; só repassa o que o scanner relatou.
//! Aqui ficam o modelo, os parsers puros e a execução cancelável; achar o scanner em cada
//! sistema vive em `platform/`.

use crate::autoinicio::{itens, revisar, EntradaAutoinicio};
use crate::planejar::chave;
use crate::scan::Token;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Defender,
    ClamAv,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanner {
    pub tipo: Tipo,
    pub exe: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Veredito {
    Limpo,
    /// O scanner relatou algo (nome da assinatura, se deu para ler).
    Relatou(Option<String>),
    Erro(String),
}

pub const LIMITE: Duration = Duration::from_secs(120);

impl Scanner {
    pub fn nome(&self) -> &'static str {
        match self.tipo {
            Tipo::Defender => "Defender",
            Tipo::ClamAv => "ClamAV",
        }
    }

    fn args(&self, arquivo: &str) -> Vec<String> {
        match self.tipo {
            Tipo::Defender => [
                "-Scan",
                "-ScanType",
                "3",
                "-File",
                arquivo,
                "-DisableRemediation",
            ]
            .map(String::from)
            .to_vec(),
            Tipo::ClamAv => vec!["--no-summary".into(), arquivo.into()],
        }
    }

    /// Verifica UM arquivo, com timeout, cancelável pelo `token`.
    pub fn verificar(&self, arquivo: &Path, limite: Duration, token: &Token) -> Veredito {
        let Some(a) = arquivo.to_str() else {
            return Veredito::Erro("caminho inválido".into());
        };
        let args = self.args(a);
        match executar(&self.exe, &args, limite, token) {
            Ok((codigo, saida)) => self.interpretar(codigo, &saida),
            Err(e) => Veredito::Erro(e),
        }
    }

    pub fn interpretar(&self, codigo: Option<i32>, saida: &str) -> Veredito {
        match self.tipo {
            Tipo::Defender => parse_defender(codigo, saida),
            Tipo::ClamAv => parse_clam(codigo, saida),
        }
    }
}

/// MpCmdRun: o código de saída vale em qualquer idioma (0 = sem ameaças, 2 = ameaças).
/// O nome vem da linha "Threat"/"Ameaça" (best effort; saída localizada sem ela fica sem nome).
pub fn parse_defender(codigo: Option<i32>, saida: &str) -> Veredito {
    match codigo {
        Some(0) => Veredito::Limpo,
        Some(2) => Veredito::Relatou(saida.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            let k = k.trim().to_lowercase();
            (k == "threat" || k == "ameaça" || k == "amenaza" || k == "menace")
                .then(|| v.trim().to_string())
                .filter(|v| !v.is_empty())
        })),
        c => Veredito::Erro(format!("o Defender terminou com o código {c:?}")),
    }
}

/// clamscan/clamdscan: 0 = `<arq>: OK`, 1 = `<arq>: <Assinatura> FOUND`, 2 = erro.
pub fn parse_clam(codigo: Option<i32>, saida: &str) -> Veredito {
    match codigo {
        Some(0) => Veredito::Limpo,
        Some(1) => Veredito::Relatou(saida.lines().find_map(|l| {
            let (_, sig) = l.trim_end().strip_suffix(" FOUND")?.rsplit_once(": ")?;
            Some(sig.to_string())
        })),
        c => Veredito::Erro(format!("o ClamAV terminou com o código {c:?}")),
    }
}

/// Texto neutro para a interface.
pub fn texto(nome: &str, v: &Veredito) -> String {
    match v {
        Veredito::Limpo => format!("O {nome} relatou: nenhuma ameaça encontrada neste arquivo."),
        Veredito::Relatou(Some(s)) => format!(
            "O {nome} relatou: {s}. O app não remove nada; decida você o que fazer com o item."
        ),
        Veredito::Relatou(None) => format!(
            "O {nome} relatou uma ameaça neste arquivo. O app não remove nada; decida você o que fazer com o item."
        ),
        Veredito::Erro(e) => format!("Não foi possível verificar com o {nome}: {e}."),
    }
}

/// Roda o scanner (stdout capturado) até terminar, estourar o tempo ou o token cancelar;
/// nos dois últimos casos o processo é morto.
pub fn executar(
    exe: &Path,
    args: &[String],
    limite: Duration,
    token: &Token,
) -> Result<(Option<i32>, String), String> {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: sem janela de console
    }
    let mut filho = cmd
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("não consegui iniciar o scanner: {e}"))?;
    let mut out = filho.stdout.take().ok_or("sem saída do scanner")?;
    let leitor = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = out.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    });
    let fim = Instant::now() + limite;
    loop {
        match filho.try_wait() {
            Ok(Some(st)) => return Ok((st.code(), leitor.join().unwrap_or_default())),
            Ok(None) if token.cancelado() => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err("verificação cancelada".into());
            }
            Ok(None) if Instant::now() >= fim => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err(format!("tempo esgotado ({}s)", limite.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Revalida no backend: `id` precisa ser de um item "Revisar" do autoinício atual e o
/// executável dele, um caminho absoluto de arquivo existente. A interface nunca manda caminho.
pub fn arquivo_do_item(entradas: &[EntradaAutoinicio], id: &str) -> Result<PathBuf, String> {
    let e = entradas
        .iter()
        .find(|e| {
            revisar(e)
                && itens(std::slice::from_ref(e))
                    .first()
                    .is_some_and(|i| chave(i) == id)
        })
        .ok_or("item não encontrado entre os itens a revisar do autoinício")?;
    let p = PathBuf::from(e.executavel.as_deref().ok_or("item sem executável")?);
    if p.is_absolute() && p.is_file() {
        Ok(p)
    } else {
        Err("o executável do item não é um arquivo existente".into())
    }
}

/// Ordena nomes de pasta de versão ("4.18.2311.7-0"): a maior vence.
pub fn chave_versao(nome: &str) -> Vec<u64> {
    nome.split(['.', '-'])
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[cfg(unix)]
    use crate::autoinicio::Procedencia;

    const DEF: Scanner = Scanner {
        tipo: Tipo::Defender,
        exe: PathBuf::new(),
    };

    #[test]
    fn defender_limpo_en_e_localizado() {
        let en = "Scan starting...\nScan finished.\nScanning C:\\x.exe found no threats.\n";
        let pt = "Verificação concluída.\nA verificação de C:\\x.exe não encontrou ameaças.\n";
        assert_eq!(parse_defender(Some(0), en), Veredito::Limpo);
        assert_eq!(parse_defender(Some(0), pt), Veredito::Limpo);
    }

    #[test]
    fn defender_ameaca_com_e_sem_nome() {
        let en = "Scan finished.\n----- Threat information -----\nThreat                  : Trojan:Win32/Foo.A\nResources: 1 total\n";
        assert_eq!(
            parse_defender(Some(2), en),
            Veredito::Relatou(Some("Trojan:Win32/Foo.A".into()))
        );
        let pt = "Verificação concluída.\nAmeaça                  : Trojan:Win32/Foo.A\n";
        assert_eq!(
            parse_defender(Some(2), pt),
            Veredito::Relatou(Some("Trojan:Win32/Foo.A".into()))
        );
        assert_eq!(
            parse_defender(Some(2), "saída em outro idioma"),
            Veredito::Relatou(None)
        );
    }

    #[test]
    fn defender_outro_codigo_e_erro() {
        assert!(matches!(parse_defender(Some(1), ""), Veredito::Erro(_)));
        assert!(matches!(parse_defender(None, ""), Veredito::Erro(_)));
    }

    #[test]
    fn clam_ok_found_e_erro() {
        assert_eq!(parse_clam(Some(0), "/tmp/a: OK\n"), Veredito::Limpo);
        assert_eq!(
            parse_clam(Some(1), "/tmp/a b: c: Win.Test.EICAR_HDB-1 FOUND\n"),
            Veredito::Relatou(Some("Win.Test.EICAR_HDB-1".into()))
        );
        assert_eq!(parse_clam(Some(1), "lixo"), Veredito::Relatou(None));
        assert!(matches!(
            parse_clam(Some(2), "ERROR: Can't open file\n"),
            Veredito::Erro(_)
        ));
    }

    #[test]
    fn texto_neutro() {
        let t = texto("ClamAV", &Veredito::Relatou(Some("X".into())));
        assert!(t.starts_with("O ClamAV relatou: X"));
        assert!(!t.to_lowercase().contains("vírus"));
        assert!(DEF.nome() == "Defender");
    }

    #[test]
    fn argumentos_so_leitura() {
        let a = DEF.args("C:\\x.exe");
        assert!(a.contains(&"-DisableRemediation".to_string()));
        let c = Scanner {
            tipo: Tipo::ClamAv,
            exe: PathBuf::new(),
        }
        .args("/x");
        assert!(!c.iter().any(|s| s.contains("remove") || s.contains("move")));
    }

    #[test]
    fn versao_mais_nova() {
        let mut v = ["4.18.2311.7-0", "4.18.24090.11-0", "4.9.1-0"];
        v.sort_by_key(|n| chave_versao(n));
        assert_eq!(v.last(), Some(&"4.18.24090.11-0"));
    }

    #[cfg(unix)]
    fn entrada(exe: &str) -> EntradaAutoinicio {
        EntradaAutoinicio {
            nome: "x".into(),
            origem: "autostart".into(),
            comando: exe.into(),
            executavel: Some(exe.into()),
            ativa: true,
            procedencia: Procedencia::SemPacote,
            desabilitar: String::new(),
        }
    }

    #[cfg(unix)]
    #[test]
    fn revalida_item_e_arquivo() {
        let d = std::env::temp_dir().join(format!("limpa-av-{}", std::process::id()));
        let tmp = d.join("tmp");
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("a.bin");
        std::fs::write(&exe, b"x").unwrap();
        let e = entrada(exe.to_str().unwrap());
        let id = chave(&itens(std::slice::from_ref(&e))[0]);
        assert_eq!(arquivo_do_item(std::slice::from_ref(&e), &id).unwrap(), exe);
        assert!(arquivo_do_item(std::slice::from_ref(&e), "outro").is_err());
        // não é "Revisar" (assinado/de pacote): recusa
        let mut ok = e.clone();
        ok.procedencia = Procedencia::DePacote;
        assert!(arquivo_do_item(&[ok], &id).is_err());
        // arquivo sumiu
        std::fs::remove_file(&exe).unwrap();
        assert!(arquivo_do_item(&[e], &id).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn executar_timeout_e_cancelamento() {
        let sh = Path::new("/bin/sh");
        let args = ["-c".to_string(), "sleep 5".to_string()];
        let r = executar(sh, &args, Duration::from_millis(200), &Token::novo());
        assert!(r.unwrap_err().contains("tempo esgotado"));
        let t = Token::novo();
        t.cancelar();
        assert!(executar(sh, &args, Duration::from_secs(5), &t)
            .unwrap_err()
            .contains("cancelada"));
        let args = ["-c".to_string(), "echo oi; exit 1".to_string()];
        let (c, s) = executar(sh, &args, Duration::from_secs(5), &Token::novo()).unwrap();
        assert_eq!((c, s.trim()), (Some(1), "oi"));
    }
}
