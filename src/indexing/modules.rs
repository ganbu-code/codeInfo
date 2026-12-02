/// Directories that usually describe a technical layer rather than a product feature.
const LAYER_DIRS: &[&str] = &[
    "controller",
    "controllers",
    "service",
    "services",
    "handler",
    "handlers",
    "repository",
    "repositories",
    "domain",
    "api",
    "apis",
    "model",
    "models",
    "dto",
    "vo",
    "entity",
    "entities",
    "usecase",
    "usecases",
    "adapter",
    "adapters",
    "gateway",
    "gateways",
    "consumer",
    "consumers",
    "listener",
    "listeners",
    "job",
    "jobs",
    "task",
    "tasks",
    "route",
    "routes",
    "resolver",
    "resolvers",
    "middleware",
    "middlewares",
    "store",
    "stores",
    "query",
    "queries",
    "command",
    "commands",
    "event",
    "events",
    "dal",
    "dao",
    "dataobject",
    "mapper",
    "mappers",
    "mysql",
    "oracle",
    "postgres",
    "postgresql",
    "redis",
    "db",
    "convert",
    "converter",
    "framework",
    "config",
    "configuration",
    "enums",
    "enum",
    "constant",
    "constants",
    "exception",
    "exceptions",
    "aspect",
    "interceptor",
    "filter",
    "validator",
    "feign",
    "client",
    "clients",
    "remote",
    "rpc",
    "mq",
    "kafka",
    "rabbit",
];

/// Directories that carry no product meaning and should not become module names.
const GENERIC_DIRS: &[&str] = &[
    "src",
    "source",
    "sources",
    "main",
    "java",
    "kotlin",
    "scala",
    "com",
    "org",
    "net",
    "io",
    "app",
    "apps",
    "application",
    "pkg",
    "internal",
    "lib",
    "libs",
    "cmd",
    "bin",
    "server",
    "backend",
    "core",
    "common",
    "shared",
    "base",
    "module",
    "modules",
    "feature",
    "features",
    "business",
    "biz",
    "component",
    "components",
    "package",
    "packages",
    "impl",
    "implementation",
    "infrastructure",
    "infra",
    "config",
    "configs",
    "test",
    "tests",
    "spec",
    "specs",
    "__tests__",
    "web",
    "rest",
    "graphql",
    "resources",
    "static",
    "public",
    "assets",
];

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "build",
    "dist",
    "vendor",
    ".rkl",
    ".cargo-home",
    ".idea",
    ".vscode",
    "__pycache__",
    ".venv",
    "venv",
];

pub fn feature_name(path: &str) -> (String, String) {
    let normalized = path.replace('\\', "/");
    let parts: Vec<&str> = normalized.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return ("项目根目录".to_string(), String::new());
    }

    let dirs = &parts[..parts.len().saturating_sub(1)];
    if dirs.is_empty() {
        return ("项目根目录".to_string(), String::new());
    }
    if let Some((name, evidence)) = framework_module(&normalized) {
        return (sanitize(name), evidence);
    }
    if let Some((name, evidence)) = maven_module(&normalized) {
        return (sanitize(name), evidence);
    }
    if let Some((name, evidence)) = java_package_module(&normalized) {
        return (sanitize(name), evidence);
    }

    let layer = dirs
        .iter()
        .position(|part| LAYER_DIRS.contains(&lower(part).as_str()));

    let mut chosen: Option<usize> = None;
    if let Some(layer_index) = layer {
        for index in (0..layer_index).rev() {
            if !is_generic(dirs[index]) {
                chosen = Some(index);
                break;
            }
        }
        if chosen.is_none() {
            for (index, dir) in dirs.iter().enumerate().skip(layer_index + 1) {
                if !is_generic(dir) && !matches!(lower(dir).as_str(), "impl" | "implementation") {
                    chosen = Some(index);
                    break;
                }
            }
        }
    }
    if chosen.is_none() {
        for (index, dir) in dirs.iter().enumerate().rev() {
            if !is_generic(dir) && !LAYER_DIRS.contains(&lower(dir).as_str()) {
                chosen = Some(index);
                break;
            }
        }
    }

    let (name, evidence) = match chosen {
        Some(index) => {
            let name = dirs[index].to_string();
            let evidence = dirs[..index].join("/");
            (name, evidence)
        }
        None => {
            let stem = parts
                .last()
                .and_then(|file| file.split('.').next())
                .filter(|stem| !stem.is_empty())
                .unwrap_or("模块")
                .to_string();
            (stem, dirs.join("/"))
        }
    };

    let name = sanitize(name);
    (name, evidence.trim_matches('/').to_string())
}

fn framework_module(path: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let framework = parts.first()?;
    let project = framework.strip_suffix("-framework")?;
    let package = parts.get(1)?;
    let mut name = package
        .strip_prefix(&format!("{project}-"))
        .unwrap_or(package)
        .to_string();
    if let Some(stripped) = name.strip_prefix("spring-boot-starter-") {
        name = stripped.to_string();
    }
    if name.is_empty() {
        return None;
    }
    Some((name, (*framework).to_string()))
}

fn maven_module(path: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (index, part) in parts.iter().enumerate() {
        let segments: Vec<&str> = part.split('-').collect();
        let Some(position) = segments.iter().position(|segment| *segment == "module") else {
            continue;
        };
        let Some(name) = segments.get(position + 1) else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() || LAYER_DIRS.contains(&lower(name).as_str()) {
            continue;
        }
        return Some((name.to_string(), parts[..index].join("/")));
    }
    None
}

