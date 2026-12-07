# limpa-pc

Varre o Windows atrás de bloatware e de coisas que ocupam espaço à toa.
**Não apaga nada**: mostra no terminal, gera `relatorio-limpeza.html` e
`comandos-limpeza.ps1` (Windows) ou `comandos-limpeza.sh` (Linux) com todos os comandos comentados.

## O que ele procura

- Programas Win32 de fábrica/trial (McAfee, Norton, WildTangent, "otimizadores"...)
- Apps da Store inúteis (Bing News, Clipchamp, Cortana, Solitaire...)
- Programas grandes, pra você decidir se ainda usa
- Caches: %TEMP%, Windows Update, navegadores, Discord, Spotify, Steam, VS Code
- Caches de dev: npm, yarn, pnpm, pip, cargo, go, gradle, maven, nuget, pub
- Pastas regeneráveis nos seus projetos: `node_modules`, `target/` (Rust/Maven), `build/` (Gradle), `.next`, venvs
- Downloads antigos (instaladores/zips com mais de 30 dias) ou muito pesados
- Arquivos gigantes na pasta do usuário
- Windows.old, hiberfil.sys e limpeza do WinSxS via DISM

Drivers (NVIDIA, Realtek, Intel), runtimes (Visual C++, .NET), Steam, winget
e o app de controle de desempenho do notebook ficam numa lista de proteção
e nunca aparecem como sugestão. As listas estão em `crates/limpa-core/src/listas.rs`.

## Compilar e rodar

1. Instale o Rust: https://rustup.rs (aceite instalar o Visual Studio Build Tools quando pedir)
2. Abra o **Terminal como administrador** nesta pasta
3. `cargo run --release`

Opções: `--saida <pasta>`, `--sem-projetos`, `--min-programa <MB>`, `--min-gigante <MB>`, `--help`.

## Rodar os comandos

Abra `comandos-limpeza.ps1` (Windows) ou `comandos-limpeza.sh` (Linux), tire o `#` só das linhas que quiser e rode:

```
powershell -ExecutionPolicy Bypass -File .\comandos-limpeza.ps1
```
