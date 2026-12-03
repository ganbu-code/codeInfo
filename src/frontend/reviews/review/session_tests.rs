use super::*;

use crate::core::db;
use std::fs;
use std::process::Command;

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

fn fixture() -> (tempfile::TempDir, tempfile::TempDir, Repo, Db) {
    let root = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("src/main/java/demo")).unwrap();
    fs::write(
        root.path().join("pom.xml"),
        "<project><modelVersion>4.0.0</modelVersion></project>",
    )
    .unwrap();
    fs::write(
        root.path().join("src/main/java/demo/Demo.java"),
        "package demo;\npublic class Demo { public int value() { return 1; } }\n",
    )
    .unwrap();
    git(root.path(), &["init", "-q"]);
    git(root.path(), &["config", "user.email", "test@example.com"]);
    git(root.path(), &["config", "user.name", "Test"]);
    git(root.path(), &["add", "."]);
    git(root.path(), &["commit", "-qm", "init"]);

    let db = Db::open(&data.path().join("test.sqlite3")).unwrap();
    let repo = {
        let conn = db.write();
        db::upsert_repo(&conn, root.path().to_str().unwrap(), "review-fixture").unwrap()
    };
    (root, data, repo, db)
}

#[test]
fn records_agent_diff_from_baseline() {
    let (root, _data, repo, db) = fixture();
    let session = ensure_session(&db, &repo, "session-1", 1, "test", None).unwrap();
    let path = root.path().join("src/main/java/demo/Demo.java");
    fs::write(
        &path,
        "package demo;\npublic class Demo { public int value() { return 2; } }\n",
    )
    .unwrap();
    {
        let conn = db.write();
        crate::core::dsh::insert(
            &conn,
            &crate::core::dsh::NewDshEvent {
                repository_id: repo.id,
                session_id: "session-1",
                turn: 1,
                kind: "tool_start",
                tool: "edit",
                path: path.to_str().unwrap(),
                added: 0,
                deleted: 0,
                summary: "edit Demo.java",
            },
        )
        .unwrap();
    }
    refresh_files(&db, &repo, session).unwrap();
    let report = report(&db, repo.id).unwrap();
    assert_eq!(report.summary.files, 1);
    assert_eq!(report.files[0].attribution, "agent");
    assert_eq!(report.files[0].added, 1);
    assert_eq!(report.files[0].deleted, 1);
    let detail = file_detail(&db, repo.id, "src/main/java/demo/Demo.java")
        .unwrap()
        .unwrap();
    assert!(detail.patch.contains("-"));
    assert!(detail.patch.contains("+"));
}

#[test]
fn accepts_linked_worktree_baseline() {
    let (root, data, _repo, _db) = fixture();
    let worktree_parent = tempfile::tempdir().unwrap();
    let worktree = worktree_parent.path().join("linked");
    git(
        root.path(),
        &[
            "worktree",
            "add",
            "-q",
            worktree.to_str().unwrap(),
            "-b",
            "review-linked",
        ],
    );
    let db = Db::open(&data.path().join("worktree.sqlite3")).unwrap();
    let repo = {
        let conn = db.write();
        db::upsert_repo(&conn, worktree.to_str().unwrap(), "linked-worktree").unwrap()
    };
    let report_session = {
        let _session = ensure_session(&db, &repo, "session-wt", 1, "test", None).unwrap();
        report(&db, repo.id).unwrap()
    };
    assert!(report_session.session.is_some());
    assert!(report_session.session.unwrap().baseline_complete);
    assert_eq!(report_session.summary.files, 0);
    let _ = report_session;
}

#[test]
fn refreshes_active_dsh_without_workspace_event() {
    let (root, _data, repo, db) = fixture();
    let session = ensure_session(&db, &repo, "session-active", 1, "DSH", None).unwrap();
    fs::write(
        root.path().join("src/main/java/demo/Demo.java"),
        "package demo;\npublic class Demo { public int value() { return 3; } }\n",
    )
    .unwrap();
    {
        let conn = db.write();
        conn.execute(
            "UPDATE agent_sessions SET updated_at=datetime('now','-5 seconds') WHERE id=?1",
            [session],
        )
        .unwrap();
    }
    assert_eq!(refresh_active(&db, &repo).unwrap(), Some(session));
    let report = report(&db, repo.id).unwrap();
    assert_eq!(report.summary.files, 1);
    assert_eq!(report.files[0].path, "src/main/java/demo/Demo.java");
}

