//! 调试断点的持久化读写（`state.json` 的 `debugBreakpoints` 一节）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::json::Json;

use super::State;

/// 一个文件保存的断点：(零基行, 零基字符列, 是否启用)。
pub type BreakpointRow = (usize, usize, bool);
/// 一个项目按文件保存的断点。
pub type ProjectBreakpoints = BTreeMap<PathBuf, Vec<BreakpointRow>>;
/// 所有项目按目录和文件保存的断点。
pub type DebugBreakpoints = BTreeMap<PathBuf, ProjectBreakpoints>;

impl State {
    /// 替换一个项目持久化的调试断点。
    pub fn remember_debug_breakpoints(
        &mut self,
        root: &Path,
        breakpoints: Vec<(PathBuf, Vec<BreakpointRow>)>,
    ) {
        let mut files = BTreeMap::new();
        for (path, values) in breakpoints {
            files.insert(path, values);
        }
        if files.is_empty() {
            self.debug_breakpoints.remove(root);
        } else {
            self.debug_breakpoints.insert(root.to_path_buf(), files);
        }
    }

    /// 返回一个项目持久化的调试断点。
    pub fn debug_breakpoints(&self, root: &Path) -> ProjectBreakpoints {
        self.debug_breakpoints
            .get(root)
            .cloned()
            .unwrap_or_default()
    }
}

/// 从 `state.json` 读出按项目和文件保存的断点列表。
pub(super) fn read_debug_breakpoints(value: Option<&Json>) -> DebugBreakpoints {
    let Some(projects) = value.and_then(Json::as_object) else {
        return BTreeMap::new();
    };
    projects
        .iter()
        .filter_map(|(root, files)| {
            let files = files.as_object()?;
            let files = files
                .iter()
                .filter_map(|(path, values)| {
                    let values = values
                        .as_array()?
                        .iter()
                        .filter_map(|value| {
                            let value = value.as_object()?;
                            let line = value.get("line")?.as_number()?.max(0.0) as usize;
                            let column = value.get("column")?.as_number()?.max(0.0) as usize;
                            let enabled = value.get("enabled")?.as_bool()?;
                            Some((line, column, enabled))
                        })
                        .collect();
                    Some((PathBuf::from(path), values))
                })
                .collect();
            Some((PathBuf::from(root), files))
        })
        .collect()
}

/// 把各项目的断点列表编码为 `debugBreakpoints` JSON 对象。
pub(super) fn debug_breakpoints_json(breakpoints: &DebugBreakpoints) -> Json {
    let projects = breakpoints.iter().map(|(root, files)| {
        let files = files.iter().map(|(path, breakpoints)| {
            let values = breakpoints.iter().map(|&(line, column, enabled)| {
                Json::object([
                    ("line".to_owned(), Json::Number(line as f64)),
                    ("column".to_owned(), Json::Number(column as f64)),
                    ("enabled".to_owned(), Json::Bool(enabled)),
                ])
            });
            (
                path.to_string_lossy().into_owned(),
                Json::Array(values.collect()),
            )
        });
        (root.to_string_lossy().into_owned(), Json::object(files))
    });
    Json::object(projects)
}
