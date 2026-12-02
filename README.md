<p align="center">
  <img src="./crates/cangie-app/assets/icon.svg" alt="Cangie" width="128" />
</p>

<h1 align="center">Cangie</h1>

<p align="center">
  A fast, lightweight desktop IDE for the Cangjie programming language, built with Rust and CPUI.
</p>

<p align="center">
  English | <a href="./README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue" /></a>
  <a href="https://github.com/DEEIX-AI/Winc"><img alt="Based on Winc" src="https://img.shields.io/badge/Based%20on-Winc%200.2-111" /></a>
  <a href="https://github.com/DEEIX-AI/cpui"><img alt="Built with CPUI" src="https://img.shields.io/badge/Built%20with-CPUI-6e40c9" /></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-b7410e" />
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows-555" />
</p>

## Overview

**Cangie** is a native desktop editor and lightweight IDE tailored for **Cangjie (仓颉)** development. Built on top of [Winc](https://github.com/DEEIX-AI/Winc) 0.2 and [CPUI](https://github.com/DEEIX-AI/cpui) (`cpui-render`), it combines sub-second startup and gigabyte-scale file performance with a first-class Cangjie workflow: compiled DFA syntax highlighting, `cjfmt` formatting, `LSPServer` intelligence, `cjpm` project management, and `lldb-vscode` DAP debugging.

## Cangjie Workflow

- **Syntax & Navigation**: Ahead-of-time compiled DFA syntax highlighting for `.cj` and `.cj.d` files, plus lightweight symbol and definition navigation (`extend`, `prop`, `macro`, `redef`, `operator`, etc.).
- **Language Service (`LSPServer`)**: Automatic `LSPServer` discovery from `cangjie.sdkPath`, `PATH`, `CANGJIE_HOME`, and `~/.cjv`, with automatic `CANGJIE_HOME` and Linux `LD_LIBRARY_PATH` environment setup for completion, diagnostics, hover, definitions, references, rename, and code actions.
- **Formatting (`cjfmt`)**: Whole-file and range formatting powered by `cjfmt`.
- **Project & Run Configurations (`cjpm`)**: Create new Cangjie projects and `.cj` files from the start page or command palette; automatically detects `cjpm.toml` (`build`, `test`, `run`), with a **top-bar run configuration selector & run button** and **status bar quick actions** (Build / Test / Run / Debug).
- **Debugging (`cangie-dap` + `lldb-vscode`)**: Gutter breakpoints (toggle, enable/disable, conditional breakpoints, persisted per project), call stack navigation, expandable variables, watch expressions, interactive expression evaluation, and a debug console.

### Cangjie SDK & Debugger Notes

Cangie automatically locates `cjc`, `cjpm`, `cjfmt`, `LSPServer`, and `lldb-vscode` via:

1. `cangjie.sdkPath` in your Cangie `config.json`
2. `PATH` and `CANGJIE_HOME`
3. `~/.cjv`

You can also configure debugging overrides in `config.json`:

```json
{
  "cangjie": {
    "sdkPath": "/path/to/cangjie"
  },
  "debug": {
    "adapter": "/path/to/lldb-vscode",
    "program": "/path/to/debug/binary"
  }
}
```

On Linux, the Cangjie SDK's `lldb-vscode` (LLDB 15) links against `libpython3.11`. Cangie checks `CANGIE_PYTHON311_HOME`, then `~/.local/share/cangjie/python-3.11.*`, and falls back to the system `libpython3.11`. You can also override the adapter path with `CANGIE_DEBUG_ADAPTER`.

## Editor Features

| Area | Capabilities |
| --- | --- |
| Editing | Multiple cursors, find and replace, split panes, native input methods, smooth scrolling in gigabyte-sized files, and Vim mode (also works in previews, file tree, and Git logs) |
| Languages & LSP | Compiled DFA highlighting for 76 languages, plus generic LSP client support (`cangie-lsp`) |
| Formatting | Built-in support for `cjfmt`, `rustfmt`, Prettier, Black, Ruff, `gofmt`, and other external formatters |
| Preview | Markdown (math & Mermaid), images, SVG, PDF and LaTeX (macOS/Windows), Word documents, and spreadsheets |
| Git | Side-by-side diffs with word-level highlights, unified uncommitted changes tab, hunk/line staging, commit graph, and blame |
| Project | File tree, quick open, and `.gitignore`-aware project search in sidebar or dialog (list or tree view) |
| Terminal | Integrated split terminal with tab groups, automatic Python venv activation, `.cangie/run.json` run configurations, and top-bar run controls |
| Remote | Experimental SSH remote editing/search/Git/terminal (Linux, macOS, Windows hosts) and WSL folder support on Windows |
| Interface | Sixteen built-in light and dark themes, custom JSON themes, and full English / Simplified Chinese localization |

## Command Line

```bash
cangie .                      # open the current folder
cangie src/main.cj:12:5       # open a file at a specific line and column
cangie --wait file.cj         # wait until the tab closes (e.g. as Git editor)
cjpm build 2>&1 | cangie -    # read standard input
```

## Building from Source

Cangie builds with Rust **1.99.1** (`rust-toolchain.toml` selects the toolchain automatically).

```bash
# Build and run in release mode
cargo run --release

# Open a specific file or Cangjie project
cargo run --release -- /path/to/cangjie-project
```

### Local Install on Linux (`~/.local`)

```bash
cargo build --release -p cangie -p cangie-pty -p cangie-server

mkdir -p ~/.local/bin ~/.local/lib/cangie \
  ~/.local/share/icons/hicolor/scalable/apps \
  ~/.local/share/applications

install -m 755 target/release/cangie ~/.local/bin/cangie
install -m 755 target/release/cangie-pty ~/.local/bin/cangie-pty
install -m 755 target/release/cangie-server ~/.local/lib/cangie/cangie-server-Linux-x86_64
install -m 644 crates/cangie-app/assets/icon.svg ~/.local/share/icons/hicolor/scalable/apps/cangie.svg
```

Make sure `~/.local/bin` is in your `PATH`.

## Development

```bash
cargo xtask test                                          # test crates affected since HEAD (macOS/Linux)
cargo xtask test --all                                    # test the entire workspace (macOS/Linux)
cargo clippy --workspace --all-targets -- -D warnings     # strict lint check
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo test -p cangie-dap --test real_cangjie -- --ignored # real Cangjie SDK + lldb-vscode DAP test
```

On Windows, run `cargo test --workspace --locked --no-fail-fast`.

### Workspace Crates

| Crate | Responsibility |
| --- | --- |
| `cangie-core` | Text buffer, editing, undo, and diffing, independent of UI |
| `cangie-syntax` | Ahead-of-time compiled DFA syntax highlighting (including `cangjie.syntax`) |
| `cangie-search` | `.gitignore`-aware project search and file walking |
| `cangie-lsp` | Language Server Protocol client and server registry (including Cangjie `LSPServer`) |
| `cangie-dap` | Debug Adapter Protocol client over loopback TCP for `lldb-vscode` |
| `cangie-editor` | Editor logic: documents, file tree, navigation, Git, and formatters (`cjfmt`, etc.) |
| `cangie-vim` | Headless Vim engine: key notation, command table, parsing, and evaluation |
| `cangie-backend` | Unified local and SSH remote filesystem access |
| `cangie-server` | Remote host server process over SSH |
| `cangie-watch` | Filesystem watching across local, WSL, and remote hosts |
| `cangie-preview` | Previews for images, SVG, Markdown, PDF, Word documents, and spreadsheets |
| `cangie-typeset` | Markdown preview layout engine |
| `cangie-pty` | Terminal emulation and pseudo-terminal helper process |
| `cangie-config` | Configuration, run config detection (`cjpm.toml`, etc.), and persisted state |
| `cangie-i18n` | Interface localization (Fluent bundles, `en-US` and `zh-CN`) |
| `cangie-emoji` | Emoji tables and width metadata |
| `cangie-version` | Product version from `VERSION` |
| `cangie-app` | Desktop application: windows, events, views, Cangjie tooling, and Debug Panel UI |
| `cangie` | Executable entry point calling into `cangie-app` |
| `xtask` | Workspace guardrails, DFA syntax compiler, benchmarks, and packaging |

## Upstream & Acknowledgments

Cangie is built upon [Winc](https://github.com/DEEIX-AI/Winc) and [CPUI](https://github.com/DEEIX-AI/cpui) by [DEEIX AI](https://github.com/DEEIX-AI).

## License

Cangie is licensed under the [GNU General Public License, version 3](LICENSE) or (at your option) any later version (`GPL-3.0-or-later`). Versions before 0.2.0 were released under the Apache License, Version 2.0. See [NOTICE](NOTICE).
