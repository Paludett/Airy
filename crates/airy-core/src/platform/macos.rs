//! Plataforma macOS: mede caches e Xcode na pasta do usuário e sugere comandos em texto.
//! Compila em qualquer SO (só `cfg` em `platform::atual`). O app nunca roda `brew`/`xcrun`:
//! são itens só-comando. Nada de apps da Apple, `/System`, `/Library` nem dados de apps
//! (Containers, Application Support): nunca medidos nem na allowlist.

use super::linux::{saida, sh_path};
use super::Plataforma;
use crate::autoinicio::{EntradaAutoinicio, Procedencia};
use crate::espaco::{add, so_comando};
use crate::model::{Item, Risco, Secao};
use crate::processos::Bloqueio;
use crate::programas::{AppLoja, ProgramaInstalado, UsoPrograma};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `home` e `externo` existem para os testes usarem perfil falso (sem tocar o disco real
/// nem chamar xcrun/brew/tccutil).
pub struct MacOs {
    home: Option<PathBuf>,
    externo: bool,
}

impl MacOs {
    fn pasta_steam(&self) -> Option<PathBuf> {
        self.home("Library/Application Support/Steam")
            .filter(|p| p.is_dir())
    }

    pub fn new() -> Self {
        MacOs {
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty()),
            externo: true,
        }
    }

    fn home(&self, rel: &str) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join(rel))
    }
}

/// Info.plist do bundle → `CFBundleIdentifier` e nome. XML lido direto; binário cai no
/// `plutil -convert xml1` (só com `externo`).
fn ler_info_plist(app: &Path, externo: bool) -> HashMap<String, String> {
    let info = app.join("Contents/Info.plist");
    let m = fs::read_to_string(&info)
        .map(|t| crate::autoinicio::parse_plist(&t))
        .unwrap_or_default();
    if m.contains_key("CFBundleIdentifier") || !externo || !info.is_file() {
        return m;
    }
    super::saida_com_timeout(
        "plutil",
        &["-convert", "xml1", "-o", "-", &info.display().to_string()],
        Duration::from_secs(5),
    )
    .map(|t| crate::autoinicio::parse_plist(&t))
    .unwrap_or_default()
}

impl MacOs {
    /// Apps de terceiros em `/Applications` e `~/Applications` (nunca `com.apple.*`).
    /// O perfil falso só olha o `Applications` do home falso.
    fn apps_instalados(&self) -> Vec<(String, PathBuf)> {
        let mut dirs: Vec<PathBuf> = self.home("Applications").into_iter().collect();
        if self.externo {
            dirs.insert(0, PathBuf::from("/Applications"));
        }
        let mut v = Vec::new();
        for d in dirs {
            let mut apps: Vec<PathBuf> = fs::read_dir(&d)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "app") && p.is_dir())
                .collect();
            apps.sort();
            for app in apps {
                let m = ler_info_plist(&app, self.externo);
                // Sem identificador legível não dá para provar que não é da Apple: fica fora.
                let Some(id) = m.get("CFBundleIdentifier") else {
                    continue;
                };
                if id.to_lowercase().starts_with("com.apple.") {
                    continue;
                }
                let nome = m
                    .get("CFBundleDisplayName")
                    .or_else(|| m.get("CFBundleName"))
                    .cloned()
                    .unwrap_or_else(|| {
                        app.file_stem().unwrap_or_default().to_string_lossy().into()
                    });
                v.push((nome, app));
            }
        }
        v
    }
}

impl Default for MacOs {
    fn default() -> Self {
        Self::new()
    }
}

const PROTEGIDAS: &[&str] = &["library", "applications", "go", "miniconda3", "anaconda3"];

/// Única allowlist da limpeza (relativa ao home): os itens só usam estes caminhos.
const RAIZES: &[&str] = &[
    "Library/Caches",
    "Library/Logs",
    "Library/Developer/Xcode/DerivedData",
    "Library/Developer/Xcode/Archives",
    "Library/Developer/Xcode/iOS DeviceSupport",
    "Library/Application Support/MobileSync/Backup",
    ".npm/_cacache",
    ".cargo/registry",
    ".cargo/git/checkouts",
    ".gradle/caches",
    ".m2/repository",
    "go/pkg/mod",
    ".android/cache",
];

/// Caches com item próprio (Homebrew) ou que não se sugere apagar à mão.
const CACHE_PROPRIO: &[&str] = &["homebrew"];

