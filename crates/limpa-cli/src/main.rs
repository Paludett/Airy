//! limpa-pc — varre o Windows atrás de bloatware e coisas que ocupam espaço.
//! Não apaga NADA: mostra no terminal, gera um relatório HTML e um .ps1
//! com os comandos de limpeza comentados pra você escolher o que rodar.

mod relatorio;

use colored::Colorize;
use limpa_core::{espaco, platform, programas, projetos};
use std::path::PathBuf;
use std::time::Instant;

const GB: u64 = 1024 * 1024 * 1024;
const MB: u64 = 1024 * 1024;

struct Args {
    saida: PathBuf,
    sem_projetos: bool,
    min_programa: u64,
    min_gigante: u64,
}

fn ajuda() -> ! {
    println!(
        "limpa-pc — encontra bloatware e lixo que ocupa espaço (não apaga nada)

USO:
  limpa-pc [opções]

OPÇÕES:
  --saida <pasta>        Onde salvar relatorio-limpeza.html e comandos-limpeza.ps1 (padrão: pasta atual)
  --sem-projetos         Não varre a pasta do usuário atrás de node_modules/target/arquivos gigantes (mais rápido)
  --min-programa <MB>    Tamanho mínimo pra listar um programa como \"grande\" (padrão: 500)
  --min-gigante <MB>     Tamanho mínimo pra listar um arquivo como gigante (padrão: 1024)
  -h, --help             Mostra esta ajuda

Dica: rode o terminal como administrador pra medir as pastas do sistema."
    );
    std::process::exit(0)
}

fn ler_args() -> Args {
    let mut a = Args {
        saida: PathBuf::from("."),
        sem_projetos: false,
        min_programa: 500 * MB,
        min_gigante: GB,
    };
    let mut it = std::env::args().skip(1);
    let numero = |v: Option<String>, nome: &str| -> u64 {
        v.and_then(|s| s.parse::<u64>().ok()).unwrap_or_else(|| {
            eprintln!("Valor inválido para {nome} (use um número em MB)");
            std::process::exit(2)
        })
    };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--saida" => a.saida = it.next().map(PathBuf::from).unwrap_or_else(|| ajuda()),
            "--sem-projetos" => a.sem_projetos = true,
            "--min-programa" => a.min_programa = numero(it.next(), "--min-programa") * MB,
            "--min-gigante" => a.min_gigante = numero(it.next(), "--min-gigante") * MB,
            "-h" | "--help" => ajuda(),
            outro => {
                eprintln!("Opção desconhecida: {outro}  (use --help)");
                std::process::exit(2);
            }
        }
    }
    a
}

fn etapa(msg: &str) -> Instant {
    println!("{} {}", "›".cyan(), msg);
    Instant::now()
}

fn feito(t: Instant, n: usize) {
    println!(
        "  {} {} itens em {:.1}s",
        "✓".green(),
        n,
        t.elapsed().as_secs_f32()
    );
}

fn main() -> std::io::Result<()> {
    let plat = platform::atual();
    #[cfg(windows)]
    let _ = colored::control::set_virtual_terminal(true);

    let args = ler_args();
    if !plat.suportada() {
        eprintln!(
            "{} este programa foi feito para Windows; aqui quase nada vai ser encontrado.",
            "Aviso:".yellow()
        );
    }

    let admin = plat.is_admin();
    println!(
        "{}",
        "limpa-pc: procurando o que dá pra limpar (nada será apagado)".bold()
    );
    if !admin {
        println!(
            "{}",
            "  Sem admin: as pastas do sistema podem ficar subestimadas.".yellow()
        );
    }
    println!();

    let mut itens = Vec::new();

    let t = etapa("Lendo programas instalados");
    let progs = plat.programas_instalados();
    let v = programas::itens_win32(&*plat, &progs, args.min_programa);
    feito(t, v.len());
    itens.extend(v);

    let t = etapa("Lendo apps da Microsoft Store");
    let v = programas::itens_appx(&*plat);
    feito(t, v.len());
    itens.extend(v);

    let t = etapa("Medindo caches e temporários");
    let v = plat.caches_conhecidos();
    feito(t, v.len());
    itens.extend(v);

    let t = etapa("Verificando limpezas do sistema");
    let v = plat.limpezas_sistema();
    feito(t, v.len());
    itens.extend(v);

    let t = etapa("Olhando a pasta Downloads");
    let (v, downloads) = espaco::varrer_downloads(&*plat, 500 * MB, 30);
    feito(t, v.len());
    itens.extend(v);

    if !args.sem_projetos {
        let t = etapa("Varrendo a pasta do usuário (projetos e arquivos gigantes), pode demorar");
        let r = projetos::varrer(&*plat, args.min_gigante, downloads);
        feito(t, r.projetos.len() + r.gigantes.len());
        itens.extend(r.projetos);
        itens.extend(r.gigantes);
    }

    relatorio::terminal(&itens, admin);

    std::fs::create_dir_all(&args.saida)?;
    let html = args.saida.join("relatorio-limpeza.html");
    let ps1 = args.saida.join("comandos-limpeza.ps1");
    let maquina = plat.nome_maquina();
    relatorio::html(&itens, &html, admin, &maquina, &plat.data_hora())?;
    relatorio::ps1(&itens, &ps1)?;

    println!();
    println!("{} {}", "Relatório:".bold(), html.display());
    println!("{} {}", "Comandos: ".bold(), ps1.display());
    println!(
        "{}",
        "Abra o .ps1, tire o # só do que quiser rodar e execute como admin.".dimmed()
    );
    Ok(())
}
