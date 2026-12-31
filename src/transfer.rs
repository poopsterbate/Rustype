//! Settings-only interchange. Never copy an open SQLite file, execute SQL
//! from an export or accept registry keys, update sources or system options.
use crate::{dictionary, history::History, spelling};
use rusqlite::{TransactionBehavior, params};
use std::{
    ffi::{CStr, c_char},
    fmt::Write as _,
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    time::Duration,
};

const LIMIT: usize = 16 * 1024 * 1024;
const WORDS: &str = "Rustype words 1";
const PREFS: &str = "Rustype preferences 1";
const FIELDS: [(&str, i32, i32); 14] = [
    ("Theme", 0, 2),
    ("Accent", -1, 0xffffff),
    ("Scale", 80, 180),
    ("Spacing", 0, 2),
    ("Traditional", 0, 1),
    ("AutoEnglish", 0, 1),
    ("Completions", 0, 1),
    ("Emoji", 0, 1),
    ("SwitchPopup", 0, 1),
    ("IdleSeconds", 0, 60),
    ("SuggestionDelayMs", 0, 1000),
    ("HoverMs", 0, 2000),
    ("TranslateOnPause", 0, 1),
    ("Language", 0, 679),
];
fn size() -> usize {
    FIELDS.len() + crate::packs::languages::installed().len()
}
type Settings = [i32];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn settings_out(values: &Settings) -> Result<String> {
    let mut output = format!("{PREFS}\n");
    for ((key, min, max), value) in FIELDS.iter().zip(values) {
        if value < min || value > max {
            return Err("out of range".into());
        }
        writeln!(output, "{key}\t{value}")?;
    }
    for (pack, n) in crate::packs::languages::installed()
        .iter()
        .zip(&values[FIELDS.len()..])
    {
        if !matches!(n, 0 | 1) {
            return Err("bad language switch".into());
        }
        writeln!(output, "{}\t{n}", pack.key())?;
    }
    Ok(output)
}
fn settings_in(text: &str) -> Result<Vec<i32>> {
    let mut lines = text.lines();
    if lines.next() != Some(PREFS) {
        return Err("wrong format".into());
    }
    let mut values = vec![0; size()];
    for (i, (key, min, max)) in FIELDS.iter().enumerate() {
        let (k, value) = lines
            .next()
            .and_then(|s| s.split_once('\t'))
            .ok_or("missing field")?;
        let n = value.parse::<i32>()?;
        if k != *key || n < *min || n > *max {
            return Err("bad field".into());
        }
        values[i] = n;
    }
    for line in lines {
        let (key, raw) = line.split_once('\t').ok_or("missing language switch")?;
        let id = key.strip_prefix("Pack.").ok_or("unknown field")?;
        if id.len() != 2 || !id.bytes().all(|b| b.is_ascii_lowercase()) || !matches!(raw, "0" | "1")
        {
            return Err("unknown field".into());
        }
        if let Some(i) = crate::packs::languages::installed()
            .iter()
            .position(|p| p.key() == key)
        {
            values[FIELDS.len() + i] = i32::from(raw == "1");
        }
    }
    Ok(values)
}

fn valid(code: &str, word: &str, ends: u64) -> bool {
    if !(1..=63).contains(&code.len())
        || !code.bytes().all(|x| x.is_ascii_lowercase())
        || ends & 1 != 0
        || ends >> code.len() != 1
        || ends.count_ones() as usize != word.chars().count()
        || !word
            .chars()
            .all(|x| matches!(x,'㐀'..='鿿'|'𠀀'..='\u{323af}'))
    {
        return false;
    }
    let mut start = 0;
    for end in 1..=code.len() {
        if ends & (1 << end) != 0 {
            let part = &code[start..end];
            if dictionary::starting_with(part).next() != Some(part) {
                return false;
            }
            start = end;
        }
    }
    true
}
fn words_out(h: &History) -> Result<String> {
    let mut out = format!("{WORDS}\n");
    let mut q = h.0.prepare(
        "SELECT code,written,ends,uses,recent,priority FROM choices ORDER BY code,written",
    )?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let code: String = r.get(0)?;
        let word: String = r.get(1)?;
        let ends = r.get::<_, i64>(2)? as u64;
        if !valid(&code, &word, ends) {
            continue;
        }
        let (uses, recent, priority) =
            (r.get::<_, u32>(3)?, r.get::<_, u32>(4)?, r.get::<_, i8>(5)?);
        writeln!(
            out,
            "{code}\t{word}\t{ends}\t{uses}\t{recent}\t{}",
            priority
        )?;
        if out.len() > LIMIT {
            return Err("too large".into());
        }
    }
    Ok(out)
}

