//! 调试器断点、求值与端到端 Mock DAP 生命周期测试。

use super::*;
use crate::bench::Bench;
use cangie_config::Config;
use cangie_editor::Editor;

fn test_app_with_file(name: &str) -> (PathBuf, PathBuf, DocumentId, App) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cangie-app-debug-{name}-{}-{serial}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.cj");
    std::fs::write(&path, "main() {\n    let x = 1\n    println(x)\n}\n").unwrap();
    let mut editor = Editor::default();
    let index = editor.open(&path);
    editor.active = Some(index);
    let id = editor.documents[index].id;
    let path = editor.documents[index].path.clone().unwrap_or(path);
    let config = Config::default();
    let fonts = cpui_render::FontSystem::new(&crate::app::font_set(&config)).unwrap();
    let themes = std::sync::Arc::new(crate::theme::Themes::built_in());
    let app = App::new(editor, None, Bench::off(), config, fonts, themes);
    (dir, path, id, app)
}

#[test]
fn removing_last_breakpoint_while_request_pending_still_syncs_empty_set() {
    let (dir, path, id, mut app) = test_app_with_file("clear-last-bp");
    let (tx, rx) = mpsc::channel();
    app.debug.status = DebugStatus::Running;
    app.debug.configuration_done = true;
    app.debug.writer = Some(tx);

    // 先添加一个断点，并模拟此时有其他 DAP 请求在途。
    app.debug.breakpoints.push(Breakpoint {
        document: id,
        path: path.clone(),
        line: 1,
        column: 0,
        enabled: true,
        verified: true,
        message: None,
        condition: None,
        hit_condition: None,
    });
    let generation = app.debug.generation;
    app.debug.pending = Some((1, generation, Pending::Threads));

    // 在途请求尚未返回时移除该文件的最后一个断点。
    app.click_debug_breakpoint(id, 1);
    assert!(app.debug.breakpoints.is_empty());
    assert_eq!(app.debug.pending_breakpoint_paths, vec![path.clone()]);
    assert!(rx.try_recv().is_err());

    // 在途请求完成后，队列必须向适配器下发空断点列表，避免残留幽灵断点。
    app.handle_debug_event(
        generation,
        ReaderEvent::Response(generation, 1, Ok(json!({"threads": []}))),
    );
    let command = rx.try_recv().expect("expected setBreakpoints request");
    assert_eq!(command.method, "setBreakpoints");
    assert_eq!(
        command.params["source"]["path"],
        json!(path.to_string_lossy())
    );
    assert_eq!(command.params["breakpoints"], json!([]));
    assert!(app.debug.pending_breakpoint_paths.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn repeated_toggles_while_pending_deduplicate_queued_path() {
    let (dir, path, id, mut app) = test_app_with_file("dedup-bp-queue");
    let (tx, rx) = mpsc::channel();
    app.debug.status = DebugStatus::Running;
    app.debug.configuration_done = true;
    app.debug.writer = Some(tx);
    let generation = app.debug.generation;
    app.debug.pending = Some((1, generation, Pending::Threads));

    app.click_debug_breakpoint(id, 0);
    app.click_debug_breakpoint(id, 1);
    app.click_debug_breakpoint(id, 0);
    assert_eq!(app.debug.pending_breakpoint_paths, vec![path.clone()]);

    app.handle_debug_event(
        generation,
        ReaderEvent::Response(generation, 1, Ok(json!({"threads": []}))),
    );
    let command = rx.try_recv().expect("expected single setBreakpoints");
    assert_eq!(command.method, "setBreakpoints");
    assert_eq!(
        command.params["breakpoints"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(command.params["breakpoints"][0]["line"], json!(2));
    assert!(app.debug.pending_breakpoint_paths.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn conditional_and_disabled_breakpoints_sync_properly() {
    let (dir, _path, id, mut app) = test_app_with_file("cond-bp");
    let (tx, rx) = mpsc::channel();
    app.debug.status = DebugStatus::Running;
    app.debug.configuration_done = true;
    app.debug.writer = Some(tx);

    app.set_debug_breakpoint_condition(id, 1, Some("x > 0".into()), Some("3".into()));
    let command = rx.try_recv().expect("expected conditional setBreakpoints");
    assert_eq!(command.params["breakpoints"][0]["line"], json!(2));
    assert_eq!(
        command.params["breakpoints"][0]["condition"],
        json!("x > 0")
    );
    assert_eq!(command.params["breakpoints"][0]["hitCondition"], json!("3"));
    app.debug.pending = None;

    // 禁用但不删除断点：断点记录保留，但同步列表为空。
    app.toggle_debug_breakpoint_enabled(id, 1);
    assert_eq!(app.debug.breakpoints.len(), 1);
    assert!(!app.debug.breakpoints[0].enabled);
    let command = rx.try_recv().expect("expected disable setBreakpoints");
    assert_eq!(command.params["breakpoints"], json!([]));
    app.debug.pending = None;

    // 重新启用后恢复条件同步。
    app.toggle_debug_breakpoint_enabled(id, 1);
    assert!(app.debug.breakpoints[0].enabled);
    let command = rx.try_recv().expect("expected re-enable setBreakpoints");
    assert_eq!(
        command.params["breakpoints"][0]["condition"],
        json!("x > 0")
    );
    assert_eq!(command.params["breakpoints"][0]["hitCondition"], json!("3"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn end_to_end_dap_lifecycle_builds_stops_inspects_evaluates_and_disconnects() {
    const MOCK_ADAPTER: &str = r#"
import json, socket, sys
port = int(sys.argv[sys.argv.index("--port") + 1])
srv = socket.socket()
srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(("127.0.0.1", port))
srv.listen(1)
conn, _ = srv.accept()
stream = conn.makefile("rwb")

def read():
    headers = {}
    while True:
        line = stream.readline()
        if line in (b"\r\n", b"\n", b""):
            break
        k, v = line.decode().split(":", 1)
        headers[k.lower()] = v.strip()
    if "content-length" not in headers:
        return None
    return json.loads(stream.read(int(headers["content-length"])))

def send(msg):
    data = json.dumps(msg, separators=(",", ":")).encode()
    stream.write(b"Content-Length: " + str(len(data)).encode() + b"\r\n\r\n" + data)
    stream.flush()

while True:
    msg = read()
    if msg is None:
        break
    cmd = msg.get("command")
    seq = msg["seq"]
    if cmd == "initialize":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd, "body": {"supportsConfigurationDoneRequest": True}})
    elif cmd == "launch":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd, "body": {}})
    elif cmd == "setBreakpoints":
        bps = msg.get("arguments", {}).get("breakpoints", [])
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd,
              "body": {"breakpoints": [{"verified": True, "line": bp["line"]} for bp in bps]}})
    elif cmd == "configurationDone":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd, "body": {}})
        send({"seq": 0, "type": "event", "event": "stopped", "body": {"reason": "breakpoint", "threadId": 1}})
    elif cmd == "threads":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd, "body": {"threads": [{"id": 1, "name": "main"}]}})
    elif cmd == "stackTrace":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd,
              "body": {"stackFrames": [{"id": 7, "name": "main", "line": 2, "column": 1}]}})
    elif cmd == "scopes":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd,
              "body": {"scopes": [{"name": "Locals", "variablesReference": 11, "expensive": False}]}})
    elif cmd == "variables":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd,
              "body": {"variables": [{"name": "x", "value": "42", "type": "Int64", "variablesReference": 0}]}})
    elif cmd == "evaluate":
        expr = msg.get("arguments", {}).get("expression", "")
        result = "43" if expr == "x + 1" else expr
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd,
              "body": {"result": result, "type": "Int64", "variablesReference": 0}})
    elif cmd == "disconnect":
        send({"seq": 0, "type": "response", "request_seq": seq, "success": True, "command": cmd, "body": {}})
        break
