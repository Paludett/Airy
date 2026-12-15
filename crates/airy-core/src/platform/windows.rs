//! Plataforma Windows: registro (winreg), Get-AppxPackage, DISM, hiberfil, `net session`
//! e os comandos PowerShell do script de limpeza. É o ÚNICO lugar com código de Windows.

use super::Plataforma;
use crate::admin::AcaoAdmin;
use crate::espaco::add;
use crate::model::{Item, Risco, Secao};
use crate::programas::{AppLoja, ProgramaInstalado, UsoPrograma};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub struct Windows;

/// Pastas que a varredura de projetos não atravessa (caches já cobertos em outro lugar,
/// pastas de sistema e ferramentas).
const PROTEGIDAS: &[&str] = &[
    "appdata",
    "go",
    "scoop",
    "miniconda3",
    "anaconda3",
    "$recycle.bin",
];

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

/// Literal PowerShell em uma linha, inclusive quando a origem contém quebras.
pub(super) fn ps_str(s: &str) -> String {
    let mut literal = String::from("'");
    let mut composto = false;
    for c in s.chars() {
        match c {
            '\'' | '\u{2018}'..='\u{201b}' => {
                literal.push(c);
                literal.push(c);
            }
            '\n' | '\r' | '\0' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                use std::fmt::Write;
                write!(literal, "'+[char]{}+'", u32::from(c)).unwrap();
                composto = true;
            }
            _ => literal.push(c),
        }
    }
    literal.push('\'');
    if composto {
        format!("({literal})")
    } else {
        literal
    }
}

/// Conteúdo de um literal PowerShell com aspas duplas.
pub(super) fn ps_escapar_duplas(s: &str) -> String {
    let mut escapado = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '`' | '$' | '"' | '\u{201c}'..='\u{201e}') {
            escapado.push('`');
        }
        escapado.push(c);
    }
    escapado
}

/// Caminho absoluto calculado na máquina que executa o script.
pub(super) fn ps_exe(nome: &str) -> String {
    format!(
        "(Join-Path -Path ([Environment]::SystemDirectory) -ChildPath {})",
        ps_str(nome)
    )
}

#[cfg(windows)]
pub(super) fn diretorio_sistema() -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

    let mut buf = [0; 260];
    // SAFETY: o buffer comporta o número de unidades UTF-16 passado à API.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len())
        .then(|| PathBuf::from(OsString::from_wide(&buf[..n])))
        .filter(|p| p.is_absolute())
}

#[cfg(not(windows))]
fn diretorio_sistema() -> Option<PathBuf> {
    None
}

fn powershell_exe() -> Option<PathBuf> {
    let dir = diretorio_sistema()?.join(r"WindowsPowerShell\v1.0");
    super::resolver_em(&[&dir], "powershell.exe").ok()
}

fn ps_path(p: &Path) -> String {
    ps_str(&p.display().to_string())
}

/// ROT13 (nomes dos valores do UserAssist).
#[cfg_attr(not(windows), allow(dead_code))]
fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' => (((c as u8 - b'a') + 13) % 26 + b'a') as char,
            'A'..='Z' => (((c as u8 - b'A') + 13) % 26 + b'A') as char,
            _ => c,
        })
        .collect()
}

/// Uma entrada do UserAssist (valor binário v5, 72 bytes): FILETIME da última execução
/// em 60..68. Zero ou formato inesperado = sem dado.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_userassist(nome_rot13: &str, dados: &[u8]) -> Option<UsoPrograma> {
    const EPOCA: u64 = 11_644_473_600; // 1601 -> 1970, em segundos
    let ft = u64::from_le_bytes(dados.get(60..68)?.try_into().ok()?);
    let secs = (ft / 10_000_000).checked_sub(EPOCA).filter(|s| *s > 0)?;
    Some(UsoPrograma {
        caminho: rot13(nome_rot13).to_lowercase(),
        quando: secs,
        exato: false,
    })
}

/// CRC-64 do shell para AppIDs de Jump List: polinômio 0x92C64265D32139A4 (refletido),
/// init todo em 1, xorout 0. Confirmado contra os AppIDs públicos do
/// Notepad (Hexacorn, 2013).
#[cfg_attr(not(windows), allow(dead_code))]
fn crc64_appid(dados: &[u8]) -> u64 {
    const POLI: u64 = 0x92C6_4265_D321_39A4; // forma refletida (algoritmo LSB-first)
    let mut crc = u64::MAX;
    for &b in dados {
        crc ^= b as u64;
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ POLI
            } else {
                crc >> 1
            };
        }
    }
    crc
}

/// AppID (16 hex maiúsculos) de um executável: prefixo de pasta conhecida trocado pelo
/// KNOWNFOLDERID, tudo em maiúsculas, UTF-16LE. `pastas` = (pasta, GUID), maior prefixo primeiro.
#[cfg_attr(not(windows), allow(dead_code))]
fn app_id(exe: &str, pastas: &[(String, &str)]) -> String {
    let norm = pastas
        .iter()
        .find_map(|(pasta, guid)| {
            let (e, p) = (exe.to_lowercase(), pasta.to_lowercase());
            let resto = e.strip_prefix(&p)?;
            (resto.is_empty() || resto.starts_with('\\')).then(|| format!("{guid}{resto}"))
        })
        .unwrap_or_else(|| exe.to_string());
    let bytes: Vec<u8> = norm
        .to_uppercase()
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    format!("{:016X}", crc64_appid(&bytes))
}

/// Último uso pela Jump List: mtime de `<dir>/<AppID>.automaticDestinations-ms` de cada
/// executável candidato. Pasta ausente/ilegível ou arquivo sem mtime = nada (sem erro).
#[cfg_attr(not(windows), allow(dead_code))]
fn usos_jumplist(exes: &[String], dir: &Path, pastas: &[(String, &str)]) -> Vec<UsoPrograma> {
    exes.iter()
        .filter_map(|exe| {
            let arq = dir.join(format!("{}.automaticDestinations-ms", app_id(exe, pastas)));
            let quando = fs::metadata(arq)
                .ok()?
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            Some(UsoPrograma {
                caminho: exe.to_lowercase(),
                quando,
                exato: false,
            })
        })
        .collect()
}

/// Lê HKCU\...\Explorer\UserAssist\*\Count (sem admin).
#[cfg(windows)]
fn listar_usos() -> Vec<UsoPrograma> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;
    let base = r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist";
    let Ok(raiz) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(base, KEY_READ) else {
        return Vec::new();
    };
    let mut usos = Vec::new();
    for guid in raiz.enum_keys().filter_map(Result::ok) {
        let Ok(count) = raiz.open_subkey_with_flags(format!(r"{guid}\Count"), KEY_READ) else {
            continue;
        };
        for (nome, v) in count.enum_values().filter_map(Result::ok) {
            usos.extend(parse_userassist(&nome, &v.bytes));
        }
    }
    // Jump Lists somam como segunda fonte; `meses_sem_uso` já usa o mais recente.
    let mut exes: Vec<String> = usos.iter().map(|u| u.caminho.clone()).collect();
    exes.extend(exes_instalados());
    let pastas = pastas_conhecidas();
    if let Some(dir) =
        env_dir("APPDATA").map(|a| a.join(r"Microsoft\Windows\Recent\AutomaticDestinations"))
    {
        usos.extend(usos_jumplist(&exes, &dir, &pastas));
    }
    usos
}