// Never discard existing words. The larger count wins on a repeated key.
// Restore priority for a new spelling without displacing a local favorite.
fn words_in(h: &mut History, text: &str) -> Result<()> {
    let mut lines = text.lines();
    if lines.next() != Some(WORDS) {
        return Err("wrong format".into());
    }
    let tx =
        h.0.transaction_with_behavior(TransactionBehavior::Immediate)?;
    {
        let mut put = tx.prepare(
            "INSERT INTO choices VALUES(?1,?2,?3,?4,?5,
                CASE WHEN ?6>0 AND EXISTS (SELECT 1 FROM choices WHERE code=?1 AND priority=?6) THEN 0 ELSE ?6 END)
              ON CONFLICT(code,written) DO UPDATE SET
                uses=max(uses,excluded.uses),recent=max(recent,excluded.recent)",
        )?;
        let mut index = tx.prepare("INSERT OR IGNORE INTO initials VALUES(?1,?2,?3)")?;
        for line in lines {
            let mut it = line.split('\t');
            let mut next = || it.next().ok_or("missing field");
            let code = next()?;
            let word = next()?;
            let ends = next()?.parse::<u64>()?;
            let uses = next()?.parse::<u32>()?;
            let recent = next()?.parse::<u32>()?;
            let priority = next()?.parse::<i8>()?;
            if it.next().is_some()
                || !valid(code, word, ends)
                || !(-1..=2).contains(&priority)
                || uses == 0
                || recent == 0
            {
                return Err("invalid row".into());
            }
            put.execute(params![code, word, ends as i64, uses, recent, priority])?;
            if let Some(key) = spelling::initials(code, ends) {
                index.execute(params![key, code, word])?;
            }
        }
    }
    tx.commit()?;
    h.imported();
    Ok(())
}
fn export(path: &Path, text: String) -> Result<()> {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temp = Path::new(&name);
    let mut opts = File::options();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(temp)?;
    let result = file
        .write_all(text.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = result.and_then(|_| fs::rename(temp, path)) {
        let _ = fs::remove_file(temp);
        return Err(e.into());
    }
    Ok(())
}
pub(crate) fn transfer(path: &Path, mode: u32, settings: &mut Settings) -> Result<()> {
    let is_words = mode < 2;
    let ext = if is_words { "rtwords" } else { "rtprefs" };
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(ext))
    {
        return Err("extension".into());
    }
    let mut text = String::new();
    if mode % 2 == 1 {
        let limit = if is_words { LIMIT } else { 16384 };
        let f = File::open(path)?;
        if !f.metadata()?.is_file() || f.take((limit + 1) as u64).read_to_string(&mut text)? > limit
        {
            return Err("invalid file".into());
        }
    }
    if is_words {
        let mut h = History::local().ok_or("database unavailable")?;
        h.0.busy_timeout(Duration::from_millis(500))?;
        if mode == 0 {
            export(path, words_out(&h)?)?
        } else {
            words_in(&mut h, &text)?
        }
    } else if mode == 2 {
        export(path, settings_out(settings)?)?
    } else if mode == 3 {
        settings.copy_from_slice(&settings_in(&text)?)
    } else {
        return Err("unknown mode".into());
    }
    Ok(())
}

// Native file panels supply a UTF-8 path and a fixed-size list of scalar values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_transfer(
    path: *const c_char,
    mode: u32,
    values: *mut i32,
    count: usize,
) -> i32 {
    if path.is_null() || values.is_null() || count != size() {
        return 0;
    }
    std::panic::catch_unwind(|| {
        let Ok(path) = unsafe { CStr::from_ptr(path) }.to_str() else {
            return 0;
        };
        i32::from(
            transfer(Path::new(path), mode, unsafe {
                std::slice::from_raw_parts_mut(values, count)
            })
            .is_ok(),
        )
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_are_portable_idempotent_and_atomic() {
        let mut h = History::open(Path::new(":memory:")).unwrap();
        let rows = "Rustype words 1\nnihao\t你好\t36\t4\t1\t1\nshi\t是\t8\t3\t1\t0\n";
        words_in(&mut h, rows).unwrap();
        words_in(&mut h, rows).unwrap();
        assert_eq!(words_out(&h).unwrap(), rows);
        assert_eq!(
            h.abbreviated(spelling::initials("nihao", 36).unwrap())
                .unwrap()[0]
                .text,
            "你好"
        );
        for bad in [
            "n\t你\t2\t1\t1\t0",
            "nihao\t你好\t32\t1\t1\t0",
            "ni\tabc\t4\t1\t1\t0",
            "ni\t你\t4\t-1\t1\t0",
            "ni\t你\t4\t1\t1\t9",
        ] {
            assert!(words_in(&mut h, &format!("{WORDS}\nwo\t我\t4\t1\t1\t0\n{bad}")).is_err());
            assert_eq!(words_out(&h).unwrap(), rows);
        }
    }
    #[test]
    fn imports_and_pins_refresh_other_readers() {
        use crate::engine::{Action, Engine, Preference};
        let path =
            std::env::temp_dir().join(format!("rustype-{}-notify.sqlite3", std::process::id()));
        let mut reader = Engine::default();
        reader.history = Some(History::open(&path).unwrap());
        let mut writer = History::open(&path).unwrap();
        let type_shi = |e: &mut Engine| {
            e.reset();
            for c in "shi".chars() {
                e.handle(Action::Letter(c));
            }
            e.view().items[0].clone()
        };
        assert_eq!(type_shi(&mut reader), "是");
        words_in(&mut writer, "Rustype words 1\nshi\t室\t8\t10\t1\t1\n").unwrap();
        assert_eq!(type_shi(&mut reader), "室");
        let trial = crate::dictionary::Choice {
            text: "试".into(),
            prediction: None,
            ends: 8,
        };
        writer.customize("shi", &trial, Preference::Pin).unwrap();
        assert_eq!(type_shi(&mut reader), "试");
        reader.handle(Action::Customize(Preference::Forget));
        assert_ne!(type_shi(&mut reader), "试");
        drop((reader, writer));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn only_portable_fields_are_accepted() {
        let mut values = vec![0; size()];
        values[..14].copy_from_slice(&[2, -1, 110, 1, 0, 1, 1, 0, 1, 3, 0, 700, 1, 4]);
        let text = settings_out(&values).unwrap();
        assert_eq!(settings_in(&text).unwrap(), values);
        for bad in [
            text.replace("Scale\t110", "Scale\t1"),
            text.replace("Emoji", "Source"),
            format!("{text}AutomaticUpdates\t0\n"),
        ] {
            assert!(settings_in(&bad).is_err());
        }
    }
}
