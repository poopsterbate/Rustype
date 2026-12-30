use crate::dictionary::Choice;
use rusqlite::{Connection, Result, TransactionBehavior, params};
use std::{path::Path, time::Duration};

pub struct History(Connection);

const EXACT: &str = "SELECT written, ends FROM choices WHERE code=?1 AND (ends & ?2)=?2
     ORDER BY priority DESC, uses DESC, recent DESC LIMIT 256";
const PREDICT: &str = "SELECT code,written,ends FROM choices
     WHERE code>?1 AND code<?2 AND (ends & ?3)=?3 AND (ends & ?4)=0
     ORDER BY priority DESC, uses DESC, recent DESC LIMIT 32";

impl History {
    pub fn local() -> Option<Self> {
        #[cfg(target_os = "macos")]
        let dir = std::path::PathBuf::from(std::env::var_os("HOME")?)
            .join("Library/Application Support/Rustype");
        #[cfg(not(target_os = "macos"))]
        let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Rustype");
        if !dir.is_absolute() {
            return None;
        }
        std::fs::create_dir_all(&dir).ok()?;
        Self::open(&dir.join("choices.sqlite3")).ok()
    }
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(4))?;
        // WAL keeps another app reading while a choice is recorded. Avoid
        // forcing a synchronous disk flush inside each TSF edit session.
        // Retain the existing journal mode if another process holds it open.
        let mode = db.query_row("PRAGMA journal_mode=WAL", [], |row| row.get::<_, String>(0));
        if mode.as_deref() == Ok("wal") {
            db.execute_batch("PRAGMA synchronous=NORMAL")?;
        }
        db.execute_batch(
            "PRAGMA trusted_schema=OFF;
            CREATE TABLE IF NOT EXISTS choices(
                code TEXT NOT NULL, written TEXT NOT NULL, ends INTEGER NOT NULL,
                uses INTEGER NOT NULL, recent INTEGER NOT NULL, priority INTEGER NOT NULL,
                PRIMARY KEY(code,written)) WITHOUT ROWID;",
        )?;
        // Compile both lookups during preparation. This runs on the update
        // worker when hot-reloading and never fabricates or commits input.
        db.prepare_cached(EXACT)?;
        db.prepare_cached(PREDICT)?;
        Ok(Self(db))
    }

    pub fn get(&self, code: &str, required: u64) -> Result<Vec<Choice>> {
        let mut q = self.0.prepare_cached(EXACT)?;
        let candidates = q.query_map(params![code, required as i64], |row| {
            Ok(Choice {
                text: row.get(0)?,
                ends: row.get::<_, i64>(1)? as u64,
                prediction: None,
            })
        })?;
        Ok(candidates
            .flatten()
            .filter(|c| {
                c.ends != 0
                    && c.len() == code.len()
                    && c.text.chars().count() == c.ends.count_ones() as usize
                    && c.text
                        .chars()
                        .all(|x| matches!(x,'㐀'..='鿿'|'𠀀'..='\u{323af}'))
            })
            .collect())
    }

    // This range uses the primary key. The database stores canonical spellings
    // even when the selection was made after typing only part of the last syllable.
    pub fn predict(&self, prefix: &str, required: u64) -> Result<Vec<Choice>> {
        let mut q = self.0.prepare_cached(PREDICT)?;
        let rows = q.query_map(
            params![
                prefix,
                format!("{prefix}{{"),
                required as i64,
                (1u64 << prefix.len()) as i64
            ],
            |row| {
                Ok(Choice {
                    prediction: Some(row.get(0)?),
                    text: row.get(1)?,
                    ends: row.get::<_, i64>(2)? as u64,
                })
            },
        )?;
        Ok(rows
            .flatten()
            .filter(|c| {
                let Some(key) = c.prediction.as_ref() else {
                    return false;
                };
                c.ends != 0
                    && c.len() == key.len()
                    && key.starts_with(prefix)
                    && key.bytes().all(|ch| ch.is_ascii_lowercase())
                    && (c.ends >> prefix.len()).count_ones() == 1
                    && c.text.chars().count() == c.ends.count_ones() as usize
                    && c.text
                        .chars()
                        .all(|x| matches!(x,'㐀'..='鿿'|'𠀀'..='\u{323af}'))
            })
            .collect())
    }

    // Write only completed selections. A user-built combination leads the
    // next list even if a competing word has a long usage history. Once a
    // choice is made for that spelling, normal count/recency ordering resumes.
    pub fn save(&mut self, code: &str, parts: &[Choice]) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        {
            let mut clear =
                tx.prepare_cached("UPDATE choices SET priority=0 WHERE code=? AND priority=1")?;
            let mut upsert = tx.prepare_cached(
                "INSERT INTO choices VALUES(?1, ?2, ?3, 1,
                    (SELECT COALESCE(MAX(recent),0)+1 FROM choices WHERE code=?1), ?4)
                 ON CONFLICT(code,written) DO UPDATE SET
                    ends=excluded.ends,uses=uses+1,recent=excluded.recent,priority=excluded.priority")?;
            let (mut pos, mut ends, mut whole) = (0, 0u64, String::new());
            for part in parts {
                let key = &code[pos..pos + part.len()];
                clear.execute([key])?;
                upsert.execute(params![key, part.text, part.ends as i64, false])?;
                ends |= part.ends << pos;
                pos += part.len();
                whole.push_str(&part.text);
            }
            if parts.len() > 1 {
                clear.execute([code])?;
                upsert.execute(params![code, whole, ends as i64, true])?;
            }
        }
        tx.commit()
    }
}
