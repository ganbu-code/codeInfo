//! DSH Hook 事件：工具操作、轮次与工作区文件变化。
//! 只保存归一化后的摘要，不保存文件内容或完整命令输出。

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::core::model::DshEvent;

#[derive(Debug, Clone)]
pub struct NewDshEvent<'a> {
    pub repository_id: i64,
    pub session_id: &'a str,
    pub turn: i64,
    pub kind: &'a str,
    pub tool: &'a str,
    pub path: &'a str,
    pub added: i64,
    pub deleted: i64,
    pub summary: &'a str,
}

#[derive(Debug, Clone, Serialize)]
pub struct DshThought {
    pub id: i64,
    pub step: i64,
    pub kind: String,
    pub text: String,
    pub created_at: String,
}

pub fn insert_thought(
    conn: &Connection,
    repository_id: i64,
    session_id: &str,
    turn: i64,
    step: i64,
    text: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO dsh_thoughts(repository_id,session_id,turn,step,kind,text)
         VALUES(?1,?2,?3,?4,'reasoning',?5)",
        params![repository_id, session_id, turn, step, text],
    )?;
    Ok(())
}

pub fn session_thoughts(
    conn: &Connection,
    repository_id: i64,
    session_id: &str,
    turn: i64,
    limit: usize,
) -> Result<Vec<DshThought>> {
    let mut stmt = conn.prepare(
        "SELECT id,step,kind,text,created_at FROM dsh_thoughts
         WHERE repository_id=?1 AND session_id=?2 AND turn=?3
         ORDER BY id LIMIT ?4",
    )?;
    let rows = stmt.query_map(
        params![repository_id, session_id, turn, limit as i64],
        |row| {
            Ok(DshThought {
                id: row.get(0)?,
                step: row.get(1)?,
                kind: row.get(2)?,
                text: row.get(3)?,
                created_at: row.get(4)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn insert_prompt(
    conn: &Connection,
    repository_id: i64,
    session_id: &str,
    turn: i64,
    text: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO turn_prompts(repository_id,session_id,turn,text)
         VALUES(?1,?2,?3,?4)
         ON CONFLICT(repository_id,session_id,turn) DO UPDATE SET
           text=excluded.text,
           created_at=CURRENT_TIMESTAMP",
        params![repository_id, session_id, turn, text],
    )?;
    Ok(())
}

pub fn session_prompt(
    conn: &Connection,
    repository_id: i64,
    session_id: &str,
    turn: i64,
) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT text FROM turn_prompts
             WHERE repository_id=?1 AND session_id=?2 AND turn=?3",
            params![repository_id, session_id, turn],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn insert(conn: &Connection, event: &NewDshEvent<'_>) -> Result<DshEvent> {
    conn.execute(
        "INSERT INTO dsh_events(repository_id,session_id,turn,kind,tool,path,added,deleted,summary)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            event.repository_id,
            event.session_id,
            event.turn,
            event.kind,
            event.tool,
            event.path,
            event.added,
            event.deleted,
            event.summary,
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(conn.query_row(
        "SELECT id,repository_id,session_id,turn,kind,tool,path,added,deleted,summary,created_at
         FROM dsh_events WHERE id=?1",
        [id],
        map_event,
    )?)
}

pub fn recent(conn: &Connection, repository_id: i64, limit: usize) -> Result<Vec<DshEvent>> {
    let mut stmt = conn.prepare(
        "SELECT id,repository_id,session_id,turn,kind,tool,path,added,deleted,summary,created_at
         FROM dsh_events WHERE repository_id=?1 ORDER BY id DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![repository_id, limit as i64], map_event)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn session_events(
    conn: &Connection,
    repository_id: i64,
    session_id: &str,
    turn: i64,
) -> Result<Vec<DshEvent>> {
    let mut stmt = conn.prepare(
        "SELECT id,repository_id,session_id,turn,kind,tool,path,added,deleted,summary,created_at
         FROM dsh_events
         WHERE repository_id=?1 AND session_id=?2 AND turn=?3
         ORDER BY id",
    )?;
    let rows = stmt.query_map(params![repository_id, session_id, turn], map_event)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn last_event_at(conn: &Connection, repository_id: i64) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT created_at FROM dsh_events WHERE repository_id=?1 ORDER BY id DESC LIMIT 1",
            [repository_id],
            |row| row.get(0),
        )
        .optional()?)
}

#[derive(Debug, Clone, Serialize)]
pub struct DshRepoStatus {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub events: i64,
    pub last_event_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DshStatus {
    pub events: i64,
    pub last_event_at: Option<String>,
    pub repositories: Vec<DshRepoStatus>,
}

pub fn status(conn: &Connection) -> Result<DshStatus> {
    let (events, last_event_at) = conn.query_row(
        "SELECT COUNT(*), MAX(created_at) FROM dsh_events",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let mut stmt = conn.prepare(
        "SELECT r.id,r.name,r.path,COUNT(e.id),MAX(e.created_at)
         FROM repositories r
         LEFT JOIN dsh_events e ON e.repository_id=r.id
         GROUP BY r.id ORDER BY r.id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(DshRepoStatus {
            id: row.get(0)?,
            name: row.get(1)?,
            path: row.get(2)?,
            events: row.get(3)?,
            last_event_at: row.get(4)?,
        })
    })?;
    let mut repositories = Vec::new();
    for row in rows {
        repositories.push(row?);
    }
    Ok(DshStatus {
        events,
        last_event_at,
        repositories,
    })
}

fn map_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<DshEvent> {
    Ok(DshEvent {
        id: row.get(0)?,
        repository_id: row.get(1)?,
        session_id: row.get(2)?,
        turn: row.get(3)?,
        kind: row.get(4)?,
        tool: row.get(5)?,
        path: row.get(6)?,
        added: row.get(7)?,
        deleted: row.get(8)?,
        summary: row.get(9)?,
        created_at: row.get(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE dsh_events(
                id INTEGER PRIMARY KEY,
                repository_id INTEGER NOT NULL,
                session_id TEXT NOT NULL DEFAULT '',
                turn INTEGER NOT NULL DEFAULT 0,
                kind TEXT NOT NULL,
                tool TEXT NOT NULL DEFAULT '',
                path TEXT NOT NULL DEFAULT '',
                added INTEGER NOT NULL DEFAULT 0,
                deleted INTEGER NOT NULL DEFAULT 0,
                summary TEXT NOT NULL DEFAULT '',
                created_at TEXT DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE dsh_thoughts(
                id INTEGER PRIMARY KEY,
                repository_id INTEGER NOT NULL,
                session_id TEXT NOT NULL DEFAULT '',
                turn INTEGER NOT NULL DEFAULT 0,
                step INTEGER NOT NULL DEFAULT 0,
                kind TEXT NOT NULL DEFAULT 'reasoning',
                text TEXT NOT NULL,
                created_at TEXT DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE turn_prompts(
                repository_id INTEGER NOT NULL,
                session_id TEXT NOT NULL DEFAULT '',
                turn INTEGER NOT NULL DEFAULT 0,
                text TEXT NOT NULL,
                created_at TEXT DEFAULT CURRENT_TIMESTAMP,
                PRIMARY KEY(repository_id, session_id, turn)
            );",
        )
        .unwrap();
        conn
    }

    #[test]
    fn stores_and_lists_dsh_events_newest_first() {
        let conn = conn();
        let first = insert(
            &conn,
            &NewDshEvent {
                repository_id: 1,
                session_id: "s1",
                turn: 1,
                kind: "tool_start",
                tool: "write",
                path: "src/A.java",
                added: 0,
                deleted: 0,
                summary: "write src/A.java",
            },
        )
        .unwrap();
        let second = insert(
            &conn,
            &NewDshEvent {
                repository_id: 1,
                session_id: "s1",
                turn: 1,
                kind: "workspace_change",
                tool: "",
                path: "src/A.java",
                added: 4,
                deleted: 1,
                summary: "+4 / -1 行",
            },
        )
        .unwrap();
        let events = recent(&conn, 1, 10).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].id, second.id);
        assert_eq!(events[1].id, first.id);
        assert_eq!(events[0].added, 4);
        assert_eq!(events[0].deleted, 1);
    }

    #[test]
    fn stores_original_reasoning_by_turn() {
        let conn = conn();
        insert_thought(&conn, 1, "s1", 7, 3, "first thought").unwrap();
        insert_thought(&conn, 1, "s1", 7, 4, "second thought").unwrap();
        let thoughts = session_thoughts(&conn, 1, "s1", 7, 10).unwrap();
        assert_eq!(thoughts.len(), 2);
        assert_eq!(thoughts[0].step, 3);
        assert_eq!(thoughts[1].text, "second thought");
        assert!(session_thoughts(&conn, 1, "s1", 8, 10).unwrap().is_empty());
    }

    #[test]
    fn reports_last_event_time_and_respects_limit() {
        let conn = conn();
        assert_eq!(last_event_at(&conn, 1).unwrap(), None);
        for index in 0..3 {
            insert(
                &conn,
                &NewDshEvent {
                    repository_id: 1,
                    session_id: "s1",
                    turn: index,
                    kind: "turn_start",
                    tool: "",
                    path: "",
                    added: 0,
                    deleted: 0,
                    summary: "轮次开始",
                },
            )
            .unwrap();
        }
        assert!(last_event_at(&conn, 1).unwrap().is_some());
        assert_eq!(recent(&conn, 1, 2).unwrap().len(), 2);
        assert!(recent(&conn, 2, 10).unwrap().is_empty());
    }
    #[test]
    fn reports_integration_status_per_repository() {
        let conn = conn();
        conn.execute_batch(
            "CREATE TABLE repositories(id INTEGER PRIMARY KEY, name TEXT NOT NULL, path TEXT NOT NULL);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO repositories(id,name,path) VALUES(1,'demo','/tmp/demo')",
            [],
        )
        .unwrap();
        insert(
            &conn,
            &NewDshEvent {
                repository_id: 1,
                session_id: "s1",
                turn: 1,
                kind: "tool_start",
                tool: "bash",
                path: "",
                added: 0,
                deleted: 0,
                summary: "echo hi",
            },
        )
        .unwrap();
        let status = status(&conn).unwrap();
        assert_eq!(status.events, 1);
        assert_eq!(status.repositories.len(), 1);
        assert_eq!(status.repositories[0].name, "demo");
        assert_eq!(status.repositories[0].events, 1);
        assert!(status.repositories[0].last_event_at.is_some());
    }
    #[test]
    fn stores_latest_prompt_per_turn() {
        let conn = conn();
        insert_prompt(&conn, 1, "s1", 2, "第一次目标").unwrap();
        insert_prompt(&conn, 1, "s1", 2, "更新后的目标").unwrap();
        assert_eq!(
            session_prompt(&conn, 1, "s1", 2).unwrap().as_deref(),
            Some("更新后的目标")
        );
        assert!(session_prompt(&conn, 1, "s1", 3).unwrap().is_none());
    }
}
