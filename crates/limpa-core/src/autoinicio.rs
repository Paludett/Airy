//! Inventário de autoinício (#83): só leitura e informativo. O app NÃO é antivírus: nada é
//! removido nem executado além da leitura; o comando para desabilitar vai só (comentado)
//! no script. Rótulos neutros ("não assinado", "não reconhecido"), nunca "vírus"/"malware".
//! Aqui ficam o modelo, os parsers puros (texto → dados) e a regra do rótulo "Revise";
//! a leitura real de cada sistema vive em `platform/`.

use crate::model::{Item, Risco, Secao};
use crate::util::truncar;
use std::collections::HashMap;

/// Procedência do executável.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Procedencia {
    /// Windows/macOS: assinatura válida.
    Assinado,
    /// Windows/macOS: sem assinatura válida.
    NaoAssinado,
    /// Linux: o arquivo pertence a um pacote instalado.
    DePacote,
    /// Linux: nenhum pacote reivindica o arquivo.
    SemPacote,
    /// Não deu para verificar (arquivo sumiu, ferramenta ausente, timeout).
    Desconhecida,
}

impl Procedencia {
    pub fn rotulo(self) -> &'static str {
        match self {
            Procedencia::Assinado => "assinado",
            Procedencia::NaoAssinado => "não assinado",
            Procedencia::DePacote => "de pacote instalado",
            Procedencia::SemPacote => "não reconhecido (sem pacote)",
            Procedencia::Desconhecida => "não verificado",
        }
    }

    fn sem_garantia(self) -> bool {
        matches!(self, Procedencia::NaoAssinado | Procedencia::SemPacote)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntradaAutoinicio {
    pub nome: String,
    /// Onde foi encontrada (ex.: "autostart do usuário", "Run (HKCU)").
    pub origem: String,
    /// Linha de comando como registrada.
    pub comando: String,
    /// Executável extraído do comando (para verificar procedência).
    pub executavel: Option<String>,
    /// `false` quando o próprio sistema a mantém desativada.
    pub ativa: bool,
    pub procedencia: Procedencia,
    /// Comando que desabilitaria a entrada. Só vai (comentado) no script.
    pub desabilitar: String,
}

/// Pasta temporária ou AppData: componente de caminho, sem diferenciar maiúsculas nem `/`/`\`.
pub fn em_pasta_temporaria(exe: &str) -> bool {
    let baixo = exe.to_lowercase().replace('\\', "/");
    baixo.starts_with("/dev/shm/")
        || baixo
            .split('/')
            .any(|c| matches!(c, "tmp" | "temp" | "appdata"))
}

/// Regra do rótulo "Revise": pasta temporária/AppData E sem assinatura/pacote E iniciando
/// com o sistema. Qualquer outra combinação é só informativa.
pub fn revisar(e: &EntradaAutoinicio) -> bool {
    e.ativa
        && e.procedencia.sem_garantia()
        && e.executavel.as_deref().is_some_and(em_pasta_temporaria)
}

/// Itens da seção: Revisar (regra acima) ou Info. Sem caminhos: nada é apagável.
pub fn itens(entradas: &[EntradaAutoinicio]) -> Vec<Item> {
    entradas
        .iter()
        .map(|e| {
            let rev = revisar(e);
            let mut nota = format!("Procedência: {}.", e.procedencia.rotulo());
            if !e.ativa {
                nota.push_str(" Desativada no sistema.");
            }
            if rev {
                nota.push_str(
                    " Roda de pasta temporária/AppData sem assinatura nem pacote: revise se você reconhece.",
                );
            }
            Item {
                secao: Secao::Autoinicio,
                nome: e.nome.clone(),
                detalhe: truncar(&format!("{} · {}", e.origem, e.comando), 160),
                tamanho: None,
                risco: if rev { Risco::Revisar } else { Risco::Info },
                nota,
                bloqueado: None,
                bloqueio: None,
                comandos: vec![e.desabilitar.clone()],
                caminhos: Vec::new(),
                so_conteudo: false,
                acao_admin: None,
                mantido: None,
                uso_meses: None,
                steam: None,
                launcher: None,
            }
        })
        .collect()
}

/// Primeiro programa de uma linha de comando (aspas respeitadas; `%f`/`%U` etc. ignorados).
pub fn executavel_de(comando: &str) -> Option<String> {
    let c = comando.trim();
    let exe = if let Some(resto) = c.strip_prefix('"') {
        resto.split('"').next()?.to_string()
    } else {
        // Windows sem aspas pode ter espaços ("C:\Program Files\x.exe /s"): corta em .exe.
        let baixo = c.to_lowercase();
        match baixo.find(".exe") {
            Some(i) => c[..i + 4].to_string(),
            None => c.split_whitespace().next()?.to_string(),
        }
    };
    (!exe.is_empty()).then_some(exe)
}

/// Entrada `.desktop` do autostart: (nome, Exec, ativa). `None` se não for uma aplicação.
pub fn parse_desktop(texto: &str) -> Option<(String, String, bool)> {
    let (mut dentro, mut nome, mut exec, mut ativa) = (false, None, None, true);
    for l in texto.lines().map(str::trim) {
        if l.starts_with('[') {
            dentro = l == "[Desktop Entry]";
        } else if dentro {
            let Some((k, v)) = l.split_once('=') else {
                continue;
            };
            match k.trim() {
                "Name" => nome = nome.or(Some(v.trim().to_string())),
                "Exec" => exec = exec.or(Some(v.trim().to_string())),
                "Hidden" if v.trim() == "true" => ativa = false,
                "X-GNOME-Autostart-enabled" if v.trim() == "false" => ativa = false,
                _ => {}
            }
        }
    }
    let exec = exec?;
    Some((nome.unwrap_or_else(|| exec.clone()), exec, ativa))
}

/// Remove os códigos de campo do `Exec` (`%f`, `%U`...) e devolve o executável.
pub fn exec_desktop(exec: &str) -> Option<String> {
    let limpo: Vec<&str> = exec
        .split_whitespace()
        .filter(|t| !(t.len() == 2 && t.starts_with('%')))
        .collect();
    executavel_de(&limpo.join(" "))
}

/// `systemctl --user list-unit-files --state=enabled`: nomes das unidades habilitadas.
pub fn parse_systemctl(saida: &str) -> Vec<String> {
    saida
        .lines()
        .filter_map(|l| {
            let mut c = l.split_whitespace();
            let (u, estado) = (c.next()?, c.next()?);
            (estado == "enabled" && u.contains('.') && !u.ends_with("@.service")).then(|| u.into())
        })
        .collect()
}

/// `ExecStart=` de `systemctl --user show -p ExecStart --value`/unit file: caminho do programa.
pub fn parse_execstart(texto: &str) -> Option<String> {
    let l = texto
        .lines()
        .find_map(|l| l.trim().strip_prefix("ExecStart="))?;
    // formato do `show`: "{ path=/usr/bin/x ; argv[]=... }"
    if let Some(i) = l.find("path=") {
        return l[i + 5..].split([' ', ';']).next().map(str::to_string);
    }
    executavel_de(l.trim_start_matches(['-', '@', ':', '+', '!']))
}

fn campos_csv(l: &str) -> Vec<String> {
    let (mut v, mut atual, mut aspas) = (Vec::new(), String::new(), false);
    let mut it = l.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if aspas && it.peek() == Some(&'"') => {
                atual.push('"');
                it.next();
            }
            '"' => aspas = !aspas,
            ',' if !aspas => v.push(std::mem::take(&mut atual)),
            _ => atual.push(c),
        }
    }
    v.push(atual);
    v
}

