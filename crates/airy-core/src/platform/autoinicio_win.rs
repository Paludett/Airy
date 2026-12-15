//! Leitura real do autoinício no Windows (#83): Run/RunOnce, StartupApproved, pastas Startup,
//! Tarefas Agendadas e assinatura via WinVerifyTrust. Só lê; validado no CI `windows-latest`
//! (compila) e manualmente no Windows (conteúdo real). Os parsers puros ficam em `autoinicio`.

use super::windows::{diretorio_sistema, ps_exe, ps_str};
use crate::autoinicio::{
    executavel_de, parse_schtasks_xml, startup_approved_ativo, EntradaAutoinicio, Procedencia,
};
use std::path::{Path, PathBuf};
use std::time::Duration;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::{RegKey, HKEY};

/// Assinatura embutida válida (WinVerifyTrust, sem UI e sem consulta de revogação na rede).
/// Assinatura só por catálogo não é reconhecida aqui: o arquivo aparece como "não assinado".
fn assinado(exe: &Path) -> Option<bool> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CHOICE_FILE,
        WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    if !exe.is_file() {
        return None;
    }
    let caminho: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    // WINTRUST_ACTION_GENERIC_VERIFY_V2
    let mut acao = GUID {
        data1: 0x00AAC56B,
        data2: 0xCD44,
        data3: 0x11D0,
        data4: [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE],
    };
    let mut arq: WINTRUST_FILE_INFO = unsafe { std::mem::zeroed() };
    arq.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
    arq.pcwszFilePath = caminho.as_ptr();
    let mut dados: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    dados.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    dados.dwUIChoice = WTD_UI_NONE;
    dados.fdwRevocationChecks = WTD_REVOKE_NONE;
    dados.dwUnionChoice = WTD_CHOICE_FILE;
    dados.Anonymous = WINTRUST_DATA_0 { pFile: &mut arq };
    dados.dwStateAction = WTD_STATEACTION_VERIFY;
    // SAFETY: estruturas zeradas e preenchidas acima, vivas até depois do CLOSE.
    let r = unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut acao, &mut dados as *mut _ as _) };
    dados.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut acao, &mut dados as *mut _ as _) };
    Some(r == 0)
}

fn procedencia(exe: &str) -> Procedencia {
    match assinado(Path::new(exe)) {
        Some(true) => Procedencia::Assinado,
        Some(false) => Procedencia::NaoAssinado,
        None => Procedencia::Desconhecida,
    }
}

fn expandir(s: &str) -> String {
    // %VAR% do registro (REG_EXPAND_SZ)
    let mut out = String::new();
    let mut resto = s;
    while let Some(i) = resto.find('%') {
        out.push_str(&resto[..i]);
        let tail = &resto[i + 1..];
        match tail.find('%') {
            Some(j) => {
                match std::env::var(&tail[..j]) {
                    Ok(v) => out.push_str(&v),
                    Err(_) => out.push_str(&resto[i..i + j + 2]),
                }
                resto = &tail[j + 1..];
            }
            None => {
                out.push_str(&resto[i..]);
                resto = "";
            }
        }
    }
    out + resto
}

fn ler_run(raiz: HKEY, rotulo_raiz: &str, sub: &str, aprovado: &str) -> Vec<EntradaAutoinicio> {
    let r = RegKey::predef(raiz);
    let Ok(k) = r.open_subkey_with_flags(sub, KEY_READ) else {
        return Vec::new();
    };
    let aprov = r.open_subkey_with_flags(aprovado, KEY_READ).ok();
    let mut v = Vec::new();
    for (nome, _) in k.enum_values().filter_map(Result::ok) {
        let Ok(cmd) = k.get_value::<String, _>(&nome) else {
            continue;
        };
        let cmd = expandir(&cmd);
        let ativa = aprov
            .as_ref()
            .and_then(|a| a.get_raw_value(&nome).ok())
            .is_none_or(|b| startup_approved_ativo(&b.bytes));
        let exe = executavel_de(&cmd);
        v.push(EntradaAutoinicio {
            procedencia: exe
                .as_deref()
                .map_or(Procedencia::Desconhecida, procedencia),
            origem: format!("{sub} ({rotulo_raiz})"),
            desabilitar: format!(
                "Remove-ItemProperty -LiteralPath {} -Name {}",
                ps_str(&format!(
                    "{}:\\{sub}",
                    if rotulo_raiz == "HKCU" {
                        "HKCU"
                    } else {
                        "HKLM"
                    }
                )),
                ps_str(&nome)
            ),
            nome,
            comando: cmd,
            executavel: exe,
            ativa,
        });
    }
    v
}

