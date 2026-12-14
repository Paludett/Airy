<p align="center"><img src="app/src/ui/marca.svg" alt="Airy" height="56"></p>

<p align="center">
Encontra bloatware e coisas que ocupam espaço à toa no seu computador, mostra tudo
com nível de risco e só remove o que <strong>você</strong> marcar e confirmar.
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licença MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-blue"></a>
  <a href="https://github.com/Paludett/Airy/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Paludett/Airy/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/Paludett/Airy/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Paludett/Airy?include_prereleases"></a>
</p>

<p align="center"><a href="https://paludett.github.io/Airy/">Página do projeto</a></p>

# Airy

App desktop (Tauri) para **Windows, macOS e Linux**, mais uma **CLI** que só gera relatório e script, sem apagar nada.

| Escuro | Claro |
| --- | --- |
| ![Varredura (escuro)](docs/capturas/varredura-escuro.png) | ![Varredura (claro)](docs/capturas/varredura-claro.png) |
| ![Resultados (escuro)](docs/capturas/resultados-escuro.png) | ![Resultados (claro)](docs/capturas/resultados-claro.png) |

## O que ele faz

Procura:

- Programas de fábrica/trial e "otimizadores" (Windows); apps da Microsoft Store/AppX (Windows)
- Programas grandes e programas sem uso, para você decidir se ainda precisa deles
- Caches e temporários: sistema, navegadores, Discord, Spotify, Steam, editores/IDEs
- Caches de desenvolvimento: npm, yarn, pnpm, pip, cargo, go, gradle, maven, nuget, pub, Docker
- Pastas regeneráveis em projetos: `node_modules`, `target/`, `build/`, `.next`, venvs
- Downloads antigos ou pesados
- Arquivos grandes e arquivos duplicados na pasta do usuário
- Itens de inicialização (o que abre junto com o sistema)
- Limpezas do sistema (veja a tabela por sistema abaixo)

O que **não** faz: não apaga nada sem sua confirmação, não mexe em drivers, runtimes nem na Steam, não envia dados para fora e não executa comandos de "só comando" (ficam no script gerado para você rodar).

## Segurança

- **Nada é apagado sem confirmação.** A tela de Confirmação mostra o que sai, o destino de cada item e o espaço a liberar.
- **Lixeira por padrão.** O espaço só volta quando você esvazia a Lixeira.
- **Exclusão definitiva só para item regenerável** (caches, `node_modules`, `target/`...), e só com a caixa de confirmação extra marcada.
- **Itens protegidos nunca viram sugestão:** drivers, runtimes (Visual C++, .NET), Steam, winget e o app de desempenho do notebook. As listas estão em `crates/limpa-core/src/listas.rs`; você soma as suas em Configurações.
- **Modo seguro** (Configurações): só varredura e relatório. O backend recusa executar limpeza, não é só um botão escondido.
- **Allowlist de pastas.** O backend revalida todo caminho vindo da interface: só aceita o que está dentro das raízes permitidas, nunca a própria pasta do usuário, nunca segue link simbólico.
- **Relatório e script para revisar antes:** HTML e script `.ps1`/`.sh` com todos os comandos comentados.

## Instalação

