//! Relatório HTML (mesmo conteúdo para CLI e app) e exportação dos dois arquivos.

use crate::model::{Item, Risco, Secao};
use crate::platform::Plataforma;
use crate::util::{escapar_html, humano, humano_opt};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const NOME_HTML: &str = "relatorio-limpeza.html";

pub fn por_secao(itens: &[Item]) -> BTreeMap<Secao, Vec<&Item>> {
    let mut mapa: BTreeMap<Secao, Vec<&Item>> = BTreeMap::new();
    for i in itens {
        mapa.entry(i.secao).or_default().push(i);
    }
    for (secao, lista) in &mut mapa {
        lista.sort_by_key(|a| {
            (
                *secao == Secao::Projetos && a.risco != Risco::Seguro,
                std::cmp::Reverse(a.tamanho),
            )
        });
    }
    mapa
}

pub fn totais(itens: &[Item]) -> BTreeMap<Risco, u64> {
    let mut t = BTreeMap::new();
    for r in Risco::TODOS {
        t.insert(r, 0);
    }
    for i in itens {
        *t.entry(i.risco).or_insert(0) += i.tamanho.unwrap_or(0);
    }
    t
}

fn classe(r: Risco) -> &'static str {
    match r {
        Risco::Seguro => "seguro",
        Risco::Revisar => "revisar",
        Risco::Cuidado => "cuidado",
        Risco::Info => "info",
    }
}

fn legenda(r: Risco) -> &'static str {
    match r {
        Risco::Seguro => "Seguro: cache ou lixo que se recria sozinho",
        Risco::Revisar => "Revisar: provavelmente inútil, confira se usa",
        Risco::Cuidado => "Cuidado: dá pra apagar, mas tem efeito colateral",
        Risco::Info => "Info: só pra você saber, decida você",
    }
}

