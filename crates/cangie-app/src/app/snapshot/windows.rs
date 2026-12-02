//! 单进程多窗口（`crate::cangie`）的测试：关闭单个窗口、⌘Q 退出全部、切换到开着目录的窗口、
//! 窗口之间同步设置与被剪切的文件。
//!
//! 测试没有事件循环，每步之后手动执行一次应用层收尾
//! （`settle_for_test`）。

use super::*;
use crate::cangie::{Cangie, Request};

/// 两个窗口：第一个开着 `name` 目录里的 `src/main.rs`，第二个在开始页。
fn two_windows(
    name: &str,
) -> (
    Cangie,
    crate::cangie::WindowKey,
    crate::cangie::WindowKey,
    PathBuf,
) {
    let dir = search_folder(name);
    let mut cangie = Cangie::new(None, None);
    let a = cangie.add_detached(app_with(&dir.join("src/main.rs"), false));
    let b = cangie.add_detached(blank_app(false));
    (cangie, a, b, dir)
}

#[test]
fn closing_one_of_two_windows_drops_it_and_the_last_one_stays_hidden() {
    let (mut cangie, a, b, dir) = two_windows("windows-close");
    cangie.app(b).request_close_window();
    assert!(cangie.app(b).window.hidden);
    cangie.settle_for_test();
    assert_eq!(cangie.keys(), [a], "还有别的窗口时关掉的窗口去掉");

    // 最后一个窗口：macOS 上关闭时保留（点击程序坞图标会带着开始页回来），不退出；其他系统上
    // 关闭最后一个窗口就是退出。
    cangie.app(a).request_close_window();
    let (_, exit) = cangie.settle_for_test();
    assert_eq!(cangie.keys(), [a]);
    if cfg!(target_os = "macos") {
        assert!(cangie.app(a).window.hidden && !exit);
    } else {
        assert!(cangie.app(a).closing.quit_requested);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// 开了「关闭窗口后退出」：macOS 上关闭最后一个窗口也退出应用，与其他系统相同；还有
/// 别的窗口时仍只关闭当前窗口。
#[test]
fn the_last_window_quits_when_set_to() {
    let (mut cangie, a, b, dir) = two_windows("windows-close-quits");
    for key in [a, b] {
        cangie.app(key).config.quit_on_last_window_close = Some(true);
    }
    cangie.app(b).request_close_window();
    assert!(cangie.app(b).window.hidden && !cangie.app(b).closing.quit_requested);
    cangie.settle_for_test();

    cangie.app(a).request_close_window();
    assert!(cangie.app(a).closing.quit_requested);
    let (_, exit) = cangie.settle_for_test();
    assert!(exit, "最后一个窗口退出后结束事件循环");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_a_window_without_a_folder_asks_about_unsaved_files() {
    let (mut cangie, a, b, dir) = two_windows("windows-close-untitled");
    let root = super::workspace::session::backup_root("windows-close-untitled");
    for key in [a, b] {
        cangie.app(key).backup.root = Some(root.clone());
    }
    // 没开目录的窗口中有未保存的笔记：备份没有之后恢复的时机，关闭前必须询问。
    cangie.app(b).new_file();
    cangie.app(b).run(Command::Insert("笔记".into()));
    cangie.app(b).request_close_window();
    assert!(cangie.app(b).closing.prompt.is_some() && !cangie.app(b).window.hidden);
    cangie.app(b).answer_save_prompt(SaveChoice::Cancel);
    cangie.settle_for_test();
    assert_eq!(cangie.keys(), [a, b], "取消了就留着");

    // 开着目录的窗口仍然不询问：内容写入备份，以后打开该目录时恢复。
    cangie.app(a).run(Command::Insert("// 还没存\n".into()));
    cangie.app(a).request_close_window();
    assert!(cangie.app(a).closing.prompt.is_none() && cangie.app(a).window.hidden);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn quitting_one_window_quits_all_of_them() {
    let (mut cangie, a, b, dir) = two_windows("windows-quit");
    cangie.set_active(a);
    cangie.app(a).request_quit();
    let (_, exit) = cangie.settle_for_test();
    assert!(cangie.app(b).closing.quit_requested, "其他窗口也请它退出");
    assert!(exit, "都退了才结束事件循环");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cancelling_in_one_window_calls_the_whole_quit_off() {
    let (mut cangie, a, b, dir) = two_windows("windows-quit-cancel");
    // 第二个窗口有不能热退出的修改：退出时要问。
    cangie.app(b).config.hot_exit = Some(false);
    cangie.app(b).new_file();
    cangie.app(b).run(Command::Insert("x".into()));
    cangie.set_active(b);

    cangie.app(a).request_quit();
    let (_, exit) = cangie.settle_for_test();
    assert!(
        !exit && cangie.app(b).closing.prompt.is_some(),
        "第二个窗口在问"
    );
    assert!(cangie.app(a).closing.quit_requested);

    cangie.app(b).answer_save_prompt(SaveChoice::Cancel);
    let (_, exit) = cangie.settle_for_test();
    assert!(!exit);
    assert!(
        !cangie.app(a).closing.quit_requested,
        "取消了：已经同意退出的窗口照常开着"
    );
    assert!(!cangie.app(b).closing.quit_requested);

    // 再退一次，这次不保存：都退了。
    cangie.app(a).request_quit();
    cangie.settle_for_test();
    cangie.app(b).answer_save_prompt(SaveChoice::Discard);
    let (_, exit) = cangie.settle_for_test();
    assert!(exit);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 一个窗口同意退出以后、另一个窗口还在询问时又做了修改：全部同意后重新询问它，不直接退出。
#[test]
fn a_window_edited_after_agreeing_to_quit_is_asked_again() {
    let (mut cangie, a, b, dir) = two_windows("windows-quit-edited");
    for key in [a, b] {
        cangie.app(key).config.hot_exit = Some(false);
    }
    cangie.app(b).new_file();
    cangie.app(b).run(Command::Insert("x".into()));
    cangie.set_active(b);

    cangie.app(a).request_quit();
    let (_, exit) = cangie.settle_for_test();
    assert!(!exit && cangie.app(a).closing.quit_requested);
    assert!(cangie.app(b).closing.prompt.is_some());

    // 第二个窗口的询问是窗口内的，第一个窗口仍可编辑。
    cangie.app(a).new_file();
    cangie.app(a).run(Command::Insert("后来写的".into()));
    cangie.app(b).answer_save_prompt(SaveChoice::Discard);
    let (_, exit) = cangie.settle_for_test();
    assert!(!exit, "第一个窗口有了新的修改，不能直接退出");
    assert!(cangie.app(a).closing.prompt.is_some());

    // 选了不保存、之后没有再修改：这次退出。
    cangie.app(a).answer_save_prompt(SaveChoice::Discard);
    let (_, exit) = cangie.settle_for_test();
    assert!(exit);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opening_a_folder_that_another_window_has_open_switches_to_that_window() {
    let (mut cangie, a, b, dir) = two_windows("windows-focus");
    // 第一个窗口开着的是 `src`（打开文件时以它所在的目录为项目）。
    cangie.app(b).switch_folder(&dir.join("src"));
    let (requests, _) = cangie.settle_for_test();
    assert_eq!(requests, [Request::Focus(a)]);
    assert!(cangie.app(b).editor.root().is_none(), "不在这里再开一份");

    // 提示框里选了切过去（移除开在另一个窗口里的工作树时）：同样只切过去；那个窗口已经关了时
    // 什么也不做。
    let src = cangie_config::files::canonicalize(dir.join("src")).unwrap();
    assert!(cangie.app(b).focus_window_with(&src));
    let (requests, _) = cangie.settle_for_test();
    assert_eq!(requests, [Request::Focus(a)]);
    assert!(!cangie.app(b).focus_window_with(&dir));
    let (requests, _) = cangie.settle_for_test();
    assert!(requests.is_empty());

    // 新建窗口的请求交给应用层。
    cangie.app(b).run_action(crate::keymap::Action::NewWindow);
    let (requests, _) = cangie.settle_for_test();
    assert_eq!(requests, [Request::NewWindow(None)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opening_another_folder_follows_the_new_window_setting() {
    let (mut cangie, a, _, dir) = two_windows("windows-open-in");
    cangie.settle_for_test();
    let root = cangie_config::files::canonicalize(&dir).unwrap();
    let src = cangie.app(a).editor.root().unwrap().to_path_buf();

    // 设成在新窗口打开：当前窗口的目录不变，请应用层新建窗口。
    cangie.app(a).config.open_folder_in_new_window = Some(true);
    cangie.app(a).open_path(&dir);
    let (requests, _) = cangie.settle_for_test();
    assert_eq!(requests, [Request::NewWindow(Some(root.clone()))]);
    assert_eq!(cangie.app(a).editor.root(), Some(src.as_path()));

    // 提示框上选了「此窗口」并勾选「不再询问」：在此窗口打开，记下这次的选择。
    cangie.app(a).config.open_folder_in_new_window = None;
    cangie.app(a).open_folder_in(&root, false, true);
    assert_eq!(cangie.app(a).config.open_folder_in_new_window, Some(false));
    assert_eq!(cangie.app(a).editor.root(), Some(root.as_path()));
    let (requests, _) = cangie.settle_for_test();
    assert!(requests.is_empty());

    // 设成在此窗口打开：直接替换。
    cangie.app(a).open_path(&src);
    assert_eq!(cangie.app(a).editor.root(), Some(src.as_path()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dropped_on_the_dock_icon_open_in_the_window_that_has_them_or_the_current_one() {
    let (mut cangie, a, b, dir) = two_windows("windows-dock");
    cangie.settle_for_test();
    let src = cangie_config::files::canonicalize(dir.join("src")).unwrap();
    let target = |path: &Path| crate::cli::Target {
        path: path.to_path_buf(),
        line: None,
        col: None,
    };

    // 开着它所在目录的窗口收下。
    assert_eq!(
        cangie.window_for_test(&[target(&src.join("main.rs"))]),
        Ok(a)
    );

    // 项目外的文件：交给当前窗口，窗口打开的目录不变，也不打开文件所在的目录。
    let elsewhere = cangie_config::files::canonicalize(&dir).unwrap();
    let file = elsewhere.join("a.txt");
    for (key, root) in [(a, Some(src.clone())), (b, None)] {
        cangie.set_active(key);
        assert_eq!(cangie.window_for_test(&[target(&file)]), Ok(key));
        cangie.app(key).open_files(&[target(&file)]);
        assert_eq!(cangie.app(key).editor.root(), root.as_deref());
    }
    cangie.settle_for_test();

    // 目录不交给已有标签的窗口：没有空着的窗口时新建窗口打开。
    let other = search_folder("windows-dock-other");
    let other = cangie_config::files::canonicalize(&other).unwrap();
    assert_eq!(
        cangie.window_for_test(&[target(&other)]),
        Err(Some(other.clone()))
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

/// 本机的文件不交给远端主机的窗口：交给最近成为当前窗口的本机窗口，没有本机窗口时新建窗口。
#[cfg(unix)]
#[test]
fn local_files_skip_windows_on_a_remote_host() {
    let (mut cangie, a, b, dir) = two_windows("windows-local-files");
    let mut remote = blank_app(false);
    let _abort = remote.begin_connection_for_test();
    let c = cangie.add_detached(remote);
    cangie.settle_for_test();
    let target = |path: &Path| crate::cli::Target {
        path: path.to_path_buf(),
        line: None,
        col: None,
    };
    let file = cangie_config::files::canonicalize(&dir)
        .unwrap()
        .join("a.txt");

    for local in [b, a] {
        cangie.set_active(local);
        cangie.set_active(c);
        assert_eq!(cangie.window_for_test(&[target(&file)]), Ok(local));
    }
    // 开着文件所在目录的窗口仍然优先。
    cangie.set_active(b);
    let src = cangie_config::files::canonicalize(dir.join("src")).unwrap();
    assert_eq!(
        cangie.window_for_test(&[target(&src.join("main.rs"))]),
        Ok(a)
    );

    let mut only_remote = Cangie::new(None, None);
    let mut remote = blank_app(false);
    let _abort = remote.begin_connection_for_test();
    only_remote.add_detached(remote);
    assert_eq!(only_remote.window_for_test(&[target(&file)]), Err(None));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_changed_in_one_window_reach_the_others() {
    let (mut cangie, a, b, dir) = two_windows("windows-config");
    cangie.app(a).step_font_size(Some(true));
    let size = cangie.app(a).config.editor_size;
    assert!(size.is_some());
    cangie.settle_for_test();
    assert_eq!(cangie.app(b).config.editor_size, size);
    assert_eq!(cangie.app(b).fonts.code, size.unwrap(), "字号也用上了");

    cangie.app(b).settings_toggle(Setting::WordWrap);
    cangie.settle_for_test();
    assert_eq!(cangie.app(a).config.word_wrap, Some(true));

    // 只改行高时不重新加载字体，另一个窗口的度量同样更新。
    cangie
        .app(a)
        .settings_adjust(Setting::EditorLineHeight, true);
    let height = cangie.app(a).fonts.line_height;
    let line_height = cangie.app(a).config.editor_line_height;
    assert!(line_height.is_some());
    cangie.settle_for_test();
    assert_eq!(cangie.app(b).config.editor_line_height, line_height);
    assert_eq!(cangie.app(b).fonts.line_height, height);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_written_back_keep_what_was_edited_in_the_file_meanwhile() {
    let (mut cangie, a, b, dir) = two_windows("windows-config-edits");
    let path = dir.join("config.json");
    for key in [a, b] {
        cangie.app(key).store.config_path = Some(path.clone());
    }
    // 程序运行期间，用户在 cangie 之外手动修改了配置文件，之后在设置页中修改了另一项。
    std::fs::write(&path, r#"{"editor": {"size": 16}}"#).unwrap();
    cangie.app(a).settings_toggle(Setting::WordWrap);
    cangie.settle_for_test();

    let (config, _) = Config::load_from(&path);
    assert_eq!(
        (config.editor_size, config.word_wrap),
        (Some(16.0), Some(true))
    );
    // 手动修改的字号没有被覆盖，两个窗口都已应用。
    for key in [a, b] {
        assert_eq!(cangie.app(key).config, config);
        assert_eq!(cangie.app(key).fonts.code, 16.0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_imported_in_one_window_reach_the_others() {
    let (mut cangie, a, b, dir) = two_windows("windows-config-import");
    let path = dir.join("config.json");
    for key in [a, b] {
        cangie.app(key).store.config_path = Some(path.clone());
    }
    let from = dir.join("settings.json");
    std::fs::write(&from, r#"{"editor": {"size": 17}}"#).unwrap();
    let pick = crate::app::workspace::files::Pick::ImportSettings;
    cangie.app(a).on_picked(pick, Some(from));
    cangie.settle_for_test();
    assert_eq!(cangie.app(b).config.editor_size, Some(17.0));
    assert_eq!(cangie.app(b).fonts.code, 17.0);
    let config = cangie.app(a).config.clone();
    assert_eq!(cangie.app(b).store.saved_config, config);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 经符号链接打开的目录：按真实路径找同一个目录、其中的文件（包括尚不存在的），都找到该窗口。
#[cfg(unix)]
#[test]
fn a_window_opened_through_a_link_is_found_by_the_real_path() {
    let (mut cangie, a, b, dir) = two_windows("windows-link");
    let link = dir.with_file_name("windows-link-alias");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    cangie.app(b).open_path(&link);
    cangie.settle_for_test();
    assert_eq!(cangie.app(b).editor.root(), Some(link.as_path()));
    let shared = std::rc::Rc::clone(&cangie.app(a).link.shared);
    assert_eq!(shared.window_with(&dir, None), Some(b));
    assert_eq!(shared.window_with(&link, None), Some(b));
    assert_eq!(
        shared.window_containing(&dir.join("new/deeper.txt")),
        Some(b)
    );
    assert_eq!(shared.window_containing(&link.join("src/main.rs")), Some(a));
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_go_to_the_innermost_window_that_contains_them() {
    let (mut cangie, a, b, dir) = two_windows("windows-containing");
    cangie.app(b).open_path(&dir);
    cangie.settle_for_test();
    let shared = std::rc::Rc::clone(&cangie.app(a).link.shared);
    let src = cangie_config::files::canonicalize(dir.join("src")).unwrap();
    assert_eq!(
        shared.window_containing(&src.join("main.rs")),
        Some(a),
        "最里面的目录"
    );
    assert_eq!(
        shared.window_containing(&src.with_file_name("a.txt")),
        Some(b)
    );
    assert_eq!(shared.window_containing(Path::new("/elsewhere/x")), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn other_windows_are_remembered_at_quit_and_reopened_at_launch() {
    let first = search_folder("windows-restore-a");
    let second = search_folder("windows-restore-b");
    let state_path = first.with_file_name("windows-restore-state.json");
    let _ = std::fs::remove_file(&state_path);
    let template = crate::cangie::Template {
        config_path: None,
        state_path: Some(state_path.clone()),
        backup_root: None,
        themes: Arc::new(Themes::built_in()),
    };
    let mut cangie = Cangie::new(None, Some(template.clone()));
    let a = cangie.add_detached(app_with(&first, false));
    let b = cangie.add_detached(app_with(&second, false));
    cangie.set_active(a);
    cangie.remember_windows_for_test();
    let root = |cangie: &mut Cangie, key| cangie.app(key).editor.root().map(Path::to_path_buf);
    let others = State::load_from(&state_path).others;
    assert_eq!(
        others,
        [root(&mut cangie, b).unwrap()],
        "当前窗口的由它自己记在 `last`"
    );

    // 下次启动：第一个窗口在开始页上时，第一个目录开在它里面，不多留一个空窗口。
    let mut cangie = Cangie::new(None, Some(template));
    let a = cangie.add_detached(blank_app(false));
    cangie.restore_windows(&others);
    assert_eq!(root(&mut cangie, a), others.first().cloned());
    assert!(cangie.settle_for_test().0.is_empty());

    // 第一个窗口开着别的目录：其余的各开一个窗口，最后切回第一个窗口。
    let mut cangie = Cangie::new(None, None);
    let a = cangie.add_detached(app_with(&first, false));
    cangie.restore_windows(&others);
    let (requests, _) = cangie.settle_for_test();
    assert_eq!(
        requests,
        [Request::RestoreWindow(others[0].clone()), Request::Focus(a)]
    );
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
    let _ = std::fs::remove_file(&state_path);
}

#[test]
fn each_folder_reopens_at_the_window_frame_it_was_closed_with() {
    let first = search_folder("windows-frame-a");
    let second = search_folder("windows-frame-b");
    let frame = |width| cangie_config::WindowFrame {
        position: Some((40.0, 60.0)),
        width,
        height: 700.0,
        scale: 2.0,
        maximized: false,
    };
    let mut app = app_with(&first, false);
    app.state.window = Some(frame(1000.0));
    app.save_session();
    let root = app.editor.root().unwrap().to_path_buf();
    let mut session = app.state.session_for(&root).cloned().unwrap();
    assert_eq!(session.window, None, "没有窗口时不记");
    assert_eq!(app.saved_window_frame(), Some(frame(1000.0)));

    session.window = Some(frame(1600.0));
    app.state.set_session(session);
    app.save_session();
    assert_eq!(
        app.saved_window_frame(),
        Some(frame(1600.0)),
        "目录自己记下的优先，没有窗口时再记一次也不丢"
    );

    let mut other = app_with(&second, false);
    other.state = app.state.clone();
    assert_eq!(other.saved_window_frame(), Some(frame(1000.0)));
    other.config.restore_window = Some(false);
    assert_eq!(other.saved_window_frame(), None);
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
}

/// 在一个窗口剪切、到另一个窗口的目录里粘贴。
///
/// 回归：此前的实现在一个窗口剪切、到另一个窗口粘贴时失败，只能移动本窗口目录里的文件；
/// 文件移过去以后，剪切那边打开着的文档要跟到新位置。
#[test]
fn files_cut_in_one_window_move_into_another_windows_folder() {
    let a_dir = search_folder("windows-move-a");
    let b_dir = search_folder("windows-move-b");
    let notes = a_dir.join("notes.txt");
    std::fs::write(&notes, "笔记\n").unwrap();
    let mut cangie = Cangie::new(None, None);
    let a = cangie.add_detached(app_with(&notes, false));
    let b = cangie.add_detached(app_with(&b_dir.join("src/main.rs"), false));

    cangie.app(a).cut_entries(std::slice::from_ref(&notes));
    cangie.app(b).clipboard.copied_files = vec![notes.clone()];
    let target = cangie
        .app(b)
        .editor
        .workspace
        .as_ref()
        .unwrap()
        .target_dir();
    cangie.app(b).paste_into_tree();
    cangie.settle_for_test();

    let moved = target.join("notes.txt");
    assert!(moved.exists() && !notes.exists());
    let doc = cangie.app(a).editor.active().unwrap();
    assert_eq!(doc.path.as_deref(), Some(moved.as_path()));
    assert!(
        cangie.app(b).link.shared.cut_files.borrow().is_empty(),
        "只移一次"
    );
    let _ = std::fs::remove_dir_all(&a_dir);
    let _ = std::fs::remove_dir_all(&b_dir);
}

/// 回归：退出时另一个窗口正在问「关标签要不要保存」，它答完以后整个退出被当作取消。
#[test]
fn a_window_busy_with_another_question_is_asked_again_after_it() {
    let (mut cangie, a, b, dir) = two_windows("windows-quit-busy");
    cangie.app(b).config.hot_exit = Some(false);
    cangie.app(b).new_file();
    cangie.app(b).run(Command::Insert("x".into()));
    let tab = cangie.app(b).editor.active.unwrap();
    cangie.app(b).close_tab(tab);
    assert!(
        cangie.app(b).closing.prompt.is_some(),
        "在问关标签要不要保存"
    );

    cangie.set_active(a);
    cangie.app(a).request_quit();
    let (_, exit) = cangie.settle_for_test();
    assert!(!exit && !cangie.app(b).closing.quit_requested, "先等它问完");

    // 关标签那件事答完：再请它退出，标签已关、没有要问的，整个退出完成。
    cangie.app(b).answer_save_prompt(SaveChoice::Discard);
    let (_, exit) = cangie.settle_for_test();
    assert!(exit && cangie.app(b).closing.quit_requested);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 开着热退出时，已写进备份的文档在退出时不再询问。
///
/// 回归：此前的实现只要有未保存的文档就要询问，macOS 上取消退出会让系统注销和关机随之中断。
/// 没写过备份的文档、关了热退出的文档仍然要问。
#[test]
fn unsaved_files_already_backed_up_do_not_need_asking_at_quit() {
    let dir = search_folder("windows-quit-backed-up");
    let root = super::workspace::session::backup_root("windows-quit-backed-up");
    let mut app = app_with(&dir.join("src/main.rs"), false);
    app.backup.root = Some(root.clone());
    assert!(!app.asks_before_quit());

    app.run(Command::Insert("// 还没存\n".into()));
    assert!(app.asks_before_quit(), "还没写过备份");
    super::workspace::session::back_up_now(&mut app);
    assert!(
        !app.asks_before_quit(),
        "已写进备份，退出时再按当前内容写一次"
    );
    // 退出时按当前内容再写一次：备份之后又输入的内容也在里面。
    app.run(Command::Insert("// 又改了\n".into()));
    assert!(!app.asks_before_quit());
    app.prepare_exit();
    let folder = app.editor.workspace.as_ref().unwrap().root.clone();
    let backups = cangie_editor::backup::Backups::new(&root, Some(&folder)).read_all();
    let text = backups[0].text().unwrap();
    assert!(text.starts_with("// 还没存\n// 又改了\n"), "{text:?}");

    app.config.hot_exit = Some(false);
    assert!(app.asks_before_quit());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

/// 「使用系统标题栏」（macOS 以外的平台）：开关马上生效，顶栏右端的窗口按钮随之去掉或回来。
#[cfg(not(target_os = "macos"))]
#[test]
fn the_title_bar_setting_applies_at_once() {
    use crate::layout::Setting;

    let (mut cangie, a, _, dir) = two_windows("windows-title-bar-setting");
    let app = cangie.app(a);
    app.sync_title_bar();
    app.relayout();
    assert!(app.window.controls && app.layout.controls.w > 0.0);
    assert!(!app.switch_on(Setting::SystemTitleBar));
    app.settings_toggle(Setting::SystemTitleBar);
    assert_eq!(app.config.ui_native_title_bar, Some(true));
    assert!(!app.window.controls);
    assert_eq!(app.layout.controls, Rect::default());
    app.settings_toggle(Setting::SystemTitleBar);
    assert!(app.window.controls && app.layout.controls.w > 0.0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 两个各开一个目录的窗口（目录内容见 `search_folder`）：返回应用、两个窗口和各自的目录。
fn two_folders(
    name: &str,
) -> (
    Cangie,
    crate::cangie::WindowKey,
    crate::cangie::WindowKey,
    PathBuf,
    PathBuf,
) {
    let from = search_folder(&format!("{name}-from"));
    let into = search_folder(&format!("{name}-into"));
    let mut cangie = Cangie::new(None, None);
    let a = cangie.add_detached(app_with(&from, false));
    let b = cangie.add_detached(app_with(&into, false));
    paint(cangie.app(a));
    paint(cangie.app(b));
    (cangie, a, b, from, into)
}

/// 返回窗口 `app` 的文件树中名字以 `name` 开头的一行的路径。
fn tree_path(app: &App, name: &str) -> PathBuf {
    let rows = app.editor.workspace.as_ref().unwrap().rows();
    rows[row_of(app, name)].path.clone()
}

/// 返回窗口 `app` 的文件树中名字以 `name` 开头的一行的中心（逻辑像素）。
fn row_center(app: &App, name: &str) -> (f32, f32) {
    tree_row_center(app, row_of(app, name))
}

/// 在窗口 `app` 的文件树中按住名字以 `name` 开头的一行，拖到窗口右边之外，不松开鼠标。
fn drag_out_right(app: &mut App, name: &str) {
    let (x, y) = tree_row_center(app, row_of(app, name));
    app.on_mouse_move(x, y);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(x + 10.0, y);
    app.on_mouse_move(app.layout.window.right() + 40.0, y);
}

/// 拖到另一个窗口的文件树上：由目标窗口标出落点，不交给系统的拖放；松开时移进落点所在的
/// 目录（同一台主机上），并切到目标窗口。
#[test]
fn tree_items_dragged_onto_another_window_land_where_it_marks() {
    let (mut cangie, a, b, from, into) = two_folders("windows-tree-drag");
    let file = tree_path(cangie.app(a), "a.txt");
    let dir = tree_path(cangie.app(b), "src");
    let (x, y) = row_center(cangie.app(b), "src");
    cangie.app(b).on_mouse_move(x, y);
    cangie.app(a).link.shared.cursor_window.set(Some(b));

    drag_out_right(cangie.app(a), "a.txt");
    assert!(cangie.app(a).panels.tree.dragged_out.is_empty());
    cangie.settle_for_test();
    assert_eq!(
        cangie.app(b).file_hover(),
        Some(&DropZone::Tree(dir.clone()))
    );

    cangie.app(a).on_mouse_up(MouseButton::Left);
    let (requests, _) = cangie.settle_for_test();
    assert_eq!(requests, [Request::Focus(b)]);
    assert_eq!(cangie.app(b).file_hover(), None);
    assert!(dir.join("a.txt").is_file());
    assert!(!file.exists());
    let _ = std::fs::remove_dir_all(&from);
    let _ = std::fs::remove_dir_all(&into);
}

/// 光标回到发起的窗口、按 Esc 取消时，另一个窗口不再标出落点，什么都不放下；按着 `⌥` 松开时
/// 复制，原处保留。
#[test]
fn tree_items_dragged_to_another_window_are_copied_with_alt_and_kept_when_cancelled() {
    let (mut cangie, a, b, from, into) = two_folders("windows-tree-drag-copy");
    let file = tree_path(cangie.app(a), "a.txt");
    let dir = tree_path(cangie.app(b), "src");
    let (x, y) = row_center(cangie.app(b), "src");
    cangie.app(b).on_mouse_move(x, y);
    let shared = cangie.app(a).link.shared.clone();

    shared.cursor_window.set(Some(b));
    drag_out_right(cangie.app(a), "a.txt");
    cangie.settle_for_test();
    assert!(cangie.app(b).file_hover().is_some());
    shared.cursor_window.set(None);
    let (ax, ay) = row_center(cangie.app(a), "src");
    cangie.app(a).on_mouse_move(ax, ay);
    cangie.settle_for_test();
    assert_eq!(cangie.app(b).file_hover(), None, "回到发起的窗口");

    shared.cursor_window.set(Some(b));
    let right = cangie.app(a).layout.window.right();
    cangie.app(a).on_mouse_move(right + 40.0, ay);
    cangie.settle_for_test();
    assert!(cangie.app(b).file_hover().is_some());
    cangie.app(a).cancel_tree_drag();
    cangie.app(a).on_mouse_up(MouseButton::Left);
    cangie.settle_for_test();
    assert_eq!(cangie.app(b).file_hover(), None, "取消");
    assert!(file.is_file() && !dir.join("a.txt").exists());

    drag_out_right(cangie.app(a), "a.txt");
    cangie.app(a).pointer.modifiers = winit::keyboard::ModifiersState::ALT;
    cangie.app(a).on_mouse_up(MouseButton::Left);
    cangie.app(a).pointer.modifiers = winit::keyboard::ModifiersState::empty();
    cangie.settle_for_test();
    assert!(file.is_file() && dir.join("a.txt").is_file());
    let _ = std::fs::remove_dir_all(&from);
    let _ = std::fs::remove_dir_all(&into);
}

/// 另一个窗口中文件树和终端以外的位置不接收文件树中拖动的项：不标出落点，松开时不处理。
#[test]
fn tree_items_dragged_onto_another_window_s_editor_are_not_dropped() {
    let (mut cangie, a, b, from, into) = two_folders("windows-tree-drag-editor");
    let file = tree_path(cangie.app(a), "a.txt");
    let editor = cangie.app(b).layout.editor;
    cangie
        .app(b)
        .on_mouse_move(editor.x + editor.w / 2.0, editor.y + editor.h / 2.0);
    cangie.app(a).link.shared.cursor_window.set(Some(b));

    drag_out_right(cangie.app(a), "a.txt");
    cangie.settle_for_test();
    assert_eq!(cangie.app(b).file_hover(), None);
    cangie.app(a).on_mouse_up(MouseButton::Left);
    cangie.settle_for_test();
    assert!(file.is_file());
    assert_eq!(
        cangie.app(b).editor.active().and_then(|d| d.path.clone()),
        None
    );
    let _ = std::fs::remove_dir_all(&from);
    let _ = std::fs::remove_dir_all(&into);
}
