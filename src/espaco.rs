//! Caches, temporários, dumps, Downloads antigos e limpezas do sistema.

use crate::listas::EXT_DOWNLOAD;
use crate::model::{Item, Risco, Secao};
use crate::util::*;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use walkdir::WalkDir;

const MIN_BYTES: u64 = 1024 * 1024; // ignora o que tiver menos de 1 MB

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

/// Adiciona um item somando o tamanho de vários caminhos.
/// `comandos = None` → gera "limpar conteúdo" para cada caminho.
fn add(
    itens: &mut Vec<Item>,
    secao: Secao,
    nome: &str,
    caminhos: Vec<Option<PathBuf>>,
    risco: Risco,
    nota: &str,
    comandos: Option<Vec<String>>,
) {
    let caminhos: Vec<PathBuf> = caminhos.into_iter().flatten().filter(|p| p.exists()).collect();
    if caminhos.is_empty() {
        return;
    }
    let total: u64 = caminhos.iter().map(|p| tamanho(p)).sum();
    if total < MIN_BYTES {
        return;
    }
    let detalhe = match caminhos.len() {
        1 => caminhos[0].display().to_string(),
        n => format!("{} (+{} pastas)", caminhos[0].display(), n - 1),
    };
    let comandos = comandos.unwrap_or_else(|| caminhos.iter().map(|p| cmd_limpar_conteudo(p)).collect());
    itens.push(Item {
        secao,
        nome: nome.to_string(),
        detalhe,
        tamanho: Some(total),
        risco,
        nota: nota.to_string(),
        comandos,
    });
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
                for sub in ["Cache", "Code Cache", "GPUCache", r"Service Worker\CacheStorage"] {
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

pub fn varrer_caches(steam: Option<PathBuf>) -> Vec<Item> {
    let ctx = Ctx::novo();
    let mut it = Vec::new();
    let c = Secao::Caches;
    let feche = |app: &str| format!("Feche o {} antes de limpar.", app);

    // --- Windows ---
    add(&mut it, c, "Temporários do usuário (%TEMP%)", vec![env_dir("TEMP")], Risco::Seguro,
        "Arquivos em uso são pulados automaticamente.", None);
    add(&mut it, c, "Temporários do Windows", vec![Some(ctx.windir.join("Temp"))], Risco::Seguro,
        "Precisa de admin.", None);
    let sd = ctx.windir.join(r"SoftwareDistribution\Download");
    add(&mut it, c, "Downloads do Windows Update", vec![Some(sd.clone())], Risco::Seguro,
        "Atualizações já instaladas. O serviço é parado e religado.",
        Some(vec![
            "Stop-Service wuauserv -Force".into(),
            cmd_limpar_conteudo(&sd),
            "Start-Service wuauserv".into(),
        ]));
    add(&mut it, c, "Cache de Otimização de Entrega",
        vec![Some(ctx.windir.join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache"))],
        Risco::Seguro, "Cache de update compartilhado entre PCs.",
        Some(vec!["Delete-DeliveryOptimizationCache -Force".into()]));
    add(&mut it, c, "Despejos de travamento e relatórios de erro",
        vec![ctx.local("CrashDumps"), Some(ctx.windir.join("Minidump")), Some(ctx.windir.join("LiveKernelReports")),
             Some(PathBuf::from(r"C:\ProgramData\Microsoft\Windows\WER\ReportArchive")),
             Some(PathBuf::from(r"C:\ProgramData\Microsoft\Windows\WER\ReportQueue"))],
        Risco::Seguro, "Só servem pra depurar travamentos antigos.", None);
    let memdmp = ctx.windir.join("MEMORY.DMP");
    add(&mut it, c, "MEMORY.DMP (dump de tela azul)", vec![Some(memdmp.clone())], Risco::Seguro,
        "Dump completo da última tela azul.", Some(vec![cmd_remover(&memdmp)]));
    let lixeira = ctx.sysdrive.join("$Recycle.Bin");
    add(&mut it, c, "Lixeira", vec![Some(lixeira)], Risco::Revisar,
        "Confira se não tem nada que você queira recuperar.", Some(vec!["Clear-RecycleBin -Force".into()]));
    add(&mut it, c, "Cache de miniaturas e ícones",
        vec![ctx.local(r"Microsoft\Windows\Explorer")], Risco::Seguro,
        "Recriado sozinho. Arquivos em uso são pulados.", None);

    // --- Shader caches: apagar causa stutter até recompilar ---
    let shader_nota = "Apagar força recompilar shaders: CS2 e outros jogos vão engasgar nas primeiras partidas. Só limpe se estiver enorme ou com bug gráfico.";
    add(&mut it, c, "Shader cache NVIDIA/DirectX",
        vec![ctx.local(r"NVIDIA\DXCache"), ctx.local(r"NVIDIA\GLCache"), ctx.local("D3DSCache"),
             ctx.perfil(r"AppData\LocalLow\NVIDIA\PerDriverVersion\DXCache")],
        Risco::Cuidado, shader_nota, None);

    // --- Steam ---
    if let Some(s) = &steam {
        add(&mut it, c, "Steam: cache web, logs e dumps",
            vec![Some(s.join(r"appcache\httpcache")), Some(s.join("logs")), Some(s.join("dumps"))],
            Risco::Seguro, &feche("Steam"), None);
        add(&mut it, c, "Steam: shader cache dos jogos", vec![Some(s.join(r"steamapps\shadercache"))],
            Risco::Cuidado, shader_nota, None);
        add(&mut it, c, "Steam: downloads incompletos", vec![Some(s.join(r"steamapps\downloading"))],
            Risco::Revisar, "Downloads pausados/cancelados. Se tem algo baixando, espere terminar.", None);
    }

    // --- Navegadores e apps ---
    add(&mut it, c, "Cache do Chrome", caches_chromium(ctx.local(r"Google\Chrome\User Data")),
        Risco::Seguro, &feche("Chrome"), None);
    add(&mut it, c, "Cache do Edge", caches_chromium(ctx.local(r"Microsoft\Edge\User Data")),
        Risco::Seguro, &feche("Edge"), None);
    add(&mut it, c, "Cache do Brave", caches_chromium(ctx.local(r"BraveSoftware\Brave-Browser\User Data")),
        Risco::Seguro, &feche("Brave"), None);
    add(&mut it, c, "Cache do Opera GX",
        vec![ctx.roaming(r"Opera Software\Opera GX Stable\Cache"), ctx.local(r"Opera Software\Opera GX Stable\Cache")],
        Risco::Seguro, &feche("Opera GX"), None);
    add(&mut it, c, "Cache do Firefox", caches_firefox(&ctx), Risco::Seguro, &feche("Firefox"), None);
    add(&mut it, c, "Cache do Discord",
        vec![ctx.roaming(r"discord\Cache"), ctx.roaming(r"discord\Code Cache"), ctx.roaming(r"discord\GPUCache")],
        Risco::Seguro, &feche("Discord (inclusive na bandeja)"), None);
    add(&mut it, c, "Cache do Spotify", vec![ctx.local(r"Spotify\Data")], Risco::Seguro,
        "Músicas em cache são baixadas de novo.", None);
    add(&mut it, c, "Cache do VS Code",
        vec![ctx.roaming(r"Code\Cache"), ctx.roaming(r"Code\CachedData"), ctx.roaming(r"Code\CachedExtensionVSIXs")],
        Risco::Seguro, &feche("VS Code"), None);

    // --- Caches de desenvolvimento ---
    let d = "Baixa de novo quando um projeto precisar.";
    add(&mut it, c, "Cache do npm", vec![ctx.local("npm-cache")], Risco::Seguro, d,
        Some(vec!["npm cache clean --force".into()]));
    add(&mut it, c, "Cache do Yarn", vec![ctx.local(r"Yarn\Cache")], Risco::Seguro, d,
        Some(vec!["yarn cache clean".into()]));
    add(&mut it, c, "Store do pnpm", vec![ctx.local(r"pnpm\store")], Risco::Seguro,
        "Remove só pacotes que nenhum projeto usa.", Some(vec!["pnpm store prune".into()]));
    add(&mut it, c, "Cache do pip", vec![ctx.local(r"pip\Cache")], Risco::Seguro, d,
        Some(vec!["pip cache purge".into()]));
    add(&mut it, c, "Cache do Cargo (registry)",
        vec![ctx.perfil(r".cargo\registry\cache"), ctx.perfil(r".cargo\registry\src"), ctx.perfil(r".cargo\git\checkouts")],
        Risco::Seguro, d, None);
    add(&mut it, c, "Cache de build do Go", vec![ctx.local("go-build")], Risco::Seguro, d,
        Some(vec!["go clean -cache".into()]));
    add(&mut it, c, "Módulos do Go", vec![ctx.perfil(r"go\pkg\mod")], Risco::Revisar, d,
        Some(vec!["go clean -modcache".into()]));
    add(&mut it, c, "Cache do Gradle", vec![ctx.perfil(r".gradle\caches")], Risco::Revisar,
        "Próximo build Java/Android vai demorar mais.", None);
    add(&mut it, c, "Repositório local do Maven", vec![ctx.perfil(r".m2\repository")], Risco::Revisar,
        "Próximo build Maven baixa tudo de novo.", None);
    add(&mut it, c, "Pacotes NuGet", vec![ctx.perfil(r".nuget\packages")], Risco::Revisar, d,
        Some(vec!["dotnet nuget locals all --clear".into()]));
    add(&mut it, c, "Cache do pub (Flutter/Dart)", vec![ctx.local(r"Pub\Cache")], Risco::Revisar, d,
        Some(vec!["flutter pub cache clean".into()]));
    add(&mut it, c, "Dados do Docker Desktop", vec![ctx.local(r"Docker\wsl")], Risco::Info,
        "Imagens e volumes. Limpe pelo Docker, nunca apagando a pasta.",
        Some(vec!["docker system prune -a".into()]));

    it
}

pub fn varrer_sistema() -> Vec<Item> {
    let ctx = Ctx::novo();
    let mut it = Vec::new();
    let s = Secao::Sistema;

    add(&mut it, s, "Windows.old (instalação anterior)", vec![Some(ctx.sysdrive.join("Windows.old"))],
        Risco::Seguro, "Você perde a opção de voltar pra versão anterior do Windows. Use a Limpeza de Disco.",
        Some(vec!["cleanmgr /d C:   # marque \"Instalações anteriores do Windows\"".into()]));
    add(&mut it, s, "hiberfil.sys (hibernação)", vec![Some(ctx.sysdrive.join("hiberfil.sys"))],
        Risco::Revisar, "Desativa hibernar e a Inicialização Rápida. No notebook, decida se usa.",
        Some(vec!["powercfg -h off".into()]));

    it.push(Item {
        secao: s,
        nome: "Limpeza do WinSxS (componentes antigos)".into(),
        detalhe: ctx.windir.join("WinSxS").display().to_string(),
        tamanho: None,
        risco: Risco::Seguro,
        nota: "Nunca apague a pasta WinSxS na mão. O DISM remove só versões substituídas.".into(),
        comandos: vec!["Dism.exe /Online /Cleanup-Image /StartComponentCleanup".into()],
    });
    it.push(Item {
        secao: s,
        nome: "WinSxS agressivo (/ResetBase)".into(),
        detalhe: "Libera mais espaço que o comando acima".into(),
        tamanho: None,
        risco: Risco::Cuidado,
        nota: "Depois disso você NÃO consegue desinstalar atualizações já instaladas.".into(),
        comandos: vec!["Dism.exe /Online /Cleanup-Image /StartComponentCleanup /ResetBase".into()],
    });
    it
}

/// Instaladores/compactados antigos e qualquer coisa muito pesada na pasta Downloads.
pub fn varrer_downloads(min_pesado: u64, dias_antigo: u64) -> (Vec<Item>, Option<PathBuf>) {
    let Some(dir) = env_dir("USERPROFILE").map(|p| p.join("Downloads")).filter(|p| p.is_dir()) else {
        return (Vec::new(), None);
    };
    let antigo = Duration::from_secs(dias_antigo * 24 * 3600);
    let mut it = Vec::new();

    for e in WalkDir::new(&dir).max_depth(2).into_iter().filter_map(Result::ok) {
        if !e.file_type().is_file() {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let tam = meta.len();
        let ext = e.path().extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        let idade = meta.modified().ok().and_then(|m| m.elapsed().ok()).unwrap_or_default();

        let instalador_velho = EXT_DOWNLOAD.contains(&ext.as_str()) && idade >= antigo && tam >= 20 * 1024 * 1024;
        let pesado = tam >= min_pesado;
        if !(instalador_velho || pesado) {
            continue;
        }
        let dias = idade.as_secs() / 86_400;
        let nota = if instalador_velho {
            format!("Instalador/compactado de {} dias atrás.", dias)
        } else {
            format!("Arquivo pesado, modificado há {} dias.", dias)
        };
        it.push(Item {
            secao: Secao::Downloads,
            nome: e.file_name().to_string_lossy().into_owned(),
            detalhe: e.path().display().to_string(),
            tamanho: Some(tam),
            risco: Risco::Revisar,
            nota,
            comandos: vec![cmd_remover(e.path())],
        });
    }
    (it, Some(dir))
}