/// Pastas do sistema e seus KNOWNFOLDERID (maior prefixo primeiro).
#[cfg(windows)]
fn pastas_conhecidas() -> Vec<(String, &'static str)> {
    let sr = env_dir("SystemRoot").unwrap_or_default();
    let mut v: Vec<(String, &str)> = vec![
        (
            sr.join("SysWOW64"),
            "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}",
        ),
        (
            sr.join("System32"),
            "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
        ),
        (sr.clone(), "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
    ]
    .into_iter()
    .map(|(p, g)| (p.display().to_string(), g))
    .collect();
    for (var, guid) in [
        (
            "ProgramFiles(x86)",
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
        ),
        ("ProgramFiles", "{6D809377-6AF0-444B-8957-A3773F02200E}"),
        ("LOCALAPPDATA", "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}"),
        ("APPDATA", "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}"),
        ("ProgramData", "{62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}"),
    ] {
        if let Some(d) = env_dir(var) {
            v.push((d.display().to_string(), guid));
        }
    }
    v.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    v
}

/// `.exe` na raiz do `InstallLocation` de cada programa instalado (candidatos à Jump List).
#[cfg(windows)]
fn exes_instalados() -> Vec<String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let sub = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    let sub32 = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut exes = Vec::new();
    for (raiz, caminho) in [
        (RegKey::predef(HKEY_LOCAL_MACHINE), sub),
        (RegKey::predef(HKEY_LOCAL_MACHINE), sub32),
        (RegKey::predef(HKEY_CURRENT_USER), sub),
    ] {
        let Ok(un) = raiz.open_subkey_with_flags(caminho, KEY_READ) else {
            continue;
        };
        for k in un.enum_keys().filter_map(Result::ok) {
            let Ok(k) = un.open_subkey_with_flags(&k, KEY_READ) else {
                continue;
            };
            let local: String = k.get_value("InstallLocation").unwrap_or_default();
            let Ok(rd) = fs::read_dir(local.trim().trim_matches('"')) else {
                continue;
            };
            exes.extend(
                rd.filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
                    .map(|p| p.display().to_string()),
            );
        }
    }
    exes
}

#[cfg(not(windows))]
fn listar_usos() -> Vec<UsoPrograma> {
    Vec::new()
}

/// Apaga o CONTEÚDO de uma pasta, mantendo a pasta.
fn cmd_limpar_conteudo(p: &Path) -> String {
    format!(
        "Get-ChildItem -LiteralPath {} -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue",
        ps_path(p)
    )
}

/// Apaga a pasta/arquivo inteiro.
fn cmd_remover(p: &Path) -> String {
    format!("Remove-Item -LiteralPath {} -Recurse -Force", ps_path(p))
}

/// Lê as três chaves de "Desinstalar programas" do registro.
#[cfg(windows)]
fn listar_win32() -> Vec<ProgramaInstalado> {
    use crate::util::tamanho;
    use std::collections::HashSet;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    const CAMINHO: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    const CAMINHO_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    let fontes = [
        (RegKey::predef(HKEY_LOCAL_MACHINE), CAMINHO),
        (RegKey::predef(HKEY_LOCAL_MACHINE), CAMINHO_32),
        (RegKey::predef(HKEY_CURRENT_USER), CAMINHO),
    ];

    let mut vistos = HashSet::new();
    let mut saida = Vec::new();

    for (raiz, caminho) in fontes.iter() {
        let Ok(uninstall) = raiz.open_subkey_with_flags(caminho, KEY_READ) else {
            continue;
        };
        for nome_chave in uninstall.enum_keys().filter_map(Result::ok) {
            let Ok(k) = uninstall.open_subkey_with_flags(&nome_chave, KEY_READ) else {
                continue;
            };
            let nome: String = match k.get_value::<String, _>("DisplayName") {
                Ok(n) if !n.trim().is_empty() => n.trim().to_string(),
                _ => continue,
            };
            // Componentes de sistema, atualizações e sub-itens não aparecem nem no Painel de Controle.
            if k.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 {
                continue;
            }
            if k.get_value::<String, _>("ParentKeyName").is_ok() {
                continue;
            }
            let release: String = k.get_value("ReleaseType").unwrap_or_default();
            if release.contains("Update") || release.contains("Hotfix") {
                continue;
            }
            if !vistos.insert(nome.to_lowercase()) {
                continue;
            }

            let fabricante: String = k.get_value("Publisher").unwrap_or_default();
            let local: String = k.get_value("InstallLocation").unwrap_or_default();
            // EstimatedSize vem em KB. Se não existir, mede a pasta de instalação.
            let tamanho_prog = match k.get_value::<u32, _>("EstimatedSize") {
                Ok(kb) if kb > 0 => Some(kb as u64 * 1024),
                _ => {
                    let local = local.trim().trim_matches('"');
                    if !local.is_empty() && Path::new(local).is_dir() {
                        Some(tamanho(Path::new(local)))
                    } else {
                        None
                    }
                }
            };

            saida.push(ProgramaInstalado {
                nome,
                fabricante: fabricante.trim().to_string(),
                tamanho: tamanho_prog,
                uninstall: k
                    .get_value::<String, _>("UninstallString")
                    .unwrap_or_default(),
                quiet_uninstall: k
                    .get_value::<String, _>("QuietUninstallString")
                    .unwrap_or_default(),
            });
        }
    }
    saida
}

#[cfg(not(windows))]
fn listar_win32() -> Vec<ProgramaInstalado> {
    Vec::new()
}

/// `(DistributionName, BasePath)` de `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss\*`.
#[cfg(windows)]
fn ler_lxss() -> Vec<(String, String)> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;
    let Ok(lxss) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Lxss", KEY_READ)
    else {
        return Vec::new();
    };
    lxss.enum_keys()
        .filter_map(Result::ok)
        .filter_map(|k| {
            let k = lxss.open_subkey_with_flags(k, KEY_READ).ok()?;
            Some((
                k.get_value("DistributionName").ok()?,
                k.get_value("BasePath").ok()?,
            ))
        })
        .collect()
}

#[cfg(not(windows))]
fn ler_lxss() -> Vec<(String, String)> {
    Vec::new()
}

/// Tamanho do arquivo e se é esparso (FILE_ATTRIBUTE_SPARSE_FILE); `None` se não existe.
fn medir_vhdx(p: &Path) -> Option<(u64, bool)> {
    let m = fs::metadata(p).ok().filter(|m| m.is_file())?;
    #[cfg(windows)]
    let esparso = std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x200 != 0;
    #[cfg(not(windows))]
    let esparso = false;
    Some((m.len(), esparso))
}

fn listar_vhdx() -> Vec<super::vhdx::DiscoVhdx> {
    use super::vhdx::{parse_lxss, DiscoVhdx};
    let mut v: Vec<DiscoVhdx> = parse_lxss(&ler_lxss())
        .into_iter()
        .filter_map(|(distro, arq)| {
            let arquivo = PathBuf::from(arq);
            let (tamanho, esparso) = medir_vhdx(&arquivo)?;
            Some(DiscoVhdx {
                distro: Some(distro),
                arquivo,
                tamanho,
                esparso,
            })
        })
        .collect();
    if let Some(local) = env_dir("LOCALAPPDATA") {
        // Docker Desktop atual; versões antigas usavam wsl\data\ext4.vhdx
        for rel in [
            r"Docker\wsl\disk\docker_data.vhdx",
            r"Docker\wsl\data\ext4.vhdx",
        ] {
            let arquivo = local.join(rel);
            if let Some((tamanho, esparso)) = medir_vhdx(&arquivo) {
                v.push(DiscoVhdx {
                    distro: None,
                    arquivo,
                    tamanho,
                    esparso,
                });
                break;
            }
        }
    }
    v
}

/// Só MSI gera um comando de remoção. Os demais recebem orientações comentadas.
fn comando_desinstalar(p: &ProgramaInstalado) -> Vec<String> {
    let linhas = [p.quiet_uninstall.trim(), p.uninstall.trim()];
    if let Some(guid) = linhas.into_iter().find_map(product_code_msi) {
        return vec![format!(
            "Start-Process -FilePath {} -ArgumentList '/x {guid} /qb' -Wait",
            ps_exe("msiexec.exe")
        )];
    }

    let mut comandos = vec!["# Use Configurações > Aplicativos para desinstalar.".into()];
    if let Some(base) = linhas.into_iter().find(|s| !s.is_empty()) {
        comandos.push(format!("# Registro (informativo): {}", ps_str(base)));
    }
    let nome = p.nome.trim();
    if !nome.is_empty() {
        comandos.push(format!("# winget uninstall --name {}", ps_str(nome)));
    }
    comandos
}

