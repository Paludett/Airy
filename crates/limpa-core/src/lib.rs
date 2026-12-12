//! Núcleo do limpa-pc: varreduras, modelo e o trait `Plataforma`.
//! Tudo que depende do sistema operacional vive em `platform/`.

pub mod admin;
pub mod antivirus;
pub mod autoinicio;
pub mod backups_ios;
pub mod config;
pub mod denylist;
pub mod docker;
pub mod duplicados;
pub mod espaco;
pub mod ferramentas;
pub mod historico;
pub mod launchers;
pub mod limpar;
pub mod listas;
pub mod model;
pub mod planejar;
pub mod platform;
pub mod processos;
pub mod programas;
pub mod projetos;
pub mod protegidos;
pub mod relatorio;
pub mod scan;
pub mod script;
pub mod steam;
pub mod util;
