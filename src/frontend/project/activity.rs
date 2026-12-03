//! DSH 回合摘要：把原始工具事件聚合成开发者能扫读的“改了什么、影响什么、验证了什么”。
//! 所有关联都来自 codeInfo 已索引数据或 DSH 自己的事件，不执行测试，也不推断未观察到的结果。

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::core::dsh::{self, DshThought};
use crate::core::model::DshEvent;
use crate::frontend::java::{EntryPolicy, JavaProject};

#[derive(Debug, Clone, Serialize)]
pub struct DshTurns {
    pub turns: Vec<DshTurn>,
    pub last_event_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DshTurn {
    pub session_id: String,
    pub turn: i64,
    pub source: String,
    pub status: String,
    pub started_at: String,
    pub ended_at: String,
    pub summary: TurnSummary,
    pub files: Vec<TurnFile>,
    pub entrypoints: Vec<TurnEntrypoint>,
    pub tests: Vec<TurnTest>,
    pub commands: Vec<TurnCommand>,
    pub operations: Vec<TurnOperation>,
    pub thoughts: Vec<DshThought>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TurnSummary {
    pub files: usize,
    pub added: i64,
    pub deleted: i64,
    pub symbols: usize,
    pub entrypoints: usize,
    pub tests: usize,
    pub commands: usize,
    pub operations: usize,
    pub thoughts: usize,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TurnFile {
    pub path: String,
    pub added: i64,
    pub deleted: i64,
    pub language: String,
    pub module: String,
    pub symbols: Vec<SymbolDelta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolDelta {
    pub name: String,
    pub change: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnEntrypoint {
    pub id: String,
    pub http_method: String,
    pub route: String,
    pub controller: String,
    /// Controller 方法名；直接关系按 `Class#method` 精确匹配。
    #[serde(default)]
    pub method: String,
    pub feature: String,
    pub business_goal: String,
    pub file: String,
    pub reason: String,
    /// direct / indirect / module。`module` 只表示同模块，不计入受影响入口。
    #[serde(default)]
    pub relation: String,
    /// symbol / file / graph / module；描述影响结论依赖哪一级证据。
    #[serde(default)]
    pub impact_confidence: String,
    #[serde(default)]
    pub impact_evidence: String,
    #[serde(default)]
    pub matched_steps: Vec<usize>,
    /// 入口安全/事务/租户策略；与 ChainEntry.policy 同源。
    #[serde(default)]
    pub policy: EntryPolicy,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnTest {
    pub class: String,
    /// 测试方法名，例如 `switchesTenant`。
    pub method: String,
    /// 测试用例名：优先取 `@DisplayName`，否则使用方法名。
    #[serde(default)]
    pub case: String,
    pub file: String,
    pub line: usize,
    #[serde(default)]
    pub assertions: Vec<TestAssertion>,
    /// `not_run` / `command_passed` / `command_failed` / `command_unknown`。
    /// 这是整轮测试命令级结果，不是该用例的逐项结果。
    #[serde(default)]
    pub result: String,
    #[serde(default)]
    pub result_detail: String,
    #[serde(default)]
    pub command: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TestAssertion {
    pub line: usize,
    pub expression: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TurnCommand {
    pub command: String,
    pub verification: bool,
    pub ok: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TurnOperation {
    pub kind: String,
    pub tool: String,
    pub path: String,
    pub summary: String,
    pub ok: Option<bool>,
    pub created_at: String,
}

pub fn build(
    conn: &Connection,
    project: &JavaProject,
    repository_id: i64,
    events: Vec<DshEvent>,
    max_turns: usize,
) -> Result<DshTurns> {
    let last_event_at = events.first().map(|event| event.created_at.clone());
    let mut grouped: BTreeMap<(String, i64), Vec<DshEvent>> = BTreeMap::new();
    for event in events {
        grouped
            .entry((event.session_id.clone(), event.turn))
            .or_default()
            .push(event);
    }
    let mut groups: Vec<((String, i64), Vec<DshEvent>)> = grouped.into_iter().collect();
    for (_, events) in &mut groups {
        events.sort_by_key(|event| event.id);
    }
    groups.sort_by(|left, right| {
        let left_id = left.1.last().map(|event| event.id).unwrap_or(0);
        let right_id = right.1.last().map(|event| event.id).unwrap_or(0);
        right_id.cmp(&left_id)
    });
    groups.truncate(max_turns);

    let module_by_path = modules_by_path(conn, repository_id)?;
    let mut turns = Vec::new();
    for ((session_id, turn), events) in groups {
        turns.push(build_turn(
            conn,
            project,
            repository_id,
            &module_by_path,
            session_id,
            turn,
            events,
        )?);
    }
    Ok(DshTurns {
        turns,
        last_event_at,
    })
}

/// 从 codeInfo 文件监听产生的索引变更构造一个只读活动轮次。
/// DSH 不在该仓库工作时，这是“实时变更”的可用证据；它不会被伪装成 DSH 工具调用。
pub fn build_watch(
    conn: &Connection,
    project: &JavaProject,
    repository_id: i64,
    limit: usize,
) -> Result<DshTurns> {
    let events = watch_events(conn, repository_id, limit)?;
    let last_event_at = events.first().map(|event| event.created_at.clone());
    if events.is_empty() {
        return Ok(DshTurns {
            turns: Vec::new(),
            last_event_at,
        });
    }
    let mut view = build(conn, project, repository_id, events, 1)?;
    if let Some(turn) = view.turns.first_mut() {
        turn.source = "watch".to_string();
        turn.status = "completed".to_string();
        turn.ended_at = turn
            .operations
            .last()
            .map(|operation| operation.created_at.clone())
            .unwrap_or_else(|| turn.started_at.clone());
        turn.notes.insert(
            0,
            "来自 codeInfo 文件监听：按最近索引变更聚合，不是 DSH 工具操作。".to_string(),
        );
    }
    view.last_event_at = last_event_at;
    Ok(view)
}

fn watch_events(conn: &Connection, repository_id: i64, limit: usize) -> Result<Vec<DshEvent>> {
    let mut stmt = conn.prepare(
        "SELECT id,path,module,kind,created_at FROM changes
         WHERE repository_id=?1 ORDER BY id DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![repository_id, limit as i64], |row| {
        let id: i64 = row.get(0)?;
        let path: String = row.get(1)?;
        let module: String = row.get(2)?;
        let kind: String = row.get(3)?;
        let created_at: String = row.get(4)?;
        let summary = if module.is_empty() {
            kind.clone()
        } else {
            format!("{kind} · {module}")
        };
        Ok(DshEvent {
            id,
            repository_id,
            session_id: "file-watch".to_string(),
            turn: 0,
            kind: "workspace_change".to_string(),
            tool: "watch".to_string(),
            path,
            added: 0,
            deleted: 0,
            summary,
            created_at,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn build_turn(
    conn: &Connection,
    project: &JavaProject,
    repository_id: i64,
    module_by_path: &HashMap<String, String>,
    session_id: String,
    turn: i64,
    events: Vec<DshEvent>,
) -> Result<DshTurn> {
    let started_at = events
        .first()
        .map(|event| event.created_at.clone())
        .unwrap_or_default();
    let finished = events.iter().any(|event| event.kind == "turn_end");
    let ended_at = if finished {
        events
            .last()
            .map(|event| event.created_at.clone())
            .unwrap_or_default()
    } else {
        String::new()
    };

    let mut paths: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for event in &events {
        if event.kind == "workspace_change" && !event.path.is_empty() {
            paths.insert(event.path.clone(), (event.added, event.deleted));
        }
    }
    for event in &events {
        if event.kind == "tool_start"
            && is_file_tool(&event.tool)
            && !event.path.is_empty()
            && !paths.contains_key(&event.path)
        {
            paths.insert(event.path.clone(), (0, 0));
        }
    }

    let mut files = Vec::new();
    let mut changed_java = Vec::new();
    for (path, (added, deleted)) in &paths {
        let (language, module) = file_meta(conn, repository_id, path, module_by_path);
        let symbols = symbol_deltas(conn, repository_id, path)?;
        if language == "Java" {
            changed_java.push(path.clone());
        }
        files.push(TurnFile {
            path: path.clone(),
            added: *added,
            deleted: *deleted,
            language,
            module,
            symbols,
        });
    }

    let (operations, commands) = build_operations(&events);
    let thoughts = dsh::session_thoughts(conn, repository_id, &session_id, turn, 80)?;
    let entrypoints = related_entrypoints(project, module_by_path, &paths);
    let mut tests = related_tests(project, &paths, &commands);
    for test in &mut tests {
        if test.case.is_empty() {
            test.case = test.method.clone();
        }
    }
    let added = files.iter().map(|file| file.added).sum();
    let deleted = files.iter().map(|file| file.deleted).sum();
    let symbols = files.iter().map(|file| file.symbols.len()).sum();
    let verified = commands.iter().any(|command| command.verification);
    let mut notes = Vec::new();
    if files.is_empty() {
        notes.push("本轮没有捕获到文件写入，只有工具调用。".to_string());
    } else if symbols == 0 {
        notes.push("没有捕获到符号差异；可能是非语义文件或索引尚未更新。".to_string());
    }
    if !files.is_empty() && tests.is_empty() {
        notes.push("没有匹配到相关测试类；这不表示不需要测试。".to_string());
    }
    if !files.is_empty() && !verified {
        notes.push("本轮没有检测到测试或构建命令；这不等于测试已通过。".to_string());
    }
    if tests.iter().any(|test| test.result == "not_run") {
        notes.push("关联测试是静态匹配；未观察到测试执行结果，不能视为已验证。".to_string());
    }
    if !changed_java.is_empty() && entrypoints.is_empty() {
        notes.push("没有匹配到 HTTP 入口；可能是内部模块或非 Spring 代码。".to_string());
    }

    Ok(DshTurn {
        session_id,
        turn,
        source: "dsh".to_string(),
        status: if finished {
            "completed".to_string()
        } else {
            "active".to_string()
        },
        started_at,
        ended_at,
        summary: TurnSummary {
            files: files.len(),
            added,
            deleted,
            symbols,
            entrypoints: entrypoints.len(),
            tests: tests.len(),
            commands: commands.len(),
            operations: operations.len(),
            thoughts: thoughts.len(),
            verified,
        },
        files,
        entrypoints,
        tests,
        commands,
        operations,
        thoughts,
        notes,
    })
}

fn build_operations(events: &[DshEvent]) -> (Vec<TurnOperation>, Vec<TurnCommand>) {
    let mut operations = Vec::new();
    let mut open: HashMap<(String, String), Vec<usize>> = HashMap::new();
    for event in events {
        let mut operation = TurnOperation {
            kind: event.kind.clone(),
            tool: event.tool.clone(),
            path: event.path.clone(),
            summary: event.summary.clone(),
            ok: None,
            created_at: event.created_at.clone(),
        };
        match event.kind.as_str() {
            "tool_start" => {
                let index = operations.len();
                open.entry((event.tool.clone(), event.path.clone()))
                    .or_default()
                    .push(index);
                operations.push(operation);
            }
            "tool_end" => {
                if let Some(index) = open
                    .get_mut(&(event.tool.clone(), event.path.clone()))
                    .and_then(Vec::pop)
                {
                    operations[index].ok = Some(!event.summary.contains("失败"));
                }
                operation.ok = Some(!event.summary.contains("失败"));
                operations.push(operation);
            }
            _ => operations.push(operation),
        }
    }
    let mut commands = Vec::new();
    let mut seen = BTreeSet::new();
    for operation in &operations {
        if operation.kind != "tool_start" || !is_shell_tool(&operation.tool) {
            continue;
        }
        let command = operation.summary.trim();
        if command.is_empty() || !seen.insert(command.to_string()) {
            continue;
        }
        commands.push(TurnCommand {
            command: command.to_string(),
            verification: is_verification(command),
            ok: operation.ok,
        });
    }
    commands.truncate(12);
    operations.truncate(100);
    (operations, commands)
}

fn related_entrypoints(
    project: &JavaProject,
    module_by_path: &HashMap<String, String>,
    paths: &BTreeMap<String, (i64, i64)>,
) -> Vec<TurnEntrypoint> {
    let changed: BTreeSet<&str> = paths.keys().map(String::as_str).collect();
    let changed_modules: BTreeSet<&str> = paths
        .keys()
        .filter(|path| path.ends_with(".java"))
        .filter_map(|path| module_by_path.get(path).map(String::as_str))
        .filter(|module| !module.is_empty())
        .collect();
    if changed.is_empty()
        || changed_modules.is_empty() && !paths.keys().any(|path| path.ends_with(".java"))
    {
        return Vec::new();
    }
    let mut exact = Vec::new();
    let mut same_module = Vec::new();
    for entry in project.entries() {
        let output = TurnEntrypoint {
            id: entry.id.clone(),
            http_method: entry.http_method.clone(),
            route: entry.path.clone(),
            controller: entry.controller.clone(),
            method: entry.method.clone(),
            feature: entry.feature.clone(),
            business_goal: entry.business_goal.clone(),
            file: entry.file.clone(),
            reason: if changed.contains(entry.file.as_str()) {
                "修改了 Controller".to_string()
            } else {
                "同模块入口，可能间接影响".to_string()
            },
            ..TurnEntrypoint::default()
        };
        if changed.contains(entry.file.as_str()) {
            exact.push(output);
        } else if entry.file.ends_with(".java")
            && module_by_path
                .get(&entry.file)
                .is_some_and(|module| changed_modules.contains(module.as_str()))
        {
            same_module.push(output);
        }
    }
    exact.sort_by(|left, right| left.route.cmp(&right.route));
    same_module.sort_by(|left, right| left.route.cmp(&right.route));
    exact.extend(same_module);
    exact.truncate(12);
    exact
}

fn related_tests(
    project: &JavaProject,
    paths: &BTreeMap<String, (i64, i64)>,
    commands: &[TurnCommand],
) -> Vec<TurnTest> {
    let stems: Vec<String> = paths
        .keys()
        .filter(|path| path.ends_with(".java"))
        .map(|path| {
            path.rsplit('/')
                .next()
                .unwrap_or(path)
                .trim_end_matches(".java")
                .trim_end_matches("Test")
                .to_lowercase()
        })
        .filter(|stem| !stem.is_empty())
        .collect();
    if stems.is_empty() {
        return Vec::new();
    }
    let mut tests = Vec::new();
    for class in project.classes() {
        if !is_test_class(&class.file, &class.simple) {
            continue;
        }
        let simple = class.simple.to_lowercase();
        let file = class.file.to_lowercase();
        if !stems
            .iter()
            .any(|stem| simple.contains(stem) || file.contains(stem))
        {
            continue;
        }
        let source = read_project_source(project, &class.file);
        for method in &class.methods {
            if !method
                .annotations
                .iter()
                .any(|annotation| annotation.name == "Test")
            {
                continue;
            }
            tests.push(TurnTest {
                class: class.simple.clone(),
                method: method.name.clone(),
                case: test_case_name(method),
                file: class.file.clone(),
                line: method.line,
                assertions: test_assertions(&source, method.line, method.end_line),
                result: "not_run".to_string(),
                result_detail: "静态匹配到测试方法；本轮没有观察到测试命令结果。".to_string(),
                command: String::new(),
                reason: "测试类名/路径包含被改类名".to_string(),
            });
        }
    }
    apply_test_commands(&mut tests, commands);
    tests.sort_by(|left, right| left.file.cmp(&right.file).then(left.line.cmp(&right.line)));
    tests.dedup_by(|left, right| left.file == right.file && left.method == right.method);
    tests.truncate(20);
    tests
}

fn read_project_source(project: &JavaProject, file: &str) -> String {
    if project.root.as_os_str().is_empty() {
        return String::new();
    }
    std::fs::read_to_string(project.root.join(file)).unwrap_or_default()
}

fn test_case_name(method: &crate::frontend::java::JavaMethod) -> String {
    method
        .annotations
        .iter()
        .find(|annotation| annotation.name == "DisplayName")
        .and_then(|annotation| annotation.values.first())
        .cloned()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| method.name.clone())
}

/// 只做源码级静态提取：`assert*` / Mockito `verify` 等常见断言形式。
/// 不执行测试，也不把“找到断言”当成通过。
fn test_assertions(source: &str, start_line: usize, end_line: usize) -> Vec<TestAssertion> {
    const MARKERS: &[&str] = &[
        "assertThat(",
        "assertEquals(",
        "assertNotEquals(",
        "assertTrue(",
        "assertFalse(",
        "assertNull(",
        "assertNotNull(",
        "assertThrows(",
        "assertDoesNotThrow(",
        "assertThatThrownBy(",
        "assertArrayEquals(",
        "Assertions.assert",
        "verify(",
        "thenReturn(",
    ];
    if source.is_empty() || start_line == 0 {
        return Vec::new();
    }
    let end = if end_line >= start_line {
        end_line
    } else {
        start_line
    };
    let mut out = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let line_no = index + 1;
        if line_no < start_line || line_no > end {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('*') {
            continue;
        }
        if !MARKERS.iter().any(|marker| trimmed.contains(*marker)) {
            continue;
        }
        let expression = trimmed
            .trim_start_matches("Assertions.")
            .chars()
            .take(220)
            .collect::<String>();
        if out
            .iter()
            .any(|item: &TestAssertion| item.expression == expression)
        {
            continue;
        }
        out.push(TestAssertion {
            line: line_no,
            expression,
        });
        if out.len() >= 6 {
            break;
        }
    }
    out
}

fn is_test_command(command: &str) -> bool {
    let lower = command.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let Some(program) = words.first() else {
        return false;
    };
    let maven = program.ends_with("mvn") || program.ends_with("mvnw");
    if maven {
        return words
            .iter()
            .any(|word| *word == "test" || *word == "verify");
    }
    let gradle = program.ends_with("gradle") || program.ends_with("gradlew");
    if gradle {
        return words.iter().any(|word| *word == "test" || *word == "check");
    }
    if matches!(*program, "npm" | "pnpm" | "yarn") {
        return words.iter().any(|word| *word == "test");
    }
    lower.starts_with("pytest") || lower.starts_with("cargo test") || lower.starts_with("go test")
}

fn apply_test_commands(tests: &mut [TurnTest], commands: &[TurnCommand]) {
    let Some(command) = commands
        .iter()
        .filter(|command| is_test_command(&command.command))
        .last()
    else {
        return;
    };
    let result = match command.ok {
        Some(true) => "command_passed",
        Some(false) => "command_failed",
        None => "command_unknown",
    };
    let detail = match command.ok {
        Some(true) => "整轮测试命令通过；未解析到该用例的逐项通过/失败。",
        Some(false) => "整轮测试命令失败；未解析到该用例的逐项通过/失败。",
        None => "观察到测试命令，但没有拿到退出结果。",
    };
    for test in tests {
        test.result = result.to_string();
        test.result_detail = detail.to_string();
        test.command = command.command.clone();
    }
}

fn modules_by_path(conn: &Connection, repository_id: i64) -> Result<HashMap<String, String>> {
    let mut stmt = conn.prepare(
        "SELECT f.path, COALESCE(m.name,'') FROM files f
         LEFT JOIN modules m ON m.id=f.module_id
         WHERE f.repository_id=?1 AND f.deleted=0",
    )?;
    let rows = stmt.query_map([repository_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (path, module) = row?;
        out.insert(path, module);
    }
    Ok(out)
}

fn file_meta(
    conn: &Connection,
    repository_id: i64,
    path: &str,
    module_by_path: &HashMap<String, String>,
) -> (String, String) {
    let info: Option<(String, String)> = conn
        .query_row(
            "SELECT f.language, COALESCE(m.name,'') FROM files f
             LEFT JOIN modules m ON m.id=f.module_id
             WHERE f.repository_id=?1 AND f.path=?2 AND f.deleted=0",
            params![repository_id, path],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .ok()
        .flatten();
    match info {
        Some((language, module)) => (language, module),
        None => (
            infer_language(path).to_string(),
            module_by_path.get(path).cloned().unwrap_or_default(),
        ),
    }
}

fn symbol_deltas(conn: &Connection, repository_id: i64, path: &str) -> Result<Vec<SymbolDelta>> {
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT symbols_added,symbols_removed,symbols_changed FROM changes
             WHERE repository_id=?1 AND path=?2 ORDER BY id DESC LIMIT 1",
            params![repository_id, path],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((added, removed, changed)) = row else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (json, label) in [(added, "added"), (removed, "removed"), (changed, "changed")] {
        let names: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
        for name in names.into_iter().take(6) {
            out.push(SymbolDelta {
                name,
                change: label.to_string(),
            });
        }
    }
    out.truncate(12);
    Ok(out)
}

fn is_file_tool(tool: &str) -> bool {
    matches!(
        tool,
        "write" | "edit" | "str_replace_editor" | "apply_patch" | "create_file"
    )
}

fn is_shell_tool(tool: &str) -> bool {
    matches!(tool, "bash" | "pwsh" | "powershell" | "terminal" | "shell")
}

fn is_verification(command: &str) -> bool {
    let lower = command.to_lowercase();
    if lower.contains("skiptests") || lower.contains("skip-tests") {
        return false;
    }
    lower.split_whitespace().any(|token| {
        matches!(
            token,
            "test" | "tests" | "pytest" | "ctest" | "jest" | "vitest"
        )
    }) || lower.contains("go test")
}

fn is_test_class(file: &str, simple: &str) -> bool {
    file.contains("/src/test/")
        || simple.ends_with("Test")
        || simple.ends_with("Tests")
        || simple.ends_with("IT")
}

fn infer_language(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "java" => "Java",
        "kt" => "Kotlin",
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" => "JavaScript",
        "py" => "Python",
        "go" => "Go",
        "rs" => "Rust",
        "sql" => "SQL",
        "xml" => "XML",
        "yml" | "yaml" => "YAML",
        "json" => "JSON",
        "md" => "Markdown",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::dsh::NewDshEvent;

    fn conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE dsh_events(id INTEGER PRIMARY KEY, repository_id INTEGER NOT NULL, session_id TEXT NOT NULL DEFAULT '', turn INTEGER NOT NULL DEFAULT 0, kind TEXT NOT NULL, tool TEXT NOT NULL DEFAULT '', path TEXT NOT NULL DEFAULT '', added INTEGER NOT NULL DEFAULT 0, deleted INTEGER NOT NULL DEFAULT 0, summary TEXT NOT NULL DEFAULT '', created_at TEXT DEFAULT CURRENT_TIMESTAMP);
             CREATE TABLE dsh_thoughts(id INTEGER PRIMARY KEY, repository_id INTEGER NOT NULL, session_id TEXT NOT NULL DEFAULT '', turn INTEGER NOT NULL DEFAULT 0, step INTEGER NOT NULL DEFAULT 0, kind TEXT NOT NULL DEFAULT 'reasoning', text TEXT NOT NULL, created_at TEXT DEFAULT CURRENT_TIMESTAMP);
             CREATE TABLE files(id INTEGER PRIMARY KEY, repository_id INTEGER NOT NULL, path TEXT NOT NULL, language TEXT NOT NULL, deleted INTEGER NOT NULL DEFAULT 0, module_id INTEGER);
             CREATE TABLE modules(id INTEGER PRIMARY KEY, name TEXT NOT NULL);
             CREATE TABLE changes(id INTEGER PRIMARY KEY, repository_id INTEGER NOT NULL, path TEXT NOT NULL, module TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'modified', symbols_added TEXT NOT NULL DEFAULT '[]', symbols_removed TEXT NOT NULL DEFAULT '[]', symbols_changed TEXT NOT NULL DEFAULT '[]', created_at TEXT DEFAULT CURRENT_TIMESTAMP);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn groups_events_into_turn_and_summarizes_files() {
        let conn = conn();
        crate::core::dsh::insert(
            &conn,
            &NewDshEvent {
                repository_id: 1,
                session_id: "s1",
                turn: 2,
                kind: "workspace_change",
                tool: "",
                path: "src/Order.java",
                added: 4,
                deleted: 1,
                summary: "+4 / -1 行",
            },
        )
        .unwrap();
        crate::core::dsh::insert(
            &conn,
            &NewDshEvent {
                repository_id: 1,
                session_id: "s1",
                turn: 2,
                kind: "tool_start",
                tool: "bash",
                path: "",
                added: 0,
                deleted: 0,
                summary: "mvn test",
            },
        )
        .unwrap();
        let events = crate::core::dsh::recent(&conn, 1, 20).unwrap();
        let view = build(&conn, &JavaProject::default(), 1, events, 10).unwrap();
        assert_eq!(view.turns.len(), 1);
        let turn = &view.turns[0];
        assert_eq!(turn.turn, 2);
        assert_eq!(turn.summary.files, 1);
        assert_eq!(turn.summary.added, 4);
        assert_eq!(turn.summary.deleted, 1);
        assert_eq!(turn.commands.len(), 1);
        assert!(turn.commands[0].verification);
    }
    #[test]
    fn builds_file_watch_turn_from_index_changes() {
        let conn = conn();
        conn.execute("INSERT INTO modules(id,name) VALUES(1,'geo')", [])
            .unwrap();
        conn.execute(
            "INSERT INTO files(id,repository_id,path,language,deleted,module_id) VALUES(1,1,'src/MeController.java','Java',0,1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO changes(repository_id,path,module,kind,symbols_added,symbols_removed,symbols_changed) VALUES(1,'src/MeController.java','geo','modified','[\"class MeController\"]','[]','[]')",
            [],
        )
        .unwrap();
        let view = build_watch(&conn, &JavaProject::default(), 1, 20).unwrap();
        assert_eq!(view.turns.len(), 1);
        let turn = &view.turns[0];
        assert_eq!(turn.source, "watch");
        assert_eq!(turn.status, "completed");
        assert_eq!(turn.summary.files, 1);
        assert_eq!(turn.files[0].module, "geo");
        assert_eq!(turn.files[0].symbols[0].name, "class MeController");
        assert!(turn.notes.iter().any(|note| note.contains("文件监听")));
        assert!(view.last_event_at.is_some());
    }

    #[test]
    fn extracts_assertions_and_command_level_results() {
        let source = r#"
@Test
@DisplayName("切换租户")
void switchesTenant() {
    assertThat(result).isEqualTo("ok");
    verify(mapper).update(1L);
}
"#;
        let assertions = test_assertions(source, 1, 6);
        assert_eq!(assertions.len(), 2);
        assert_eq!(assertions[0].line, 5);
        assert!(assertions[0].expression.contains("assertThat"));
        assert!(assertions[1].expression.contains("verify"));
        let mut tests = vec![TurnTest {
            class: "MeControllerTest".to_string(),
            method: "switchesTenant".to_string(),
            case: "切换租户".to_string(),
            file: "src/test/java/MeControllerTest.java".to_string(),
            line: 3,
            assertions,
            result: "not_run".to_string(),
            ..TurnTest::default()
        }];
        apply_test_commands(
            &mut tests,
            &[TurnCommand {
                command: "mvn test -Dtest=MeControllerTest".to_string(),
                verification: true,
                ok: Some(true),
            }],
        );
        assert_eq!(tests[0].result, "command_passed");
        assert!(tests[0].result_detail.contains("未解析到该用例"));
        assert_eq!(tests[0].command, "mvn test -Dtest=MeControllerTest");
    }

    #[test]
    fn deserializes_historical_test_without_new_evidence_fields() {
        let test: TurnTest = serde_json::from_str(
            r#"{"class":"MeTest","method":"works","file":"MeTest.java","line":12,"reason":"静态匹配"}"#,
        )
        .unwrap();
        assert_eq!(test.case, "");
        assert!(test.assertions.is_empty());
        assert_eq!(test.result, "");
    }
}