fn product_code_msi(s: &str) -> Option<&str> {
    let (exe, args) = if let Some(aspado) = s.strip_prefix('"') {
        let (exe, resto) = aspado.split_once('"')?;
        if !resto.starts_with(char::is_whitespace) {
            return None;
        }
        (exe, resto)
    } else {
        s.split_once(char::is_whitespace)?
    };
    let nome = exe.rsplit(['\\', '/']).next()?;
    if !nome.eq_ignore_ascii_case("msiexec.exe") && !nome.eq_ignore_ascii_case("msiexec") {
        return None;
    }

    let args = args.trim_start();
    let (opcao, resto) = args.split_at_checked(2)?;
    if !opcao.eq_ignore_ascii_case("/i") && !opcao.eq_ignore_ascii_case("/x") {
        return None;
    }
    let resto = resto.trim_start();
    let (guid, sufixo) = resto.split_at_checked(38)?;
    if !sufixo.is_empty() && !sufixo.starts_with(char::is_whitespace) {
        return None;
    }
    guid.bytes()
        .enumerate()
        .all(|(i, c)| match i {
            0 => c == b'{',
            37 => c == b'}',
            9 | 14 | 19 | 24 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
        .then_some(guid)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AppxRaw {
    name: String,
    install_location: Option<String>,
    is_framework: Option<bool>,
    non_removable: Option<bool>,
    signature_kind: Option<String>,
}

const PS_APPX: &str = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; \
Get-AppxPackage | Select-Object Name,InstallLocation,IsFramework,NonRemovable,\
@{n='SignatureKind';e={\"$($_.SignatureKind)\"}} | ConvertTo-Json -Compress";

fn listar_appx() -> Vec<AppLoja> {
    let Some(exe) = powershell_exe() else {
        return Vec::new();
    };
    let Ok(out) = Command::new(exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", PS_APPX])
        .output()
    else {
        return Vec::new();
    };
    let texto = String::from_utf8_lossy(&out.stdout);
    let texto = texto.trim().trim_start_matches('\u{feff}');
    if texto.is_empty() {
        return Vec::new();
    }
    // ConvertTo-Json devolve objeto (não lista) quando só existe 1 item.
    serde_json::from_str::<Vec<AppxRaw>>(texto)
        .or_else(|_| serde_json::from_str::<AppxRaw>(texto).map(|a| vec![a]))
        .unwrap_or_default()
        .into_iter()
        .map(|a| AppLoja {
            nome: a.name,
            local: a.install_location.unwrap_or_default(),
            removivel: !(a.is_framework.unwrap_or(false)
                || a.non_removable.unwrap_or(false)
                || a.signature_kind.as_deref() == Some("System")),
        })
        .collect()
}

/// Pasta da Steam: lê do registro e cai pro caminho padrão.
fn pasta_steam() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
            if let Ok(p) = k.get_value::<String, _>("SteamPath") {
                let p = std::path::PathBuf::from(p.replace('/', "\\"));
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }
    env_dir("ProgramFiles(x86)")
        .map(|p| p.join("Steam"))
        .filter(|p| p.is_dir())
}

/// Pastas de jogos do GOG Galaxy (`path` de cada jogo no registro). `None` se ilegível.
#[cfg(windows)]
fn gog_registrados() -> Option<Vec<PathBuf>> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let k = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\WOW6432Node\GOG.com\Games", KEY_READ)
        .ok()?;
    Some(
        k.enum_keys()
            .flatten()
            .filter_map(|id| k.open_subkey(id).ok()?.get_value::<String, _>("path").ok())
            .map(PathBuf::from)
            .collect(),
    )
}
#[cfg(not(windows))]
fn gog_registrados() -> Option<Vec<PathBuf>> {
    None
}

/// (manifestos Epic, pasta de jogos Epic, pasta de jogos GOG) nos locais padrão.
fn pastas_launchers() -> (PathBuf, PathBuf, PathBuf) {
    let pf = env_dir("ProgramFiles").unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let pf86 =
        env_dir("ProgramFiles(x86)").unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let pd = env_dir("ProgramData").unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    (
        pd.join(r"Epic\EpicGamesLauncher\Data\Manifests"),
        pf.join("Epic Games"),
        pf86.join(r"GOG Galaxy\Games"),
    )
}

struct Ctx {
    local: Option<PathBuf>,   // %LOCALAPPDATA%
    roaming: Option<PathBuf>, // %APPDATA%
    perfil: Option<PathBuf>,  // %USERPROFILE%
    windir: PathBuf,
    sysdrive: PathBuf,
}

impl Ctx {
    fn novo() -> Self {
        let sysdrive = env_dir("SystemDrive").unwrap_or_else(|| PathBuf::from("C:"));
        Ctx {
            local: env_dir("LOCALAPPDATA"),
            roaming: env_dir("APPDATA"),
            perfil: env_dir("USERPROFILE"),
            windir: env_dir("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows")),
            sysdrive: PathBuf::from(format!("{}\\", sysdrive.display())),
        }
    }
    fn local(&self, rel: &str) -> Option<PathBuf> {
        self.local.as_ref().map(|p| p.join(rel))
    }
    fn roaming(&self, rel: &str) -> Option<PathBuf> {
        self.roaming.as_ref().map(|p| p.join(rel))
    }
    fn perfil(&self, rel: &str) -> Option<PathBuf> {
        self.perfil.as_ref().map(|p| p.join(rel))
    }
}

/// Caches dos navegadores baseados em Chromium (todas as perfis).
fn caches_chromium(user_data: Option<PathBuf>) -> Vec<Option<PathBuf>> {
    let mut v = Vec::new();
    let Some(base) = user_data else { return v };
    for sub in ["ShaderCache", "GrShaderCache"] {
        v.push(Some(base.join(sub)));
    }
    if let Ok(rd) = fs::read_dir(&base) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                for sub in [
                    "Cache",
                    "Code Cache",
                    "GPUCache",
                    r"Service Worker\CacheStorage",
                ] {
                    v.push(Some(p.join(sub)));
                }
            }
        }
    }
    v
}

fn caches_firefox(ctx: &Ctx) -> Vec<Option<PathBuf>> {
    let mut v = Vec::new();
    if let Some(perfis) = ctx.local(r"Mozilla\Firefox\Profiles") {
        if let Ok(rd) = fs::read_dir(perfis) {
            for e in rd.flatten() {
                v.push(Some(e.path().join("cache2")));
            }
        }
    }
    v
}

/// `base/parte1/parte2...` com separador do sistema (nunca embute `\\` na string).
fn sub(base: Option<PathBuf>, partes: &[&str]) -> Option<PathBuf> {
    base.map(|b| partes.iter().fold(b, |acc, p| acc.join(p)))
}

