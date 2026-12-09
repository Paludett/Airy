//! Saída no terminal colorido (relatório HTML e script comentado vêm do core).

use colored::{ColoredString, Colorize};
use limpa_core::model::{Item, Risco};
use limpa_core::relatorio::{por_secao, totais};
use limpa_core::util::{humano, humano_opt, truncar};

fn selo(r: Risco) -> ColoredString {
    let txt = format!("{:<7}", r.rotulo());
    match r {
        Risco::Seguro => txt.green().bold(),
        Risco::Revisar => txt.yellow().bold(),
        Risco::Cuidado => txt.red().bold(),
        Risco::Info => txt.blue().bold(),
    }
}

// ---------------------------------------------------------------- terminal

pub fn terminal(itens: &[Item], admin: bool) {
    for (secao, lista) in por_secao(itens) {
        let total: u64 = lista.iter().filter_map(|i| i.tamanho).sum();
        println!();
        let total_txt = if total > 0 {
            humano(total)
        } else {
            String::new()
        };
        println!(
            "{} {}  {}",
            "▌".cyan(),
            secao.titulo().bold(),
            total_txt.dimmed()
        );
        let limite = secao.limite_terminal();
        for i in lista.iter().take(limite) {
            println!(
                "  {} {:>10}  {}",
                selo(i.risco),
                humano_opt(i.tamanho),
                truncar(&i.nome, 70)
            );
            if let Some(aviso) = &i.bloqueado {
                println!("  {:20}{}", "", aviso.yellow());
            }
            if !i.nota.is_empty() {
                println!("  {:20}{}", "", truncar(&i.nota, 90).dimmed());
            }
        }
        if lista.len() > limite {
            println!(
                "  {:20}{}",
                "",
                format!("… e mais {} itens no relatório HTML", lista.len() - limite).italic()
            );
        }
    }

    let t = totais(itens);
    println!();
    println!("{}", "Resumo do espaço encontrado".bold().underline());
    for r in Risco::TODOS {
        println!("  {} {:>10}", selo(r), humano(t[&r]));
    }
    println!(
        "  {}",
        "(Programas e apps contam pelo tamanho informado no registro; pode não ser exato.)"
            .dimmed()
    );
    if !admin {
        println!();
        println!(
            "{} rodou sem admin, então algumas pastas do sistema podem ter dado tamanho menor que o real.",
            "Aviso:".yellow().bold()
        );
    }
}
