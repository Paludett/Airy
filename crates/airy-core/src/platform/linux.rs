//! Plataforma Linux: mede caches e sugere comandos em texto. A varredura só lê.
//! Limpezas elevadas no app usam `elevar` (pkexec e argumentos fixos de `AcaoAdmin`).

use super::Plataforma;
use crate::admin::{AcaoAdmin, Gerenciador};
use crate::autoinicio::{EntradaAutoinicio, Procedencia};
use crate::espaco::add;
use crate::model::{Item, Risco, Secao};
use crate::processos::Bloqueio;
use crate::programas::{AppLoja, ProgramaInstalado, UsoPrograma};
use crate::util::tamanho;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// `home`, `var_cache` e `externo` existem para os testes usarem um perfil falso
/// (sem tocar o disco real nem chamar journalctl/flatpak).
pub struct Linux {
    home: Option<PathBuf>,
    var_cache: PathBuf,
    externo: bool,
    /// Raiz do snapd (`/snap`); no teste aponta para o perfil falso.
    raiz_snap: PathBuf,
}

impl Linux {
    pub fn new() -> Self {
        Linux {
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty()),
            var_cache: PathBuf::from("/var/cache"),
            externo: true,
            raiz_snap: PathBuf::from("/snap"),
        }
    }

    fn home(&self, rel: &str) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join(rel))
    }
}

impl Default for Linux {
    fn default() -> Self {
        Self::new()
    }
}

/// Pastas de primeiro nível que a varredura de projetos não atravessa.
const PROTEGIDAS: &[&str] = &["go", "snap", "steam", "miniconda3", "anaconda3"];

/// Subpastas de `~/.cache` com item próprio (não entram na lista genérica).
const CACHE_PROPRIO: &[&str] = &["thumbnails", "pip", "yarn", "go-build"];

/// String entre aspas simples no shell (aspas internas viram `'\''`).
pub(super) fn sh_str(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

pub(super) fn sh_path(p: &Path) -> String {
    sh_str(&p.display().to_string())
}

/// "1.2G", "512.0M", "3,5 GB", "140 kB"... → bytes (base 1024). `None` se não entender.
fn parse_tamanho(s: &str) -> Option<u64> {
    let s: String = s.trim().replace(['\u{a0}', ' '], "");
    let fim = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let num: f64 = s[..fim].replace(',', ".").parse().ok()?;
    let mult = match s[fim..].to_ascii_lowercase().trim_end_matches('b') {
        "" => 1u64,
        "k" => 1 << 10,
        "m" => 1 << 20,
        "g" => 1 << 30,
        "t" => 1 << 40,
        _ => return None,
    };
    Some((num * mult as f64) as u64)
}

/// Lê "Archived and active journals take up 1.2G in the file system."
fn parse_journal(saida: &str) -> Option<u64> {
    let resto = saida.split("take up").nth(1)?;
    parse_tamanho(resto.split_whitespace().next()?)
}

/// Linhas `id<TAB>nome<TAB>tamanho` do `flatpak list --app`.
fn parse_flatpak(saida: &str) -> Vec<ProgramaInstalado> {
    saida
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let (id, nome) = (c.next()?.trim(), c.next()?.trim());
            if id.is_empty() || nome.is_empty() {
                return None;
            }
            Some(ProgramaInstalado {
                nome: nome.to_string(),
                fabricante: format!("Flatpak ({id})"),
                tamanho: c.next().and_then(parse_tamanho),
                uninstall: format!("flatpak uninstall -y {}", sh_str(id)),
                quiet_uninstall: String::new(),
            })
        })
        .collect()
}

/// Apps do usuário em `~/.local/share/applications/*.desktop` (AppImage etc.).
/// Os de pacote (`/usr/share/applications`) ficam de fora: são do sistema.
fn listar_desktop(home: &Path) -> Vec<ProgramaInstalado> {
    let Ok(rd) = fs::read_dir(home.join(".local/share/applications")) else {
        return Vec::new();
    };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "desktop"))
        .filter_map(|e| {
            let txt = fs::read_to_string(e.path()).ok()?;
            let campo = |k: &str| {
                txt.lines()
                    .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
                    .map(|v| v.trim().to_string())
            };
            let nome = campo("Name")?;
            if campo("NoDisplay").as_deref() == Some("true") {
                return None;
            }
            // Só mede se o executável estiver dentro da pasta do usuário.
            let exec = campo("Exec").unwrap_or_default();
            let bin = exec
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches('"');
            let tam = Some(Path::new(bin))
                .filter(|b| b.starts_with(home) && b.exists())
                .map(tamanho);
            Some(ProgramaInstalado {
                nome,
                fabricante: "Arquivo .desktop".into(),
                tamanho: tam,
                uninstall: String::new(),
                quiet_uninstall: String::new(),
            })
        })
        .collect()
}

/// `true` se o ponto de montagem que contém `p` (o mais longo) usa `noatime`, ou se não achar
/// nenhum (sem dado = não confiar). Linhas de `/proc/self/mountinfo`: o ponto de montagem é
/// o 5º campo e as opções, o 6º. (Escapes octais como `\040` não são tratados: só erram
/// para o lado de "sem dados".)
fn montagem_noatime(mountinfo: &str, p: &Path) -> bool {
    mountinfo
        .lines()
        .filter_map(|l| {
            let mut c = l.split_whitespace().skip(4);
            Some((c.next()?, c.next()?))
        })
        .filter(|(ponto, _)| p.starts_with(ponto))
        .max_by_key(|(ponto, _)| ponto.len())
        .is_none_or(|(_, opts)| opts.split(',').any(|o| o == "noatime"))
}

/// atime (segundos Unix) dos executáveis dos `.desktop` do usuário, só se a montagem não
/// for `noatime`. Com `relatime` o atime anda no máximo a cada 24h, o que basta para meses.
/// O texto de busca junta o nome do app e o caminho do binário.
fn usos_desktop(home: &Path, mountinfo: &str) -> Vec<UsoPrograma> {
    let Ok(rd) = fs::read_dir(home.join(".local/share/applications")) else {
        return Vec::new();
    };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "desktop"))
        .filter_map(|e| {
            let txt = fs::read_to_string(e.path()).ok()?;
            let campo = |k: &str| {
                txt.lines()
                    .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
                    .map(|v| v.trim().to_string())
            };
            let nome = campo("Name")?;
            let exec = campo("Exec")?;
            let bin = Path::new(exec.split_whitespace().next()?.trim_matches('"'));
            if !bin.starts_with(home) || montagem_noatime(mountinfo, bin) {
                return None;
            }
            let atime = fs::metadata(bin).ok()?.accessed().ok()?;
            let quando = atime.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(UsoPrograma {
                caminho: format!("{nome} {}", bin.display()).to_lowercase(),
                quando,
                exato: false,
            })
        })
        .collect()
}