/// Sem Full Disk Access, ler pastas protegidas (TCC.db, Mail) falha com permissão negada.
fn sem_acesso_total(home: &Path) -> bool {
    let negado =
        |r: std::io::Result<()>| r.is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    negado(fs::File::open(home.join("Library/Application Support/com.apple.TCC/TCC.db")).map(drop))
        || negado(fs::read_dir(home.join("Library/Mail")).map(drop))
}

impl MacOs {
    fn varrer_caches(&self) -> Vec<Item> {
        let mut it = Vec::new();
        let c = Secao::Caches;
        let d = "Recriado quando o programa precisar.";

        // Uma entrada por app em ~/Library/Caches; os da Apple (com.apple.*) ficam de fora.
        if let Some(cache) = self.home("Library/Caches") {
            let mut subs: Vec<_> = fs::read_dir(&cache)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.path().is_dir())
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    !n.starts_with("com.apple.") && !CACHE_PROPRIO.contains(&n.as_str())
                })
                .collect();
            subs.sort_by_key(|e| e.file_name());
            for e in subs {
                let nome = e.file_name().to_string_lossy().into_owned();
                if let Some(item) = add(
                    self,
                    &mut it,
                    c,
                    &format!("Cache de {nome}"),
                    vec![Some(e.path())],
                    Risco::Seguro,
                    d,
                    None,
                ) {
                    item.bloqueio = match nome.to_ascii_lowercase().as_str() {
                        "com.google.chrome" | "google" => Some(Bloqueio::new(
                            "Chrome",
                            &["google chrome", "google chrome helper"],
                        )),
                        "com.microsoft.edgemac" => Some(Bloqueio::new(
                            "Edge",
                            &["microsoft edge", "microsoft edge helper"],
                        )),
                        "com.brave.browser" | "bravesoftware" => Some(Bloqueio::new(
                            "Brave",
                            &["brave browser", "brave browser helper"],
                        )),
                        "org.mozilla.firefox" | "firefox" => {
                            Some(Bloqueio::new("Firefox", &["firefox", "firefox-bin"]))
                        }
                        "com.hnc.discord" | "discord" => {
                            Some(Bloqueio::new("Discord", &["discord", "discord helper"]))
                        }
                        "com.spotify.client" | "spotify" => {
                            Some(Bloqueio::new("Spotify", &["spotify", "spotify helper"]))
                        }
                        "com.valvesoftware.steam" | "steam" => Some(Bloqueio::new(
                            "Steam",
                            &["steam", "steam_osx", "steamwebhelper"],
                        )),
                        "com.microsoft.vscode" | "code" => Some(Bloqueio::new(
                            "VS Code",
                            &["code", "code helper", "visual studio code"],
                        )),
                        "com.operasoftware.operagx" => {
                            Some(Bloqueio::new("Opera GX", &["opera gx", "opera gx helper"]))
                        }
                        _ => None,
                    };
                }
            }
        }
        add(
            self,
            &mut it,
            c,
            "Logs de apps",
            vec![self.home("Library/Logs")],
            Risco::Seguro,
            "Só histórico de logs; os apps criam de novo.",
            None,
        );
        add(
            self,
            &mut it,
            c,
            "Lixeira",
            vec![self.home(".Trash")],
            Risco::Revisar,
            "Confira se não tem nada que você queira recuperar.",
            Some(vec![
                r#"osascript -e 'tell application "Finder" to empty the trash'"#.into(),
            ]),
        );
        so_comando(&mut it, "Lixeira");
        add(
            self,
            &mut it,
            c,
            "Cache do Homebrew",
            vec![self.home("Library/Caches/Homebrew")],
            Risco::Seguro,
            "Só downloads antigos; os pacotes instalados ficam.",
            Some(vec!["brew cleanup".into()]),
        );
        so_comando(&mut it, "Cache do Homebrew");

        // Xcode.
        for (nome, rel, risco, nota) in [
            (
                "Xcode: DerivedData",
                "Library/Developer/Xcode/DerivedData",
                Risco::Seguro,
                "Artefatos de build; o Xcode recria no próximo build.",
            ),
            (
                "Xcode: Archives",
                "Library/Developer/Xcode/Archives",
                Risco::Revisar,
                "Builds arquivados para publicação: confira antes, não dá para recriar o mesmo.",
            ),
            (
                "Xcode: iOS DeviceSupport",
                "Library/Developer/Xcode/iOS DeviceSupport",
                Risco::Seguro,
                "Símbolos de aparelhos; baixados de novo ao conectar o iPhone.",
            ),
        ] {
            add(
                self,
                &mut it,
                c,
                nome,
                vec![self.home(rel)],
                risco,
                nota,
                None,
            );
        }

        // Só comando: o app nunca executa `xcrun`.
        if self
            .home("Library/Developer/CoreSimulator")
            .is_some_and(|p| p.is_dir())
        {
            it.push(Item {
                secao: c,
                nome: "Simuladores indisponíveis do Xcode".into(),
                detalhe: "xcrun simctl delete unavailable".into(),
                tamanho: None,
                risco: Risco::Revisar,
                nota: "Remove só simuladores de runtimes que não existem mais.".into(),
                comandos: vec!["xcrun simctl delete unavailable".into()],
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

        // Caches de dev.
        for (nome, rels, risco, nota, cmd) in [
            (
                "Cache do npm",
                vec![".npm/_cacache"],
                Risco::Seguro,
                d,
                Some("npm cache clean --force"),
            ),
            (
                "Store do pnpm",
                vec!["Library/pnpm/store"],
                Risco::Seguro,
                "O comando `pnpm store prune` remove só os pacotes que nenhum projeto usa; apagar a pasta quebraria os node_modules (hardlinks).",
                Some("pnpm store prune"),
            ),
            (
                "Cache do Cargo (registry)",
                vec![
                    ".cargo/registry/cache",
                    ".cargo/registry/src",
                    ".cargo/git/checkouts",
                ],
                Risco::Seguro,
                d,
                None,
            ),
            (
                "Cache do Gradle",
                vec![".gradle/caches"],
                Risco::Revisar,
                "Próximo build Java/Android vai demorar mais.",
                None,
            ),
            (
                "Repositório local do Maven",
                vec![".m2/repository"],
                Risco::Revisar,
                "Próximo build Maven baixa tudo de novo.",
                None,
            ),
            (
                "Módulos do Go",
                vec!["go/pkg/mod"],
                Risco::Revisar,
                "Próximo build Go baixa tudo de novo.",
                Some("go clean -modcache"),
            ),
        ] {
            add(
                self,
                &mut it,
                c,
                nome,
                rels.into_iter().map(|r| self.home(r)).collect(),
                risco,
                nota,
                cmd.map(|c| vec![c.to_string()]),
            );
        }
        so_comando(&mut it, "Store do pnpm");
        so_comando(&mut it, "Módulos do Go");
        crate::espaco::add_so_comando(
            self,
            &mut it,
            c,
            "Cache do uv",
            vec![self.home("Library/Caches/uv")],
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
            vec![self.home("Library/Caches/pypoetry")],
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
        if let Some(s) = self.pasta_steam() {
            it.extend(crate::steam::itens(self, &s));
        }
        it.extend(crate::backups_ios::itens_backups(
            self,
            &self
                .home("Library/Application Support/MobileSync/Backup")
                .into_iter()
                .collect::<Vec<_>>(),
        ));
        it
    }

    #[cfg(test)]
    pub(crate) fn de_teste(home: &Path) -> Self {
        MacOs {
            home: Some(home.to_path_buf()),
            externo: false,
        }
    }
}

/// `codesign --verify --strict` (assinatura íntegra) e `spctl --assess` (política do
/// Gatekeeper). Os dois imprimem nada no stdout: sucesso = `Some`. Arquivo ausente = não verificado.
fn procedencia_assinatura(exe: &str) -> Procedencia {
    if !Path::new(exe).exists() {
        return Procedencia::Desconhecida;
    }
    let lim = Duration::from_secs(5);
    let ok = super::saida_com_timeout("codesign", &["--verify", "--strict", exe], lim).is_some()
        && super::saida_com_timeout("spctl", &["--assess", "--type", "execute", exe], lim)
            .is_some();
    if ok {
        Procedencia::Assinado
    } else {
        Procedencia::NaoAssinado
    }
}

/// `*.plist` de uma pasta de LaunchAgents/Daemons (plist binário é ignorado).
fn ler_launchd(
    dir: &Path,
    origem: &str,
    procedencia: &dyn Fn(&str) -> Procedencia,
) -> Vec<EntradaAutoinicio> {
    let mut arqs: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "plist"))
        .collect();
    arqs.sort();
    let mut v = Vec::new();
    for p in arqs {
        let Some(m) = fs::read_to_string(&p)
            .ok()
            .map(|t| crate::autoinicio::parse_plist(&t))
        else {
            continue;
        };
        let Some(exe) = m
            .get("ProgramArguments")
            .or_else(|| m.get("Program"))
            .cloned()
        else {
            continue;
        };
        let ativa = m.get("Disabled").is_none_or(|d| d != "true");
        v.push(EntradaAutoinicio {
            nome: m
                .get("Label")
                .cloned()
                .unwrap_or_else(|| p.file_stem().unwrap_or_default().to_string_lossy().into()),
            origem: origem.into(),
            procedencia: procedencia(&exe),
            comando: exe.clone(),
            executavel: Some(exe),
            ativa,
            desabilitar: format!("launchctl unload -w {}", sh_path(&p)),
        });
    }
    v
}