/// Teams, Slack, Adobe, Telegram, WhatsApp e shaders AMD/Intel.
/// Nunca entram em `caminhos`: Local Storage, IndexedDB e `tdata` (sessão/login).
fn caches_apps_terceiros(ctx: &Ctx, it: &mut Vec<Item>) {
    let c = Secao::Caches;
    let b = crate::processos::Bloqueio::new;
    let chromium = |base: Option<PathBuf>, extra: &[&str]| -> Vec<Option<PathBuf>> {
        let mut v: Vec<Option<PathBuf>> = ["Cache", "Code Cache", "GPUCache"]
            .iter()
            .map(|d| sub(base.clone(), &[d]))
            .collect();
        v.push(sub(base.clone(), &["Service Worker", "CacheStorage"]));
        v.extend(extra.iter().map(|d| sub(base.clone(), &[d])));
        v
    };
    let teams_novo = sub(
        ctx.local.clone(),
        &[
            "Packages",
            "MSTeams_8wekyb3d8bbwe",
            "LocalCache",
            "Microsoft",
            "MSTeams",
        ],
    );
    if let Some(i) = add(
        &Windows,
        it,
        c,
        "Cache do Teams (novo)",
        vec![teams_novo],
        Risco::Seguro,
        "Feche o Teams (inclusive na bandeja) antes de limpar.",
        None,
    ) {
        i.bloqueio = Some(b("Teams", &["ms-teams", "msteams"]));
    }
    if let Some(i) = add(
        &Windows,
        it,
        c,
        "Cache do Teams (clássico)",
        chromium(sub(ctx.roaming.clone(), &["Microsoft", "Teams"]), &[]),
        Risco::Seguro,
        "Feche o Teams (inclusive na bandeja) antes de limpar.",
        None,
    ) {
        i.bloqueio = Some(b("Teams", &["teams"]));
    }
    if let Some(i) = add(
        &Windows,
        it,
        c,
        "Cache do Slack",
        chromium(sub(ctx.roaming.clone(), &["Slack"]), &[]),
        Risco::Seguro,
        "Feche o Slack (inclusive na bandeja) antes de limpar.",
        None,
    ) {
        i.bloqueio = Some(b("Slack", &["slack"]));
    }
    if let Some(i) = add(
        &Windows,
        it,
        c,
        "Adobe Media Cache",
        vec![
            sub(
                ctx.roaming.clone(),
                &["Adobe", "Common", "Media Cache Files"],
            ),
            sub(ctx.roaming.clone(), &["Adobe", "Common", "Media Cache"]),
        ],
        Risco::Seguro,
        "Recriado pelo Premiere/After Effects. Feche os apps Adobe antes de limpar.",
        None,
    ) {
        i.bloqueio = Some(b(
            "Adobe",
            &[
                "premiere pro",
                "adobe premiere pro",
                "afterfx",
                "media encoder",
                "adobe media encoder",
            ],
        ));
    }
    // Só informar: sem `caminhos`, a limpeza nunca executa nada.
    if let Some(i) = add(
        &Windows,
        it,
        c,
        "Telegram: mídia em cache",
        vec![sub(ctx.roaming.clone(), &["Telegram Desktop", "tdata", "user_data"])],
        Risco::Info,
        "Limpe pelo próprio Telegram (Configurações > Avançado > Gerenciar armazenamento). Não apague a pasta tdata: ela guarda sua sessão.",
        Some(Vec::new()),
    ) {
        i.caminhos.clear();
        i.so_conteudo = false;
    }
    if let Some(i) = add(
        &Windows,
        it,
        c,
        "WhatsApp: mídia das conversas",
        vec![sub(
            ctx.local.clone(),
            &["Packages", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm", "LocalState"],
        )],
        Risco::Info,
        "Aqui ficam as fotos, vídeos e arquivos das suas conversas. Só informativo: gerencie pelo próprio WhatsApp.",
        Some(Vec::new()),
    ) {
        i.caminhos.clear();
        i.so_conteudo = false;
    }
    let shader_nota = "Apagar força recompilar shaders: jogos vão engasgar nas primeiras partidas. Só limpe se estiver enorme ou com bug gráfico.";
    add(
        &Windows,
        it,
        c,
        "Shader cache AMD",
        ["DxCache", "DxcCache", "VkCache", "GLCache"]
            .iter()
            .map(|d| sub(ctx.local.clone(), &["AMD", d]))
            .collect(),
        Risco::Revisar,
        shader_nota,
        None,
    );
    add(
        &Windows,
        it,
        c,
        "Shader cache Intel",
        vec![sub(ctx.local.clone(), &["Intel", "ShaderCache"])],
        Risco::Revisar,
        shader_nota,
        None,
    );
}

fn varrer_caches(steam: Option<PathBuf>) -> Vec<Item> {
    let ctx = Ctx::novo();
    let mut it = Vec::new();
    let c = Secao::Caches;

    // --- Windows ---
    add(
        &Windows,
        &mut it,
        c,
        "Temporários do usuário (%TEMP%)",
        vec![env_dir("TEMP")],
        Risco::Seguro,
        "Arquivos em uso são pulados automaticamente.",
        None,
    );
    add(
        &Windows,
        &mut it,
        c,
        "Temporários do Windows",
        vec![Some(ctx.windir.join("Temp"))],
        Risco::Seguro,
        "Precisa de admin.",
        None,
    );
    let sd = ctx.windir.join(r"SoftwareDistribution\Download");
    add(
        &Windows,
        &mut it,
        c,
        "Downloads do Windows Update",
        vec![Some(sd.clone())],
        Risco::Seguro,
        "Atualizações já instaladas. O serviço é parado e religado.",
        Some(vec![
            "Stop-Service wuauserv -Force".into(),
            cmd_limpar_conteudo(&sd),
            "Start-Service wuauserv".into(),
        ]),
    );
    add(&Windows, &mut it, c, "Cache de Otimização de Entrega",
        vec![Some(ctx.windir.join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache"))],
        Risco::Seguro, "Cache de update compartilhado entre PCs.",
        Some(vec!["Delete-DeliveryOptimizationCache -Force".into()]));
    add(
        &Windows,
        &mut it,
        c,
        "Despejos de travamento e relatórios de erro",
        vec![
            ctx.local("CrashDumps"),
            Some(ctx.windir.join("Minidump")),
            Some(ctx.windir.join("LiveKernelReports")),
            Some(PathBuf::from(
                r"C:\ProgramData\Microsoft\Windows\WER\ReportArchive",
            )),
            Some(PathBuf::from(
                r"C:\ProgramData\Microsoft\Windows\WER\ReportQueue",
            )),
        ],
        Risco::Seguro,
        "Só servem pra depurar travamentos antigos.",
        None,
    );
    let memdmp = ctx.windir.join("MEMORY.DMP");
    add(
        &Windows,
        &mut it,
        c,
        "MEMORY.DMP (dump de tela azul)",
        vec![Some(memdmp.clone())],
        Risco::Seguro,
        "Dump completo da última tela azul.",
        Some(vec![cmd_remover(&memdmp)]),
    );
    let lixeira = ctx.sysdrive.join("$Recycle.Bin");
    add(
        &Windows,
        &mut it,
        c,
        "Lixeira",
        vec![Some(lixeira)],
        Risco::Revisar,
        "Confira se não tem nada que você queira recuperar.",
        Some(vec!["Clear-RecycleBin -Force".into()]),
    );
    crate::espaco::so_comando(&mut it, "Lixeira");
    add(
        &Windows,
        &mut it,
        c,
        "Cache de miniaturas e ícones",
        vec![ctx.local(r"Microsoft\Windows\Explorer")],
        Risco::Seguro,
        "Recriado sozinho. Arquivos em uso são pulados.",
        None,
    );

    // --- Shader caches: apagar causa stutter até recompilar ---
    let shader_nota = "Apagar força recompilar shaders: CS2 e outros jogos vão engasgar nas primeiras partidas. Só limpe se estiver enorme ou com bug gráfico.";
    add(
        &Windows,
        &mut it,
        c,
        "Shader cache NVIDIA/DirectX",
        vec![
            ctx.local(r"NVIDIA\DXCache"),
            ctx.local(r"NVIDIA\GLCache"),
            ctx.local("D3DSCache"),
            ctx.perfil(r"AppData\LocalLow\NVIDIA\PerDriverVersion\DXCache"),
        ],
        Risco::Cuidado,
        shader_nota,
        None,
    );

    // --- Steam ---
    if let Some(s) = &steam {
        let bloqueio = crate::processos::Bloqueio::new("Steam", &["steam", "steamwebhelper"]);
        if let Some(item) = add(
            &Windows,
            &mut it,
            c,
            "Steam: cache web, logs e dumps",
            vec![
                Some(s.join(r"appcache\httpcache")),
                Some(s.join("logs")),
                Some(s.join("dumps")),
            ],
            Risco::Seguro,
            "Feche o Steam antes de limpar.",
            None,
        ) {
            item.bloqueio = Some(bloqueio);
        }
        if let Some(item) = add(
            &Windows,
            &mut it,
            c,
            "Steam: shader cache dos jogos",
            vec![Some(s.join(r"steamapps\shadercache"))],
            Risco::Cuidado,
            shader_nota,
            None,
        ) {
            item.bloqueio = Some(bloqueio);
        }
        if let Some(item) = add(
            &Windows,
            &mut it,
            c,
            "Steam: downloads incompletos",
            vec![Some(s.join(r"steamapps\downloading"))],
            Risco::Revisar,
            "Downloads pausados/cancelados. Se tem algo baixando, espere terminar.",
            None,
        ) {
            item.bloqueio = Some(bloqueio);
        }
        it.extend(crate::steam::itens(&Windows, s));
    }

    // --- Epic e GOG: jogos desinstalados ---
    let (manifestos, epic, gog) = pastas_launchers();
    it.extend(crate::launchers::itens_epic(&Windows, &manifestos, &epic));
    it.extend(crate::launchers::itens_gog(
        &Windows,
        gog_registrados(),
        &gog,
    ));

    // --- Backups de iPhone/iPad ---
    {
        let ctx = Ctx::novo();
        let pastas: Vec<PathBuf> = [
            ctx.roaming(r"Apple Computer\MobileSync\Backup"),
            ctx.perfil(r"Apple\MobileSync\Backup"),
        ]
        .into_iter()
        .flatten()
        .collect();
        it.extend(crate::backups_ios::itens_backups(&Windows, &pastas));
    }

    // --- Navegadores e apps ---
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do Chrome",
        caches_chromium(ctx.local(r"Google\Chrome\User Data")),
        Risco::Seguro,
        "Feche o Chrome antes de limpar.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new("Chrome", &["chrome"]));
    }
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do Edge",
        caches_chromium(ctx.local(r"Microsoft\Edge\User Data")),
        Risco::Seguro,
        "Feche o Edge antes de limpar.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new("Edge", &["msedge"]));
    }
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do Brave",
        caches_chromium(ctx.local(r"BraveSoftware\Brave-Browser\User Data")),
        Risco::Seguro,
        "Feche o Brave antes de limpar.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new("Brave", &["brave"]));
    }
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do Opera GX",
        vec![
            ctx.roaming(r"Opera Software\Opera GX Stable\Cache"),
            ctx.local(r"Opera Software\Opera GX Stable\Cache"),
        ],
        Risco::Seguro,
        "Feche o Opera GX antes de limpar.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new(
            "Opera GX",
            &["opera", "opera_gx"],
        ));
    }
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do Firefox",
        caches_firefox(&ctx),
        Risco::Seguro,
        "Feche o Firefox antes de limpar.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new("Firefox", &["firefox"]));
    }
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do Discord",
        vec![
            ctx.roaming(r"discord\Cache"),
            ctx.roaming(r"discord\Code Cache"),
            ctx.roaming(r"discord\GPUCache"),
        ],
        Risco::Seguro,
        "Feche o Discord (inclusive na bandeja) antes de limpar.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new("Discord", &["discord"]));
    }
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do Spotify",
        vec![ctx.local(r"Spotify\Data")],
        Risco::Seguro,
        "Músicas em cache são baixadas de novo.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new("Spotify", &["spotify"]));
    }
    if let Some(item) = add(
        &Windows,
        &mut it,
        c,
        "Cache do VS Code",
        vec![
            ctx.roaming(r"Code\Cache"),
            ctx.roaming(r"Code\CachedData"),
            ctx.roaming(r"Code\CachedExtensionVSIXs"),
        ],
        Risco::Seguro,
        "Feche o VS Code antes de limpar.",
        None,
    ) {
        item.bloqueio = Some(crate::processos::Bloqueio::new("VS Code", &["code"]));
    }

    caches_apps_terceiros(&ctx, &mut it);

    // --- Caches de desenvolvimento ---
    let d = "Baixa de novo quando um projeto precisar.";
    add(
        &Windows,
        &mut it,
        c,
        "Cache do npm",
        vec![ctx.local("npm-cache")],
        Risco::Seguro,
        d,
        Some(vec!["npm cache clean --force".into()]),
    );
    add(
        &Windows,
        &mut it,
        c,
        "Cache do Yarn",
        vec![ctx.local(r"Yarn\Cache")],
        Risco::Seguro,
        d,
        Some(vec!["yarn cache clean".into()]),
    );
    add(
        &Windows,
        &mut it,
        c,
        "Store do pnpm",
        vec![ctx.local(r"pnpm\store")],
        Risco::Seguro,
        "O comando `pnpm store prune` remove só os pacotes que nenhum projeto usa; apagar a pasta quebraria os node_modules (hardlinks).",
        Some(vec!["pnpm store prune".into()]),
    );
    crate::espaco::so_comando(&mut it, "Store do pnpm");
    crate::espaco::add_so_comando(
        &Windows,
        &mut it,
        c,
        "Cache do uv",
        vec![ctx.local(r"uv\cache")],
        "Remove só o que não é mais usado; o uv baixa de novo quando precisar.",
        "uv cache prune",
    );
    crate::espaco::add_so_comando(
        &Windows,
        &mut it,
        c,
        "Pacotes do conda",
        vec![
            ctx.perfil("miniconda3\\pkgs"),
            ctx.perfil("anaconda3\\pkgs"),
            ctx.perfil("miniforge3\\pkgs"),
            ctx.perfil("mambaforge\\pkgs"),
        ],
        "Remove pacotes e tarballs não usados; nunca use `-f`.",
        "conda clean --all",
    );
    crate::espaco::add_so_comando(
        &Windows,
        &mut it,
        c,
        "Cache do bun",
        vec![ctx.perfil(r".bun\install\cache")],
        "O bun baixa de novo quando precisar.",
        "bun pm cache rm",
    );
    crate::espaco::add_so_comando(
        &Windows,
        &mut it,
        c,
        "Cache do poetry",
        vec![ctx.local(r"pypoetry\Cache")],
        "O poetry baixa de novo quando precisar; veja outros caches com `poetry cache list`.",
        "poetry cache clear --all pypi",
    );
    add(
        &Windows,
        &mut it,
        c,
        "Cache do pip",
        vec![ctx.local(r"pip\Cache")],
        Risco::Seguro,
        d,
        Some(vec!["pip cache purge".into()]),
    );
    add(
        &Windows,
        &mut it,
        c,
        "Cache do Cargo (registry)",
        vec![
            ctx.perfil(r".cargo\registry\cache"),
            ctx.perfil(r".cargo\registry\src"),
            ctx.perfil(r".cargo\git\checkouts"),
        ],
        Risco::Seguro,
        d,
        None,
    );
    add(
        &Windows,
        &mut it,
        c,
        "Cache de build do Go",
        vec![ctx.local("go-build")],
        Risco::Seguro,
        d,
        Some(vec!["go clean -cache".into()]),
    );
    add(
        &Windows,
        &mut it,
        c,
        "Módulos do Go",
        vec![ctx.perfil(r"go\pkg\mod")],
        Risco::Revisar,
        d,
        Some(vec!["go clean -modcache".into()]),
    );
    crate::espaco::so_comando(&mut it, "Módulos do Go");
    add(
        &Windows,
        &mut it,
        c,
        "Cache do Gradle",
        vec![ctx.perfil(r".gradle\caches")],
        Risco::Revisar,
        "Próximo build Java/Android vai demorar mais.",
        None,
    );
    add(
        &Windows,
        &mut it,
        c,
        "Repositório local do Maven",
        vec![ctx.perfil(r".m2\repository")],
        Risco::Revisar,
        "Próximo build Maven baixa tudo de novo.",
        None,
    );
    add(
        &Windows,
        &mut it,
        c,
        "Pacotes NuGet",
        vec![ctx.perfil(r".nuget\packages")],
        Risco::Revisar,
        d,
        Some(vec!["dotnet nuget locals all --clear".into()]),
    );
    add(
        &Windows,
        &mut it,
        c,
        "Cache do pub (Flutter/Dart)",
        vec![ctx.local(r"Pub\Cache")],
        Risco::Revisar,
        d,
        Some(vec!["flutter pub cache clean".into()]),
    );
    add(
        &Windows,
        &mut it,
        c,
        "Dados do Docker Desktop",
        vec![ctx.local(r"Docker\wsl")],
        Risco::Info,
        "Imagens e volumes. Limpe pelo Docker, nunca apagando a pasta.",
        Some(vec!["docker system prune -a".into()]),
    );

    it
}