/// `schtasks /query /fo csv /v`: tarefas ativas que iniciam no logon/boot, fora da pasta
/// `\Microsoft\` do próprio Windows. Devolve (nome da tarefa, comando).
pub fn parse_schtasks(csv: &str) -> Vec<(String, String)> {
    let mut linhas = csv.lines().filter(|l| !l.trim().is_empty());
    let Some(cab) = linhas.next().map(campos_csv) else {
        return Vec::new();
    };
    let col = |nome: &str, padrao: usize| {
        cab.iter()
            .position(|c| c.eq_ignore_ascii_case(nome))
            .unwrap_or(padrao)
    };
    let (i_nome, i_cmd) = (col("TaskName", 1), col("Task To Run", 8));
    let (i_estado, i_tipo) = (col("Scheduled Task State", 11), col("Schedule Type", 18));
    let mut v = Vec::new();
    for l in linhas {
        let c = campos_csv(l);
        let (Some(nome), Some(cmd)) = (c.get(i_nome), c.get(i_cmd)) else {
            continue;
        };
        if c.get(i_nome) == cab.get(i_nome) {
            continue; // cabeçalho repetido entre pastas
        }
        let tipo = c.get(i_tipo).map(|s| s.to_lowercase()).unwrap_or_default();
        let desativada = c
            .get(i_estado)
            .is_some_and(|s| s.eq_ignore_ascii_case("disabled"));
        let no_boot =
            tipo.contains("logon") || tipo.contains("start up") || tipo.contains("startup");
        if desativada
            || !no_boot
            || cmd.trim().is_empty()
            || nome.to_lowercase().starts_with("\\microsoft\\")
        {
            continue;
        }
        v.push((
            nome.trim_start_matches('\\').to_string(),
            cmd.trim().to_string(),
        ));
    }
    v
}