impl Plataforma for MacOs {
    fn nome(&self) -> &'static str {
        "macos"
    }

    fn is_admin(&self) -> bool {
        saida("id", &["-u"]).is_some_and(|o| o.trim() == "0")
    }

    fn nome_maquina(&self) -> String {
        saida("scutil", &["--get", "ComputerName"])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "este Mac".into())
    }

    fn data_hora(&self) -> String {
        saida("date", &["+%d/%m/%Y %H:%M"])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "data desconhecida".into())
    }

    fn pastas_ide(&self) -> crate::ferramentas::PastasIde {
        crate::ferramentas::PastasIde {
            jetbrains: self.home("Library/Caches/JetBrains"),
            // VS Code (Application Support) fica de fora: a allowlist do macOS nunca o inclui.
            vscode: Vec::new(),
        }
    }

    fn pasta_usuario(&self) -> Option<PathBuf> {
        self.home.clone()
    }

    fn pastas_protegidas(&self) -> &'static [&'static str] {
        PROTEGIDAS
    }

    fn raizes_limpeza(&self) -> Vec<PathBuf> {
        let steam = self.pasta_steam();
        RAIZES
            .iter()
            .filter_map(|r| self.home(r))
            .chain(steam.iter().flat_map(|s| crate::steam::raizes(s)))
            .collect()
    }

    fn programas_instalados(&self) -> Vec<ProgramaInstalado> {
        self.apps_instalados()
            .into_iter()
            .map(|(nome, app)| ProgramaInstalado {
                nome,
                fabricante: String::new(),
                tamanho: Some(crate::util::tamanho(&app)), // só aqui: medir bundle é caro
                uninstall: app.display().to_string(),
                quiet_uninstall: String::new(),
            })
            .collect()
    }

    fn usos_programas(&self) -> Vec<UsoPrograma> {
        if !self.externo {
            return Vec::new(); // perfil falso (testes) nunca chama mdls
        }
        self.apps_instalados()
            .into_iter()
            .filter_map(|(nome, app)| {
                let s = super::saida_com_timeout(
                    "mdls",
                    &[
                        "-raw",
                        "-name",
                        "kMDItemLastUsedDate",
                        &app.display().to_string(),
                    ],
                    Duration::from_secs(5),
                )?;
                Some(UsoPrograma {
                    caminho: format!("{} {nome}", app.display()).to_lowercase(),
                    exato: true,
                    quando: crate::programas::parse_mdls_data(&s)?,
                })
            })
            .collect()
    }

    fn apps_loja(&self) -> Vec<AppLoja> {
        Vec::new()
    }

    fn processos(&self) -> Result<Vec<String>, String> {
        super::processos::listar()
    }
    fn caches_conhecidos(&self) -> Vec<Item> {
        self.varrer_caches()
    }

    fn limpezas_sistema(&self) -> Vec<Item> {
        self.snapshots_locais()
            .and_then(|s| crate::backups_ios::item_snapshots(&s))
            .into_iter()
            .collect()
    }

    fn snapshots_locais(&self) -> Option<String> {
        if !self.externo {
            return None;
        }
        super::saida_com_timeout(
            "tmutil",
            &["listlocalsnapshots", "/"],
            Duration::from_secs(10),
        )
    }

    fn cmd_remover(&self, p: &Path) -> String {
        format!("rm -rf -- {}", sh_path(p))
    }

    fn cmd_limpar_conteudo(&self, p: &Path) -> String {
        format!("find {} -mindepth 1 -delete", sh_path(p))
    }

    /// Só texto: mover o `.app` para a Lixeira pelo Finder. O app nunca executa.
    fn cmd_desinstalar(&self, p: &ProgramaInstalado) -> Vec<String> {
        if p.uninstall.is_empty() {
            return Vec::new();
        }
        let as_str = p.uninstall.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("tell application \"Finder\" to delete POSIX file \"{as_str}\"");
        vec![format!("osascript -e {}", super::linux::sh_str(&script))]
    }

    fn cmd_remover_app_loja(&self, _: &str) -> String {
        String::new()
    }

    fn scanner_antivirus(&self) -> Option<crate::antivirus::Scanner> {
        if !self.externo {
            return None; // perfil falso (testes) nunca chama programa externo
        }
        super::clamav_em(&[
            Path::new("/usr/bin"),
            Path::new("/usr/local/bin"),
            Path::new("/opt/homebrew/bin"),
        ])
    }

    fn autoinicio(&self) -> Vec<EntradaAutoinicio> {
        if !self.externo {
            return Vec::new();
        }
        let mut v = Vec::new();
        if let Some(d) = self.home("Library/LaunchAgents") {
            v.extend(ler_launchd(
                &d,
                "LaunchAgents do usuário",
                &procedencia_assinatura,
            ));
        }
        for (d, o) in [
            ("/Library/LaunchAgents", "LaunchAgents do sistema"),
            ("/Library/LaunchDaemons", "LaunchDaemons do sistema"),
        ] {
            v.extend(ler_launchd(Path::new(d), o, &procedencia_assinatura));
        }
        v
    }

    fn docker_df(&self) -> Option<String> {
        self.externo.then(super::docker_df_real).flatten()
    }

    fn elevar(&self, _: &str, _: &[&str], _: Duration) -> Result<(), String> {
        Err("elevação sem suporte neste sistema".into())
    }

    fn orientacao_permissao(&self) -> Option<String> {
        let h = self.home.as_ref().filter(|_| self.externo)?;
        sem_acesso_total(h).then(|| {
            "Sem Acesso Total ao Disco, parte dos caches e logs não é medida. Para liberar: \
             Ajustes do Sistema → Privacidade e Segurança → Acesso Total ao Disco → ative o Airy \
             e reabra o app."
                .into()
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn launchd_le_plist_e_gera_unload() {
        let d = tempfile::tempdir().unwrap();
        fs::write(
            d.path().join("a.plist"),
            "<plist><dict><key>Label</key><string>com.x.a</string><key>ProgramArguments</key><array><string>/tmp/a</string></array><key>Disabled</key><true/></dict></plist>",
        )
        .unwrap();
        fs::write(
            d.path().join("b.plist"),
            "<plist><dict><key>Label</key><string>sem</string></dict></plist>",
        )
        .unwrap();
        let v = ler_launchd(d.path(), "teste", &|_| Procedencia::NaoAssinado);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].nome, "com.x.a");
        assert!(!v[0].ativa);
        assert!(v[0].desabilitar.starts_with("launchctl unload -w "));
        assert!(falso(d.path()).autoinicio().is_empty());
    }

    fn app_falso(home: &Path, pasta: &str, id: &str, nome: &str) {
        let c = home.join("Applications").join(pasta).join("Contents");
        fs::create_dir_all(&c).unwrap();
        fs::write(
            c.join("Info.plist"),
            format!("<plist><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleName</key><string>{nome}</string></dict></plist>"),
        )
        .unwrap();
        fs::write(c.join("x.bin"), vec![0u8; 1024]).unwrap();
    }

    #[test]
    fn apps_de_terceiros_entram_e_os_da_apple_nunca() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        app_falso(&h, "Slack.app", "com.tinyspeck.slackmacgap", "Slack");
        app_falso(&h, "Safari.app", "com.Apple.Safari", "Safari");
        app_falso(&h, "Quebrado.app", "", "x");
        fs::write(
            h.join("Applications/Quebrado.app/Contents/Info.plist"),
            "bin",
        )
        .unwrap();
        let m = falso(d.path());
        let v = m.programas_instalados();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].nome, "Slack");
        assert!(v[0].tamanho.unwrap() >= 1024);
        assert!(m.usos_programas().is_empty()); // perfil falso nunca chama mdls
        let cmd = m.cmd_desinstalar(&v[0]);
        assert!(cmd[0].starts_with("osascript -e "));
        assert!(cmd[0].contains("Finder") && cmd[0].contains("Slack.app"));
    }

    fn falso(d: &Path) -> MacOs {
        MacOs {
            home: Some(d.join("home")),
            externo: false,
        }
    }

    fn encher(p: PathBuf) {
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("x.bin"), vec![0u8; 2 * 1024 * 1024]).unwrap();
    }

    #[test]
    fn caches_de_dev_extras_so_comando_e_ausente_nao_aparece() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        for r in [
            "Library/Caches/uv",
            "Library/Caches/pypoetry",
            "anaconda3/pkgs",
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
        assert!(h.join("Library/Caches/uv").join("x.bin").exists());
        let vazio = tempfile::tempdir().unwrap();
        let it = falso(vazio.path()).caches_conhecidos();
        assert!(!it
            .iter()
            .any(|i| i.nome == "Cache do uv" || i.nome == "Pacotes do conda"));
    }

    #[test]
    fn caches_xcode_e_brew_no_perfil_falso() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        for r in [
            "Library/Caches/com.spotify.client",
            "Library/Caches/Homebrew",
            "Library/Logs/app",
            ".Trash",
            "Library/Developer/Xcode/DerivedData/p",
            "Library/Developer/Xcode/Archives/a",
            "Library/Developer/Xcode/iOS DeviceSupport/i",
            ".npm/_cacache",
        ] {
            encher(h.join(r));
        }
        fs::create_dir_all(h.join("Library/Developer/CoreSimulator")).unwrap();
        let it = falso(d.path()).caches_conhecidos();
        let n: Vec<&str> = it.iter().map(|i| i.nome.as_str()).collect();
        for esperado in [
            "Cache de com.spotify.client",
            "Logs de apps",
            "Lixeira",
            "Cache do Homebrew",
            "Xcode: DerivedData",
            "Xcode: Archives",
            "Xcode: iOS DeviceSupport",
            "Simuladores indisponíveis do Xcode",
            "Cache do npm",
        ] {
            assert!(n.contains(&esperado), "faltou {esperado}: {n:?}");
        }
        for (nome, cmd) in [
            ("Cache do Homebrew", "brew cleanup"),
            (
                "Simuladores indisponíveis do Xcode",
                "xcrun simctl delete unavailable",
            ),
        ] {
            let i = it.iter().find(|i| i.nome == nome).unwrap();
            assert_eq!(i.comandos, [cmd]);
            assert!(i.caminhos.is_empty() && i.acao_admin.is_none(), "{nome}");
        }
        assert!(it.iter().all(|i| i.acao_admin.is_none()));
        // Homebrew não duplica na lista genérica
        assert!(!n.contains(&"Cache de Homebrew"));
    }

    #[test]
    fn apple_sistema_e_dados_de_apps_nunca_aparecem() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path().join("home");
        for r in [
            "Library/Caches/com.apple.Safari",
            "Library/Containers/com.x.app",
            "Library/Application Support/Algo",
            "Library/Mail",
            "Library/Group Containers/g",
            "Applications/Safari.app",
        ] {
            encher(h.join(r));
        }
        let m = falso(d.path());
        let mut todos = m.caches_conhecidos();
        todos.extend(m.limpezas_sistema());
        todos.extend(m.programas_instalados().iter().map(|p| Item {
            secao: Secao::Bloatware,
            nome: p.nome.clone(),
            detalhe: String::new(),
            tamanho: None,
            risco: Risco::Seguro,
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
        }));
        assert!(
            todos.is_empty(),
            "{:?}",
            todos.iter().map(|i| &i.nome).collect::<Vec<_>>()
        );
        // allowlist: só pastas do usuário que os itens usam, nunca Containers/App Support/sistema
        let r = m.raizes_limpeza();
        let hr = crate::util::real(&h);
        assert!(r.iter().all(|p| p.starts_with(&h) || p.starts_with(&hr)));
        let r: Vec<_> = r
            .iter()
            .filter(|p| !p.starts_with(h.join("Library/Application Support/Steam")))
            .filter(|p| !p.starts_with(h.join("Library/Application Support/MobileSync/Backup")))
            .collect();
        for proibido in ["Containers", "Application Support", "Mail", "Applications"] {
            assert!(
                !r.iter()
                    .any(|p| p.components().any(|c| c.as_os_str() == proibido)),
                "{proibido}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn full_disk_access_detecta_permissao_negada() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let mail = d.path().join("Library/Mail");
        fs::create_dir_all(&mail).unwrap();
        assert!(!sem_acesso_total(d.path()));
        fs::set_permissions(&mail, fs::Permissions::from_mode(0o000)).unwrap();
        let negado = fs::read_dir(&mail).is_err(); // root ignora a permissão
        assert_eq!(sem_acesso_total(d.path()), negado);
        fs::set_permissions(&mail, fs::Permissions::from_mode(0o700)).unwrap();
        // perfil falso nunca consulta o sistema real
        assert!(falso(d.path()).orientacao_permissao().is_none());
    }
}
