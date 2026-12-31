use crate::changes::Signal;
use crate::dictionary::Choice;
use rusqlite::{Connection, Result, TransactionBehavior, params};
use std::{
    path::Path,
    time::{Duration, Instant},
};

struct Revision {
    signal: Option<Signal>,
    check: Instant,
    version: i64,
    empty: bool,
    prefixes: [std::cell::Cell<Option<u32>>; 26],
}
pub struct History(pub(crate) Connection, Revision);

const EXACT: &str = "SELECT written, ends, priority FROM choices WHERE code=?1 AND (ends & ?2)=?2
     ORDER BY priority DESC, uses DESC, recent DESC LIMIT 256";
const PREDICT: &str = "SELECT code,written,ends FROM choices
     WHERE priority>=0 AND code>?1 AND code<?2 AND (ends & ?3)=?3 AND (ends & ?4)=0
     ORDER BY priority DESC, uses DESC, recent DESC LIMIT 32";
const INITIALS: &str = "SELECT s.code,s.written,c.ends FROM initials AS s
    JOIN choices AS c ON c.code=s.code AND c.written=s.written
    WHERE s.shortcut=?1 AND c.priority>=0 ORDER BY c.priority DESC,c.uses DESC,c.recent DESC LIMIT 16";
const INDEX_WORD: &str = "INSERT OR IGNORE INTO initials(shortcut,code,written) VALUES(?1,?2,?3)";

