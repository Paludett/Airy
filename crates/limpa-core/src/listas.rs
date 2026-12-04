//! Listas de nomes conhecidos. Edite à vontade: é aqui que você ensina o
//! programa o que é lixo e o que NUNCA deve ser sugerido.
//! Todas as comparações são feitas em minúsculas.

/// Programas Win32 que nunca devem aparecer como sugestão de remoção.
/// Drivers, runtimes e o app de controle do notebook (modo desempenho/ventoinhas).
pub const WIN32_MANTER: &[&str] = &[
    "nvidia",
    "realtek",
    "intel(r)",
    "intel ",
    "amd ",
    "microsoft visual c++",
    ".net",
    "microsoft edge webview2",
    "directx",
    "steam",
    "microsoft update health",
    "windows sdk",
    "windows software development kit",
    "dolby",
    "waves maxxaudio",
    "synaptics",
    "elan",
    "killer",
    // Apps de controle de desempenho/ventoinha dos notebooks gamer:
    "nitrosense",
    "predatorsense",
    "armoury crate",
    "lenovo vantage",
    "legion",
    "omen gaming hub",
    "omen command center",
    "msi center",
    "dragon center",
    "control center",
    "gaming center",
    "clevo",
];

/// Programas Win32 que quase sempre são bloatware/trial que veio de fábrica.
pub const WIN32_BLOAT: &[(&str, &str)] = &[
    (
        "mcafee",
        "Antivírus trial de fábrica. O Windows Defender já protege e pesa menos.",
    ),
    (
        "norton",
        "Antivírus trial de fábrica. O Windows Defender já protege e pesa menos.",
    ),
    (
        "avast",
        "Antivírus de terceiros: costuma pesar e mostrar propaganda.",
    ),
    (
        "avg ",
        "Antivírus de terceiros: costuma pesar e mostrar propaganda.",
    ),
    ("wildtangent", "Joguinhos de fábrica com propaganda."),
    ("candy crush", "Joguinho pré-instalado."),
    ("booking.com", "Atalho promocional pré-instalado."),
    ("expressvpn", "VPN trial pré-instalada."),
    (
        "iobit",
        "\"Otimizadores\" da IObit costumam mais atrapalhar que ajudar.",
    ),
    (
        "advanced systemcare",
        "\"Otimizador\" que mais atrapalha que ajuda.",
    ),
    (
        "driver booster",
        "Atualizador de drivers de terceiros: prefira os do site da fabricante/NVIDIA.",
    ),
    (
        "driver easy",
        "Atualizador de drivers de terceiros: prefira os do site da fabricante/NVIDIA.",
    ),
    ("segurazo", "Antivírus falso/adware."),
    ("web companion", "Adware que vem junto com instaladores."),
    ("wave browser", "Navegador adware."),
    ("onelaunch", "Adware."),
    (
        "cyberlink",
        "Software de mídia de fábrica, geralmente trial.",
    ),
    ("wps office", "Office de fábrica com propaganda."),
    ("hp wolf", "Software de segurança da HP de fábrica."),
    ("hp sure", "Software de segurança da HP de fábrica."),
    (
        "dell supportassist",
        "Assistente da Dell: útil pra drivers, mas roda em segundo plano.",
    ),
    ("mybitdefender", "Antivírus trial de fábrica."),
];

/// Fabricantes que costumam instalar utilitários duvidosos. Só marca como REVISAR.
pub const WIN32_FABRICANTE_REVISAR: &[&str] = &[
    "acer",
    "asus",
    "lenovo",
    "hp ",
    "hewlett",
    "dell",
    "samsung",
    "positivo",
    "multilaser",
];

