//! Ações que exigem administrador (#33). Enum FECHADO: programa e argumentos fixos no código,
//! nunca texto vindo de item, de comando exibido ou da interface. A elevação em si
//! (UAC/pkexec) fica em `Plataforma::elevar`; aqui só se decide O QUE pode rodar.

use crate::platform::Plataforma;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gerenciador {
    Dnf,
    Apt,
    Pacman,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AcaoAdmin {
    DismCleanup,
    DismResetBase,
    DesativarHibernacao,
    VacuumJournal,
    LimparCachePacotes(Gerenciador),
}

impl AcaoAdmin {
    /// Programa e argumentos fixos. Sem shell, sem string montada.
    pub fn comando(self) -> (&'static str, &'static [&'static str]) {
        match self {
            AcaoAdmin::DismCleanup => (
                "Dism.exe",
                &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
            ),
            AcaoAdmin::DismResetBase => (
                "Dism.exe",
                &[
                    "/Online",
                    "/Cleanup-Image",
                    "/StartComponentCleanup",
                    "/ResetBase",
                ],
            ),
            AcaoAdmin::DesativarHibernacao => ("powercfg.exe", &["-h", "off"]),
            AcaoAdmin::VacuumJournal => ("journalctl", &["--vacuum-size=200M"]),
            AcaoAdmin::LimparCachePacotes(Gerenciador::Dnf) => ("dnf", &["clean", "all"]),
            AcaoAdmin::LimparCachePacotes(Gerenciador::Apt) => ("apt-get", &["clean"]),
            AcaoAdmin::LimparCachePacotes(Gerenciador::Pacman) => {
                ("pacman", &["-Sc", "--noconfirm"])
            }
        }
    }

    /// Tempo máximo (inclui o usuário digitar a senha / aceitar o UAC).
    pub fn limite(self) -> Duration {
        match self {
            AcaoAdmin::DismCleanup | AcaoAdmin::DismResetBase => Duration::from_secs(40 * 60),
            _ => Duration::from_secs(5 * 60),
        }
    }
}

/// Quem eleva. Atrás de trait para os testes nunca elevarem nem rodarem comando real.
pub trait Elevacao {
    fn rodar(&self, a: AcaoAdmin) -> Result<(), String>;
}

/// Elevação real: delega à plataforma.
pub struct ElevacaoReal<'a>(pub &'a dyn Plataforma);

impl Elevacao for ElevacaoReal<'_> {
    fn rodar(&self, a: AcaoAdmin) -> Result<(), String> {
        let (prog, args) = a.comando();
        self.0.elevar(prog, args, a.limite())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn comandos_fixos() {
        assert_eq!(
            AcaoAdmin::VacuumJournal.comando(),
            ("journalctl", &["--vacuum-size=200M"][..])
        );
        assert_eq!(
            AcaoAdmin::LimparCachePacotes(Gerenciador::Dnf).comando(),
            ("dnf", &["clean", "all"][..])
        );
        assert!(AcaoAdmin::DismResetBase.comando().1.contains(&"/ResetBase"));
    }
}