Baixe o instalador do seu sistema na [última release](https://github.com/Paludett/Airy/releases/latest).

**Windows** — `.msi` ou `.exe`. Na primeira abertura o SmartScreen avisa "O Windows protegeu seu computador": **Mais informações** → **Executar assim mesmo**.

**macOS** — `.dmg`. O Gatekeeper avisa que o desenvolvedor não pode ser verificado: botão direito no app → **Abrir** → **Abrir** (ou Ajustes do Sistema → Privacidade e Segurança → **Abrir Mesmo Assim**). Se disser que o app está "danificado":

```
xattr -cr /Applications/Airy.app
```

**Linux** — `.AppImage` ou `.deb`:

```
chmod +x Airy*.AppImage && ./Airy*.AppImage
sudo apt install ./Airy*.deb
```

O `.AppImage` é maior (~86 MB) porque já traz o WebKitGTK embutido.

### Atualização automática

O app verifica a última release ao abrir e oferece instalar a nova versão. O pacote tem assinatura do updater (Tauri), validada antes de instalar. Isso é separado das assinaturas do sistema, por isso os avisos de primeira abertura acima ainda aparecem.

## Uso

### App

1. **Varredura** → **Varrer**. As etapas aparecem conforme terminam e dá para **Cancelar**.
2. **Resultados**: filtre por nome ou risco (seguro, atenção, cuidado, info), marque itens ou seções inteiras e, se quiser, exporte o relatório e o script.
3. **Confirmação**: revisão final. **Nada foi apagado até aqui.**
4. **Limpeza**: executa; um item que falha não interrompe os outros.

Além disso: **Histórico** (limpezas feitas, com filtros de data e de caminho) e **Configurações** (tema claro/escuro/sistema, idioma pt-BR/English, limiares de "programa grande" e "arquivo gigante", pastas ignoradas, protegidos extras, modo seguro). Ficam em `~/.limpa-pc/config.json`; o histórico em `~/.limpa-pc/historico.jsonl`.

| Escuro | Claro |
| --- | --- |
| ![Confirmação (escuro)](docs/capturas/confirmacao-escuro.png) | ![Confirmação (claro)](docs/capturas/confirmacao-claro.png) |
| ![Histórico (escuro)](docs/capturas/historico-escuro.png) | ![Histórico (claro)](docs/capturas/historico-claro.png) |
| ![Configurações (escuro)](docs/capturas/configuracoes-escuro.png) | ![Configurações (claro)](docs/capturas/configuracoes-claro.png) |

### CLI (só relatório, não apaga nada)

```
cargo run --release -- [opções]
```

| Opção | Efeito |
| --- | --- |
| `--saida <pasta>` | onde salvar os arquivos (padrão: pasta atual) |
| `--sem-projetos` | não varre a pasta do usuário atrás de `node_modules`/`target`/arquivos gigantes |
| `--min-programa <MB>` | tamanho mínimo para listar um programa como grande (padrão 500) |
| `--min-gigante <MB>` | tamanho mínimo para um arquivo gigante (padrão 1024) |
| `-h`, `--help` | ajuda |

Gera `relatorio-limpeza.html` e `comandos-limpeza.ps1` (Windows) ou `comandos-limpeza.sh` (Linux/macOS) com todos os comandos comentados. Tire o `#` só das linhas que quiser e rode, por exemplo no Windows:

```
powershell -ExecutionPolicy Bypass -File .\comandos-limpeza.ps1
```

No Windows, rode o terminal como administrador para medir as pastas do sistema.

## O que muda por sistema

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Programas e apps | Win32 + apps da Store (AppX) | apps `.app` instalados | programas do sistema e Flatpak |
| Limpezas do sistema | `Windows.old`, `hiberfil.sys`, WinSxS (DISM), pontos de restauração (VSS), relatórios de erro, Windows Update | Lixeira, cache do Homebrew, Xcode (DerivedData, Archives, iOS DeviceSupport), simuladores indisponíveis, backups de iOS, snapshots do Time Machine | caches de pacotes (APT, DNF, Pacman), kernels antigos, journal do systemd, runtimes Flatpak sem uso, revisões antigas de snap (só comando) |
| Itens de inicialização | registro e pastas de inicialização | LaunchAgents/LaunchDaemons | entradas `.desktop` de autostart |
| Administrador | UAC, só para a ação daquele item (DISM, hibernação) | sem elevação: itens que precisam ficam como comando no script | `pkexec`, só para a ação daquele item (journal, caches de pacotes) |

Se você recusar a elevação, só aquele item falha. No macOS, sem **Acesso Total ao Disco** parte dos caches não é medida; o app avisa como liberar (Ajustes do Sistema → Privacidade e Segurança).

## Desenvolvimento

Pré-requisitos: [Rust](https://rustup.rs) estável e Node 22.

- **Windows:** Visual Studio Build Tools (carga C++) e WebView2.
- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Linux (Debian/Ubuntu):** `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev patchelf`

```
# app
cd app && npm ci && npm run tauri:dev

# antes de abrir PR (raiz do repo)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd app && npm run typecheck && npm run lint && npm run check-types
```

Estrutura do workspace:

- `crates/limpa-core`: varredura, planejamento e limpeza; código de sistema só em `platform/`
- `crates/limpa-cli`: a CLI (`limpa-pc`)
- `app/src-tauri`: backend do app (Tauri)
- `app`: interface (React + TypeScript + Vite)

### Gerar uma release

Tag `v*` (ex.: `v0.2.0`) dispara o workflow `Release`, que builda Windows, Linux e macOS e cria uma release **em rascunho**; publicar é manual. Exige os secrets `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. O workflow também roda por `workflow_dispatch` (sem tag): só builda e sobe os instaladores como artifacts.

## Licença

[MIT](LICENSE)
