//! Política de bloqueio de caches por processos ativos.

#[derive(Clone, Copy, Debug)]
pub struct Bloqueio {
    app: &'static str,
    nomes: &'static [&'static str],
}

impl Bloqueio {
    pub const fn new(app: &'static str, nomes: &'static [&'static str]) -> Self {
        Self { app, nomes }
    }

    pub(crate) fn aviso(self, processos: &Result<Vec<String>, String>) -> Option<String> {
        match processos {
            Ok(processos) => processos
                .iter()
                .any(|p| {
                    let nome = p.to_ascii_lowercase();
                    self.nomes
                        .contains(&nome.strip_suffix(".exe").unwrap_or(&nome))
                })
                .then(|| format!("Feche {} para limpar", self.app)),
            Err(erro) => Some(format!(
                "Não foi possível verificar se {} está aberto: {erro}",
                self.app
            )),
        }
    }
}
