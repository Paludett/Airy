//! Espaço recuperável do Docker, perguntado ao próprio Docker (`docker system df`).
//! Só parser e montagem dos itens; quem executa o comando é a `Plataforma`.
//! Os comandos de limpeza vão só como texto: itens sem caminhos, o app nunca executa.

use crate::model::{Item, Risco, Secao};
use crate::util::humano;

/// Nome do item de pasta do Windows que este módulo substitui quando o Docker responde.
pub const NOME_DESKTOP: &str = "Dados do Docker Desktop";
/// Argumentos do único comando que o app executa.
pub const ARGS_DF: [&str; 4] = ["system", "df", "--format", "{{json .}}"];
const MIN_BYTES: u64 = 100_000_000;

/// "4.033GB (57%)" -> bytes (o Docker usa unidades decimais).
fn parse_tamanho(s: &str) -> Option<u64> {
    let s = s.split_whitespace().next()?;
    let fim = s.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
    let n: f64 = s[..fim].parse().ok()?;
    let mult = match &s[fim..] {
        "B" => 1.0,
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    Some((n * mult) as u64)
}

/// Itens a partir da saída de `docker system df --format '{{json .}}'`.
/// `None` (Docker ausente/parado) ou saída inesperada = nenhum item.
pub fn itens(saida: Option<&str>) -> Vec<Item> {
    let mut it = Vec::new();
    for linha in saida.unwrap_or("").lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(linha) else {
            continue;
        };
        let campo = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("");
        let Some(bytes) = parse_tamanho(campo("Reclaimable")).filter(|b| *b >= MIN_BYTES) else {
            continue;
        };
        let (nome, cmd, risco, nota) = match campo("Type") {
            "Build Cache" => (
                "Docker: cache de build",
                "docker builder prune -f",
                Risco::Seguro,
                "Recriado no próximo build (mais lento na primeira vez).",
            ),
            "Containers" => (
                "Docker: containers parados",
                "docker container prune -f",
                Risco::Revisar,
                "Confira se não quer reiniciar algum deles.",
            ),
            "Images" => (
                "Docker: imagens sem uso",
                "docker image prune -a -f",
                Risco::Revisar,
                "Serão baixadas de novo quando precisar.",
            ),
            "Local Volumes" => (
                "Docker: volumes órfãos",
                "docker volume prune -f",
                Risco::Cuidado,
                "Podem ter dados de banco de dados. Confira antes.",
            ),
            _ => continue,
        };
        it.push(Item {
            secao: Secao::Caches,
            nome: nome.into(),
            detalhe: format!("{} de {} em uso total", humano(bytes), campo("Size")),
            tamanho: Some(bytes),
            risco,
            nota: nota.into(),
            comandos: vec![cmd.into()],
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
    it
}

#[cfg(test)]
mod testes {
    use super::*;

    const DF: &str = r#"{"Active":"3","Reclaimable":"1.5GB (30%)","Size":"5GB","TotalCount":"10","Type":"Images"}
{"Active":"0","Reclaimable":"0B (0%)","Size":"0B","TotalCount":"0","Type":"Containers"}
{"Active":"33","Reclaimable":"4.033GB (57%)","Size":"6.953GB","TotalCount":"110","Type":"Local Volumes"}
{"Active":"0","Reclaimable":"800MB","Size":"1GB","TotalCount":"5","Type":"Build Cache"}
{"Active":"0","Reclaimable":"50MB","Size":"1GB","TotalCount":"5","Type":"Outro"}
lixo"#;

    #[test]
    fn monta_itens_so_comando() {
        let it = itens(Some(DF));
        assert_eq!(it.len(), 3); // containers < limiar, "Outro" e lixo ignorados
        assert!(it.iter().all(|i| i.caminhos.is_empty() && !i.so_conteudo));
        let vol = it.iter().find(|i| i.nome.contains("volumes")).unwrap();
        assert_eq!(vol.risco, Risco::Cuidado);
        assert_eq!(vol.tamanho, Some(4_033_000_000));
        assert_eq!(vol.comandos, vec!["docker volume prune -f"]);
        let b = it.iter().find(|i| i.nome.contains("build")).unwrap();
        assert_eq!((b.risco, b.tamanho), (Risco::Seguro, Some(800_000_000)));
    }

    #[test]
    fn sem_docker_nada() {
        assert!(itens(None).is_empty());
        assert!(itens(Some("")).is_empty());
    }

    #[test]
    fn unidades() {
        assert_eq!(parse_tamanho("1.5kB (2%)"), Some(1500));
        assert_eq!(parse_tamanho("0B"), Some(0));
        assert_eq!(parse_tamanho("abc"), None);
    }
}