fn varrer_sistema() -> Vec<Item> {
    let ctx = Ctx::novo();
    let mut it = Vec::new();
    let s = Secao::Sistema;

    add(
        &Windows,
        &mut it,
        s,
        "Windows.old (instalação anterior)",
        vec![Some(ctx.sysdrive.join("Windows.old"))],
        Risco::Seguro,
        "Você perde a opção de voltar pra versão anterior do Windows. Use a Limpeza de Disco.",
        Some(vec![format!(
            "& {} /d C:   # marque \"Instalações anteriores do Windows\"",
            ps_exe("cleanmgr.exe")
        )]),
    );
    let n = it.len();
    add(
        &Windows,
        &mut it,
        s,
        "hiberfil.sys (hibernação)",
        vec![Some(ctx.sysdrive.join("hiberfil.sys"))],
        Risco::Revisar,
        "Desativa hibernar e a Inicialização Rápida. No notebook, decida se usa.",
        Some(vec![format!("& {} -h off", ps_exe("powercfg.exe"))]),
    );
    if let Some(i) = it.get_mut(n) {
        i.acao_admin = Some(AcaoAdmin::DesativarHibernacao);
    }

    it.push(Item {
        secao: s,
        nome: "Limpeza do WinSxS (componentes antigos)".into(),
        detalhe: ctx.windir.join("WinSxS").display().to_string(),
        tamanho: None,
        risco: Risco::Seguro,
        nota: "Nunca apague a pasta WinSxS na mão. O DISM remove só versões substituídas.".into(),
        comandos: vec![format!(
            "& {} /Online /Cleanup-Image /StartComponentCleanup",
            ps_exe("Dism.exe")
        )],
        caminhos: Vec::new(),
        so_conteudo: false,
        acao_admin: Some(AcaoAdmin::DismCleanup),
        bloqueado: None,
        mantido: None,
        uso_meses: None,
        steam: None,
        launcher: None,
        bloqueio: None,
    });
    it.push(Item {
        secao: s,
        nome: "WinSxS agressivo (/ResetBase)".into(),
        detalhe: "Libera mais espaço que o comando acima".into(),
        tamanho: None,
        risco: Risco::Cuidado,
        nota: "Depois disso você NÃO consegue desinstalar atualizações já instaladas.".into(),
        comandos: vec![format!(
            "& {} /Online /Cleanup-Image /StartComponentCleanup /ResetBase",
            ps_exe("Dism.exe")
        )],
        caminhos: Vec::new(),
        so_conteudo: false,
        acao_admin: Some(AcaoAdmin::DismResetBase),
        bloqueado: None,
        mantido: None,
        uso_meses: None,
        steam: None,
        launcher: None,
        bloqueio: None,
    });
    pastas_so_informar(&ctx, &mut it, vss_usado());
    it
}