pub fn html_para(
    itens: &[Item],
    destino: &Path,
    admin: bool,
    maquina: &str,
    quando: &str,
    script: &str,
) -> io::Result<()> {
    let t = totais(itens);
    let soma: u64 = t.values().sum::<u64>().max(1);
    let e = escapar_html;

    let mut medidor = String::new();
    for r in Risco::TODOS {
        let pct = t[&r] as f64 * 100.0 / soma as f64;
        if pct > 0.0 {
            medidor.push_str(&format!(
                r#"<span class="seg {c}" style="width:{pct:.2}%" title="{rot}: {tam}"></span>"#,
                c = classe(r),
                rot = r.rotulo(),
                tam = humano(t[&r])
            ));
        }
    }
    let mut chaves = String::new();
    for r in Risco::TODOS {
        chaves.push_str(&format!(
            r#"<li><span class="ponto {c}"></span><strong>{tam}</strong> {leg}</li>"#,
            c = classe(r),
            tam = humano(t[&r]),
            leg = e(legenda(r))
        ));
    }

    let mut corpo = String::new();
    for (secao, lista) in por_secao(itens) {
        let total: u64 = lista.iter().filter_map(|i| i.tamanho).sum();
        let maior = lista
            .iter()
            .filter_map(|i| i.tamanho)
            .max()
            .unwrap_or(1)
            .max(1);
        corpo.push_str(&format!(
            r#"<section><header class="sec"><h2>{t}</h2><span class="sec-total">{tam}{n} {itens}</span></header><ol class="lista">"#,
            t = e(secao.titulo()),
            tam = if total > 0 { format!("{} em ", humano(total)) } else { String::new() },
            n = lista.len(),
            itens = if lista.len() == 1 { "item" } else { "itens" }
        ));
        for i in lista {
            let pct = i
                .tamanho
                .map(|x| x as f64 * 100.0 / maior as f64)
                .unwrap_or(0.0);
            let cmds = if i.comandos.is_empty() {
                String::new()
            } else {
                format!(
                    "<details><summary>Comando</summary><pre><code>{}</code></pre></details>",
                    e(&i.comandos.join("\n"))
                )
            };
            corpo.push_str(&format!(
                r#"<li class="item"><div class="barra {c}" style="width:{pct:.2}%"></div>
<div class="linha"><span class="selo {c}">{rot}</span><span class="tam">{tam}</span><span class="nome">{nome}</span></div>
<div class="meta">{det}{nota}{bloqueio}</div>{cmds}</li>"#,
                c = classe(i.risco),
                rot = i.risco.rotulo().to_lowercase(),
                tam = humano_opt(i.tamanho),
                nome = e(&i.nome),
                det = if i.detalhe.is_empty() { String::new() } else { format!(r#"<span class="det">{}</span>"#, e(&i.detalhe)) },
                bloqueio = i.bloqueado.as_ref().map_or_else(String::new, |aviso| format!(r#"<span class="nota">{}</span>"#, e(aviso))),
                nota = if i.nota.is_empty() { String::new() } else { format!(r#"<span class="nota">{}</span>"#, e(&i.nota)) },
            ));
        }
        corpo.push_str("</ol></section>");
    }

    let aviso = if admin {
        String::new()
    } else {
        r#"<p class="aviso">Rodou sem administrador: algumas pastas do sistema podem ter aparecido menores que o real.</p>"#.to_string()
    };

    let pagina = format!(
        r#"<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Relatório de limpeza — {maquina}</title>
<style>
:root {{
  --fundo: #eef1f5; --papel: #ffffff; --tinta: #18212d; --suave: #5b6778; --linha: #d8dee6;
  --seguro: #1f7a55; --revisar: #946300; --cuidado: #b3263e; --info: #3f5d8a;
  --code: #f4f6f9;
  color-scheme: light;
}}
@media (prefers-color-scheme: dark) {{
  :root {{
    --fundo: #161c24; --papel: #1e2630; --tinta: #e6ebf1; --suave: #9aa6b5; --linha: #2f3a47;
    --seguro: #4cc38a; --revisar: #e0a82e; --cuidado: #f06b80; --info: #7fa3d9;
    --code: #151b22;
    color-scheme: dark;
  }}
}}
* {{ box-sizing: border-box; }}
body {{
  margin: 0; background: var(--fundo); color: var(--tinta);
  font: 15px/1.5 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
}}
main {{ max-width: 1040px; margin: 0 auto; padding: 40px 20px 80px; }}
h1 {{ font: 600 2.1rem/1.15 "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif; margin: 0 0 4px; letter-spacing: -0.01em; }}
.sub {{ color: var(--suave); margin: 0 0 28px; }}
.medidor {{ display: flex; height: 28px; border-radius: 6px; overflow: hidden; background: var(--linha); }}
.seg {{ display: block; height: 100%; }}
.seg.seguro, .ponto.seguro, .barra.seguro {{ background: var(--seguro); }}
.seg.revisar, .ponto.revisar, .barra.revisar {{ background: var(--revisar); }}
.seg.cuidado, .ponto.cuidado, .barra.cuidado {{ background: var(--cuidado); }}
.seg.info, .ponto.info, .barra.info {{ background: var(--info); }}
.chaves {{ list-style: none; padding: 0; margin: 14px 0 8px; display: grid; gap: 6px 24px; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); color: var(--suave); }}
.chaves strong {{ color: var(--tinta); font-variant-numeric: tabular-nums; margin-right: 4px; }}
.ponto {{ display: inline-block; width: 10px; height: 10px; border-radius: 50%; margin-right: 8px; }}
.aviso {{ border-left: 3px solid var(--revisar); padding: 8px 12px; background: var(--papel); }}
.dica {{ color: var(--suave); font-size: .92rem; max-width: 72ch; }}
section {{ margin-top: 44px; }}
.sec {{ display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: 4px 16px; border-bottom: 1px solid var(--linha); padding-bottom: 8px; }}
h2 {{ font-size: 1.15rem; font-weight: 600; margin: 0; }}
.sec-total {{ color: var(--suave); font-variant-numeric: tabular-nums; }}
.lista {{ list-style: none; margin: 0; padding: 0; }}
.item {{ position: relative; padding: 10px 12px 10px 12px; border-bottom: 1px solid var(--linha); background: var(--papel); overflow: hidden; }}
.barra {{ position: absolute; left: 0; top: 0; bottom: 0; opacity: .10; pointer-events: none; }}
.linha {{ position: relative; display: grid; grid-template-columns: 76px 84px 1fr; gap: 12px; align-items: baseline; }}
.selo {{ font-size: .78rem; font-weight: 600; }}
.selo.seguro {{ color: var(--seguro); }} .selo.revisar {{ color: var(--revisar); }}
.selo.cuidado {{ color: var(--cuidado); }} .selo.info {{ color: var(--info); }}
.tam {{ font-variant-numeric: tabular-nums; text-align: right; font-weight: 600; }}
.nome {{ overflow-wrap: anywhere; }}
.meta {{ position: relative; margin: 2px 0 0 172px; color: var(--suave); font-size: .88rem; display: flex; flex-direction: column; }}
.det {{ overflow-wrap: anywhere; }}
details {{ position: relative; margin: 6px 0 0 172px; }}
summary {{ cursor: pointer; color: var(--info); font-size: .88rem; width: fit-content; }}
summary:focus-visible {{ outline: 2px solid var(--info); outline-offset: 2px; }}
pre {{ margin: 6px 0 0; padding: 10px 12px; background: var(--code); border: 1px solid var(--linha); border-radius: 4px; overflow-x: auto; }}
code {{ font: .84rem/1.45 "Cascadia Mono", Consolas, monospace; }}
@media (max-width: 640px) {{
  .linha {{ grid-template-columns: 64px 76px 1fr; gap: 8px; }}
  .meta, details {{ margin-left: 0; }}
}}
</style>
</head>
<body>
<main>
<h1>Relatório de limpeza</h1>
<p class="sub">{maquina}, {quando}. Dá pra liberar até {total}, dos quais {seguro} sem risco nenhum. Os arquivos marcados como info ficam de fora dessa conta.</p>
<div class="medidor" role="img" aria-label="Distribuição do espaço por risco">{medidor}</div>
<ul class="chaves">{chaves}</ul>
{aviso}
<p class="dica">Nada foi apagado. Os comandos de cada item também estão no arquivo {script}, todos comentados: tire o # só do que você quer rodar.</p>
{corpo}
</main>
</body>
</html>"#,
        script = e(script),
        maquina = e(maquina),
        quando = e(quando),
        total = humano(t[&Risco::Seguro] + t[&Risco::Revisar] + t[&Risco::Cuidado]),
        seguro = humano(t[&Risco::Seguro]),
    );
    fs::write(destino, pagina)
}

/// Grava `relatorio-limpeza.html` e o script da plataforma em `pasta`. Só esses dois nomes
/// fixos; a pasta precisa existir. Se algum já existe e `sobrescrever` é falso, erro
/// `AlreadyExists` sem escrever nada. Nada é executado.
pub fn exportar(
    itens: &[Item],
    plat: &dyn Plataforma,
    pasta: &Path,
    admin: bool,
    sobrescrever: bool,
) -> io::Result<Vec<PathBuf>> {
    if !pasta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} não é uma pasta existente", pasta.display()),
        ));
    }
    let formato = plat.formato_script();
    let html = pasta.join(NOME_HTML);
    let script = pasta.join(formato.arquivo);
    // symlink_metadata não segue links: link (até pendurado) no nome fixo é sempre recusado,
    // senão o write escreveria no alvo, fora da pasta.
    let mut existentes = Vec::new();
    for p in [&html, &script] {
        match fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "{} é um link simbólico; remova-o antes de exportar",
                        p.display()
                    ),
                ))
            }
            Ok(_) => existentes.push(p.display().to_string()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    if !sobrescrever && !existentes.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("já existe: {}", existentes.join(", ")),
        ));
    }
    html_para(
        itens,
        &html,
        admin,
        &plat.nome_maquina(),
        &plat.data_hora(),
        formato.arquivo,
    )?;
    crate::script::gerar(itens, plat, &script)?;
    Ok(vec![html, script])
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::platform;

    #[test]
    fn exporta_so_os_dois_nomes_e_nao_sobrescreve() {
        let d = std::env::temp_dir().join(format!("limpa-exp-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let plat = platform::atual();
        let r = exportar(&[], &*plat, &d, true, false).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        let e = exportar(&[], &*plat, &d, true, false).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert!(exportar(&[], &*plat, &d, true, true).is_ok());
        assert!(exportar(&[], &*plat, &d.join("nao-existe"), true, true).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn recusa_link_simbolico_pendurado_mesmo_sobrescrevendo() {
        let d = std::env::temp_dir().join(format!("limpa-exp-link-{}", std::process::id()));
        let fora = d.join("fora.txt");
        let pasta = d.join("pasta");
        std::fs::create_dir_all(&pasta).unwrap();
        std::os::unix::fs::symlink(&fora, pasta.join(NOME_HTML)).unwrap();
        let plat = platform::atual();
        for sobrescrever in [false, true] {
            let e = exportar(&[], &*plat, &pasta, true, sobrescrever).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        }
        assert!(!fora.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