/// `Explorer\StartupApproved\Run`: primeiro byte par (02/06) = ativo; ímpar (03/07) = desativado.
pub fn startup_approved_ativo(dados: &[u8]) -> bool {
    dados.first().is_none_or(|b| b % 2 == 0)
}

fn desfazer_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Plist XML de LaunchAgent/Daemon: chaves de primeiro nível com valor texto, booleano
/// (`"true"`/`"false"`) ou o primeiro item de um array (ex.: `ProgramArguments`).
/// Plist binário não é XML: vira vazio.
pub fn parse_plist(xml: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    let mut resto = xml;
    while let Some(i) = resto.find("<key>") {
        resto = &resto[i + 5..];
        let Some(f) = resto.find("</key>") else { break };
        let chave = desfazer_xml(&resto[..f]);
        resto = resto[f + 6..].trim_start();
        let valor = if let Some(r) = resto.strip_prefix("<string>") {
            r.split("</string>").next().map(desfazer_xml)
        } else if resto.starts_with("<true/>") {
            Some("true".into())
        } else if resto.starts_with("<false/>") {
            Some("false".into())
        } else if let Some(r) = resto.strip_prefix("<array>") {
            r.split("</array>")
                .next()
                .and_then(|a| a.split_once("<string>"))
                .and_then(|(_, s)| s.split("</string>").next().map(desfazer_xml))
        } else {
            None
        };
        if let Some(v) = valor {
            m.entry(chave).or_insert(v);
        }
    }
    m
}

#[cfg(test)]
mod testes {
    use super::*;

    fn entrada(exe: &str, p: Procedencia, ativa: bool) -> EntradaAutoinicio {
        EntradaAutoinicio {
            nome: "x".into(),
            origem: "teste".into(),
            comando: exe.into(),
            executavel: Some(exe.into()),
            ativa,
            procedencia: p,
            desabilitar: "desabilitar x".into(),
        }
    }

    #[test]
    fn revise_exige_as_tres_condicoes() {
        let tmp = "/tmp/x/agente";
        assert!(revisar(&entrada(tmp, Procedencia::SemPacote, true)));
        assert!(revisar(&entrada(
            r"C:\Users\a\AppData\Local\Temp\x.exe",
            Procedencia::NaoAssinado,
            true
        )));
        // falta uma condição de cada vez
        assert!(!revisar(&entrada(tmp, Procedencia::DePacote, true)));
        assert!(!revisar(&entrada(tmp, Procedencia::Assinado, true)));
        assert!(!revisar(&entrada(tmp, Procedencia::Desconhecida, true)));
        assert!(!revisar(&entrada(tmp, Procedencia::SemPacote, false)));
        assert!(!revisar(&entrada(
            "/usr/bin/x",
            Procedencia::SemPacote,
            true
        )));
        // "tmp" tem de ser componente, não substring
        assert!(!revisar(&entrada(
            "/opt/tmpfiles/x",
            Procedencia::SemPacote,
            true
        )));
    }

    #[test]
    fn itens_sem_caminhos_e_rotulos_neutros() {
        let v = itens(&[
            entrada("/tmp/a", Procedencia::SemPacote, true),
            entrada("/usr/bin/b", Procedencia::DePacote, true),
        ]);
        assert_eq!(v[0].risco, Risco::Revisar);
        assert_eq!(v[1].risco, Risco::Info);
        for i in &v {
            assert!(i.caminhos.is_empty());
            assert_eq!(i.comandos, ["desabilitar x"]);
            let t = format!("{} {}", i.nota, i.detalhe).to_lowercase();
            assert!(!t.contains("vírus") && !t.contains("virus") && !t.contains("malware"));
        }
    }

    #[test]
    fn desktop_entry() {
        let t = "[Desktop Entry]\nName=Dropbox\nExec=/usr/bin/dropbox start %U\nX-GNOME-Autostart-enabled=false\n[Desktop Action x]\nExec=/bin/outro\n";
        let (n, e, ativa) = parse_desktop(t).unwrap();
        assert_eq!((n.as_str(), ativa), ("Dropbox", false));
        assert_eq!(exec_desktop(&e).as_deref(), Some("/usr/bin/dropbox"));
        assert!(parse_desktop("[Desktop Entry]\nName=Sem exec\n").is_none());
        assert!(parse_desktop("[Desktop Entry]\nExec=a\nHidden=true\n").is_some_and(|d| !d.2));
    }