impl History {
    pub fn local() -> Option<Self> {
        #[cfg(target_os = "macos")]
        let dir = std::path::PathBuf::from(std::env::var_os("HOME")?)
            .join("Library/Application Support/Rustype");
        #[cfg(target_os = "linux")]
        let dir = crate::packs::languages::data_dir()?;
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Rustype");
        if !dir.is_absolute() {
            return None;
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)
                .ok()?;
        }
        #[cfg(not(target_os = "linux"))]
        std::fs::create_dir_all(&dir).ok()?;
        Self::open(&dir.join("choices.sqlite3")).ok()
    }
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        // These short prepared queries do not need SQLite's default 48 KB
        // per-connection lookaside allocation. SQLite owns the smaller pool.
        unsafe {
            rusqlite::ffi::sqlite3_db_config(
                db.handle(),
                rusqlite::ffi::SQLITE_DBCONFIG_LOOKASIDE,
                std::ptr::null_mut::<std::ffi::c_void>(),
                512i32,
                8i32,
            );
        }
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
        // Index existing selections once, before the session starts. A busy
        // database must not prevent normal learning or direct Pinyin input.
        if db.prepare(INITIALS).is_err() {
            let _ = Self::index_existing(&mut db);
        }
        Ok(Self(
            db,
            Revision {
                signal: Signal::open(),
                check: Instant::now(),
                version: -1,
                empty: false,
                prefixes: Default::default(),
            },
        ))
    }

    fn index_existing(db: &mut Connection) -> Result<()> {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS initials(
            shortcut INTEGER NOT NULL,code TEXT NOT NULL,written TEXT NOT NULL,
            PRIMARY KEY(shortcut,code,written)) WITHOUT ROWID;",
        )?;
        {
            let mut insert = tx.prepare(INDEX_WORD)?;
            let mut select = tx.prepare(
                "SELECT code,written,ends FROM choices WHERE length(written) BETWEEN 2 AND 6",
            )?;
            let mut rows = select.query([])?;
            while let Some(row) = rows.next()? {
                let code: String = row.get(0)?;
                let ends = row.get::<_, i64>(2)? as u64;
                if let Some(key) = crate::spelling::initials(&code, ends) {
                    insert.execute(params![key, code, row.get::<_, String>(1)?])?;
                }
            }
        }
        tx.commit()
    }
    // Poll SQLite as a backstop for older clients and on every key if
    // the OS signal is unavailable. No timers or background work.
    pub fn revision(&mut self) -> Result<i64> {
        let result = self.check_version();
        if result.is_err() {
            self.1.empty = false;
            self.1.prefixes = Default::default();
        }
        result
    }
    fn check_version(&mut self) -> Result<i64> {
        let state = &mut self.1;
        let now = Instant::now();
        if state.signal.as_mut().and_then(Signal::changed) != Some(false) || now >= state.check {
            state.check = now;
            let version = self
                .0
                .prepare_cached("PRAGMA data_version")?
                .query_row([], |r| r.get::<_, i64>(0))?;
            if version != state.version {
                state.empty =
                    !self
                        .0
                        .query_row("SELECT EXISTS(SELECT 1 FROM choices)", [], |r| {
                            r.get::<_, bool>(0)
                        })?;
                state.prefixes = Default::default();
                state.version = version;
            }
            state.check = now + Duration::from_millis(50);
        }
        Ok(state.version)
    }
    // Cache a negative answer for two-letter prefixes. One-letter
    // entries and large groups conservatively use the full SQL path.
    pub fn relevant(&self, code: &str) -> bool {
        if self.1.empty || code.is_empty() {
            return false;
        }
        let initial = code.as_bytes()[0] - b'a';
        let slot = &self.1.prefixes[initial as usize];
        let present = match slot.get() {
            Some(mask) => mask,
            None => {
                let Ok(mask) = self.prefixes(initial) else {
                    return true;
                };
                slot.set(Some(mask));
                mask
            }
        };
        match code.as_bytes().get(1) {
            Some(b) => present & (1 << (b - b'a')) != 0,
            None => present != 0,
        }
    }
    fn prefixes(&self, initial: u8) -> Result<u32> {
        let mut stmt = self
            .0
            .prepare_cached("SELECT code FROM choices WHERE code>=?1 AND code<?2 LIMIT 17")?;
        let first = b'a' + initial;
        let mut rows = stmt.query(params![
            char::from(first).to_string(),
            char::from(first + 1).to_string()
        ])?;
        let mut bits = 0;
        for _ in 0..17 {
            let Some(row) = rows.next()? else {
                return Ok(bits);
            };
            let bytes = row.get_ref(0)?.as_str()?.as_bytes();
            let Some(b @ b'a'..=b'z') = bytes.get(1) else {
                return Ok(u32::MAX);
            };
            bits |= 1 << (b - b'a');
        }
        Ok(u32::MAX)
    }
    fn include(&self, code: &str) {
        let slot = &self.1.prefixes[(code.as_bytes()[0] - b'a') as usize];
        if let Some(mask) = slot.get() {
            slot.set(Some(
                mask | code.as_bytes().get(1).map_or(u32::MAX, |b| 1 << (b - b'a')),
            ));
        }
    }
    pub fn imported(&mut self) {
        self.1.prefixes = Default::default();
        self.published();
    }
    fn published(&mut self) {
        self.1.empty = false;
        if self.1.signal.as_mut().is_none_or(Signal::publish) {
            self.1.check = Instant::now();
        }
    }
    pub fn snapshot(&self) -> Result<rusqlite::Transaction<'_>> {
        self.0.unchecked_transaction()
    }
    // Every stored prefix sorts at or below code. The nearest such row
    // must share at least as many leading bytes as any actual prefix.
    // Bound the per-prefix probes using one index seek in the same snapshot.
    pub fn prefix_bound(&self, code: &str) -> usize {
        let result = self
            .0
            .prepare_cached("SELECT code FROM choices WHERE code<=?1 ORDER BY code DESC LIMIT 1")
            .and_then(|mut q| {
                q.query_row([code], |row| {
                    let bytes = row.get_ref(0)?.as_str()?.as_bytes();
                    Ok(bytes
                        .iter()
                        .zip(code.as_bytes())
                        .take_while(|(a, b)| a == b)
                        .count())
                })
            });
        match result {
            Ok(bound) => bound,
            Err(rusqlite::Error::QueryReturnedNoRows) => 0,
            Err(_) => code.len(),
        }
    }
    pub fn abbreviated(&self, key: u32) -> Result<Vec<Choice>> {
        let mut stmt = self.0.prepare_cached(INITIALS)?;
        let rows = stmt.query_map([key], |r| {
            Ok(Choice {
                prediction: Some(r.get(0)?),
                text: r.get(1)?,
                ends: r.get::<_, i64>(2)? as u64,
            })
        })?;
        Ok(rows
            .flatten()
            .filter(|c| {
                let code = c.prediction.as_deref().unwrap_or_default();
                c.ends != 0
                    && c.len() == code.len()
                    && c.text.chars().count() == c.ends.count_ones() as usize
                    && c.text
                        .chars()
                        .all(|x| matches!(x,'㐀'..='鿿'|'𠀀'..='\u{323af}'))
                    && crate::spelling::initials(code, c.ends) == Some(key)
            })
            .collect())
    }

    #[cfg(test)]
    pub fn get(&self, code: &str, required: u64) -> Result<Vec<Choice>> {
        self.ranked(code, required)
            .map(|list| list.into_iter().map(|(c, _)| c).collect())
    }
    pub fn ranked(&self, code: &str, required: u64) -> Result<Vec<(Choice, bool)>> {
        let mut q = self.0.prepare_cached(EXACT)?;
        let candidates = q.query_map(params![code, required as i64], |row| {
            Ok((
                Choice {
                    text: row.get(0)?,
                    ends: row.get::<_, i64>(1)? as u64,
                    prediction: None,
                },
                row.get::<_, i64>(2)? < 0,
            ))
        })?;
        Ok(candidates
            .flatten()
            .filter(|(c, _)| {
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

    // Priority 1 remains the temporary boost for a newly composed phrase.
    // Manual pins and demotions survive normal learning and app restarts.
    pub fn customize(
        &mut self,
        code: &str,
        c: &Choice,
        op: crate::engine::Preference,
    ) -> Result<()> {
        use crate::engine::Preference::*;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if op == Forget {
            tx.execute(
                "DELETE FROM initials WHERE code=?1 AND written=?2",
                params![code, c.text],
            )?;
            tx.execute(
                "DELETE FROM choices WHERE code=?1 AND written=?2",
                params![code, c.text],
            )?;
        } else {
            if op == Pin {
                tx.execute(
                    "UPDATE choices SET priority=0 WHERE code=?1 AND priority=2",
                    [code],
                )?;
            }
            tx.execute("INSERT INTO choices VALUES (?1,?2,?3,1,
                (SELECT COALESCE(MAX(recent),0)+1 FROM choices WHERE code=?1),?4)
                ON CONFLICT(code,written) DO UPDATE SET priority=excluded.priority,recent=excluded.recent,ends=excluded.ends",
                params![code,c.text,c.ends as i64,if op==Pin{2}else{-1}])?;
            if let Some(key) = crate::spelling::initials(code, c.ends) {
                tx.execute(INDEX_WORD, params![key, code, c.text])?;
            }
        }
        tx.commit()?;
        self.include(code);
        self.published();
        Ok(())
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
                    ends=excluded.ends,uses=uses+1,recent=excluded.recent,priority=CASE WHEN priority IN (-1,2) THEN priority ELSE excluded.priority END")?;
            let (mut pos, mut ends) = (0, 0u64);
            // Most selections are already a single complete dictionary entry.
            let mut whole = std::borrow::Cow::Borrowed("");
            for part in parts {
                let key = &code[pos..pos + part.len()];
                clear.execute([key])?;
                upsert.execute(params![key, part.text, part.ends as i64, false])?;
                ends |= part.ends << pos;
                pos += part.len();
                if parts.len() == 1 {
                    whole = std::borrow::Cow::Borrowed(part.text.as_str());
                } else {
                    whole.to_mut().push_str(&part.text);
                }
            }
            if parts.len() > 1 {
                clear.execute([code])?;
                upsert.execute(params![code, whole.as_ref(), ends as i64, true])?;
            }
            if let Some(key) = crate::spelling::initials(code, ends)
                && let Ok(mut stmt) = tx.prepare_cached(INDEX_WORD)
            {
                stmt.execute(params![key, code, whole.as_ref()])?;
            }
        }
        tx.commit()?;
        let mut start = 0;
        for part in parts {
            self.include(&code[start..start + part.len()]);
            start += part.len();
        }
        if parts.len() > 1 {
            self.include(code);
        }
        self.published();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backfill_indexes_previous_selections() {
        let mut h = History::open(Path::new(":memory:")).unwrap();
        h.0.execute_batch(
            "DROP TABLE initials;
            INSERT INTO choices VALUES ('chuangjie','创界',576,3,1,1);",
        )
        .unwrap();
        History::index_existing(&mut h.0).unwrap();
        let key = crate::spelling::initials("cj", u64::MAX).unwrap();
        assert_eq!(h.abbreviated(key).unwrap()[0].text, "创界");
        assert_eq!(h.get("chuangjie", 0).unwrap()[0].text, "创界");
    }
}
