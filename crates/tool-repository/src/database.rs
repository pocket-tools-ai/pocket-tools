use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Upload,
    Download,
    Reshare,
}

impl EventKind {
    fn as_str(self) -> &'static str {
        match self {
            EventKind::Upload => "upload",
            EventKind::Download => "download",
            EventKind::Reshare => "reshare",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredTool {
    pub hash: String,
    pub manifest: serde_json::Value,
    pub size: u64,
    pub uploaded_at: u64,
}

/// How much each event adds to a tool's score, and how fast scores fade.
#[derive(Clone, Copy, Debug)]
pub struct Scoring {
    pub upload: f64,
    pub download: f64,
    pub reshare: f64,
    pub half_life_days: f64,
}

impl Default for Scoring {
    fn default() -> Self {
        Scoring {
            upload: 5.0,
            download: 1.0,
            reshare: 2.0,
            half_life_days: 7.0,
        }
    }
}

/// The tools a node keeps and what happened to them. Scores are worked out
/// from the raw events only when eviction needs them, so the formula can
/// change without migrating anything.
pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::with(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::with(Connection::open_in_memory()?)
    }

    fn with(connection: Connection) -> rusqlite::Result<Self> {
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS tools (
               hash        TEXT PRIMARY KEY,
               manifest    TEXT NOT NULL,
               size        INTEGER NOT NULL,
               uploaded_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS events (
               hash TEXT NOT NULL REFERENCES tools(hash) ON DELETE CASCADE,
               kind TEXT NOT NULL CHECK (kind IN ('upload', 'download', 'reshare')),
               at   INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS events_by_hash ON events(hash, at);",
        )?;
        Ok(Database { connection })
    }

    pub fn insert_tool(&self, tool: &StoredTool) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT OR IGNORE INTO tools (hash, manifest, size, uploaded_at) VALUES (?1, ?2, ?3, ?4)",
            params![tool.hash, tool.manifest.to_string(), tool.size, tool.uploaded_at],
        )?;
        Ok(())
    }

    pub fn record(&self, hash: &str, kind: EventKind, at: u64) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO events (hash, kind, at) SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM tools WHERE hash = ?1)",
            params![hash, kind.as_str(), at],
        )?;
        Ok(())
    }

    pub fn tool(&self, hash: &str) -> rusqlite::Result<Option<StoredTool>> {
        self.connection
            .query_row(
                "SELECT hash, manifest, size, uploaded_at FROM tools WHERE hash = ?1",
                params![hash],
                |row| {
                    let manifest: String = row.get(1)?;
                    Ok(StoredTool {
                        hash: row.get(0)?,
                        manifest: serde_json::from_str(&manifest).unwrap_or_default(),
                        size: row.get(2)?,
                        uploaded_at: row.get(3)?,
                    })
                },
            )
            .optional()
    }

    pub fn downloads(&self, hash: &str) -> rusqlite::Result<u64> {
        self.connection.query_row(
            "SELECT COUNT(*) FROM events WHERE hash = ?1 AND kind = 'download'",
            params![hash],
            |row| row.get(0),
        )
    }

    pub fn total_size(&self) -> rusqlite::Result<u64> {
        self.connection
            .query_row("SELECT COALESCE(SUM(size), 0) FROM tools", [], |row| {
                row.get(0)
            })
    }

    pub fn delete_tool(&self, hash: &str) -> rusqlite::Result<()> {
        self.connection
            .execute("DELETE FROM tools WHERE hash = ?1", params![hash])?;
        Ok(())
    }

    /// Every tool with its size and score at `now`, lowest score first.
    pub fn ranked(&self, scoring: Scoring, now: u64) -> rusqlite::Result<Vec<(String, u64, f64)>> {
        let mut statement = self.connection.prepare(
            "SELECT tools.hash, tools.size, events.kind, events.at
             FROM tools LEFT JOIN events ON events.hash = tools.hash",
        )?;
        let mut scores: std::collections::HashMap<String, (u64, f64)> = Default::default();
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u64>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<u64>>(3)?,
            ))
        })?;
        for row in rows {
            let (hash, size, kind, at) = row?;
            let entry = scores.entry(hash).or_insert((size, 0.0));
            if let (Some(kind), Some(at)) = (kind, at) {
                entry.1 += weight(scoring, &kind) * decay(scoring, now.saturating_sub(at));
            }
        }
        let mut ranked: Vec<(String, u64, f64)> = scores
            .into_iter()
            .map(|(hash, (size, score))| (hash, size, score))
            .collect();
        ranked.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
        Ok(ranked)
    }
}

fn weight(scoring: Scoring, kind: &str) -> f64 {
    match kind {
        "upload" => scoring.upload,
        "download" => scoring.download,
        _ => scoring.reshare,
    }
}

fn decay(scoring: Scoring, age_seconds: u64) -> f64 {
    let days = age_seconds as f64 / 86_400.0;
    0.5_f64.powf(days / scoring.half_life_days)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(hash: &str, uploaded_at: u64) -> StoredTool {
        StoredTool {
            hash: hash.into(),
            manifest: serde_json::json!({ "name": hash }),
            size: 100,
            uploaded_at,
        }
    }

    #[test]
    fn downloads_and_age_decide_the_ranking() {
        let database = Database::in_memory().unwrap();
        let day = 86_400;
        for (hash, at) in [("old", 0), ("used", 0), ("new", 20 * day)] {
            database.insert_tool(&tool(hash, at)).unwrap();
            database.record(hash, EventKind::Upload, at).unwrap();
        }
        for _ in 0..3 {
            database
                .record("used", EventKind::Download, 19 * day)
                .unwrap();
        }
        let ranked = database.ranked(Scoring::default(), 20 * day).unwrap();
        let order: Vec<&str> = ranked.iter().map(|(hash, _, _)| hash.as_str()).collect();
        assert_eq!(order, ["old", "used", "new"]);
    }

    #[test]
    fn deleting_a_tool_deletes_its_events() {
        let database = Database::in_memory().unwrap();
        database.insert_tool(&tool("a", 0)).unwrap();
        database.record("a", EventKind::Download, 1).unwrap();
        database.delete_tool("a").unwrap();
        database.record("a", EventKind::Download, 2).unwrap();
        assert_eq!(database.ranked(Scoring::default(), 3).unwrap(), vec![]);
        assert_eq!(database.total_size().unwrap(), 0);
    }
}