    #[test]
    fn systemctl_lista() {
        let s = "UNIT FILE   STATE   PRESET\npipewire.service enabled enabled\nfoo@.service enabled enabled\nbar.timer disabled enabled\ndbus.socket enabled enabled\n\n3 unit files listed.\n";
        assert_eq!(parse_systemctl(s), ["pipewire.service", "dbus.socket"]);
        assert_eq!(
            parse_execstart("ExecStart={ path=/usr/bin/pipewire ; argv[]=/usr/bin/pipewire ; }")
                .as_deref(),
            Some("/usr/bin/pipewire")
        );
        assert_eq!(
            parse_execstart("ExecStart=-/usr/bin/x -a").as_deref(),
            Some("/usr/bin/x")
        );
    }

    #[test]
    fn schtasks_csv() {
        let csv = "\"HostName\",\"TaskName\",\"Next Run Time\",\"Status\",\"Logon Mode\",\"Last Run Time\",\"Last Result\",\"Author\",\"Task To Run\",\"Start In\",\"Comment\",\"Scheduled Task State\",\"Idle Time\",\"Power Management\",\"Run As User\",\"Delete Task If Not Rescheduled\",\"Stop Task If Runs X Hours and X Mins\",\"Schedule\",\"Schedule Type\"\n\
\"PC\",\"\\Atualizador\",\"N/A\",\"Ready\",\"x\",\"x\",\"0\",\"a\",\"\"C:\\Users\\a\\AppData\\Local\\Temp\\up.exe\" /s\",\"N/A\",\"N/A\",\"Enabled\",\"x\",\"x\",\"a\",\"x\",\"x\",\"x\",\"At logon time\"\n\
\"PC\",\"\\Microsoft\\Windows\\X\",\"N/A\",\"Ready\",\"x\",\"x\",\"0\",\"a\",\"c.exe\",\"N/A\",\"N/A\",\"Enabled\",\"x\",\"x\",\"a\",\"x\",\"x\",\"x\",\"At logon time\"\n\
\"PC\",\"\\Desligada\",\"N/A\",\"Ready\",\"x\",\"x\",\"0\",\"a\",\"d.exe\",\"N/A\",\"N/A\",\"Disabled\",\"x\",\"x\",\"a\",\"x\",\"x\",\"x\",\"At logon time\"\n\
\"PC\",\"\\Diaria\",\"N/A\",\"Ready\",\"x\",\"x\",\"0\",\"a\",\"e.exe\",\"N/A\",\"N/A\",\"Enabled\",\"x\",\"x\",\"a\",\"x\",\"x\",\"x\",\"Daily\"\n";
        // aspas internas escapadas como "" no CSV real
        let csv = csv
            .replace("\"\"C:", "\"\"\"C:")
            .replace(".exe\" /s\"", ".exe\"\" /s\"");
        let v = parse_schtasks(&csv);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, "Atualizador");
        assert!(v[0].1.contains("up.exe"));
    }

    #[test]
    fn run_e_startup_approved() {
        assert_eq!(
            executavel_de(r#""C:\Program Files\A\a.exe" --x"#).as_deref(),
            Some(r"C:\Program Files\A\a.exe")
        );
        assert_eq!(
            executavel_de(r"C:\Program Files\A\a.exe /s").as_deref(),
            Some(r"C:\Program Files\A\a.exe")
        );
        assert!(startup_approved_ativo(&[0x02, 0, 0]));
        assert!(!startup_approved_ativo(&[0x03, 0, 0]));
    }

    #[test]
    fn plist_launch_agent() {
        let x = r#"<?xml version="1.0"?><plist version="1.0"><dict>
<key>Label</key><string>com.x.agent</string>
<key>ProgramArguments</key><array><string>/Applications/X &amp; Y.app/run</string><string>-a</string></array>
<key>RunAtLoad</key><true/>
<key>EnvironmentVariables</key><dict><key>Label</key><string>nao</string></dict>
</dict></plist>"#;
        let m = parse_plist(x);
        assert_eq!(m["Label"], "com.x.agent");
        assert_eq!(m["ProgramArguments"], "/Applications/X & Y.app/run");
        assert_eq!(m["RunAtLoad"], "true");
        assert!(parse_plist("bplist00\u{1}").is_empty());
    }
}
