//! Tudo que é específico de sistema operacional fica aqui, atrás do trait `Plataforma`.

use crate::model::Item;
use crate::programas::{AppLoja, ProgramaInstalado};
use crate::script::FormatoScript;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub mod arquivo;
#[cfg(windows)]
mod autoinicio_win;
pub mod linux;
pub mod macos;
mod processos;
pub mod vhdx;
pub mod vssadmin;
pub mod windows;

/// `Sync` porque as etapas da varredura rodam em paralelo (rayon).
pub trait Plataforma: Sync {
    fn nome(&self) -> &'static str;
    /// `false` quando ainda não existe implementação real para este sistema.
    fn suportada(&self) -> bool {
        true
    }
    fn is_admin(&self) -> bool;
    fn nome_maquina(&self) -> String;
    fn data_hora(&self) -> String;
    /// Pasta pessoal do usuário (base da varredura de projetos e Downloads).
    fn pasta_usuario(&self) -> Option<PathBuf>;
    /// Nomes de pastas (em minúsculas) que a varredura de projetos nunca atravessa.
    fn pastas_protegidas(&self) -> &'static [&'static str];
    /// Allowlist da limpeza (#32): pasta do usuário e só as pastas de sistema que os itens
    /// usam. Nada fora destas raízes é apagado pelo app.
    fn raizes_limpeza(&self) -> Vec<PathBuf>;
    /// Pastas de jogos registradas no GOG Galaxy. `None`: sem GOG nesta plataforma ou
    /// registro ilegível (então nada é sugerido nem apagado).
    fn pastas_gog(&self) -> Option<Vec<PathBuf>> {
        None
    }
    /// Saída de `tmutil listlocalsnapshots /` (só macOS). Só lista; nunca apaga.
    fn snapshots_locais(&self) -> Option<String> {
        None
    }
    fn programas_instalados(&self) -> Vec<ProgramaInstalado>;
    fn apps_loja(&self) -> Vec<AppLoja>;
    /// Últimas execuções de programas conhecidas pelo sistema (só leitura, sem admin).
    /// Sem fonte confiável = vazio, e o item fica "sem dados de uso".
    fn usos_programas(&self) -> Vec<crate::programas::UsoPrograma> {
        Vec::new()
    }
    fn caches_conhecidos(&self) -> Vec<Item>;
    /// Nomes dos processos ativos. A implementação padrão não consulta o sistema.
    fn processos(&self) -> Result<Vec<String>, String> {
        Err("listagem sem suporte".into())
    }
    fn limpezas_sistema(&self) -> Vec<Item>;
    /// Comando (texto do script de limpeza) que apaga o caminho inteiro.
    fn cmd_remover(&self, p: &Path) -> String;
    /// Comando que apaga só o conteúdo da pasta, mantendo a pasta.
    fn cmd_limpar_conteudo(&self, p: &Path) -> String;
    fn cmd_desinstalar(&self, p: &ProgramaInstalado) -> Vec<String>;
    fn cmd_remover_app_loja(&self, nome: &str) -> String;
    /// Saída de `docker system df --format '{{json .}}'`; `None` se Docker ausente, parado,
    /// sem permissão ou lento. Único comando do Docker que o app executa.
    /// Sem implementação padrão: cada plataforma declara (fakes de teste devolvem `None`).
    fn docker_df(&self) -> Option<String>;
    /// VHDX do WSL e do Docker Desktop já medidos. Só leitura (registro/arquivos); sem
    /// implementação real = nenhum disco.
    fn discos_vhdx(&self) -> Vec<vhdx::DiscoVhdx> {
        Vec::new()
    }
    /// Roda UM programa com argumentos fixos elevado (UAC / pkexec), só nesta chamada.
    /// `Err` com mensagem clara em recusa/cancelamento, falha do comando ou timeout.
    /// Só `admin::ElevacaoReal` chama isto, com programa/args vindos de `AcaoAdmin`.
    fn elevar(&self, programa: &str, args: &[&str], limite: Duration) -> Result<(), String>;
    /// Texto de orientação quando falta uma permissão do sistema para varrer tudo (macOS:
    /// Full Disk Access). `None` = nada a avisar.
    fn orientacao_permissao(&self) -> Option<String> {
        None
    }
    /// Pastas de IDEs que mudam por sistema (JetBrains, VS Code). Padrão: nenhuma.
    fn pastas_ide(&self) -> crate::ferramentas::PastasIde {
        Default::default()
    }
    /// Programas que iniciam com o sistema, com procedência. Só leitura; padrão: nenhum.
    fn autoinicio(&self) -> Vec<crate::autoinicio::EntradaAutoinicio> {
        Vec::new()
    }
    /// Antivírus instalado (Defender/ClamAV) para verificar um arquivo; `None` = botão some.
    fn scanner_antivirus(&self) -> Option<crate::antivirus::Scanner> {
        None
    }
    /// Formato do script de comandos comentados (padrão: bash; o Windows usa PowerShell).
    fn formato_script(&self) -> FormatoScript {
        FormatoScript::bash()
    }
}

/// Procura `nome` só nestes diretórios (nunca no PATH), na ordem; o primeiro arquivo que
/// existir vence. Nome com separador ou inexistente é erro (e nada é elevado).
pub(crate) fn resolver_em(dirs: &[&Path], nome: &str) -> Result<PathBuf, String> {
    if nome.is_empty() || nome.contains(['/', '\\']) {
        return Err(format!("nome de programa inválido: {nome}"));
    }
    dirs.iter()
        .map(|d| d.join(nome))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("{nome} não encontrado nos diretórios do sistema"))
}

