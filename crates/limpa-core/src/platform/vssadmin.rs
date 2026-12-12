//! Parser da saída de `vssadmin list shadowstorage` (só leitura). O vssadmin é localizado
//! (pt-BR, inglês...), então não dependemos do texto dos rótulos: em cada associação
//! (bloco que começa numa linha com `Volume{`) a primeira linha com tamanho é o espaço USADO.

/// Soma, de todas as associações, o espaço usado pelos pontos de restauração (bytes).
/// `None` se a saída não trouxe nenhum tamanho.
pub fn parse_shadowstorage(saida: &str) -> Option<u64> {
    let (mut total, mut achou, mut no_bloco) = (0u64, false, false);
    for linha in saida.lines() {
        if linha.contains("Volume{") && no_bloco {
            no_bloco = false;
        }
        if !no_bloco {
            if let Some(b) = tamanho_da_linha(linha) {
                total += b;
                achou = true;
                no_bloco = true;
            }
        }
    }
    achou.then_some(total)
}

/// Lê o valor depois do último `:` ("12,5 GB (2%)"). Último separador `,`/`.` = decimal.
fn tamanho_da_linha(linha: &str) -> Option<u64> {
    let valor = linha.rsplit_once(':')?.1.trim();
    let mut partes = valor.split_whitespace();
    let num = partes.next()?;
    let mult: f64 = match partes.next()?.to_ascii_uppercase().as_str() {
        "B" | "BYTES" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        "TB" => 1024.0_f64.powi(4),
        _ => return None,
    };
    let pos = num.rfind([',', '.']);
    let (int, frac) = match pos {
        Some(p) => (&num[..p], &num[p + 1..]),
        None => (num, ""),
    };
    let int: String = int.chars().filter(|c| c.is_ascii_digit()).collect();
    if int.is_empty() || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let v: f64 = format!("{int}.{}", if frac.is_empty() { "0" } else { frac })
        .parse()
        .ok()?;
    Some((v * mult) as u64)
}

#[cfg(test)]
mod testes {
    use super::*;

    const EN: &str = "vssadmin 1.1 - Volume Shadow Copy Service administrative command-line tool\r\n\r\n\
Shadow Copy Storage association\r\n   For volume: (C:)\\\\?\\Volume{aaaa-1}\\\r\n   Shadow Copy Storage volume: (C:)\\\\?\\Volume{aaaa-1}\\\r\n   Used Shadow Copy Storage space: 12.5 GB (2%)\r\n   Allocated Shadow Copy Storage space: 13.1 GB (2%)\r\n   Maximum Shadow Copy Storage space: 47.6 GB (10%)\r\n\r\n\
Shadow Copy Storage association\r\n   For volume: (D:)\\\\?\\Volume{bbbb-2}\\\r\n   Shadow Copy Storage volume: (D:)\\\\?\\Volume{bbbb-2}\\\r\n   Used Shadow Copy Storage space: 512 MB (0%)\r\n   Allocated Shadow Copy Storage space: 600 MB (0%)\r\n   Maximum Shadow Copy Storage space: UNBOUNDED (100%)\r\n";

    const PT: &str = "vssadmin 1.1 - Ferramenta de linha de comando administrativa do Serviço de Cópias de Sombra de Volume\r\n\r\n\
Associação de armazenamento de cópias de sombra\r\n   Para o volume: (C:)\\\\?\\Volume{aaaa-1}\\\r\n   Volume de armazenamento de cópias de sombra: (C:)\\\\?\\Volume{aaaa-1}\\\r\n   Espaço de armazenamento de cópias de sombra usado: 12,5 GB (2%)\r\n   Espaço de armazenamento de cópias de sombra alocado: 13,1 GB (2%)\r\n   Espaço de armazenamento de cópias de sombra máximo: 47,6 GB (10%)\r\n";

    const GB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn ingles_soma_so_o_usado_de_cada_volume() {
        let esperado = (12.5 * GB as f64) as u64 + 512 * 1024 * 1024;
        assert_eq!(parse_shadowstorage(EN), Some(esperado));
    }

    #[test]
    fn pt_br_virgula_decimal() {
        assert_eq!(parse_shadowstorage(PT), Some((12.5 * GB as f64) as u64));
    }

    #[test]
    fn sem_pontos_de_restauracao() {
        assert_eq!(
            parse_shadowstorage("No items found that satisfy the query."),
            None
        );
        assert_eq!(parse_shadowstorage(""), None);
    }
}
