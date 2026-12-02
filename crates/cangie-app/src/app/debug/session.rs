//! 后台调试会话线程：预构建产物、配置 SDK 与 Python 3.11 环境、连接并驱动 DAP 适配器。
#![allow(
    clippy::disallowed_methods,
    reason = "debug adapters, SDK files and build artifacts are local; remote projects are rejected"
)]

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use cangie_dap::{Event as DapEvent, TcpConfig};
use serde_json::json;

use super::{DebugLaunch, Generation, REQUEST_TIMEOUT, ReaderCommand, ReaderEvent};

pub(super) fn run_debug_session(
    generation: Generation,
    launch: DebugLaunch,
    events: mpsc::Sender<ReaderEvent>,
    commands: mpsc::Receiver<ReaderCommand>,
) {
    if launch.program.as_os_str().is_empty() {
        let _ = events.send(ReaderEvent::Connected(
            generation,
            Err(cangie_i18n::t!("debug-build-artifact-missing").to_owned()),
        ));
        return;
    }
    if !launch.config.args.is_empty() {
        let mut command = std::process::Command::new(&launch.config.command);
        command.args(&launch.config.args).current_dir(&launch.root);
        for (key, value) in debug_adapter_env(&launch.adapter) {
            command.env(key, value);
        }
        if let Some(root) = launch.adapter.ancestors().nth(4) {
            command.env("CANGJIE_HOME", root);
        }
        let output = command.output();
        match output {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if !stdout.trim().is_empty() {
                    let _ = events.send(ReaderEvent::Event(
                        generation,
                        DapEvent::Output(json!({
                            "category": "console",
                            "output": stdout.into_owned(),
                        })),
                    ));
                }
                let stderr = String::from_utf8_lossy(&output.stderr);
                if !stderr.trim().is_empty() {
                    let _ = events.send(ReaderEvent::Event(
                        generation,
                        DapEvent::Output(json!({
                            "category": "stderr",
                            "output": stderr.into_owned(),
                        })),
                    ));
                }
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                if !stdout.trim().is_empty() {
                    let _ = events.send(ReaderEvent::Event(
                        generation,
                        DapEvent::Output(json!({
                            "category": "console",
                            "output": stdout.as_ref(),
                        })),
                    ));
                }
                let detail = if stderr.trim().is_empty() {
                    stdout
                } else {
                    stderr
                };
                let _ = events.send(ReaderEvent::Connected(
                    generation,
                    Err(detail
                        .chars()
                        .rev()
                        .take(4000)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect()),
                ));
                return;
            }
            Err(error) => {
                let _ = events.send(ReaderEvent::Connected(generation, Err(error.to_string())));
                return;
            }
        }
    }
    if !launch.program.is_file() {
        let _ = events.send(ReaderEvent::Connected(
            generation,
            Err(cangie_i18n::t!("debug-build-artifact-missing").to_owned()),
        ));
        return;
    }
    let mut tcp = TcpConfig::new(launch.adapter.clone());
    tcp.cwd = Some(launch.root.clone());
    tcp.env = debug_adapter_env(&launch.adapter);
    let connected = cangie_dap::Client::connect(tcp);
    let mut client = match connected {
        Ok(connected) => connected.client,
        Err(error) => {
            let _ = events.send(ReaderEvent::Connected(generation, Err(error.to_string())));
            return;
        }
    };
    if events
        .send(ReaderEvent::Connected(generation, Ok(())))
        .is_err()
    {
        return;
    }
    while let Ok(command) = commands.recv() {
        if command.disconnect || command.generation != generation {
            break;
        }
        if command.method == "disconnect" {
            let _ = client
                .request("disconnect", command.params)
                .map_err(|e| std::io::Error::other(e.to_string()))
                .and_then(|r| {
                    r.recv_timeout(REQUEST_TIMEOUT)
                        .map_err(|e| std::io::Error::other(e.to_string()))
                });
            break;
        }
        let answer = client
            .request(&command.method, command.params)
            .map_err(|e| e.to_string())
            .and_then(|r| r.recv_timeout(REQUEST_TIMEOUT).map_err(|e| e.to_string()));
        if events
            .send(ReaderEvent::Response(generation, command.id, answer))
            .is_err()
        {
            break;
        }
        while let Some(event) = client.try_next_event() {
            if events.send(ReaderEvent::Event(generation, event)).is_err() {
                return;
            }
        }
    }
    let _ = events.send(ReaderEvent::Closed(generation));
}