#[test]
fn records_deleted_file_and_external_attribution() {
    let (root, _data, repo, db) = fixture();
    let session = ensure_session(&db, &repo, "session-delete", 1, "test", None).unwrap();
    fs::remove_file(root.path().join("src/main/java/demo/Demo.java")).unwrap();
    refresh_files(&db, &repo, session).unwrap();
    let report = report(&db, repo.id).unwrap();
    assert_eq!(report.summary.files, 1);
    assert_eq!(report.files[0].change_kind, "deleted");
    assert_eq!(report.files[0].attribution, "external");
    assert!(report.files[0].deleted > 0);
    assert!(report.files[0].added == 0);
    let detail = file_detail(&db, repo.id, "src/main/java/demo/Demo.java")
        .unwrap()
        .unwrap();
    assert!(detail.new_text.is_empty());
    assert!(detail.old_text.contains("class Demo"));
}

#[test]
fn flags_incomplete_baseline_and_missing_validation() {
    let session = SessionRow {
        id: 1,
        session_id: "s".to_string(),
        turn: 1,
        agent: "test".to_string(),
        status: "completed".to_string(),
        started_at: "2026-01-01 00:00:00".to_string(),
        ended_at: None,
        base_ref: String::new(),
        baseline_json: String::new(),
        impact_json: String::new(),
        error: String::new(),
    };
    let summary = ReviewSummary {
        files: 1,
        agent_files: 1,
        ..ReviewSummary::default()
    };
    let impact = ReviewImpact::default();
    let baseline = Baseline {
        complete: false,
        reason: "没有 .git".to_string(),
        ..Baseline::default()
    };
    let risks = review_risks(&session, &summary, &impact, &baseline);
    assert!(
        risks
            .iter()
            .any(|risk| risk.title == "基线不完整" && risk.level == "high")
    );
    assert!(risks.iter().any(|risk| risk.title == "本轮没有验证记录"));
}

#[test]
fn normalizes_absolute_event_paths() {
    let root = Path::new("/tmp/repo");
    assert_eq!(
        normalize_path(root, "/tmp/repo/src/Demo.java").as_deref(),
        Some("src/Demo.java")
    );
    assert_eq!(normalize_path(root, "/tmp/repo/src/../Demo.java"), None);
    assert_eq!(normalize_path(root, "/tmp/other/Demo.java"), None);
}

#[test]
fn marks_file_dirty_at_start_as_preexisting() {
    let (root, _data, repo, db) = fixture();
    let path = root.path().join("src/main/java/demo/Demo.java");
    fs::write(
        &path,
        "package demo;\npublic class Demo { public int value() { return 2; } }\n",
    )
    .unwrap();
    let session = ensure_session(&db, &repo, "session-2", 1, "test", None).unwrap();
    fs::write(
        &path,
        "package demo;\npublic class Demo { public int value() { return 3; } }\n",
    )
    .unwrap();
    refresh_files(&db, &repo, session).unwrap();
    let report = report(&db, repo.id).unwrap();
    assert_eq!(report.summary.files, 1);
    assert!(report.files[0].preexisting);
    assert_eq!(report.files[0].attribution, "preexisting");
}

#[test]
fn no_change_has_no_risk_assessment_claim() {
    let session = SessionRow {
        id: 1,
        session_id: "s".to_string(),
        turn: 68,
        agent: "DSH".to_string(),
        status: "completed".to_string(),
        started_at: "2026-01-01 00:00:00".to_string(),
        ended_at: None,
        base_ref: "abc".to_string(),
        baseline_json: String::new(),
        impact_json: String::new(),
        error: String::new(),
    };
    let summary = ReviewSummary::default();
    let impact = ReviewImpact::default();
    let baseline = Baseline {
        complete: true,
        ..Baseline::default()
    };
    let risks = review_risks(&session, &summary, &impact, &baseline);
    assert_eq!(risks.len(), 1);
    assert_eq!(risks[0].title, "没有检测到代码变更");
    assert_eq!(risks[0].level, "info");
    assert!(risks[0].detail.contains("暂不生成影响分析"));
    assert!(risks.iter().all(|risk| risk.title != "未发现明显风险"));
}