pub(super) fn saida(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd)
        .args(args)
        .env("LC_ALL", "C")
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn item_comando_sistema(
    nome: &str,
    detalhe: String,
    tamanho: Option<u64>,
    risco: Risco,
    nota: &str,
    comando: String,
) -> Item {
    Item {
        secao: Secao::Sistema,
        nome: nome.into(),
        detalhe,
        tamanho,
        risco,
        nota: nota.into(),
        comandos: vec![comando],
        caminhos: Vec::new(),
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

fn item_coredumps(raiz: &Path) -> Option<Item> {
    if !fs::symlink_metadata(raiz).ok()?.is_dir() {
        return None;
    }
    let bytes: u64 = fs::read_dir(raiz)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| tamanho(&e.path()))
        .sum();
    (bytes > 0).then(|| {
        item_comando_sistema(
            "Coredumps do systemd",
            raiz.display().to_string(),
            Some(bytes),
            Risco::Seguro,
            "Remove arquivos de diagnóstico de falhas. Precisa de sudo.",
            format!("sudo find {} -maxdepth 1 -type f -delete", sh_path(raiz)),
        )
    })
}

fn parse_apt_kernels(plano: &str, em_uso: &str) -> Option<usize> {
    let mut total = 0;
    for linha in plano.lines() {
        let mut campos = linha.split_whitespace();
        if !matches!(campos.next(), Some("Purg" | "Remv")) {
            continue;
        }
        let Some(pacote) = campos.next().and_then(|p| p.split(':').next()) else {
            continue;
        };
        let Some(versao) = pacote.strip_prefix("linux-image-") else {
            continue;
        };
        let versao = versao.strip_prefix("unsigned-").unwrap_or(versao);
        if versao == em_uso {
            return None;
        }
        if versao.starts_with(|c: char| c.is_ascii_digit()) {
            total += 1;
        }
    }
    Some(total)
}

const LIMITE_SONDAGEM: Duration = Duration::from_secs(5);

fn plano_rpm_kernels(saida: &str, em_uso: &str) -> Option<(usize, String)> {
    let mut versoes = saida
        .lines()
        .filter_map(|linha| linha.strip_prefix("kernel-core "))
        .filter(|versao| {
            versao.starts_with(|c: char| c.is_ascii_digit())
                && versao
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
        });
    let ultima_instalada = versoes.next_back()?;
    let pacotes: Vec<_> = versoes
        .filter(|versao| *versao != em_uso && *versao != ultima_instalada)
        .map(|versao| format!("kernel-core-{versao}"))
        .collect();
    (!pacotes.is_empty()).then(|| {
        let comando = format!(
            "sudo dnf --setopt=protect_running_kernel=True remove {}",
            pacotes.join(" ")
        );
        (pacotes.len(), comando)
    })
}

fn item_kernels_antigos() -> Option<Item> {
    let release = super::saida_com_timeout("uname", &["-r"], LIMITE_SONDAGEM)?;
    let em_uso = release.trim();
    if em_uso.is_empty() {
        return None;
    }

    let (total, comando) = if let Some(plano) = super::saida_com_timeout(
        "env",
        &[
            "LC_ALL=C",
            "apt-get",
            "-s",
            "-o",
            "APT::Protect-Kernels=true",
            "autoremove",
            "--purge",
        ],
        LIMITE_SONDAGEM,
    ) {
        (
            parse_apt_kernels(&plano, em_uso)?,
            "sudo apt -o APT::Protect-Kernels=true autoremove --purge".into(),
        )
    } else {
        let instalados = super::saida_com_timeout(
            "rpm",
            &[
                "-q",
                "--qf",
                r"%{NAME} %{VERSION}-%{RELEASE}.%{ARCH}
",
                "kernel-core",
            ],
            LIMITE_SONDAGEM,
        )?;
        plano_rpm_kernels(&instalados, em_uso)?
    };

    (total > 0).then(|| {
        item_comando_sistema(
            "Kernels antigos",
            format!("{total} pacote(s) de kernel antigo"),
            None,
            Risco::Revisar,
            "Revise a transação antes de confirmar. Precisa de sudo.",
            comando,
        )
    })
}

// A API do Flatpak considera dependências, extensões e pins. A CLI não oferece
// uma simulação de uninstall --unused. PyGObject e o typelib são opcionais.
const CONSULTAR_FLATPAK_SEM_USO: &str = r#"
import gi
gi.require_version("Flatpak", "1.0")
from gi.repository import Flatpak, GLib

for instalacao in [Flatpak.Installation.new_user(), *Flatpak.get_system_installations()]:
    try:
        refs = instalacao.list_unused_refs()
    except GLib.Error:
        continue
    for ref in refs:
        print(ref.format_ref(), ref.get_installed_size(), sep="	")
"#;

fn parse_flatpak_sem_uso(saida: &str) -> (usize, u64) {
    saida
        .lines()
        .filter_map(|linha| {
            let (referencia, bytes) = linha.split_once('\t')?;
            let partes: Vec<_> = referencia.split('/').collect();
            if !matches!(partes.as_slice(), ["runtime", id, arch, branch]
                if !id.is_empty() && !arch.is_empty() && !branch.is_empty())
            {
                return None;
            }
            bytes.parse::<u64>().ok()
        })
        .fold((0, 0u64), |(total, bytes), tamanho| {
            (total + 1, bytes.saturating_add(tamanho))
        })
}

fn item_flatpak_sem_uso() -> Option<Item> {
    let refs = super::saida_com_timeout(
        "python3",
        &["-I", "-c", CONSULTAR_FLATPAK_SEM_USO],
        LIMITE_SONDAGEM,
    )?;
    let (total, bytes) = parse_flatpak_sem_uso(&refs);
    (total > 0).then(|| {
        item_comando_sistema(
            "Runtimes Flatpak sem uso",
            format!("{total} runtime(s) e extensão(ões) sem uso"),
            (bytes > 0).then_some(bytes),
            Risco::Seguro,
            "O Flatpak verifica quais runtimes e extensões podem ser removidos.",
            "flatpak uninstall --unused".into(),
        )
    })
}

impl Linux {
    /// Instalações da Steam (nativa e Flatpak), sem repetir a mesma pasta via symlink.
    fn pastas_steam(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = Vec::new();
        for r in [
            ".local/share/Steam",
            ".steam/steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ] {
            let Some(p) = self.home(r).filter(|p| p.is_dir()) else {
                continue;
            };
            let real = p.canonicalize().unwrap_or_else(|_| p.clone());
            if !v
                .iter()
                .any(|x| x.canonicalize().ok().as_ref() == Some(&real))
            {
                v.push(p);
            }
        }
        v
    }

    fn varrer_caches(&self) -> Vec<Item> {
        let mut it = Vec::new();
        let c = Secao::Caches;
        let d = "Recriado quando o programa precisar.";

        // Uma entrada por app em ~/.cache.
        if let Some(cache) = self.home(".cache") {
            let mut subs: Vec<_> = fs::read_dir(&cache)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.path().is_dir())
                .filter(|e| !CACHE_PROPRIO.contains(&e.file_name().to_string_lossy().as_ref()))
                .collect();
            subs.sort_by_key(|e| e.file_name());
            for e in subs {
                let nome = e.file_name().to_string_lossy().into_owned();
                let min = nome.to_lowercase();
                let shader = min.contains("shader")
                    || ["nvidia", "radv", "dxvk"].iter().any(|g| min.contains(g));
                if let Some(item) = add(
                    self,
                    &mut it,
                    c,
                    &format!("Cache de {nome}"),
                    vec![Some(e.path())],
                    if shader {
                        Risco::Cuidado
                    } else {
                        Risco::Seguro
                    },
                    if shader {
                        "Shaders são recompilados: pode haver travadas nos primeiros jogos."
                    } else {
                        d
                    },
                    None,
                ) {
                    item.bloqueio = match min.as_str() {
                        "google-chrome" | "google-chrome-beta" | "google-chrome-unstable" => {
                            Some(Bloqueio::new("Chrome", &["chrome", "google-chrome"]))
                        }
                        "chromium" => {
                            Some(Bloqueio::new("Chromium", &["chromium", "chromium-browser"]))
                        }
                        "microsoft-edge" | "microsoft-edge-beta" | "microsoft-edge-dev" => {
                            Some(Bloqueio::new("Edge", &["msedge", "microsoft-edge"]))
                        }
                        "bravesoftware" | "brave" => {
                            Some(Bloqueio::new("Brave", &["brave", "brave-browser"]))
                        }
                        "mozilla" | "firefox" => {
                            Some(Bloqueio::new("Firefox", &["firefox", "firefox-bin"]))
                        }
                        "discord" => Some(Bloqueio::new("Discord", &["discord"])),
                        "spotify" => Some(Bloqueio::new("Spotify", &["spotify"])),
                        "steam" => Some(Bloqueio::new(
                            "Steam",
                            &["steam", "steamwebhelper", "steamwebhelper.sh"],
                        )),
                        "code" | "vscode" => Some(Bloqueio::new("VS Code", &["code"])),
                        _ => None,
                    };
                }
            }
        }

        add(
            self,
            &mut it,
            c,
            "Cache de miniaturas",
            vec![self.home(".cache/thumbnails")],
            Risco::Seguro,
            "Recriado ao abrir o gerenciador de arquivos.",
            None,
        );
        add(
            self,
            &mut it,
            c,
            "Lixeira",
            vec![self.home(".local/share/Trash")],
            Risco::Revisar,
            "Confira se não tem nada que você queira recuperar.",
            Some(vec!["gio trash --empty".into()]),
        );
        crate::espaco::so_comando(&mut it, "Lixeira");

        // Caches de dev.
        add(
            self,
            &mut it,
            c,
            "Cache do npm",
            vec![self.home(".npm/_cacache")],
            Risco::Seguro,
            d,
            Some(vec!["npm cache clean --force".into()]),
        );
        add(
            self,
            &mut it,
            c,
            "Cache do Yarn",
            vec![self.home(".cache/yarn")],
            Risco::Seguro,
            d,
            Some(vec!["yarn cache clean".into()]),
        );
        add(
            self,
            &mut it,
            c,
            "Store do pnpm",
            vec![self.home(".local/share/pnpm/store")],
            Risco::Seguro,
            "O comando `pnpm store prune` remove só os pacotes que nenhum projeto usa; apagar a pasta quebraria os node_modules (hardlinks).",
            Some(vec!["pnpm store prune".into()]),
        );
        crate::espaco::so_comando(&mut it, "Store do pnpm");
        crate::espaco::add_so_comando(
            self,
            &mut it,
            c,
            "Cache do uv",
            vec![self.home(".cache/uv")],
            "Remove só o que não é mais usado; o uv baixa de novo quando precisar.",
            "uv cache prune",
        );
        crate::espaco::add_so_comando(
            self,
            &mut it,
            c,
            "Pacotes do conda",
            vec![
                self.home("miniconda3/pkgs"),
                self.home("anaconda3/pkgs"),
                self.home("miniforge3/pkgs"),
                self.home("mambaforge/pkgs"),
            ],
            "Remove pacotes e tarballs não usados; nunca use `-f`.",
            "conda clean --all",
        );
        crate::espaco::add_so_comando(
            self,
            &mut it,
            c,
            "Cache do bun",
            vec![self.home(".bun/install/cache")],
            "O bun baixa de novo quando precisar.",
            "bun pm cache rm",
        );
        crate::espaco::add_so_comando(
            self,
            &mut it,
            c,
            "Cache do poetry",
            vec![self.home(".cache/pypoetry")],
            "O poetry baixa de novo quando precisar; veja outros caches com `poetry cache list`.",
            "poetry cache clear --all pypi",
        );
        crate::espaco::add_so_comando(
            self,
            &mut it,
            c,
            "Pacotes do NuGet",
            vec![self.home(".nuget/packages")],
            "O dotnet restaura de novo no próximo build.",
            "dotnet nuget locals all --clear",
        );
        add(
            self,
            &mut it,
            c,
            "Cache do pip",
            vec![self.home(".cache/pip")],
            Risco::Seguro,
            d,
            Some(vec!["pip cache purge".into()]),
        );
        add(
            self,
            &mut it,
            c,
            "Cache do Cargo (registry)",
            vec![
                self.home(".cargo/registry/cache"),
                self.home(".cargo/registry/src"),
                self.home(".cargo/git/checkouts"),
            ],
            Risco::Seguro,
            d,
            None,
        );
        add(
            self,
            &mut it,
            c,
            "Cache de build do Go",
            vec![self.home(".cache/go-build")],
            Risco::Seguro,
            d,
            Some(vec!["go clean -cache".into()]),
        );
        add(
            self,
            &mut it,
            c,
            "Módulos do Go",
            vec![self.home("go/pkg/mod")],
            Risco::Revisar,
            "Próximo build Go baixa tudo de novo.",
            Some(vec!["go clean -modcache".into()]),
        );
        crate::espaco::so_comando(&mut it, "Módulos do Go");
        add(
            self,
            &mut it,
            c,
            "Cache do Gradle",
            vec![self.home(".gradle/caches")],
            Risco::Revisar,
            "Próximo build Java/Android vai demorar mais.",
            None,
        );
        add(
            self,
            &mut it,
            c,
            "Repositório local do Maven",
            vec![self.home(".m2/repository")],
            Risco::Revisar,
            "Próximo build Maven baixa tudo de novo.",
            None,
        );
        for s in self.pastas_steam() {
            it.extend(crate::steam::itens(self, &s));
        }
        it
    }

    fn varrer_sistema(&self) -> Vec<Item> {
        let mut it = Vec::new();
        let s = Secao::Sistema;
        if self.externo {
            it.extend(item_coredumps(Path::new("/var/lib/systemd/coredump")));
            it.extend(item_kernels_antigos());
            it.extend(item_flatpak_sem_uso());
            if let Some(b) = saida("journalctl", &["--disk-usage"]).and_then(|o| parse_journal(&o))
            {
                it.push(Item {
                    secao: s,
                    nome: "Logs do journald".into(),
                    detalhe: "/var/log/journal".into(),
                    tamanho: Some(b),
                    risco: Risco::Seguro,
                    nota: "Só o histórico de logs. Precisa de sudo.".into(),
                    comandos: vec!["sudo journalctl --vacuum-size=200M".into()],
                    caminhos: Vec::new(),
                    so_conteudo: false,
                    acao_admin: Some(AcaoAdmin::VacuumJournal),
                    bloqueado: None,
                    mantido: None,
                    uso_meses: None,
                    steam: None,
                    launcher: None,
                    bloqueio: None,
                });
            }
        }
        // Só comando (sem ação nem caminho): o app nunca executa `snap`.
        if self.raiz_snap.is_dir() {
            it.push(Item {
                secao: s,
                nome: "Revisões antigas de snaps".into(),
                detalhe: "snap list --all (as marcadas como disabled)".into(),
                tamanho: None,
                risco: Risco::Revisar,
                nota: "Remove só revisões desativadas; as em uso ficam. Precisa de sudo.".into(),
                comandos: vec![
                    "snap list --all | awk '/disabled/{print $1, $3}' | while read -r nome rev; do sudo snap remove \"$nome\" --revision=\"$rev\"; done".into(),
                ],
                caminhos: Vec::new(),
                so_conteudo: false,
                acao_admin: None,
                bloqueio: None,
                bloqueado: None,
                mantido: None,
                uso_meses: None,
                steam: None,
                launcher: None,
            });
        }
        for (nome, sub, cmd, ger) in [
            (
                "Cache de pacotes do DNF",
                "dnf",
                "sudo dnf clean all",
                Gerenciador::Dnf,
            ),
            (
                "Cache de pacotes do APT",
                "apt",
                "sudo apt clean",
                Gerenciador::Apt,
            ),
            (
                "Cache de pacotes do Pacman",
                "pacman",
                "sudo pacman -Sc",
                Gerenciador::Pacman,
            ),
        ] {
            let p = self.var_cache.join(sub);
            let n = it.len();
            add(
                self,
                &mut it,
                s,
                nome,
                vec![Some(p)],
                Risco::Seguro,
                "Só pacotes baixados; os instalados e os kernels não são tocados. Precisa de sudo.",
                Some(vec![cmd.into()]),
            );
            if let Some(i) = it.get_mut(n) {
                i.acao_admin = Some(AcaoAdmin::LimparCachePacotes(ger));
            }
        }
        it
    }
}