/// LLDB and its DAP adapter load libraries from the SDK, not from PATH.
fn debug_adapter_env(adapter: &Path) -> Vec<(String, String)> {
    let mut dirs = Vec::new();
    if let Some(root) = adapter.ancestors().nth(4) {
        dirs.extend([
            root.join("third_party/llvm/lib"),
            root.join("tools/lib"),
            root.join("lib"),
        ]);
        if let Ok(entries) = std::fs::read_dir(root.join("runtime/lib")) {
            dirs.extend(
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir()),
            );
        }
    }
    if let Some(path) = std::env::var_os("LD_LIBRARY_PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    let mut env = Vec::new();
    let python = python311_home();
    if let Some(python) = &python {
        dirs.insert(0, python.join("lib"));
    }
    if let Some(value) = std::env::join_paths(dirs)
        .ok()
        .and_then(|value| value.into_string().ok())
    {
        env.push(("LD_LIBRARY_PATH".to_owned(), value));
    }
    if let Some(python) = python {
        env.push((
            "PYTHONHOME".to_owned(),
            python.to_string_lossy().into_owned(),
        ));
    }
    env
}

/// LLDB 15 in the Cangjie SDK links against Python 3.11. Prefer `CANGIE_PYTHON311_HOME`,
/// then the locally installed runtime; the system runtime is used as-is when present.
fn python311_home() -> Option<PathBuf> {
    let has_lib = |home: &Path| home.join("lib/libpython3.11.so.1.0").is_file();
    if let Some(home) = std::env::var_os("CANGIE_PYTHON311_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        && has_lib(&home)
    {
        return Some(home);
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    let find = |base: PathBuf| {
        std::fs::read_dir(base)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("python-3.11"))
                    && has_lib(path)
            })
    };
    find(PathBuf::from(&home).join(".local/share/cangjie"))
        .or_else(|| find(PathBuf::from(home).join(".local/share/cangie")))
}

pub(super) fn resolve_program(root: &Path, configured: &str) -> PathBuf {
    let path = PathBuf::from(configured);
    if path.is_absolute() {
        path
    } else {
        root.join(path)
    }
}

pub(super) fn built_program(root: &Path) -> PathBuf {
    let name = std::fs::read_to_string(root.join("cjpm.toml"))
        .ok()
        .and_then(|text| {
            let package = text
                .split("[package]")
                .nth(1)
                .map(|part| part.split('[').next().unwrap_or_default())?;
            package
                .lines()
                .find_map(|line| line.trim().strip_prefix("name")?.split_once('='))
                .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_owned())
        })
        .unwrap_or_else(|| {
            root.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    for relative in [
        "target/debug/bin/main".to_owned(),
        format!("target/debug/bin/{name}"),
        "target/release/bin/main".to_owned(),
        format!("target/release/bin/{name}"),
        format!("target/debug/{name}"),
        format!("target/release/{name}"),
    ] {
        let path = root.join(relative);
        if path.is_file() {
            return path;
        }
    }
    root.join("target/debug/bin/main")
}

pub(super) fn debug_adapter_path(
    root: &Path,
    configured: Option<&str>,
    configured_sdk: Option<&str>,
) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("CANGIE_DEBUG_ADAPTER").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let configured = configured
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let root = crate::app::cangjie::sdk_root(configured_sdk)?;
            Some(root.join("third_party/llvm/bin/lldb-vscode"))
        })?;
    let path = if configured.is_absolute() {
        configured
    } else {
        root.join(configured)
    };
    path.is_file().then_some(path)
}
