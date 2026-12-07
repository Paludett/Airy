//! Script de limpeza: todos os comandos comentados, nunca executa nada.
//! O formato (PowerShell ou bash) vem da `Plataforma`.

use crate::model::{Item, Secao};
use crate::platform::Plataforma;
use crate::util::humano_opt;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// Como o script é escrito neste sistema.
pub struct FormatoScript {
    /// Nome do arquivo gerado (também citado no relatório HTML).
    pub arquivo: &'static str,
    /// Linhas iniciais (cabeçalho e avisos), já com o marcador de comentário.
    pub cabecalho: Vec<String>,
    /// Última linha (mensagem final).
    pub rodape: &'static str,
    /// `true`: BOM UTF-8 + CRLF (Windows PowerShell 5.1 estraga acentos sem BOM).
    pub bom_crlf: bool,
}

impl FormatoScript {
    /// Formato bash (Linux/macOS).
    pub fn bash() -> Self {
        let c = |s: &str| s.to_string();
        FormatoScript {
            arquivo: "comandos-limpeza.sh",
            cabecalho: vec![
                c("#!/usr/bin/env bash"),
                c("# ====================================================================="),
                c("#  Script de limpeza gerado pelo limpa-pc"),
                c("#"),
                c("#  NADA aqui roda sozinho: todos os comandos estão comentados."),
                c("#  Tire o '#' do começo SÓ das linhas que você quer executar."),
                c("#"),
                c("#  Como rodar:  bash comandos-limpeza.sh"),
                c("#  (os comandos que precisam de root já trazem 'sudo')"),
                c("# ====================================================================="),
            ],
            rodape: "echo 'Pronto.'",
            bom_crlf: false,
        }
    }
}

/// Escreve o script em `destino`, no formato da plataforma.
pub fn gerar(itens: &[Item], plat: &dyn Plataforma, destino: &Path) -> io::Result<()> {
    std::fs::write(destino, montar(itens, &plat.formato_script()))
}

fn montar(itens: &[Item], f: &FormatoScript) -> Vec<u8> {
    let mut l: Vec<String> = f.cabecalho.clone();
    let mut mapa: BTreeMap<Secao, Vec<&Item>> = BTreeMap::new();
    for i in itens.iter().filter(|i| !i.comandos.is_empty()) {
        mapa.entry(i.secao).or_default().push(i);
    }
    for (secao, mut lista) in mapa {
        lista.sort_by_key(|a| std::cmp::Reverse(a.tamanho));
        l.push(String::new());
        l.push(format!("# ===== {} =====", secao.titulo()));
        for i in lista {
            l.push(String::new());
            l.push(format!(
                "# [{}] {}  {}",
                i.risco.rotulo(),
                humano_opt(i.tamanho),
                i.nome
            ));
            if !i.detalhe.is_empty() {
                l.push(format!("#   {}", i.detalhe));
            }
            if !i.nota.is_empty() {
                l.push(format!("#   Obs: {}", i.nota));
            }
            for c in &i.comandos {
                // comandos que já começam com '#' são só dicas
                if c.starts_with('#') {
                    l.push(c.clone());
                } else {
                    l.push(format!("# {c}"));
                }
            }
        }
    }
    l.push(String::new());
    l.push(f.rodape.to_string());
    if f.bom_crlf {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice(l.join("\r\n").as_bytes());
        b
    } else {
        let mut s = l.join("\n");
        s.push('\n');
        s.into_bytes()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::model::Risco;

    fn item(cmd: &str) -> Item {
        Item {
            secao: Secao::Sistema,
            nome: "Teste".into(),
            detalhe: String::new(),
            tamanho: Some(1024),
            risco: Risco::Seguro,
            nota: "n".into(),
            comandos: vec![cmd.into(), "# dica".into()],
            caminhos: Vec::new(),
            so_conteudo: false,
            acao_admin: None,
        }
    }

    #[test]
    fn bash_tudo_comentado() {
        let b = montar(&[item("rm -rf /x")], &FormatoScript::bash());
        let s = String::from_utf8(b).unwrap();
        assert!(s.starts_with("#!/usr/bin/env bash\n"));
        assert!(s.contains("\n# rm -rf /x\n"));
        assert!(!s.contains('\r'));
        // só o rodapé fixo é linha ativa
        let ativas: Vec<_> = s
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        assert_eq!(ativas, vec!["echo 'Pronto.'"]);
    }
}