"#;
    let (dir, path, id, mut app) = test_app_with_file("e2e-dap");
    let program = dir.join("dummy-bin");
    std::fs::write(&program, "elf").unwrap();
    let script = dir.join("mock_dap.py");
    std::fs::write(&script, MOCK_ADAPTER).unwrap();
    let adapter = dir.join("mock-adapter");
    cangie_backend::testing::write_script(
        &adapter,
        &format!(
            "#!/bin/sh\nexec env -u PYTHONHOME python3 '{}' \"$@\"\n",
            script.display()
        ),
    );
    let builder = dir.join("mock-build");
    cangie_backend::testing::write_script(&builder, "#!/bin/sh\necho 'cjpm build -g ok'\nexit 0\n");

    app.set_debug_breakpoint_condition(id, 1, Some("x == 42".into()), None);
    app.add_debug_watch("x + 1");

    let launch = DebugLaunch {
        config: cangie_config::RunConfig {
            name: "Cangjie Debug".into(),
            command: builder.to_string_lossy().into_owned(),
            args: vec!["build".into(), "-g".into()],
            cwd: Some(dir.to_string_lossy().into_owned()),
            env: Vec::new(),
        },
        program,
        adapter,
        root: dir.clone(),
    };
    app.begin_debug(launch);

    let wait_for = |app: &mut App, pred: &dyn Fn(&App) -> bool, what: &str| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !pred(app) {
            app.poll_debug();
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}; status={:?} err={:?}",
                app.debug.status,
                app.debug.error
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    };

    // 等待停在断点，且调用栈、变量与 Watch 均已完成加载。
    wait_for(
        &mut app,
        &|a| {
            a.debug.status == DebugStatus::Stopped
                && !a.debug.stack.is_empty()
                && a.debug
                    .scopes
                    .first()
                    .is_some_and(|scope| !scope.variables.is_empty())
                && a.debug
                    .watches
                    .first()
                    .and_then(|watch| watch.value.as_deref())
                    == Some("43")
        },
        "stopped with stack, variables, and watch",
    );

    // 验证构建输出已回显到调试输出面板、断点已验证、调用栈与变量正确解析。
    assert!(app.debug.output.contains("cjpm build -g ok"));
    assert!(app.debug.breakpoints[0].verified);
    assert_eq!(app.debug.stack[0].name, "main");
    assert_eq!(app.debug.scopes[0].variables[0].name, "x");
    assert_eq!(app.debug.scopes[0].variables[0].value, "42");
    assert_eq!(app.debug.watches[0].value.as_deref(), Some("43"));

    // 发起即时表达式求值（REPL）。
    app.evaluate_debug_expression("x + 1");
    wait_for(
        &mut app,
        &|a| a.debug.last_eval.as_ref().map(|(_, v)| v.as_str()) == Some("43"),
        "repl evaluate",
    );
    assert!(app.debug.output.contains("> x + 1\n43"));

    // 正常结束调试会话。
    app.stop_debug();
    assert_eq!(app.debug.status, DebugStatus::Terminated);
    let _ = path;
    let _ = std::fs::remove_dir_all(&dir);
}
