//! Programas instalados (registro do Windows) e apps da Microsoft Store.

use crate::listas::*;
use crate::model::{Item, Risco, Secao};
use crate::util::{ps_str, tamanho};
use serde::Deserialize;
use std::path::Path;
use std::process::Command;

pub struct ProgramaInstalado {
    pub nome: String,
    pub fabricante: String,
    pub tamanho: Option<u64>,
    pub uninstall: String,
    pub quiet_uninstall: String,
}

/// Lê as três chaves de "Desinstalar programas" do registro.
#[cfg(windows)]
pub fn listar_win32() -> Vec<ProgramaInstalado> {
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
                uninstall: k.get_value::<String, _>("UninstallString").unwrap_or_default(),
                quiet_uninstall: k.get_value::<String, _>("QuietUninstallString").unwrap_or_default(),
            });
        }
    }
    saida
}

#[cfg(not(windows))]
pub fn listar_win32() -> Vec<ProgramaInstalado> {
    Vec::new()
}

/// Monta o comando de desinstalação. Prefere a versão "silenciosa" quando existe.
fn comando_desinstalar(p: &ProgramaInstalado) -> Vec<String> {
    let base = if !p.quiet_uninstall.trim().is_empty() {
        p.quiet_uninstall.trim()
    } else {
        p.uninstall.trim()
    };
    if base.is_empty() {
        return vec![format!("# (sem comando no registro) winget uninstall --name {}", ps_str(&p.nome))];
    }
    if base.to_lowercase().contains("msiexec") {
        if let Some(guid) = extrair_guid(base) {
            // /x = desinstalar (o registro costuma trazer /I, que abre o "modificar")
            return vec![format!("Start-Process msiexec.exe -ArgumentList '/x {} /qb' -Wait", guid)];
        }
    }
    vec![format!("cmd /c {}", ps_str(base))]
}

fn extrair_guid(s: &str) -> Option<&str> {
    let ini = s.find('{')?;
    let fim = s[ini..].find('}')? + ini;
    Some(&s[ini..=fim])
}

enum Classe {
    Manter,
    Bloat(&'static str),
    Fabricante,
    Normal,
}

fn classificar(p: &ProgramaInstalado) -> Classe {
    let nome = p.nome.to_lowercase();
    let fab = p.fabricante.to_lowercase();
    if WIN32_MANTER.iter().any(|m| nome.contains(m)) {
        return Classe::Manter;
    }
    if let Some((_, nota)) = WIN32_BLOAT.iter().find(|(m, _)| nome.contains(m)) {
        return Classe::Bloat(nota);
    }
    if WIN32_FABRICANTE_REVISAR.iter().any(|f| fab.starts_with(f)) {
        return Classe::Fabricante;
    }
    Classe::Normal
}

/// Converte os programas em itens do relatório.
pub fn itens_win32(programas: &[ProgramaInstalado], min_grande: u64) -> Vec<Item> {
    let mut itens = Vec::new();
    for p in programas {
        let (secao, risco, nota) = match classificar(p) {
            Classe::Manter => continue,
            Classe::Bloat(nota) => (Secao::Bloatware, Risco::Revisar, nota.to_string()),
            Classe::Fabricante => (
                Secao::Bloatware,
                Risco::Revisar,
                "Utilitário da fabricante. Confira antes: se ele controla modo desempenho/ventoinhas, MANTENHA.".to_string(),
            ),
            Classe::Normal => {
                if p.tamanho.unwrap_or(0) >= min_grande {
                    (Secao::ProgramasGrandes, Risco::Info, String::new())
                } else {
                    continue;
                }
            }
        };
        itens.push(Item {
            secao,
            nome: p.nome.clone(),
            detalhe: p.fabricante.clone(),
            tamanho: p.tamanho,
            risco,
            nota,
            comandos: comando_desinstalar(p),
        });
    }
    itens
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

fn listar_appx() -> Vec<AppxRaw> {
    let Ok(out) = Command::new("powershell")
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
}

pub fn itens_appx() -> Vec<Item> {
    let mut itens = Vec::new();
    for app in listar_appx() {
        if app.is_framework.unwrap_or(false) || app.non_removable.unwrap_or(false) {
            continue;
        }
        if app.signature_kind.as_deref() == Some("System") {
            continue;
        }
        let nome = app.name.to_lowercase();
        if APPX_MANTER.iter().any(|m| nome.starts_with(m)) {
            continue;
        }
        let (risco, nota) = if let Some((_, n)) = APPX_BLOAT.iter().find(|(m, _)| nome.starts_with(m)) {
            (Risco::Seguro, *n)
        } else if let Some((_, n)) = APPX_REVISAR.iter().find(|(m, _)| nome.starts_with(m)) {
            (Risco::Revisar, *n)
        } else {
            continue;
        };
        let tam = app
            .install_location
            .as_deref()
            .filter(|l| !l.is_empty())
            .map(|l| tamanho(Path::new(l)));
        itens.push(Item {
            secao: Secao::AppsStore,
            nome: app.name.clone(),
            detalhe: app.install_location.unwrap_or_default(),
            tamanho: tam,
            risco,
            nota: nota.to_string(),
            comandos: vec![format!("Get-AppxPackage -Name {} | Remove-AppxPackage", ps_str(&app.name))],
        });
    }
    itens
}

/// Pasta da Steam: lê do registro e cai pro caminho padrão.
pub fn pasta_steam() -> Option<std::path::PathBuf> {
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
    crate::util::env_dir("ProgramFiles(x86)")
        .map(|p| p.join("Steam"))
        .filter(|p| p.is_dir())
}
