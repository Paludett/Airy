//! limpa-pc — varre o Windows atrás de bloatware e coisas que ocupam espaço.
//! Não apaga NADA: mostra no terminal, gera um relatório HTML e um .ps1
//! com os comandos de limpeza comentados pra você escolher o que rodar.

mod relatorio;

use colored::Colorize;
use limpa_core::platform;
use limpa_core::scan::{self, Evento, Opcoes, Token};
use std::path::PathBuf;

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
  --saida <pasta>        Onde salvar relatorio-limpeza.html e comandos-limpeza.ps1/.sh (padrão: pasta atual)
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

    let opcoes = Opcoes {
        sem_projetos: args.sem_projetos,
        min_programa: args.min_programa,
        min_gigante: args.min_gigante,
        ..Opcoes::default()
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let impressor = std::thread::spawn(move || {
        for ev in rx {
            match ev {
                Evento::Progresso { etapa, itens: None } => println!("{} {}", "›".cyan(), etapa),
                Evento::Progresso {
                    etapa,
                    itens: Some(n),
                } => println!("  {} {}: {} itens", "✓".green(), etapa, n),
                _ => {}
            }
        }
    });
    let itens = scan::escanear(&opcoes, Some(&tx), &Token::novo());
    drop(tx);
    let _ = impressor.join();

    relatorio::terminal(&itens, admin);

    std::fs::create_dir_all(&args.saida)?;
    let html = args.saida.join("relatorio-limpeza.html");
    let formato = plat.formato_script();
    let ps1 = args.saida.join(formato.arquivo);
    let maquina = plat.nome_maquina();
    limpa_core::relatorio::html_para(
        &itens,
        &html,
        admin,
        &maquina,
        &plat.data_hora(),
        formato.arquivo,
    )?;
    limpa_core::script::gerar(&itens, &*plat, &ps1)?;

    println!();
    println!("{} {}", "Relatório:".bold(), html.display());
    println!("{} {}", "Comandos: ".bold(), ps1.display());
    println!(
        "{}",
        "Abra o script, tire o # só do que quiser rodar e execute.".dimmed()
    );
    Ok(())
}
