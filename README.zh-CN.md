<p align="center">
  <img src="./crates/cangie-app/assets/icon.svg" alt="Cangie" width="128" />
</p>

<h1 align="center">Cangie</h1>

<p align="center">
  基于 Rust 与 CPUI 构建的轻量、极速仓颉（Cangjie）桌面 IDE。
</p>

<p align="center">
  <a href="./README.md">English</a> | 简体中文
</p>

<p align="center">
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue" /></a>
  <a href="https://github.com/DEEIX-AI/Winc"><img alt="Based on Winc" src="https://img.shields.io/badge/Based%20on-Winc%200.2-111" /></a>
  <a href="https://github.com/DEEIX-AI/cpui"><img alt="Built with CPUI" src="https://img.shields.io/badge/Built%20with-CPUI-6e40c9" /></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-b7410e" />
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows-555" />
</p>

## 概述

**Cangie** 是一款面向 **仓颉（Cangjie）** 编程语言的原生桌面编辑器与轻量 IDE。项目基于 [Winc](https://github.com/DEEIX-AI/Winc) 0.2 与 [CPUI](https://github.com/DEEIX-AI/cpui)（`cpui-render`）构建，在保留约 0.1 秒冷启动、GB 级大文件流畅滚动等原生性能优势的同时，深度集成了仓颉开发全流程：编译期 DFA 语法高亮、`cjfmt` 格式化、`LSPServer` 语言服务、`cjpm` 项目工作流以及 `lldb-vscode` DAP 调试器。

## 仓颉开发工作流

- **语法高亮与符号导航**：为 `.cj` / `.cj.d` 提供构建期预编译的 DFA 语法高亮，以及不依赖 LSP 的轻量跳转定义与符号识别（支持 `extend`、`prop`、`macro`、`redef`、`operator` 等语法）。
- **仓颉语言服务（`LSPServer`）**：自动从 `cangjie.sdkPath`、`PATH`、`CANGJIE_HOME` 和 `~/.cjv` 探测 `LSPServer`，自动注入 `CANGJIE_HOME` 与 Linux `LD_LIBRARY_PATH`，提供代码补全、诊断提示、悬浮文档、跳转定义、查找引用、重命名和快速修复。
- **代码格式化（`cjfmt`）**：内置 `cjfmt` 格式化器，支持整文件与选区格式化。
- **项目与运行配置（`cjpm`）**：支持在开始页或命令面板一键新建仓颉项目和 `.cj` 文件；自动识别 `cjpm.toml` 并生成 `build` / `test` / `run` 配置，提供**顶栏运行配置下拉与一键运行按钮**，以及**状态栏构建 / 测试 / 运行 / 调试快捷入口**。
- **图形化调试（`cangie-dap` + `lldb-vscode`）**：支持行号栏断点（添加/删除、启用/禁用、条件断点，按项目持久化）、调用栈切换、可展开变量树、监视表达式（Watch）、表达式求值和调试控制台输出。

### 仓颉 SDK 与调试器配置说明

Cangie 按以下顺序自动查找 `cjc`、`cjpm`、`cjfmt`、`LSPServer` 与 `lldb-vscode`：

1. Cangie 配置文件 `config.json` 中的 `cangjie.sdkPath`
2. 环境变量 `PATH` 与 `CANGJIE_HOME`
3. `~/.cjv` 目录

也可以在 `config.json` 中手动覆盖 SDK 或调试器路径：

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

在 Linux 上，仓颉 SDK 自带的 `lldb-vscode`（LLDB 15）动态链接 `libpython3.11`。Cangie 会依次查找 `CANGJIE_PYTHON311_HOME`、`~/.local/share/cangjie/python-3.11.*`，最后回退到系统 `libpython3.11`；也可以通过环境变量 `CANGIE_DEBUG_ADAPTER` 显式指定调试适配器路径。

## 编辑器核心能力

| 方面 | 能力 |
| --- | --- |
| 编辑 | 多光标、查找替换、拆分窗格、系统输入法、GB 级文件流畅滚动，以及覆盖预览/文件树/Git 日志的 Vim 模式 |
| 语法与 LSP | 76 种语言的预编译 DFA 语法高亮，以及内置通用 LSP 客户端（`cangie-lsp`） |
| 格式化 | 内置支持 `cjfmt`、`rustfmt`、Prettier、Black、Ruff、`gofmt` 等外部格式化工具 |
| 预览 | Markdown（含公式与 Mermaid 图）、图片、SVG、PDF 和 LaTeX（macOS/Windows）、Word 文档、表格 |
| Git | 并排差异（词级高亮）、单标签页查看全部未提交更改、按块/按行暂存提交、提交图与逐行追溯 |
| 项目 | 文件树、快速打开、遵循 `.gitignore` 的项目搜索（支持侧栏/弹窗、列表/树形展示） |
| 终端 | 内置分栏终端与标签页组，自动加载 Python 虚拟环境，支持 `.cangie/run.json` 与顶栏运行按钮 |
| 远程 | 实验性 SSH 远程（Linux/macOS/Windows 主机上的编辑、搜索、Git 与终端）及 Windows WSL 目录支持 |
| 界面 | 16 套内置浅色/深色主题、JSON 自定义主题，以及完整的简体中文与英文界面 |

## 命令行

```bash
cangie .                      # 打开当前目录
cangie src/main.cj:12:5       # 打开文件并跳到指定行和列
cangie --wait file.cj         # 等待标签页关闭后再退出（例如作为 Git 编辑器）
cjpm build 2>&1 | cangie -    # 从标准输入读取内容
```

## 从源代码构建

需要 Rust **1.99.1**，`rust-toolchain.toml` 会自动选择对应工具链。

```bash
# 构建并以 Release 模式运行
cargo run --release

# 打开指定文件或仓颉项目目录
cargo run --release -- /path/to/cangjie-project
```

### Linux 本地安装（`~/.local`）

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

请确保 `~/.local/bin` 位于你的 `PATH` 中。

## 开发与测试

```bash
cargo xtask test                                          # 仅测试相对 HEAD 改动影响的 crate（macOS/Linux）
cargo xtask test --all                                    # 测试整个 workspace（macOS/Linux）
cargo clippy --workspace --all-targets -- -D warnings     # 严格 Lint 检查
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo test -p cangie-dap --test real_cangjie -- --ignored # 真实仓颉 SDK + lldb-vscode DAP 端到端测试
```

Windows 上请运行 `cargo test --workspace --locked --no-fail-fast`。

### Workspace 分层结构

| Crate | 职责 |
| --- | --- |
| `cangie-core` | 文本缓冲、编辑、撤销与差异等与界面无关的基础能力 |
| `cangie-syntax` | 构建期预编译的 DFA 语法高亮引擎（含 `cangjie.syntax`） |
| `cangie-search` | 遵循 `.gitignore` 的项目遍历与全局搜索 |
| `cangie-lsp` | LSP 客户端与语言服务器注册表（含仓颉 `LSPServer`） |
| `cangie-dap` | 基于本地回环 TCP 的 DAP 调试客户端（对接 `lldb-vscode`） |
| `cangie-editor` | 文档、文件树、导航、Git 与格式化器（含 `cjfmt`）等编辑器核心逻辑 |
| `cangie-vim` | 无界面 Vim 引擎：按键记法、命令表、解析与求值 |
| `cangie-backend` | 本机与 SSH 远端统一文件系统访问层 |
| `cangie-server` | 运行在远端主机上的 SSH 文件服务进程 |
| `cangie-watch` | 本机、WSL 与远端目录的文件监听 |
| `cangie-preview` | 图片、SVG、Markdown、PDF、Word 文档与表格预览 |
| `cangie-typeset` | Markdown 预览排版引擎 |
| `cangie-pty` | 终端仿真与伪终端辅助进程 |
| `cangie-config` | 配置文件、运行配置探测（含 `cjpm.toml`）与状态持久化 |
| `cangie-i18n` | Fluent 多语言文案包（`en-US` / `zh-CN`） |
| `cangie-emoji` | Emoji 码表与宽度数据 |
| `cangie-version` | 读取自 `VERSION` 的产品版本号 |
| `cangie-app` | 桌面应用本体：窗口、事件循环、界面渲染、仓颉工具链与调试面板 UI |
| `cangie` | 可执行程序入口，调用 `cangie-app` |
| `xtask` | 架构约束检查、DFA 规则编译、性能基准与打包工具 |

## 上游致谢

Cangie 基于 [DEEIX AI](https://github.com/DEEIX-AI) 开源的 [Winc](https://github.com/DEEIX-AI/Winc) 与 [CPUI](https://github.com/DEEIX-AI/cpui) 构建。

## 许可证

Cangie 以 [GNU General Public License v3.0 or later](LICENSE)（`GPL-3.0-or-later`）授权；0.2.0 之前的版本以 Apache License 2.0 授权。另见 [NOTICE](NOTICE)。
