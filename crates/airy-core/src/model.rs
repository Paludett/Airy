//! Tipos compartilhados entre as varreduras e os relatórios.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Risco {
    /// Pode apagar sem medo: é cache/lixo que se recria sozinho.
    Seguro,
    /// Provavelmente inútil, mas confira se você usa.
    Revisar,
    /// Dá pra apagar, mas tem efeito colateral (ex: shader cache → stutter).
    Cuidado,
    /// Só informativo; decida você.
    Info,
}

impl Risco {
    pub fn rotulo(self) -> &'static str {
        match self {
            Risco::Seguro => "SEGURO",
            Risco::Revisar => "REVISAR",
            Risco::Cuidado => "CUIDADO",
            Risco::Info => "INFO",
        }
    }

    pub const TODOS: [Risco; 4] = [Risco::Seguro, Risco::Revisar, Risco::Cuidado, Risco::Info];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Secao {
    Bloatware,
    AppsStore,
    ProgramasGrandes,
    Caches,
    Projetos,
    Downloads,
    Gigantes,
    Duplicados,
    Sistema,
    Autoinicio,
}

impl Secao {
    /// Ordem de exibição (a mesma da declaração).
    pub const TODAS: [Secao; 10] = [
        Secao::Bloatware,
        Secao::AppsStore,
        Secao::ProgramasGrandes,
        Secao::Caches,
        Secao::Projetos,
        Secao::Downloads,
        Secao::Gigantes,
        Secao::Duplicados,
        Secao::Sistema,
        Secao::Autoinicio,
    ];

    pub fn titulo(self) -> &'static str {
        match self {
            Secao::Bloatware => "Programas que provavelmente são bloatware",
            Secao::AppsStore => "Apps da Microsoft Store que dá pra remover",
            Secao::ProgramasGrandes => "Programas grandes (veja se você ainda usa)",
            Secao::Caches => "Caches, temporários e lixo",
            Secao::Projetos => "Pastas de projeto regeneráveis (node_modules, target...)",
            Secao::Downloads => "Downloads antigos ou pesados",
            Secao::Gigantes => "Arquivos gigantes na sua pasta de usuário",
            Secao::Duplicados => "Arquivos duplicados na sua pasta de usuário",
            Secao::Sistema => "Limpezas do sistema",
            Secao::Autoinicio => "Inicia com o sistema (só informativo)",
        }
    }

    /// Quantos itens mostrar no terminal (o HTML mostra todos).
    pub fn limite_terminal(self) -> usize {
        match self {
            Secao::ProgramasGrandes | Secao::Gigantes | Secao::Downloads | Secao::Duplicados => 12,
            _ => 25,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Item {
    pub secao: Secao,
    pub nome: String,
    /// Caminho, fabricante ou outro detalhe útil.
    pub detalhe: String,
    /// `None` quando não dá pra medir (ex: limpeza do WinSxS).
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub tamanho: Option<u64>,
    pub risco: Risco,
    pub nota: String,
    /// Aviso da última varredura. A execução verifica a lista novamente.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub bloqueado: Option<String>,
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub bloqueio: Option<crate::processos::Bloqueio>,
    /// Comandos PowerShell que fariam a limpeza. Vão comentados no .ps1.
    pub comandos: Vec<String>,
    /// Caminhos reais que a limpeza apagaria. Vazio = item só de comando
    /// (desinstalar programa, journald, DISM): a interface só mostra o comando.
    #[cfg_attr(feature = "ts", ts(type = "string[]"))]
    #[serde(default)]
    pub caminhos: Vec<std::path::PathBuf>,
    /// `true` quando algum caminho é pasta cuja limpeza apaga só o CONTEÚDO (a pasta em si
    /// nunca some: %TEMP%, ~/.cache/x...). Caminhos que são arquivo são removidos por inteiro.
    /// `false`: o próprio caminho é removido (projetos, downloads, gigantes).
    #[serde(default)]
    pub so_conteudo: bool,
    /// Ação de administrador que o app sabe executar (elevando só nela). Preenchida pela
    /// plataforma. `None`: item só de comando (desinstalar programa, Docker...).
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(default)]
    pub acao_admin: Option<crate::admin::AcaoAdmin>,
    /// Duplicados: a cópia que fica. `caminhos` guarda só as outras; o backend recusa o item
    /// se esta cópia sumir, então nunca se apaga o grupo inteiro.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    #[serde(default)]
    pub mantido: Option<std::path::PathBuf>,
    /// Programas: meses desde o último uso. `None` = sem dados de uso (nunca significa
    /// "não usado"). Dado pessoal: fica só na máquina e não entra no relatório exportado.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    #[serde(default)]
    pub uso_meses: Option<u32>,
    /// Steam órfã: pasta PRINCIPAL da Steam, para revalidar com todas as bibliotecas.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub steam: Option<std::path::PathBuf>,
    /// Epic/GOG órfã: de onde revalidar na hora de apagar.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub launcher: Option<crate::launchers::Origem>,
}
