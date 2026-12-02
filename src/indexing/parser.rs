use crate::indexing::modules;

#[derive(Debug, Clone, Default)]
pub struct ParsedFile {
    pub symbols: Vec<SymbolRow>,
    pub dependencies: Vec<DependencyRow>,
    pub calls: Vec<CallRow>,
    pub mechanisms: Vec<MechanismRow>,
}

#[derive(Debug, Clone)]
pub struct SymbolRow {
    pub kind: String,
    pub name: String,
    pub parent: Option<String>,
    pub line: usize,
    pub end_line: usize,
    pub signature: String,
    pub snippet: String,
}

#[derive(Debug, Clone)]
pub struct DependencyRow {
    pub to: String,
    pub line: usize,
    pub evidence: String,
    pub confidence: f64,
}

#[derive(Debug, Clone)]
pub struct CallRow {
    pub caller: String,
    pub callee: String,
    pub line: usize,
    pub certainty: String,
}

#[derive(Debug, Clone)]
pub struct MechanismRow {
    pub category: String,
    pub evidence: String,
    pub line: usize,
    pub confidence: f64,
}

pub fn language_name(extension: &str) -> &'static str {
    match extension {
        "rs" => "Rust",
        "java" => "Java",
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "go" => "Go",
        "c" | "h" => "C",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "C++",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "cs" => "C#",
        "rb" => "Ruby",
        "php" => "PHP",
        "scala" => "Scala",
        "sh" | "bash" | "zsh" => "Shell",
        "sql" => "SQL",
        "html" | "htm" => "HTML",
        "css" | "scss" | "sass" | "less" => "CSS",
        "vue" => "Vue",
        "svelte" => "Svelte",
        "dart" => "Dart",
        "lua" => "Lua",
        "r" => "R",
        "ex" | "exs" => "Elixir",
        "clj" | "cljs" => "Clojure",
        "groovy" => "Groovy",
        "md" | "mdx" => "Markdown",
        "json" | "yaml" | "yml" | "toml" | "xml" | "ini" | "conf" => "Config",
        _ => "Other",
    }
}

pub fn grammar(extension: &str) -> Option<tree_sitter::Language> {
    match extension {
        "rs" => Some(tree_sitter_rust::LANGUAGE.into()),
        "java" => Some(tree_sitter_java::LANGUAGE.into()),
        "ts" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        "tsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        "js" | "jsx" | "mjs" | "cjs" => Some(tree_sitter_javascript::LANGUAGE.into()),
        "py" => Some(tree_sitter_python::LANGUAGE.into()),
        _ => None,
    }
}

pub fn parse_file(relative_path: &str, text: &str, from_module: &str) -> ParsedFile {
    let mut parsed = ParsedFile::default();
    let extension = extension(relative_path);

    if let Some(language) = grammar(extension)
        && let Some(tree) = parse(language, text)
    {
        collect_symbols(
            tree.root_node(),
            text,
            relative_path,
            None,
            &mut parsed.symbols,
        );
        collect_calls(
            tree.root_node(),
            text,
            relative_path,
            &parsed.symbols,
            &mut parsed.calls,
        );
    }

    collect_imports(relative_path, text, from_module, &mut parsed.dependencies);
    collect_mechanisms(relative_path, text, &mut parsed.mechanisms);
    parsed
}

fn parse(language: tree_sitter::Language, source: &str) -> Option<tree_sitter::Tree> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language).ok()?;
    parser.parse(source, None)
}