/// Procura um scanner ClamAV (`clamscan` antes de `clamdscan`: não depende do daemon) só
/// em diretórios fixos do sistema, nunca no PATH.
pub(crate) fn clamav_em(dirs: &[&Path]) -> Option<crate::antivirus::Scanner> {
    ["clamscan", "clamdscan"].iter().find_map(|n| {
        resolver_em(dirs, n)
            .ok()
            .map(|exe| crate::antivirus::Scanner {
                tipo: crate::antivirus::Tipo::ClamAv,
                exe,
            })
    })
}

/// Roda o comando e devolve o código de saída; `Err` se não iniciou ou estourou o tempo
/// (o processo é morto; um filho já elevado pode continuar até terminar sozinho).
pub(crate) fn codigo_com_timeout(
    cmd: &str,
    args: &[&str],
    limite: Duration,
) -> Result<Option<i32>, String> {
    let mut c = Command::new(cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: sem janela de console
    }
    let mut filho = c
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("não consegui iniciar {cmd}: {e}"))?;
    let fim = Instant::now() + limite;
    loop {
        match filho.try_wait() {
            Ok(Some(st)) => return Ok(st.code()),
            Ok(None) if Instant::now() < fim => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err(format!("tempo esgotado ({}s)", limite.as_secs()));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

pub(crate) fn docker_df_real() -> Option<String> {
    saida_com_timeout("docker", &crate::docker::ARGS_DF, Duration::from_secs(5))
}

/// Resultado de rodar um programa externo, distinguindo "respondeu que não" de "não deu
/// para saber" (não iniciou ou estourou o tempo).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Saida {
    /// Código 0, com o stdout.
    Ok(String),
    /// Terminou a tempo com código diferente de 0.
    Falhou,
    /// Não iniciou ou estourou o tempo (o processo é morto).
    Indisponivel,
}

pub(crate) fn saida_status(cmd: &str, args: &[&str], limite: Duration) -> Saida {
    let mut c = Command::new(cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: sem janela de console
    }
    let Ok(mut filho) = c
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Saida::Indisponivel;
    };
    let Some(mut out) = filho.stdout.take() else {
        let _ = filho.kill();
        let _ = filho.wait();
        return Saida::Indisponivel;
    };
    let leitor = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let fim = Instant::now() + limite;
    loop {
        match filho.try_wait() {
            Ok(Some(st)) if st.success() => {
                return leitor.join().map_or(Saida::Indisponivel, Saida::Ok)
            }
            Ok(Some(_)) => return Saida::Falhou,
            Ok(None) if Instant::now() < fim => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Saida::Indisponivel;
            }
        }
    }
}

/// Roda o comando e devolve o stdout se sair com sucesso a tempo; senão mata o processo.
pub(crate) fn saida_com_timeout(cmd: &str, args: &[&str], limite: Duration) -> Option<String> {
    match saida_status(cmd, args, limite) {
        Saida::Ok(s) => Some(s),
        _ => None,
    }
}

/// Plataforma sem implementação ainda (Linux/macOS: issues próprias). Não acha nada.
pub struct SemSuporte;

impl Plataforma for SemSuporte {
    fn nome(&self) -> &'static str {
        "sem suporte"
    }
    fn suportada(&self) -> bool {
        false
    }
    fn is_admin(&self) -> bool {
        false
    }
    fn nome_maquina(&self) -> String {
        "este PC".into()
    }
    fn data_hora(&self) -> String {
        "data desconhecida".into()
    }
    fn pasta_usuario(&self) -> Option<PathBuf> {
        None
    }
    fn pastas_protegidas(&self) -> &'static [&'static str] {
        &[]
    }
    fn raizes_limpeza(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn programas_instalados(&self) -> Vec<ProgramaInstalado> {
        Vec::new()
    }
    fn apps_loja(&self) -> Vec<AppLoja> {
        Vec::new()
    }
    fn caches_conhecidos(&self) -> Vec<Item> {
        Vec::new()
    }
    fn limpezas_sistema(&self) -> Vec<Item> {
        Vec::new()
    }
    fn cmd_remover(&self, _: &Path) -> String {
        String::new()
    }
    fn cmd_limpar_conteudo(&self, _: &Path) -> String {
        String::new()
    }
    fn cmd_desinstalar(&self, _: &ProgramaInstalado) -> Vec<String> {
        Vec::new()
    }
    fn cmd_remover_app_loja(&self, _: &str) -> String {
        String::new()
    }
    fn docker_df(&self) -> Option<String> {
        None
    }
    fn elevar(&self, _: &str, _: &[&str], _: Duration) -> Result<(), String> {
        Err("elevação sem suporte neste sistema".into())
    }
}

/// Plataforma do sistema em que o programa está rodando.
pub fn atual() -> Box<dyn Plataforma> {
    if cfg!(windows) {
        Box::new(windows::Windows)
    } else if cfg!(target_os = "linux") {
        Box::new(linux::Linux::new())
    } else if cfg!(target_os = "macos") {
        Box::new(macos::MacOs::new())
    } else {
        Box::new(SemSuporte)
    }
}