/// Onde os programas elevados são procurados (nunca o PATH do usuário).
const DIRS_SISTEMA: [&str; 4] = ["/usr/bin", "/usr/sbin", "/bin", "/sbin"];

/// Pacote dono do arquivo: `rpm -qf`, `dpkg -S` ou `pacman -Qo` (o primeiro gerenciador
/// que existir responde). Executável ausente ou sem gerenciador = `Desconhecida`.
fn procedencia_pacote(exe: &str) -> Procedencia {
    use std::sync::OnceLock;
    static GER: OnceLock<Option<(&str, &[&str])>> = OnceLock::new();
    let ger = GER.get_or_init(|| {
        let tem = |c: &str| {
            std::env::var_os("PATH")
                .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(c).is_file()))
        };
        [
            ("rpm", &["-qf"][..]),
            ("dpkg", &["-S"][..]),
            ("pacman", &["-Qo"][..]),
        ]
        .into_iter()
        .find(|(c, _)| tem(c))
    });
    let (Some((cmd, flag)), true) = (ger, Path::new(exe).is_absolute() && Path::new(exe).exists())
    else {
        return Procedencia::Desconhecida;
    };
    // resolve links (/bin -> /usr/bin) para o gerenciador reconhecer o arquivo
    let real = fs::canonicalize(exe).map(|p| p.display().to_string());
    let alvo = real.as_deref().unwrap_or(exe);
    let mut args: Vec<&str> = flag.to_vec();
    args.push(alvo);
    procedencia_de(super::saida_status(cmd, &args, Duration::from_secs(3)))
}