fn extension(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

fn collect_symbols(
    node: tree_sitter::Node,
    source: &str,
    file: &str,
    parent: Option<String>,
    out: &mut Vec<SymbolRow>,
) {
    if out.len() >= 2_000 {
        return;
    }

    let category = match node.kind() {
        "class_declaration" | "class_definition" => Some("class"),
        "interface_declaration" => Some("interface"),
        "struct_item" => Some("struct"),
        "enum_item" | "enum_declaration" => Some("enum"),
        "trait_item" | "trait_declaration" => Some("trait"),
        "record_declaration" => Some("record"),
        "function_item"
        | "function_declaration"
        | "method_declaration"
        | "method_definition"
        | "function"
        | "function_definition"
        | "constructor_declaration" => Some("function"),
        _ => None,
    };

    let mut next_parent = parent.clone();
    if let Some(kind) = category {
        let name = node
            .child_by_field_name("name")
            .and_then(|child| child.utf8_text(source.as_bytes()).ok())
            .unwrap_or("<anonymous>")
            .to_string();
        let text = node.utf8_text(source.as_bytes()).unwrap_or("");
        let signature = text
            .lines()
            .map(str::trim)
            .find(|line| {
                !line.is_empty()
                    && !line.starts_with('@')
                    && !line.starts_with('#')
                    && !line.starts_with("//")
                    && !line.starts_with("/*")
                    && !line.starts_with('*')
            })
            .unwrap_or("")
            .chars()
            .take(200)
            .collect::<String>();
        let snippet = text
            .lines()
            .take(12)
            .collect::<Vec<_>>()
            .join("\n")
            .chars()
            .take(4_000)
            .collect::<String>();
        let parent_name = parent.clone();
        next_parent = Some(name.clone());
        out.push(SymbolRow {
            kind: kind.to_string(),
            name,
            parent: parent_name,
            line: node.start_position().row + 1,
            end_line: node.end_position().row + 1,
            signature,
            snippet,
        });
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_symbols(child, source, file, next_parent.clone(), out);
    }
    let _ = file;
}

fn collect_calls(
    node: tree_sitter::Node,
    source: &str,
    _file: &str,
    symbols: &[SymbolRow],
    out: &mut Vec<CallRow>,
) {
    if out.len() >= 5_000 {
        return;
    }

    if matches!(
        node.kind(),
        "call_expression" | "method_call_expression" | "call"
    ) {
        let row = node.start_position().row + 1;
        let caller = symbols
            .iter()
            .filter(|symbol| {
                symbol.kind == "function" && symbol.line <= row && symbol.end_line >= row
            })
            .min_by_key(|symbol| symbol.end_line.saturating_sub(symbol.line));

        if let Some(caller) = caller {
            let target = node
                .child_by_field_name("function")
                .or_else(|| node.child_by_field_name("name"))
                .and_then(|child| child.utf8_text(source.as_bytes()).ok())
                .unwrap_or("");
            let target = target.split('<').next().unwrap_or(target);
            let target = target.split('(').next().unwrap_or(target);
            let callee = target
                .rsplit(['.', ':'])
                .next()
                .unwrap_or(target)
                .trim_matches(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '!' | '?'))
                .to_string();

            if !callee.is_empty() && callee != "self" {
                let resolved = symbols
                    .iter()
                    .any(|symbol| symbol.kind == "function" && symbol.name == callee);
                out.push(CallRow {
                    caller: caller.name.clone(),
                    callee,
                    line: row,
                    certainty: if resolved {
                        "same_file_resolved".to_string()
                    } else {
                        "unresolved_inference".to_string()
                    },
                });
            }
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_calls(child, source, _file, symbols, out);
    }
}

fn collect_imports(
    relative_path: &str,
    text: &str,
    from_module: &str,
    out: &mut Vec<DependencyRow>,
) {
    if out.len() >= 1_000 {
        return;
    }
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if !(trimmed.starts_with("use ")
            || trimmed.starts_with("import ")
            || trimmed.starts_with("from "))
        {
            continue;
        }
        if trimmed.len() > 500 {
            continue;
        }
        if let Some(to) = resolve_import(trimmed, relative_path, from_module) {
            if to.is_empty() || to == from_module {
                continue;
            }
            out.push(DependencyRow {
                to,
                line: index + 1,
                evidence: trimmed.chars().take(180).collect(),
                confidence: if trimmed.contains("./") || trimmed.contains("../") {
                    0.8
                } else if trimmed.starts_with("use ") {
                    0.75
                } else {
                    0.68
                },
            });
            if out.len() >= 1_000 {
                return;
            }
        }
    }
}

fn resolve_import(line: &str, relative_path: &str, _from_module: &str) -> Option<String> {
    let code = line.trim().trim_end_matches(';').trim();

    if let Some(rest) = code.strip_prefix("use ") {
        let rest = rest.split(" as ").next().unwrap_or(rest);
        let head = rest
            .split('{')
            .next()
            .unwrap_or(rest)
            .trim_end_matches("::");
        let parts: Vec<&str> = head
            .split("::")
            .map(str::trim)
            .filter(|part| !part.is_empty() && *part != "self" && *part != "super")
            .collect();
        if parts.is_empty() {
            return None;
        }
        let first = parts[0].trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
        if matches!(first, "crate" | "self" | "super") {
            return parts.get(1).map(|part| clean_segment(part));
        }
        return Some(clean_segment(first));
    }

    if let Some(rest) = code.strip_prefix("from ") {
        let module = rest.split(" import ").next().unwrap_or(rest).trim();
        let parts: Vec<&str> = module
            .split('.')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        return parts.last().map(|part| clean_segment(part));
    }

    if let Some(rest) = code.strip_prefix("import ") {
        let rest = rest.trim_start_matches("static ").trim();
        let target = if let Some(quote) = rest.find(['\'', '"']) {
            let after = &rest[quote + 1..];
            let end = after.find(['\'', '"']).unwrap_or(after.len());
            after[..end].to_string()
        } else {
            rest.split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches(';')
                .to_string()
        };
        if target.is_empty() {
            return None;
        }
        if target.starts_with('.') {
            let base = relative_path
                .rsplit_once('/')
                .map(|(dir, _)| dir)
                .unwrap_or("");
            let joined = resolve_relative(base, &target);
            return Some(modules::feature_name(&joined).0);
        }
        if target.contains('/') {
            return target
                .rsplit('/')
                .find(|part| !part.is_empty())
                .map(clean_segment);
        }
        let parts: Vec<&str> = target.split('.').filter(|part| !part.is_empty()).collect();
        if parts.len() >= 2 {
            return Some(clean_segment(parts[parts.len() - 2]));
        }
        return parts.first().map(|part| clean_segment(part));
    }

    None
}