fn java_package_module(path: &str) -> Option<(String, String)> {
    if !path.contains("/src/main/java/") && !path.contains("/src/test/java/") {
        return None;
    }
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let position = parts.iter().position(|part| *part == "module")?;
    let name = parts.get(position + 1)?;
    if name.is_empty() || LAYER_DIRS.contains(&lower(name).as_str()) {
        return None;
    }
    Some((name.to_string(), parts[..position].join("/")))
}

pub fn module_key(name: &str, evidence: &str) -> String {
    if evidence.is_empty() {
        name.to_string()
    } else {
        format!("{evidence}/{name}")
    }
}

pub fn is_test_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/").to_ascii_lowercase();
    let original = path.replace('\\', "/");
    let file = original.rsplit('/').next().unwrap_or(&original);
    normalized
        .split('/')
        .any(|part| matches!(part, "test" | "tests" | "__tests__" | "spec" | "specs"))
        || file.ends_with("_test.rs")
        || file.ends_with("_test.go")
        || file.ends_with("_test.py")
        || file.contains(".test.")
        || file.contains(".spec.")
        || file.ends_with("Test.java")
        || file.ends_with("Tests.java")
        || file.ends_with("Test.kt")
        || file.ends_with("Test.ts")
        || file.ends_with("Test.tsx")
}

pub fn is_generated_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/").to_ascii_lowercase();
    normalized.split('/').any(|part| {
        matches!(
            part,
            "generated" | "gen" | "dist" | "build" | "target" | "vendor" | "node_modules"
        )
    }) || normalized.ends_with(".min.js")
        || normalized.ends_with(".min.css")
        || normalized.ends_with(".g.dart")
        || normalized.ends_with("_pb2.py")
        || normalized.ends_with(".generated.ts")
        || normalized.ends_with(".designer.cs")
        || normalized.contains(".generated.")
}

pub fn is_ignored_rel(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    normalized.split('/').any(|part| {
        IGNORED_DIRS.contains(&part.to_ascii_lowercase().as_str())
            || part == ".DS_Store"
            || part.starts_with("codeinfo.sqlite3")
            || part.starts_with("repo-knowledge-lite.sqlite3")
    })
}

pub fn is_ignored_abs(root: &std::path::Path, path: &std::path::Path) -> bool {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let text = relative.to_string_lossy();
    is_ignored_rel(&text)
}

fn is_generic(part: &str) -> bool {
    let part = lower(part);
    GENERIC_DIRS.contains(&part.as_str())
}

fn lower(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn sanitize(value: String) -> String {
    let trimmed = value.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "项目根目录".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_maven_and_java_package_modules() {
        let (name, evidence) = feature_name(
            "yudao-module-geo/yudao-module-geo-server/src/main/java/cn/iocoder/yudao/module/geo/dal/mysql/GeoFileMapper.java",
        );
        assert_eq!(name, "geo");
        assert_eq!(evidence, "");

        let (name, _) = feature_name(
            "yudao-module-infra/yudao-module-infra-server/src/test/resources/codegen/vben5.vm",
        );
        assert_eq!(name, "infra");

        let (name, _) =
            feature_name("src/main/java/com/acme/shop/order/dal/mysql/OrderMapper.java");
        assert_eq!(name, "order");
    }

    #[test]
    fn groups_framework_starters() {
        let (name, evidence) = feature_name(
            "yudao-framework/yudao-spring-boot-starter-web/src/main/java/cn/iocoder/yudao/framework/web/WebConfig.java",
        );
        assert_eq!(name, "web");
        assert_eq!(evidence, "yudao-framework");

        let (name, _) = feature_name(
            "yudao-framework/yudao-common/src/test/java/cn/iocoder/yudao/framework/common/UtilTest.java",
        );
        assert_eq!(name, "common");
    }

    #[test]
    fn groups_java_layer_into_feature() {
        let (name, evidence) =
            feature_name("src/main/java/com/acme/shop/order/service/OrderService.java");
        assert_eq!(name, "order");
        assert_eq!(evidence, "src/main/java/com/acme/shop");
    }

    #[test]
    fn groups_ts_feature_layer() {
        let (name, evidence) = feature_name("src/features/orders/service/OrderService.ts");
        assert_eq!(name, "orders");
        assert_eq!(evidence, "src/features");
    }

    #[test]
    fn falls_back_to_last_meaningful_directory() {
        let (name, _) = feature_name("src/utils/date.ts");
        assert_eq!(name, "utils");
        let (name, _) = feature_name("src/main/java/com/acme/shop/order/OrderService.java");
        assert_eq!(name, "order");
    }

    #[test]
    fn groups_root_files_together() {
        let (name, evidence) = feature_name("README.md");
        assert_eq!(name, "项目根目录");
        assert_eq!(evidence, "");
    }

    #[test]
    fn falls_back_to_file_stem() {
        let (name, evidence) = feature_name("app/services/user.py");
        assert_eq!(name, "user");
        assert_eq!(evidence, "app/services");
    }

    #[test]
    fn detects_tests_and_generated_files() {
        assert!(is_test_path("src/test/java/FooTest.java"));
        assert!(is_test_path("web/app.test.ts"));
        assert!(is_test_path("crates/core/src/lib_test.rs"));
        assert!(!is_test_path("src/contest.rs"));
        assert!(!is_test_path("src/contest.java"));
        assert!(is_generated_path("web/app.min.js"));
        assert!(is_generated_path("proto/user_pb2.py"));
    }

    #[test]
    fn ignores_build_directories() {
        assert!(is_ignored_rel("node_modules/react/index.js"));
        assert!(is_ignored_rel("target/debug/app"));
        assert!(!is_ignored_rel("src/main.rs"));
    }
}