/// Espaço dos pontos de restauração (`vssadmin list shadowstorage`, só leitura). Sem admin
/// o vssadmin falha e o item some.
fn vss_usado() -> Option<u64> {
    let exe = diretorio_sistema()?.join("vssadmin.exe");
    let saida = super::saida_com_timeout(
        exe.to_str()?,
        &["list", "shadowstorage"],
        Duration::from_secs(10),
    )?;
    super::vssadmin::parse_shadowstorage(&saida)
}

/// Pastas grandes que não se apagam à mão (#88): só tamanho e orientação, sem `caminhos`
/// (a denylist #73 recusa essas pastas) e sem executar nada.
fn pastas_so_informar(ctx: &Ctx, it: &mut Vec<Item>, vss: Option<u64>) {
    let s = Secao::Sistema;
    if let Some(b) = vss.filter(|b| *b >= 1024 * 1024) {
        let mut i = info_sem_caminho(
            "Pontos de restauração (VSS)",
            "Armazenamento de cópias de sombra",
            "Não apague arquivos do System Volume Information. Reduza o limite em Proteção do sistema ou pelo comando.",
            vec![
                format!("& {} list shadowstorage", ps_exe("vssadmin.exe")),
                format!("& {} resize shadowstorage /for=C: /on=C: /maxsize=10GB", ps_exe("vssadmin.exe")),
            ],
        );
        i.tamanho = Some(b);
        it.push(i);
    }
    let mut pasta = |nome: &str, dir: PathBuf, nota: &str, cmds: Vec<String>| {
        if let Some(i) = add(
            &Windows,
            it,
            s,
            nome,
            vec![Some(dir)],
            Risco::Info,
            nota,
            Some(cmds),
        ) {
            i.caminhos.clear();
            i.so_conteudo = false;
        }
    };
    pasta(
        "DriverStore (drivers do Windows)",
        ctx.windir.join("System32").join("DriverStore").join("FileRepository"),
        "Não apague a pasta. Remova só drivers antigos que você reconhece, com o pnputil (sem /force).",
        vec![
            "pnputil /enum-drivers".into(),
            "pnputil /delete-driver oemNN.inf".into(),
        ],
    );
    pasta(
        "C:\\Windows\\Installer",
        ctx.windir.join("Installer"),
        "Não apague: é necessário para reparar e desinstalar programas.",
        Vec::new(),
    );
    pasta(
        "Package Cache (instaladores do VS/.NET/VC++)",
        ctx.sysdrive.join("ProgramData").join("Package Cache"),
        "Não apague: quebra o reparo e a desinstalação do Visual Studio, .NET e VC++.",
        Vec::new(),
    );
}

fn info_sem_caminho(nome: &str, detalhe: &str, nota: &str, comandos: Vec<String>) -> Item {
    Item {
        secao: Secao::Sistema,
        nome: nome.into(),
        detalhe: detalhe.into(),
        tamanho: None,
        risco: Risco::Info,
        nota: nota.into(),
        comandos,
        caminhos: Vec::new(),
        so_conteudo: false,
        acao_admin: None,
        bloqueado: None,
        mantido: None,
        uso_meses: None,
        steam: None,
        launcher: None,
        bloqueio: None,
    }
}

impl Plataforma for Windows {
    #[cfg(windows)]
    fn autoinicio(&self) -> Vec<crate::autoinicio::EntradaAutoinicio> {
        super::autoinicio_win::ler()
    }

    fn scanner_antivirus(&self) -> Option<crate::antivirus::Scanner> {
        use crate::antivirus::{chave_versao, Scanner, Tipo};
        let exe = |d: PathBuf| Some(d.join("MpCmdRun.exe")).filter(|p| p.is_file());
        // Versão mais nova em ProgramData\...\Platform; senão a pasta antiga em Program Files.
        let nova = env_dir("ProgramData")
            .map(|d| d.join(r"Microsoft\Windows Defender\Platform"))
            .and_then(|d| fs::read_dir(d).ok())
            .and_then(|rd| {
                rd.flatten()
                    .filter(|e| e.path().is_dir())
                    .max_by_key(|e| chave_versao(&e.file_name().to_string_lossy()))
                    .and_then(|e| exe(e.path()))
            });
        let exe =
            nova.or_else(|| env_dir("ProgramFiles").and_then(|d| exe(d.join("Windows Defender"))))?;
        Some(Scanner {
            tipo: Tipo::Defender,
            exe,
        })
    }

    fn formato_script(&self) -> crate::script::FormatoScript {
        let c = |s: &str| s.to_string();
        crate::script::FormatoScript {
            arquivo: "comandos-limpeza.ps1",
            cabecalho: vec![
                c("# ====================================================================="),
                c("#  Script de limpeza gerado pelo Airy"),
                c("#"),
                c("#  NADA aqui roda sozinho: todos os comandos estão comentados."),
                c("#  Tire o '#' do começo SÓ das linhas que você quer executar."),
                c("#"),
                c("#  Como rodar (PowerShell como administrador):"),
                c("#    powershell -NoProfile -ExecutionPolicy Bypass -File .\\comandos-limpeza.ps1"),
                c("# ====================================================================="),
                c("#Requires -RunAsAdministrator"),
                String::new(),
                c("# Recomendado antes de qualquer coisa: ponto de restauração"),
                c("# Checkpoint-Computer -Description 'Antes do Airy' -RestorePointType MODIFY_SETTINGS"),
            ],
            rodape: "Write-Host 'Pronto. Reinicie o PC se removeu programas ou mexeu no Windows Update.'",
            bom_crlf: true,
        }
    }