/// Só afirma "sem pacote" quando o gerenciador respondeu (código ≠ 0) dentro do prazo.
fn procedencia_de(s: super::Saida) -> Procedencia {
    match s {
        super::Saida::Ok(_) => Procedencia::DePacote,
        super::Saida::Falhou => Procedencia::SemPacote,
        super::Saida::Indisponivel => Procedencia::Desconhecida,
    }
}

/// `Exec` sem caminho (`nextcloud --background`): procura nos diretórios do PATH.
fn resolver_no_path(exe: String, dirs: &[PathBuf]) -> String {
    if exe.contains('/') {
        return exe;
    }
    dirs.iter()
        .map(|d| d.join(&exe))
        .find(|p| p.is_file())
        .map_or(exe, |p| p.display().to_string())
}

fn dirs_path() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default()
}

/// Lê `*.desktop` de uma pasta de autostart. `usuario`: o comando de desabilitar edita o
/// próprio arquivo; no `/etc` ele cria a cópia no perfil do usuário.
fn ler_autostart(
    dir: &Path,
    origem: &str,
    usuario: Option<&Path>,
    substituidos: &[std::ffi::OsString],
    dirs: &[PathBuf],
    procedencia: &dyn Fn(&str) -> Procedencia,
) -> Vec<EntradaAutoinicio> {
    let mut v = Vec::new();
    let mut arqs: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "desktop"))
        .collect();
    arqs.sort();
    for p in arqs {
        // XDG: o arquivo do usuário com o MESMO NOME DE ARQUIVO substitui o do sistema
        if p.file_name()
            .is_some_and(|n| substituidos.iter().any(|s| s == n))
        {
            continue;
        }
        let Some((nome, exec, ativa)) = fs::read_to_string(&p)
            .ok()
            .and_then(|t| crate::autoinicio::parse_desktop(&t))
        else {
            continue;
        };
        let exe = crate::autoinicio::exec_desktop(&exec).map(|e| resolver_no_path(e, dirs));
        let marcar = |f: &Path| {
            format!(
                "sed -i '/^\\[Desktop Entry\\]/a Hidden=true' {}",
                sh_path(f)
            )
        };
        let desabilitar = match usuario {
            None => marcar(&p),
            Some(u) => {
                let destino = u.join(p.file_name().unwrap_or_default());
                format!(
                    "mkdir -p {} && cp {} {} && {}",
                    sh_path(u),
                    sh_path(&p),
                    sh_path(&destino),
                    marcar(&destino)
                )
            }
        };
        v.push(EntradaAutoinicio {
            nome,
            origem: origem.into(),
            procedencia: exe
                .as_deref()
                .map_or(Procedencia::Desconhecida, procedencia),
            comando: exec,
            executavel: exe,
            ativa,
            desabilitar,
        });
    }
    v
}

