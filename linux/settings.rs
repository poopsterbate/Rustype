//! Use the same bounded .rtprefs and .rtwords formats as the desktop apps.
use super::input::Input;
use crate::{
    packs::{Active, languages},
    transfer::transfer,
};
use std::{ffi::OsStr, os::unix::fs::DirBuilderExt, path::PathBuf};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const DEFAULT: [i32; 14] = [0, -1, 100, 1, 0, 1, 1, 1, 1, 3, 0, 700, 1, 0];
pub const TRAD: usize = 4;
pub const AUTO: usize = 5;
pub const SUGGEST: usize = 6;
pub const EMOJI: usize = 7;
pub const NOTIFY: usize = 8;
pub const IDLE: usize = 9;
pub const DELAY: usize = 10;
pub const PAUSE: usize = 11;
pub const TRANSLATE: usize = 12;
pub const PACK: usize = DEFAULT.len();

fn path() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            home.is_absolute().then(|| home.join(".config"))
        })
        .ok_or("No absolute config directory")?;
    Ok(base.join("rustype/settings.rtprefs"))
}
pub struct Settings(pub Vec<i32>);
impl Settings {
    pub fn read() -> Self {
        let mut fields = DEFAULT.to_vec();
        fields.resize(PACK + languages::installed().len(), 0);
        if let Ok(file) = path()
            && file.exists()
            && transfer(&file, 3, &mut fields).is_err()
        {
            eprintln!("Cannot read Rustype settings. Using defaults.");
        }
        Self(fields)
    }
    pub fn save(&mut self) -> Result<()> {
        let file = path()?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(file.parent().unwrap())?;
        transfer(&file, 2, &mut self.0)
    }
    pub fn apply(&self, input: &mut Input) {
        input.engine.pinyin_only = self.0[AUTO] == 0;
        input.engine.hide_completions = self.0[SUGGEST] == 0;
        input.engine.hide_emoji = self.0[EMOJI] == 0;
        input.engine.translate_words = self.0[TRANSLATE] != 0;
        let packs = languages::installed();
        input.engine.packs = Active::read(|key| {
            packs
                .iter()
                .enumerate()
                .any(|(i, p)| p.key() == key && self.0[PACK + i] != 0)
        });
    }
    pub fn chinese(&self) -> bool {
        match self.0[13] {
            0 => ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(|s| std::env::var(s).ok())
                .find(|s| !s.is_empty())
                .is_some_and(|s| s.starts_with("zh")),
            lang => matches!(lang, 2 | 3),
        }
    }
}

pub fn backup(op: &OsStr, file: &OsStr) -> Result<()> {
    let mode = match op.to_str() {
        Some("--export-words") => 0,
        Some("--import-words") => 1,
        Some("--export-settings") => 2,
        Some("--import-settings") => 3,
        _ => return Err("Unknown operation".into()),
    };
    let mut settings = Settings::read();
    let file = std::path::absolute(file)?;
    if mode % 2 == 0 && file.exists() {
        return Err("Choose a new output file".into());
    }
    transfer(&file, mode, &mut settings.0)?;
    if mode == 3 {
        settings.save()?;
    }
    Ok(())
}