fn resolve_relative(base: &str, target: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn clean_segment(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c: char| {
            c.is_whitespace() || matches!(c, '{' | '}' | ';' | ',' | '"' | '\'' | '*' | '`')
        })
        .to_string()
}

fn collect_mechanisms(relative_path: &str, text: &str, out: &mut Vec<MechanismRow>) {
    let _ = relative_path;
    if out.len() >= 2_000 {
        return;
    }
    const RULES: &[(&str, &str)] = &[
        ("transaction", "事务"),
        ("@transactional", "事务"),
        ("redis", "缓存"),
        ("cache", "缓存"),
        ("kafka", "消息队列"),
        ("rabbitmq", "消息队列"),
        ("publish(", "消息队列"),
        ("mutex", "并发控制"),
        ("lock(", "锁"),
        ("rate_limit", "限流"),
        ("circuitbreaker", "熔断"),
        ("circuit_breaker", "熔断"),
    ];

    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        for (needle, category) in RULES {
            if lower.contains(needle) {
                out.push(MechanismRow {
                    category: (*category).to_string(),
                    evidence: trimmed.chars().take(220).collect(),
                    line: index + 1,
                    confidence: if trimmed.starts_with("use ")
                        || trimmed.starts_with("import ")
                        || trimmed.starts_with("from ")
                    {
                        0.55
                    } else {
                        0.72
                    },
                });
                break;
            }
        }
        if out.len() >= 2_000 {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_rust_symbols_and_calls() {
        let source =
            "pub struct Foo;\nimpl Foo {\n    pub fn bar(&self) { baz(); }\n}\nfn baz() {}\n";
        let parsed = parse_file("src/foo.rs", source, "foo");
        assert!(
            parsed
                .symbols
                .iter()
                .any(|s| s.name == "Foo" && s.kind == "struct")
        );
        assert!(
            parsed
                .symbols
                .iter()
                .any(|s| s.name == "bar" && s.kind == "function")
        );
        assert!(
            parsed
                .calls
                .iter()
                .any(|c| c.caller == "bar" && c.callee == "baz")
        );
    }

    #[test]
    fn extracts_typescript_symbols() {
        let source = "interface User { id: string }\nclass UserService {\n  load(id: string) { return fetch(id); }\n}\nexport function makeUser(): User { return { id: '1' }; }\n";
        let parsed = parse_file("src/user/service.ts", source, "user");
        assert!(
            parsed
                .symbols
                .iter()
                .any(|s| s.name == "UserService" && s.kind == "class")
        );
        assert!(
            parsed
                .symbols
                .iter()
                .any(|s| s.name == "load" && s.parent.as_deref() == Some("UserService"))
        );
        assert!(parsed.symbols.iter().any(|s| s.name == "makeUser"));
    }

    #[test]
    fn extracts_python_symbols_and_calls() {
        let source = "import redis\n\nclass UserService:\n    def load(self, user_id):\n        return redis.get(user_id)\n\ndef helper():\n    return 1\n";
        let parsed = parse_file("app/services/user.py", source, "user");
        assert!(
            parsed
                .symbols
                .iter()
                .any(|s| s.name == "UserService" && s.kind == "class")
        );
        assert!(
            parsed
                .symbols
                .iter()
                .any(|s| s.name == "load" && s.parent.as_deref() == Some("UserService"))
        );
        assert!(
            parsed
                .calls
                .iter()
                .any(|c| c.caller == "load" && c.callee == "get")
        );
    }

    #[test]
    fn resolves_common_imports() {
        assert_eq!(
            resolve_import(
                "use crate::order::service::OrderService;",
                "src/main.rs",
                "app"
            ),
            Some("order".to_string())
        );
        assert_eq!(
            resolve_import(
                "import com.acme.shop.order.OrderService;",
                "src/App.java",
                "app"
            ),
            Some("order".to_string())
        );
        assert_eq!(
            resolve_import(
                "import { load } from './order/service';",
                "src/app/page.ts",
                "app"
            ),
            Some("order".to_string())
        );
        assert_eq!(
            resolve_import("from app.order import service", "app/main.py", "main"),
            Some("order".to_string())
        );
    }

    #[test]
    fn finds_mechanism_evidence() {
        let source = "use redis::Client;\nlet guard = mutex.lock();\n";
        let parsed = parse_file("src/cache.rs", source, "cache");
        assert!(parsed.mechanisms.iter().any(|m| m.category == "缓存"));
        assert!(parsed.mechanisms.iter().any(|m| m.category == "并发控制"));
    }
}