    fn nome(&self) -> &'static str {
        "windows"
    }

    /// `net session` só funciona com privilégio elevado.
    fn is_admin(&self) -> bool {
        let Some(dir) = diretorio_sistema() else {
            return false;
        };
        Command::new(dir.join("net.exe"))
            .arg("session")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn nome_maquina(&self) -> String {
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "este PC".into())
    }

    #[cfg(windows)]
    fn data_hora(&self) -> String {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;

        let mut hora = SYSTEMTIME {
            wYear: 0,
            wMonth: 0,
            wDayOfWeek: 0,
            wDay: 0,
            wHour: 0,
            wMinute: 0,
            wSecond: 0,
            wMilliseconds: 0,
        };
        // SAFETY: a API escreve a hora local na estrutura válida.
        unsafe { GetLocalTime(&mut hora) };
        format!(
            "{:02}/{:02}/{:04} {:02}:{:02}",
            hora.wDay, hora.wMonth, hora.wYear, hora.wHour, hora.wMinute
        )
    }

    #[cfg(not(windows))]
    fn data_hora(&self) -> String {
        "data desconhecida".into()
    }

    fn pastas_ide(&self) -> crate::ferramentas::PastasIde {
        let ctx = Ctx::novo();
        crate::ferramentas::PastasIde {
            jetbrains: ctx.local("JetBrains"),
            vscode: ["Code", "Code - Insiders", "VSCodium"]
                .iter()
                .filter_map(|p| ctx.roaming(&format!(r"{p}\User\workspaceStorage")))
                .collect(),
        }
    }

    fn pasta_usuario(&self) -> Option<PathBuf> {
        env_dir("USERPROFILE")
    }

    fn pastas_protegidas(&self) -> &'static [&'static str] {
        PROTEGIDAS
    }

    fn programas_instalados(&self) -> Vec<ProgramaInstalado> {
        listar_win32()
    }

    fn apps_loja(&self) -> Vec<AppLoja> {
        listar_appx()
    }

    fn usos_programas(&self) -> Vec<UsoPrograma> {
        listar_usos()
    }

    fn processos(&self) -> Result<Vec<String>, String> {
        super::processos::listar()
    }
    fn caches_conhecidos(&self) -> Vec<Item> {
        varrer_caches(pasta_steam())
    }

    fn limpezas_sistema(&self) -> Vec<Item> {
        varrer_sistema()
    }

    fn cmd_remover(&self, p: &Path) -> String {
        cmd_remover(p)
    }

    fn cmd_limpar_conteudo(&self, p: &Path) -> String {
        cmd_limpar_conteudo(p)
    }

    fn cmd_desinstalar(&self, p: &ProgramaInstalado) -> Vec<String> {
        comando_desinstalar(p)
    }

    fn docker_df(&self) -> Option<String> {
        super::docker_df_real()
    }

    fn discos_vhdx(&self) -> Vec<super::vhdx::DiscoVhdx> {
        listar_vhdx()
    }

    /// UAC só para este programa: `Start-Process -Verb RunAs`. Programa e args são fixos
    /// (`AcaoAdmin`), sem espaços nem aspas, então a lista de argumentos é segura.
    fn elevar(&self, programa: &str, args: &[&str], limite: Duration) -> Result<(), String> {
        if !cfg!(windows) {
            return Err("elevação só no Windows".into());
        }
        // caminho absoluto em %SystemRoot%\\System32, nunca só o nome (PATH)
        let sys32 = diretorio_sistema().ok_or("diretório do sistema indisponível")?;
        let programa = super::resolver_em(&[&sys32], programa)?;
        let programa = programa.to_string_lossy();
        let lista = args.iter().map(|a| ps_str(a)).collect::<Vec<_>>().join(",");
        let script = format!(
            "try {{ $p = Start-Process -FilePath {} -ArgumentList {} -Verb RunAs -Wait -PassThru -WindowStyle Hidden; exit $p.ExitCode }} catch {{ exit 1223 }}",
            ps_str(&programa),
            lista
        );
        let ps = powershell_exe().ok_or("PowerShell do sistema indisponível")?;
        match super::codigo_com_timeout(
            &ps.to_string_lossy(),
            &["-NoProfile", "-NonInteractive", "-Command", &script],
            limite,
        )? {
            Some(0) | Some(3010) => Ok(()),
            Some(1223) => Err("UAC cancelado ou recusado".into()),
            Some(c) => Err(format!("{programa} falhou (código {c})")),
            None => Err(format!("{programa} foi interrompido")),
        }
    }

    fn raizes_limpeza(&self) -> Vec<PathBuf> {
        let ctx = Ctx::novo();
        let w = &ctx.windir;
        let mut r: Vec<PathBuf> = ctx.perfil.into_iter().collect();
        r.extend([
            w.join("Temp"),
            w.join(r"SoftwareDistribution\Download"),
            w.join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache"),
            w.join("Minidump"),
            w.join("LiveKernelReports"),
            PathBuf::from(r"C:\ProgramData\Microsoft\Windows\WER\ReportArchive"),
            PathBuf::from(r"C:\ProgramData\Microsoft\Windows\WER\ReportQueue"),
        ]);
        r.extend(pasta_steam().iter().flat_map(|s| crate::steam::raizes(s)));
        let (manifestos, epic, gog) = pastas_launchers();
        let extras = crate::launchers::bibliotecas_extras;
        let libs = extras(&crate::launchers::epic_instalados(&manifestos))
            .into_iter()
            .chain(extras(&gog_registrados().unwrap_or_default()))
            .chain([epic, gog]);
        r.extend(crate::launchers::raizes_reais(libs));
        r
    }

    fn pastas_gog(&self) -> Option<Vec<PathBuf>> {
        gog_registrados()
    }

    fn cmd_remover_app_loja(&self, nome: &str) -> String {
        format!(
            "Get-AppxPackage -Name {} | Remove-AppxPackage",
            ps_str(nome)
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn app_id_bate_com_notepad_publico() {
        let pastas = vec![
            (
                r"C:\Windows\System32".to_string(),
                "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
            ),
            (
                r"C:\Windows\SysWOW64".to_string(),
                "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}",
            ),
        ];
        // Pares públicos (Hexacorn, 2013): Notepad 64 e 32 bits.
        assert_eq!(
            app_id(r"C:\Windows\System32\notepad.exe", &pastas),
            "9B9CDC69C1C24E2B"
        );
        assert_eq!(
            app_id(r"c:\windows\syswow64\notepad.exe", &pastas),
            "918E0ECB43D17E23"
        );
        let x86 = vec![(
            r"C:\Program Files (x86)".to_string(),
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
        )];
        assert_eq!(
            app_id(r"C:\Program Files (x86)\VideoLAN\VLC\vlc.exe", &x86),
            "9FDA41B86DDCF1DB"
        );
    }

    #[test]
    fn jumplist_usa_mtime_e_pasta_ausente_nao_da_erro() {
        let pastas = vec![(
            r"C:\Windows\System32".to_string(),
            "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
        )];
        let exes = vec![r"c:\windows\system32\notepad.exe".to_string()];
        let tmp = tempfile::tempdir().unwrap();
        assert!(usos_jumplist(&exes, tmp.path(), &pastas).is_empty());
        assert!(usos_jumplist(&exes, &tmp.path().join("nao-existe"), &pastas).is_empty());
        fs::write(
            tmp.path().join("9B9CDC69C1C24E2B.automaticDestinations-ms"),
            b"x",
        )
        .unwrap();
        let usos = usos_jumplist(&exes, tmp.path(), &pastas);
        assert_eq!(usos.len(), 1);
        assert!(usos[0].quando > 1_600_000_000);
    }

    #[test]
    fn userassist_rot13_e_filetime() {
        // "P:\Cebtenz Svyrf\k.rkr" em ROT13 = "C:\Program Files\x.exe"
        let mut d = vec![0u8; 72];
        // 2024-01-01 00:00:00 UTC = 1704067200 s Unix
        let ft: u64 = (1_704_067_200 + 11_644_473_600) * 10_000_000;
        d[60..68].copy_from_slice(&ft.to_le_bytes());
        let u = parse_userassist(r"P:\Cebtenz Svyrf\k.rkr", &d).unwrap();
        assert_eq!(u.caminho, r"c:\program files\x.exe");
        assert_eq!(u.quando, 1_704_067_200);
        // nunca executado (FILETIME zero) e dado curto = sem dado
        assert!(parse_userassist("n", &[0u8; 72]).is_none());
        assert!(parse_userassist("n", &[0u8; 8]).is_none());
    }

    fn prog(uninstall: &str, quiet: &str) -> ProgramaInstalado {
        ProgramaInstalado {
            nome: "X".into(),
            fabricante: String::new(),
            tamanho: None,
            uninstall: uninstall.into(),
            quiet_uninstall: quiet.into(),
        }
    }

    fn ctx_falso(raiz: &Path) -> Ctx {
        Ctx {
            local: Some(raiz.join("local")),
            roaming: Some(raiz.join("roaming")),
            perfil: Some(raiz.to_path_buf()),
            windir: raiz.join("win"),
            sysdrive: raiz.to_path_buf(),
        }
    }

    fn grande(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("x.bin"), vec![0u8; 2 * 1024 * 1024]).unwrap();
    }

    #[test]
    fn apps_terceiros_no_perfil_falso() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        let ro = r.join("roaming");
        let lo = r.join("local");
        grande(&ro.join("Slack").join("Cache"));
        grande(&ro.join("Slack").join("Local Storage"));
        grande(&ro.join("Slack").join("IndexedDB"));
        grande(&ro.join("Microsoft").join("Teams").join("GPUCache"));
        grande(&ro.join("Microsoft").join("Teams").join("Local Storage"));
        grande(&ro.join("Telegram Desktop").join("tdata").join("user_data"));
        grande(&lo.join("Intel").join("ShaderCache"));
        let zap = lo
            .join("Packages")
            .join("5319275A.WhatsAppDesktop_cv1g1gvanyjgm");
        grande(&zap.join("LocalState"));

        let mut it = Vec::new();
        caches_apps_terceiros(&ctx_falso(r), &mut it);
        let nome = |n: &str| it.iter().find(|i| i.nome == n);

        assert!(
            nome("Adobe Media Cache").is_none(),
            "pasta ausente não aparece"
        );
        assert!(nome("Shader cache AMD").is_none());
        let slack = nome("Cache do Slack").unwrap();
        assert!(slack.bloqueio.is_some());
        let teams = nome("Cache do Teams (clássico)").unwrap();
        assert!(teams.bloqueio.is_some());
        assert!(matches!(
            nome("Shader cache Intel").unwrap().risco,
            Risco::Revisar
        ));

        for i in &it {
            for p in &i.caminhos {
                for proibido in ["Local Storage", "IndexedDB", "tdata", "LocalState"] {
                    assert!(
                        !p.components().any(|c| c.as_os_str() == proibido),
                        "{} não pode entrar em caminhos de {}",
                        proibido,
                        i.nome
                    );
                }
            }
        }
        assert!(slack.caminhos.iter().any(|p| p.ends_with("Slack/Cache")));
        for n in ["Telegram: mídia em cache", "WhatsApp: mídia das conversas"] {
            let i = nome(n).unwrap();
            assert!(i.caminhos.is_empty() && i.comandos.is_empty() && i.tamanho.is_some());
            assert!(i.bloqueio.is_none() && matches!(i.risco, Risco::Info));
        }
    }

    #[test]
    fn pastas_so_informar_sem_caminhos() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = ctx_falso(tmp.path());
        for d in [
            "win/System32/DriverStore/FileRepository",
            "win/Installer",
            "ProgramData/Package Cache",
        ] {
            let p = tmp.path().join(d);
            std::fs::create_dir_all(&p).unwrap();
            grande(&p);
        }
        let mut it = Vec::new();
        pastas_so_informar(&ctx, &mut it, Some(5 * 1024 * 1024));
        assert_eq!(it.len(), 4);
        for i in &it {
            assert!(matches!(i.risco, Risco::Info), "{}", i.nome);
            assert!(
                i.caminhos.is_empty() && i.acao_admin.is_none(),
                "{}",
                i.nome
            );
            assert!(i.tamanho.is_some());
        }
        let dr = it
            .iter()
            .find(|i| i.nome.starts_with("DriverStore"))
            .unwrap();
        assert!(dr.comandos.iter().all(|c| !c.contains("/force")));
        let mut vazio = Vec::new();
        pastas_so_informar(&ctx_falso(&tmp.path().join("nada")), &mut vazio, None);
        assert!(vazio.is_empty());
    }

    /// Caminhos reais casam com a denylist (#73); a medição (`util::tamanho`, via `add`) não
    /// aplica a denylist, então os itens informativos mantêm tamanho > 0 e aparecem.
    #[test]
    fn denylist_nao_zera_tamanho_dos_itens_informativos() {
        let tmp = tempfile::tempdir().unwrap();
        let raiz = tmp.path();
        let ctx = Ctx {
            local: None,
            roaming: None,
            perfil: None,
            windir: raiz.join("Windows"),
            sysdrive: raiz.to_path_buf(),
        };
        let installer = ctx.windir.join("Installer");
        let cache = ctx.sysdrive.join("ProgramData").join("Package Cache");
        assert!(crate::denylist::casa(&installer).is_some());
        assert!(crate::denylist::casa(&cache).is_some());
        for p in [
            &installer,
            &cache,
            &ctx.windir
                .join("System32")
                .join("DriverStore")
                .join("FileRepository"),
        ] {
            std::fs::create_dir_all(p).unwrap();
            grande(p);
        }
        let mut it = Vec::new();
        pastas_so_informar(&ctx, &mut it, None);
        assert_eq!(it.len(), 3);
        assert!(it
            .iter()
            .all(|i| i.tamanho.unwrap_or(0) > 0 && i.caminhos.is_empty()));
    }

    const GUID_MSI: &str = "{a1234567-0123-4567-89AB-0123456789ab}";

    #[test]
    fn msi_vira_x_com_guid() {
        for registro in [
            format!("MsiExec.exe /I{GUID_MSI}"),
            format!(r#""C:\Windows\System32\msiexec.exe" /x {GUID_MSI} /quiet"#),
        ] {
            let c = comando_desinstalar(&prog(&registro, ""));
            assert_eq!(
                c,
                vec![format!(
                    "Start-Process -FilePath {} -ArgumentList '/x {GUID_MSI} /qb' -Wait",
                    ps_exe("msiexec.exe")
                )]
            );
        }
    }

    #[test]
    fn msi_invalido_e_desinstalador_generico_sao_informativos() {
        for registro in [
            "MsiExec.exe /X{ABC-123}".into(),
            "MsiExec.exe /X{ABC'123}".into(),
            format!("MsiExec.exe /I{GUID_MSI}extra"),
            format!("outro.exe /I{GUID_MSI} msiexec"),
            format!("msiexec.exe /package {GUID_MSI}"),
            "uninstall.exe /S\r\n‘nome’".into(),
        ] {
            let c = comando_desinstalar(&prog("normal.exe", &registro));
            assert!(c.iter().all(|linha| linha.starts_with('#')));
            assert!(c[1].contains(&ps_str(&registro)));
            assert!(c.iter().all(|linha| linha.lines().count() == 1));
        }
    }

    #[test]
    fn desinstalador_generico_sugere_winget_com_nome_escapado() {
        let mut p = prog("uninstall.exe", "");
        p.nome = "App d’Arte".into();
        assert_eq!(
            comando_desinstalar(&p).last().unwrap(),
            "# winget uninstall --name 'App d’’Arte'"
        );

        p.nome = "  ".into();
        assert!(comando_desinstalar(&p)
            .iter()
            .all(|c| !c.contains("winget")));
    }

    #[test]
    fn aspas_powershell_sao_escapadas() {
        assert_eq!(ps_str("'‘’‚‛"), "'''‘‘’’‚‚‛‛'");
        assert_eq!(ps_escapar_duplas("`$\"“”„"), "```$`\"`“`”`„");
        assert_eq!(ps_str("a\r\nb"), "('a'+[char]13+''+[char]10+'b')");
    }

    #[test]
    fn caminho_do_perfil_falso_entra_como_literal_no_script() {
        let perfil = tempfile::tempdir().unwrap();
        let arq = perfil.path().join("a'‘’‚‛$`.zip");
        fs::write(&arq, b"teste").unwrap();
        let item = info_sem_caminho("Teste", "", "", vec![cmd_remover(&arq)]);
        let destino = perfil.path().join("comandos-limpeza.ps1");
        crate::script::gerar(&[item], &Windows, &destino).unwrap();
        let texto = fs::read_to_string(destino).unwrap();
        assert!(texto.lines().any(|linha| {
            linha.starts_with("# Remove-Item -LiteralPath '")
                && linha.ends_with("a''‘‘’’‚‚‛‛$`.zip' -Recurse -Force")
        }));
        assert!(arq.is_file());
    }

    #[cfg(windows)]
    #[test]
    fn powershell_preserva_aspas_e_metacaracteres() {
        let perfil = tempfile::tempdir().unwrap();
        let teste = perfil.path().join("literais.ps1");
        let simples = "'‘’‚‛$`\r\n";
        let duplas = "\"“”„$`";
        let script = format!(
            "\u{feff}\
             [Console]::OutputEncoding = [Text.Encoding]::UTF8\n\
             [Console]::Write({})\n\
             [Console]::Write(\"{}\")",
            ps_str(simples),
            ps_escapar_duplas(duplas)
        );
        fs::write(&teste, script).unwrap();
        let output = Command::new(powershell_exe().unwrap())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(teste)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!("{simples}{duplas}")
        );
    }

    /// Só compila e roda no Windows (CI `windows-latest`): exercita winreg de verdade.
    #[cfg(windows)]
    #[test]
    fn le_programas_do_registro() {
        let progs = listar_win32();
        assert!(!progs.is_empty(), "runner Windows tem programas instalados");
        assert!(progs.iter().all(|p| !p.nome.trim().is_empty()));
    }
}