/// Apps da Store (UWP/Appx) que nunca devem ser sugeridos (prefixo do Name).
pub const APPX_MANTER: &[&str] = &[
    "microsoft.windowsstore",
    "microsoft.storepurchaseapp",
    "microsoft.desktopappinstaller", // winget!
    "microsoft.windowsterminal",
    "microsoft.windowscalculator",
    "microsoft.windows.photos",
    "microsoft.windowsnotepad",
    "microsoft.paint",
    "microsoft.screensketch",
    "microsoft.sechealthui",
    "microsoft.gamingservices",
    "microsoft.vclibs",
    "microsoft.ui.xaml",
    "microsoft.net",
    "microsoft.windowsappruntime",
    "microsoft.services.store",
    "microsoft.hevcvideoextension",
    "microsoft.webpimageextension",
    "microsoft.webmediaextensions",
    "microsoft.vp9videoextensions",
    "microsoft.heifimageextension",
    "microsoft.rawimageextension",
    "microsoft.avcencodervideoextension",
    "nvidiacorp.",
    "realteksemiconductorcorp.",
    "appup.intel",
    "advancedmicrodevicesinc",
    "dolbylaboratories.",
];

/// Apps da Store que normalmente são inúteis. (prefixo do Name, risco é decidido em `revisar`)
pub const APPX_BLOAT: &[(&str, &str)] = &[
    ("microsoft.bingnews", "Notícias do Bing."),
    ("microsoft.bingweather", "Clima do Bing."),
    ("microsoft.bingsearch", "Integração de pesquisa do Bing."),
    ("microsoft.gethelp", "App \"Obter Ajuda\"."),
    ("microsoft.getstarted", "App \"Dicas\"."),
    (
        "microsoft.microsoftsolitairecollection",
        "Paciência com propaganda.",
    ),
    ("microsoft.people", "App Pessoas."),
    ("microsoft.windowsfeedbackhub", "Hub de Feedback."),
    ("microsoft.zunevideo", "Filmes e TV."),
    ("clipchamp.clipchamp", "Editor de vídeo Clipchamp."),
    ("microsoft.todos", "Microsoft To Do."),
    ("microsoft.powerautomatedesktop", "Power Automate."),
    (
        "microsoft.microsoftofficehub",
        "Atalho/propaganda do Office.",
    ),
    ("microsoft.549981c3f5f10", "Cortana."),
    ("microsoft.windowsmaps", "Mapas."),
    ("microsoft.mixedreality.portal", "Realidade Mista."),
    ("microsoft.skypeapp", "Skype."),
    ("microsoft.copilot", "Copilot."),
    ("microsoft.windows.devhome", "Dev Home (descontinuado)."),
    ("microsoftteams", "Teams pessoal."),
    ("msteams", "Teams."),
    ("king.com.", "Joguinho pré-instalado."),
    ("disney.", "App pré-instalado."),
    ("bytedancepte.", "TikTok pré-instalado."),
    ("facebook.", "App pré-instalado."),
    ("amazonvideo.", "Prime Video pré-instalado."),
    ("5a894077.mcafeesecurity", "McAfee da Store."),
];

/// Apps da Store que DÁ pra remover, mas que talvez você use.
pub const APPX_REVISAR: &[(&str, &str)] = &[
    (
        "microsoft.zunemusic",
        "Media Player. Remova só se usa outro player.",
    ),
    ("microsoft.yourphone", "Vincular ao Celular."),
    ("microsoft.outlookforwindows", "Novo Outlook."),
    ("microsoft.microsoftstickynotes", "Notas Autoadesivas."),
    ("microsoft.windowssoundrecorder", "Gravador de Som."),
    ("microsoft.windowsalarms", "Relógio/Alarmes."),
    ("microsoft.office.onenote", "OneNote."),
    ("spotifyab.", "Spotify (se usa, mantenha)."),
    (
        "microsoft.gamingapp",
        "App Xbox. Precisa dele pra Game Pass; CS2 via Steam não usa.",
    ),
    (
        "microsoft.xboxgamingoverlay",
        "Xbox Game Bar. Sem ele o Win+G para de funcionar.",
    ),
    ("microsoft.xboxapp", "App Xbox antigo."),
    (
        "microsoft.xboxspeechtotextoverlay",
        "Overlay de fala do Xbox.",
    ),
];

/// Extensões consideradas "instalador/arquivo compactado" na pasta Downloads.
pub const EXT_DOWNLOAD: &[&str] = &[
    "exe", "msi", "iso", "zip", "rar", "7z", "tar", "gz", "img", "dmg", "apk",
];
