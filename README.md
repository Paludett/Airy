<p align="center"><img src="app/src/ui/marca.svg" alt="Airy" height="56"></p>

# Airy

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

## Instaladores (Releases)

Tag `v*` gera um Release **em rascunho** com `.msi`/`.exe` (Windows), `.AppImage`/`.deb` (Linux) e `.dmg` (macOS); publicar é manual. O `.AppImage` é bem maior (~86 MB) porque já vem com o WebKitGTK embutido; os demais instaladores ficam em poucos MB. O workflow `Release` também roda por `workflow_dispatch` (sem tag): só builda e sobe os instaladores como artifacts.

O workflow usa a versão da tag no app e no `latest.json`. Builds de tag exigem os secrets `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Após a publicação, versões com updater verificam o GitHub ao abrir e oferecem a instalação. O Tauri valida a assinatura do pacote e a versão assinada antes de instalar.

A assinatura do updater é própria do Tauri. Os instaladores ainda podem gerar avisos do sistema na primeira abertura:

- **Windows (SmartScreen):** "O Windows protegeu seu computador" → **Mais informações** → **Executar assim mesmo**.
- **macOS (Gatekeeper):** "não pode ser aberto porque o desenvolvedor não pode ser verificado" → clique com o botão direito no app → **Abrir** → **Abrir**. Ou em Ajustes do Sistema → Privacidade e Segurança → **Abrir Mesmo Assim**. Se disser que o app está "danificado": `xattr -cr /Applications/Airy.app`.
- **Linux:** `chmod +x Airy*.AppImage` e execute, ou `sudo apt install ./Airy*.deb`.

## Rodar os comandos

Abra `comandos-limpeza.ps1` (Windows) ou `comandos-limpeza.sh` (Linux), tire o `#` só das linhas que quiser e rode:

```
powershell -ExecutionPolicy Bypass -File .\comandos-limpeza.ps1
```

## Licença

[MIT](LICENSE).