fn ler_pasta_startup(dir: &Path, origem: &str) -> Vec<EntradaAutoinicio> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let nome = e.file_name().to_string_lossy().into_owned();
        if !p.is_file() || nome.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        // atalhos (.lnk) exigem COM para resolver o alvo: ficam "não verificado"
        let direto = p.extension().is_some_and(|x| {
            ["exe", "bat", "cmd"]
                .iter()
                .any(|y| x.eq_ignore_ascii_case(y))
        });
        let exe = direto.then(|| p.display().to_string());
        v.push(EntradaAutoinicio {
            procedencia: exe
                .as_deref()
                .map_or(Procedencia::Desconhecida, procedencia),
            origem: origem.into(),
            desabilitar: format!(
                "Move-Item -LiteralPath {} -Destination \"$env:USERPROFILE\\Desktop\"",
                ps_str(&p.display().to_string())
            ),
            comando: p.display().to_string(),
            executavel: exe,
            nome,
            ativa: true,
        });
    }
    v
}

fn ler_tarefas() -> Vec<EntradaAutoinicio> {
    let Some(dir) = diretorio_sistema() else {
        return Vec::new();
    };
    let exe = dir.join("schtasks.exe");
    let Some(xml) = exe.to_str().and_then(|e| {
        super::saida_com_timeout(e, &["/query", "/xml", "ONE"], Duration::from_secs(20))
    }) else {
        return Vec::new();
    };
    parse_schtasks_xml(&xml)
        .into_iter()
        .map(|(nome, cmd)| {
            let cmd = expandir(&cmd);
            let exe = executavel_de(&cmd);
            EntradaAutoinicio {
                procedencia: exe
                    .as_deref()
                    .map_or(Procedencia::Desconhecida, procedencia),
                origem: "Tarefa Agendada".into(),
                desabilitar: if nome.contains('"') || nome.chars().any(char::is_control) {
                    "# Desabilite esta tarefa no Agendador de Tarefas.".into()
                } else {
                    format!(
                        "& {} /change /tn {} /disable",
                        ps_exe("schtasks.exe"),
                        ps_str(&format!("\\{nome}"))
                    )
                },
                nome,
                comando: cmd,
                executavel: exe,
                ativa: true,
            }
        })
        .collect()
}

pub fn ler() -> Vec<EntradaAutoinicio> {
    const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    const RUN_ONCE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce";
    const RUN_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    const APROV: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const APROV_32: &str =
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";
    let mut v = Vec::new();
    for (raiz, r) in [(HKEY_CURRENT_USER, "HKCU"), (HKEY_LOCAL_MACHINE, "HKLM")] {
        v.extend(ler_run(raiz, r, RUN, APROV));
        v.extend(ler_run(raiz, r, RUN_ONCE, APROV));
    }
    v.extend(ler_run(HKEY_LOCAL_MACHINE, "HKLM", RUN_32, APROV_32));
    for (var, origem) in [
        ("APPDATA", "pasta Startup do usuário"),
        ("ProgramData", "pasta Startup de todos os usuários"),
    ] {
        if let Some(b) = std::env::var_os(var) {
            let d = PathBuf::from(b).join(r"Microsoft\Windows\Start Menu\Programs\StartUp");
            v.extend(ler_pasta_startup(&d, origem));
        }
    }
    v.extend(ler_tarefas());
    v
}