fn ler_systemd_usuario() -> Vec<EntradaAutoinicio> {
    let lim = Duration::from_secs(3);
    let Some(lista) = super::saida_com_timeout(
        "systemctl",
        &[
            "--user",
            "list-unit-files",
            "--state=enabled",
            "--no-legend",
        ],
        lim,
    ) else {
        return Vec::new();
    };
    crate::autoinicio::parse_systemctl(&lista)
        .into_iter()
        .map(|u| {
            let exe = super::saida_com_timeout(
                "systemctl",
                &["--user", "show", "-p", "ExecStart", &u],
                lim,
            )
            .and_then(|s| crate::autoinicio::parse_execstart(&s));
            EntradaAutoinicio {
                procedencia: exe
                    .as_deref()
                    .map_or(Procedencia::Desconhecida, procedencia_pacote),
                nome: u.clone(),
                origem: "systemd do usuário".into(),
                comando: exe.clone().unwrap_or_else(|| u.clone()),
                executavel: exe,
                ativa: true,
                desabilitar: format!("systemctl --user disable {}", sh_str(&u)),
            }
        })
        .collect()
}

impl Plataforma for Linux {
    fn nome(&self) -> &'static str {
        "linux"
    }

    fn is_admin(&self) -> bool {
        saida("id", &["-u"]).is_some_and(|o| o.trim() == "0")
    }

    fn nome_maquina(&self) -> String {
        fs::read_to_string("/proc/sys/kernel/hostname")
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "este PC".into())
    }

    fn data_hora(&self) -> String {
        saida("date", &["+%d/%m/%Y %H:%M"])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "data desconhecida".into())
    }

    fn pastas_ide(&self) -> crate::ferramentas::PastasIde {
        crate::ferramentas::PastasIde {
            jetbrains: self.home(".cache/JetBrains"),
            vscode: ["Code", "Code - Insiders", "VSCodium"]
                .iter()
                .filter_map(|p| self.home(&format!(".config/{p}/User/workspaceStorage")))
                .collect(),
        }
    }

    fn pasta_usuario(&self) -> Option<PathBuf> {
        self.home.clone()
    }

    fn pastas_protegidas(&self) -> &'static [&'static str] {
        PROTEGIDAS
    }

    fn programas_instalados(&self) -> Vec<ProgramaInstalado> {
        if !self.externo {
            return Vec::new();
        }
        let mut v = saida(
            "flatpak",
            &["list", "--app", "--columns=application,name,size"],
        )
        .map(|o| parse_flatpak(&o))
        .unwrap_or_default();
        if let Some(h) = &self.home {
            v.extend(listar_desktop(h));
        }
        v
    }

    fn apps_loja(&self) -> Vec<AppLoja> {
        Vec::new()
    }

    fn scanner_antivirus(&self) -> Option<crate::antivirus::Scanner> {
        if !self.externo {
            return None; // perfil falso (testes) nunca chama programa externo
        }
        super::clamav_em(&[Path::new("/usr/bin"), Path::new("/usr/local/bin")])
    }

    fn autoinicio(&self) -> Vec<EntradaAutoinicio> {
        if !self.externo {
            return Vec::new();
        }
        let user = self.home(".config/autostart");
        let dirs = dirs_path();
        let mut v = user
            .as_deref()
            .map(|d| {
                ler_autostart(
                    d,
                    "autostart do usuário",
                    None,
                    &[],
                    &dirs,
                    &procedencia_pacote,
                )
            })
            .unwrap_or_default();
        // nomes de arquivo do usuário (inclusive Hidden=true) escondem os do sistema
        let nomes: Vec<std::ffi::OsString> = user
            .iter()
            .flat_map(fs::read_dir)
            .flatten()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        v.extend(ler_autostart(
            Path::new("/etc/xdg/autostart"),
            "autostart do sistema (/etc/xdg)",
            user.as_deref(),
            &nomes,
            &dirs,
            &procedencia_pacote,
        ));
        v.extend(ler_systemd_usuario());
        v
    }

    fn usos_programas(&self) -> Vec<UsoPrograma> {
        let (true, Some(h)) = (self.externo, &self.home) else {
            return Vec::new();
        };
        let mi = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        usos_desktop(h, &mi)
    }

    fn processos(&self) -> Result<Vec<String>, String> {
        super::processos::listar()
    }
    fn caches_conhecidos(&self) -> Vec<Item> {
        self.varrer_caches()
    }

    fn limpezas_sistema(&self) -> Vec<Item> {
        self.varrer_sistema()
    }

    fn cmd_remover(&self, p: &Path) -> String {
        format!("rm -rf -- {}", sh_path(p))
    }

    fn cmd_limpar_conteudo(&self, p: &Path) -> String {
        format!("find {} -mindepth 1 -delete", sh_path(p))
    }

    fn cmd_desinstalar(&self, p: &ProgramaInstalado) -> Vec<String> {
        Some(p.uninstall.clone())
            .filter(|u| !u.is_empty())
            .into_iter()
            .collect()
    }

    fn raizes_limpeza(&self) -> Vec<PathBuf> {
        // /var/cache só para os itens de pacotes (dnf/apt/pacman); o resto é a pasta do usuário.
        self.home
            .iter()
            .cloned()
            .chain(["dnf", "apt", "pacman"].map(|s| self.var_cache.join(s)))
            .chain(
                self.pastas_steam()
                    .iter()
                    .flat_map(|s| crate::steam::raizes(s)),
            )
            .collect()
    }

    fn cmd_remover_app_loja(&self, _: &str) -> String {
        String::new()
    }

    fn elevar(&self, programa: &str, args: &[&str], limite: Duration) -> Result<(), String> {
        // perfil falso (testes) nunca eleva
        if !self.externo {
            return Err("elevação desligada no perfil falso".into());
        }
        let dirs = DIRS_SISTEMA.map(Path::new);
        let abs = super::resolver_em(&dirs, programa)?;
        let abs = abs.to_string_lossy();
        // o lançador também vem de dir do sistema (um pkexec falso no PATH roubaria a senha)
        let pkexec = super::resolver_em(&dirs, "pkexec")?;
        let pkexec = pkexec.to_string_lossy();
        match super::codigo_com_timeout(&pkexec, &[&[&*abs], args].concat(), limite)? {
            Some(0) => Ok(()),
            Some(126) => Err("autenticação cancelada ou recusada".into()),
            Some(127) => Err("sem autorização (pkexec recusou ou não está instalado)".into()),
            Some(c) => Err(format!("{programa} falhou (código {c})")),
            None => Err(format!("{programa} foi interrompido")),
        }
    }

    fn docker_df(&self) -> Option<String> {
        // perfil falso (testes) nunca chama programa externo
        self.externo.then(super::docker_df_real).flatten()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn falso(d: &Path) -> Linux {
        Linux {
            home: Some(d.join("home")),
            var_cache: d.join("var-cache"),
            externo: false,
            raiz_snap: d.join("sem-snap"),
        }
    }

    #[test]
    fn autostart_le_desktop_e_gera_comando_de_desabilitar() {
        let d = tempfile::tempdir().unwrap();
        let sis = d.path().join("etc");
        fs::create_dir_all(&sis).unwrap();
        fs::write(
            sis.join("a.desktop"),
            "[Desktop Entry]\nName=A\nExec=/tmp/agente %U\n",
        )
        .unwrap();
        fs::write(sis.join("b.txt"), "[Desktop Entry]\nExec=x\n").unwrap();
        let u = d.path().join("home/.config/autostart");
        let v = ler_autostart(&sis, "sistema", Some(&u), &[], &[], &|_| {
            Procedencia::SemPacote
        });
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].executavel.as_deref(), Some("/tmp/agente"));
        assert!(crate::autoinicio::revisar(&v[0]));
        assert!(v[0].desabilitar.contains("cp ") && v[0].desabilitar.contains("Hidden=true"));
        // só leitura: o arquivo do sistema continua intacto
        assert!(!fs::read_to_string(sis.join("a.desktop"))
            .unwrap()
            .contains("Hidden"));
        // perfil falso nunca chama programa externo
        assert!(falso(d.path()).autoinicio().is_empty());
        // mesmo nome de arquivo no usuário (Hidden=true) esconde a entrada do sistema
        let sub = [std::ffi::OsString::from("a.desktop")];
        assert!(ler_autostart(&sis, "sistema", Some(&u), &sub, &[], &|_| {
            Procedencia::SemPacote
        })
        .is_empty());
    }

    #[test]
    fn procedencia_so_afirma_sem_pacote_quando_o_gerenciador_respondeu() {
        use super::super::Saida;
        assert_eq!(procedencia_de(Saida::Ok("x".into())), Procedencia::DePacote);
        assert_eq!(procedencia_de(Saida::Falhou), Procedencia::SemPacote);
        assert_eq!(
            procedencia_de(Saida::Indisponivel),
            Procedencia::Desconhecida
        );
    }

    #[test]
    fn exec_sem_caminho_resolve_no_path() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("nextcloud"), "").unwrap();
        let dirs = [d.path().to_path_buf()];
        let r = resolver_no_path("nextcloud".into(), &dirs);
        assert!(Path::new(&r).ends_with("nextcloud") && Path::new(&r).is_file());
        assert_eq!(resolver_no_path("outro".into(), &dirs), "outro");
        assert_eq!(resolver_no_path("/opt/x".into(), &dirs), "/opt/x");
    }

    fn encher(p: PathBuf) {
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("x.bin"), vec![0u8; 2 * 1024 * 1024]).unwrap();
    }

    #[test]
    fn steam_orfas_so_pastas_orfas_com_bloqueio_e_na_lixeira() {
        let d = tempfile::tempdir().unwrap();
        let l = falso(d.path());
        let (steam, _) = crate::steam::testes::cena(&d.path().join("home/.local/share"));
        // a cena usa `Steam` como nome: confere que é a pasta que o Linux procura
        assert!(steam.ends_with("Steam"));
        let itens = crate::steam::itens(&l, &steam);
        let nomes: Vec<_> = itens.iter().map(|i| i.nome.as_str()).collect();
        assert_eq!(
            nomes,
            [
                "Steam órfã: Velho",
                "Steam órfã: 99",
                "Steam órfã: Velho2",
                "Steam órfã: 77"
            ]
        );
        for i in &itens {
            assert!(i.bloqueio.is_some() && !i.so_conteudo);
            assert_eq!(i.risco, Risco::Revisar);
            assert_eq!(
                crate::planejar::destino(i),
                crate::planejar::Destino::Lixeira
            );
            assert!(i.caminhos.iter().all(|p| p != &steam
                && !p.ends_with("steamapps")
                && crate::denylist::casa(p).is_none()));
        }
    }

    #[test]
    fn ide_e_android_no_perfil_falso() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        encher(h.join(".cache/JetBrains/PyCharm2023.1"));
        encher(h.join(".cache/JetBrains/PyCharm2024.1"));
        encher(h.join(".android/cache"));
        let l = falso(d.path());
        let it = crate::ferramentas::itens_ide(&l);
        assert_eq!(it.len(), 2);
        let jb = &it[0];
        assert!(jb.nome.ends_with("PyCharm2023.1") && jb.bloqueio.is_some());
        assert!(jb.caminhos[0].ends_with(".cache/JetBrains/PyCharm2023.1"));
        // dentro da allowlist (pasta do usuário)
        assert!(l
            .raizes_limpeza()
            .iter()
            .any(|r| jb.caminhos[0].starts_with(r)));
        assert!(h.join(".cache/JetBrains/PyCharm2024.1/x.bin").exists());
    }

    #[test]
    fn steam_acha_flatpak_sem_repetir_symlink_e_libera_biblioteca_externa() {
        let d = tempfile::tempdir().unwrap();
        let l = falso(d.path());
        let flat = d
            .path()
            .join("home/.var/app/com.valvesoftware.Steam/.local/share");
        let (steam, _) = crate::steam::testes::cena(&flat);
        assert_eq!(l.pastas_steam(), std::slice::from_ref(&steam));
        let nat = d.path().join("home/.local/share/Steam");
        fs::create_dir_all(nat.parent().unwrap()).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&steam, &nat).unwrap();
            let home_steam = d.path().join("home/.steam");
            fs::create_dir_all(&home_steam).unwrap();
            std::os::unix::fs::symlink(&nat, home_steam.join("steam")).unwrap();
            // nativa, .steam/steam (symlinks) e Flatpak: a mesma pasta, uma só entrada
            assert_eq!(l.pastas_steam().len(), 1);
        }
        assert!(l
            .raizes_limpeza()
            .iter()
            .any(|r| r.ends_with("steamapps/common")));
    }

    #[test]
    fn apt_conta_imagens_versionadas_e_rejeita_remocao_do_kernel_em_uso() {
        let plano = "Purg linux-image-6.1.0-30-amd64 [6.1.124]\n\
                     Remv linux-image-unsigned-6.1.0-31-amd64:amd64 [6.1.128]\n\
                     Purg linux-headers-6.1.0-30-amd64 [6.1.124]\n\
                     Purg linux-image-amd64 [6.1.128]";
        assert_eq!(parse_apt_kernels(plano, "6.1.0-32-amd64"), Some(2));
        assert_eq!(parse_apt_kernels(plano, "6.1.0-31-amd64"), None);
        assert_eq!(parse_apt_kernels("0 to remove", "6.1.0-32-amd64"), Some(0));
    }

    #[test]
    fn comando_dnf_inclui_apenas_kernels_antigos_com_versoes_seguras() {
        let instalados = "kernel-core 6.18.1-200.fc43.x86_64\n\
                          kernel-core 6.19.1-200.fc43.x86_64\n\
                          kernel-core 6.19.10-200.fc43.x86_64\n\
                          kernel-modules-core 6.19.1-200.fc43.x86_64\n\
                          kernel-core 6.19.2;echo";
        let (total, comando) = plano_rpm_kernels(instalados, "6.19.10-200.fc43.x86_64").unwrap();
        assert_eq!(total, 2);
        assert_eq!(
            comando,
            "sudo dnf --setopt=protect_running_kernel=True remove kernel-core-6.18.1-200.fc43.x86_64 kernel-core-6.19.1-200.fc43.x86_64"
        );
        assert!(plano_rpm_kernels(
            "kernel-core 6.19.10-200.fc43.x86_64",
            "6.19.10-200.fc43.x86_64"
        )
        .is_none());
    }

    #[test]
    fn comando_dnf_preserva_o_ultimo_kernel_quando_o_mais_antigo_esta_em_uso() {
        let instalados = "kernel-core 6.18.1-200.fc43.x86_64\n\
                          kernel-core 6.19.1-200.fc43.x86_64\n\
                          kernel-core 6.19.10-200.fc43.x86_64\n";
        let (total, comando) = plano_rpm_kernels(instalados, "6.18.1-200.fc43.x86_64").unwrap();
        assert_eq!(total, 1);
        assert_eq!(
            comando,
            "sudo dnf --setopt=protect_running_kernel=True remove kernel-core-6.19.1-200.fc43.x86_64"
        );
    }

    #[test]
    fn flatpak_soma_apenas_refs_de_runtime_validas() {
        let refs = "runtime/org.example.Platform/x86_64/42\t1024\n\
                    runtime/org.example.Platform.Locale/x86_64/42\t256\n\
                    app/org.example.App/x86_64/stable\t512\n\
                    runtime/incompleto\t64\n\
                    runtime/org.example.Sdk/x86_64/42\tinválido";
        assert_eq!(parse_flatpak_sem_uso(refs), (2, 1280));
        assert_eq!(parse_flatpak_sem_uso(""), (0, 0));
    }

    #[test]
    fn coredumps_so_sugere_limpeza_quando_ha_arquivos() {
        let d = tempfile::tempdir().unwrap();
        assert!(item_coredumps(d.path()).is_none());
        encher(d.path().to_owned());
        let item = item_coredumps(d.path()).unwrap();
        assert_eq!(item.tamanho, Some(2 * 1024 * 1024));
        assert_eq!(item.risco, Risco::Seguro);
        assert!(item.caminhos.is_empty() && item.acao_admin.is_none());
    }

    #[test]
    fn caches_de_usuario_e_dev_no_perfil_falso() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        for r in [
            ".cache/firefox",
            ".cache/mesa_shader_cache",
            ".cache/nvidia",
            ".cache/thumbnails",
            ".cache/pip",
            ".local/share/Trash/files",
            ".npm/_cacache",
            ".cargo/registry/cache",
            ".gradle/caches",
            ".m2/repository",
            "go/pkg/mod",
        ] {
            encher(h.join(r));
        }
        let l = falso(d.path());
        let it = l.caches_conhecidos();
        let n: Vec<&str> = it.iter().map(|i| i.nome.as_str()).collect();
        for esperado in [
            "Cache de firefox",
            "Cache de miniaturas",
            "Cache do pip",
            "Cache do npm",
            "Cache do Cargo (registry)",
            "Cache do Gradle",
            "Repositório local do Maven",
            "Módulos do Go",
        ] {
            assert!(n.contains(&esperado), "faltou {esperado}: {n:?}");
        }
        let lix = it.iter().find(|i| i.nome == "Lixeira").expect("lixeira");
        assert!(lix.caminhos.is_empty() && !lix.so_conteudo);
        assert_eq!(lix.comandos, ["gio trash --empty"]);
        let ff = it.iter().find(|i| i.nome == "Cache de firefox").unwrap();
        assert!(
            ff.so_conteudo && !ff.caminhos.is_empty(),
            "pasta de cache: só conteúdo"
        );
        // thumbnails/pip não duplicam na lista genérica
        assert!(!n.contains(&"Cache de thumbnails") && !n.contains(&"Cache de pip"));
        for nome in ["Cache de mesa_shader_cache", "Cache de nvidia"] {
            let i = it.iter().find(|i| i.nome == nome).expect(nome);
            assert_eq!(i.risco, Risco::Cuidado, "{nome}");
        }
        assert!(it
            .iter()
            .all(|i| i.detalhe.starts_with(d.path().to_str().unwrap())));
        // arquivos continuam lá (só leitura)
        assert!(h.join(".cache/firefox/x.bin").exists());
    }

    #[test]
    fn pnpm_e_go_mod_so_comando_e_pasta_intacta() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        encher(h.join(".local/share/pnpm/store"));
        encher(h.join("go/pkg/mod"));
        let it = falso(d.path()).caches_conhecidos();
        for (nome, cmd) in [
            ("Store do pnpm", "pnpm store prune"),
            ("Módulos do Go", "go clean -modcache"),
        ] {
            let i = it.iter().find(|i| i.nome == nome).expect(nome);
            assert!(i.caminhos.is_empty() && !i.so_conteudo, "{nome}");
            assert!(i.tamanho.is_some(), "{nome}: tamanho medido");
            assert_eq!(i.comandos, [cmd]);
        }
        assert!(h.join(".local/share/pnpm/store/x.bin").exists());
        assert!(h.join("go/pkg/mod/x.bin").exists());
    }

    #[test]
    fn caches_de_dev_extras_so_comando_e_ausente_nao_aparece() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        for r in [
            ".cache/uv",
            ".cache/pypoetry",
            "miniconda3/pkgs",
            ".bun/install/cache",
            ".nuget/packages",
        ] {
            encher(h.join(r));
        }
        let it = falso(d.path()).caches_conhecidos();
        for (nome, cmd) in [
            ("Cache do uv", "uv cache prune"),
            ("Pacotes do conda", "conda clean --all"),
            ("Cache do bun", "bun pm cache rm"),
            ("Cache do poetry", "poetry cache clear --all pypi"),
            ("Pacotes do NuGet", "dotnet nuget locals all --clear"),
        ] {
            let i = it.iter().find(|i| i.nome == nome).expect(nome);
            assert!(i.caminhos.is_empty() && !i.so_conteudo, "{nome}");
            assert!(i.tamanho.is_some(), "{nome}: tamanho medido");
            assert_eq!(i.comandos, [cmd]);
        }
        assert!(h.join(".cache/uv").join("x.bin").exists());
        let vazio = tempfile::tempdir().unwrap();
        let it = falso(vazio.path()).caches_conhecidos();
        assert!(!it
            .iter()
            .any(|i| i.nome == "Cache do uv" || i.nome == "Pacotes do conda"));
    }

    #[test]
    fn cache_de_pacotes_mede_so_o_do_perfil_falso() {
        let d = tempfile::tempdir().unwrap();
        encher(d.path().join("var-cache/dnf"));
        let it = falso(d.path()).limpezas_sistema();
        assert_eq!(it.len(), 1);
        assert_eq!(it[0].comandos, vec!["sudo dnf clean all"]);
        assert_eq!(
            it[0].acao_admin,
            Some(AcaoAdmin::LimparCachePacotes(Gerenciador::Dnf))
        );
        // perfil falso nunca eleva
        assert!(falso(d.path())
            .elevar("dnf", &["clean", "all"], Duration::from_secs(1))
            .is_err());
    }

    #[test]
    fn snap_so_comando_e_so_se_existir() {
        let d = tempfile::tempdir().unwrap();
        assert!(falso(d.path()).limpezas_sistema().is_empty());
        let mut l = falso(d.path());
        l.raiz_snap = d.path().join("snap");
        fs::create_dir_all(&l.raiz_snap).unwrap();
        let it = l.limpezas_sistema();
        assert_eq!(it.len(), 1);
        assert!(it[0].comandos[0].contains("disabled"));
        assert!(it[0].acao_admin.is_none() && it[0].caminhos.is_empty());
    }

    #[test]
    fn pacotes_e_kernel_nunca_sugeridos() {
        let d = tempfile::tempdir().unwrap();
        encher(d.path().join("var-cache/dnf"));
        encher(d.path().join("var-cache/apt"));
        encher(d.path().join("home/.cache/firefox"));
        let mut l = falso(d.path());
        l.raiz_snap = d.path().join("snap");
        fs::create_dir_all(&l.raiz_snap).unwrap();
        let mut todos = l.limpezas_sistema();
        todos.extend(l.caches_conhecidos());
        let proibido = [
            "autoremove",
            "purge",
            "remove kernel",
            "dnf remove",
            "apt remove",
            "apt-get remove",
            "pacman -R",
            "rpm -e",
            "oldinstallonly",
            "/boot",
            "/lib/modules",
            "/usr/lib",
        ];
        for i in &todos {
            for c in &i.comandos {
                assert!(!proibido.iter().any(|p| c.contains(p)), "{c}");
            }
            for p in &i.caminhos {
                assert!(p.starts_with(d.path()), "{p:?}");
            }
        }
        let r = l.raizes_limpeza();
        assert!(r.iter().all(|p| p.starts_with(d.path())));
        assert!(!r
            .iter()
            .any(|p| ["/boot", "/usr", "/lib"].iter().any(|x| p.starts_with(x))));
    }

    #[test]
    fn mountinfo_noatime_pega_a_montagem_mais_especifica() {
        let mi = "20 1 8:1 / / rw,relatime - ext4 /dev/sda1 rw\n\
                  30 20 8:2 / /home rw,noatime - ext4 /dev/sda2 rw\n\
                  40 30 8:3 / /home/x/apps rw,relatime - ext4 /dev/sda3 rw";
        assert!(montagem_noatime(mi, Path::new("/home/y/app")));
        assert!(!montagem_noatime(mi, Path::new("/home/x/apps/a.AppImage")));
        assert!(!montagem_noatime(mi, Path::new("/opt/a")));
        assert!(montagem_noatime("", Path::new("/opt/a"))); // sem dado = não confiar
    }

    #[test]
    fn programas_so_do_usuario() {
        let d = tempfile::tempdir().unwrap();
        let apps = d.path().join("home/.local/share/applications");
        fs::create_dir_all(&apps).unwrap();
        fs::write(
            apps.join("a.desktop"),
            "[Desktop Entry]\nName=Meu App\nExec=/opt/x\n",
        )
        .unwrap();
        fs::write(
            apps.join("b.desktop"),
            "[Desktop Entry]\nName=Oculto\nNoDisplay=true\n",
        )
        .unwrap();
        let v = listar_desktop(&d.path().join("home"));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].nome, "Meu App");
        assert_eq!(v[0].tamanho, None);
    }

    #[test]
    fn resolucao_so_nos_diretorios_dados() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(b.join("dnf"), "").unwrap();
        fs::write(a.join("dnf"), "").unwrap();
        let r = super::super::resolver_em(&[&a, &b], "dnf").unwrap();
        assert_eq!(r, a.join("dnf"), "primeiro da ordem vence");
        assert!(super::super::resolver_em(&[&a, &b], "nada").is_err());
        assert!(super::super::resolver_em(&[&a], "../b/dnf").is_err());
    }

    #[test]
    fn parsers() {
        assert_eq!(
            parse_journal("Archived and active journals take up 1.5G in the file system."),
            Some(3 << 29)
        );
        assert_eq!(parse_tamanho("140.0 kB"), Some(143360));
        assert_eq!(parse_tamanho("2,0\u{a0}MB"), Some(2 << 20));
        assert_eq!(parse_tamanho("lixo"), None);
        let v = parse_flatpak("org.x.App\tX App\t1.0 GB\n");
        assert_eq!(v[0].tamanho, Some(1 << 30));
        assert_eq!(v[0].uninstall, "flatpak uninstall -y 'org.x.App'");
    }

    #[test]
    fn comandos_escapam_aspas() {
        let l = falso(Path::new("/x"));
        assert_eq!(l.cmd_remover(Path::new("/a/b'c")), r"rm -rf -- '/a/b'\''c'");
    }
}
