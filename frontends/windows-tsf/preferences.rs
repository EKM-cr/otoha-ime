//! 只读用户主动保存的前端选项，不把运行时状态或打字历史写回配置。
use otoha_rt::{composer::UserPhraseLookup, config::UserPhrase};
use std::{io::Read, path::PathBuf};

#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub scheme: String,
    pub theme: String,
    pub reduced_motion: bool,
    pub scale: u16,
    pub font_size: u8,
    pub width: u16,
    pub page_size: u8,
    pub traditional: bool,
    pub compact: bool,
    pub comma_paging: bool,
    pub typo: bool,
    pub fuzzy: u16,
    pub learn_words: bool,
    pub remember_apps: bool,
    pub no_windows: bool,
    pub no_tools: bool,
    pub ascii_punct: bool,
    pub no_underline: bool,
    pub brace: u8,
    pub phrases: Vec<UserPhrase>,
}
pub fn home() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    (root.is_absolute() && !root.to_string_lossy().starts_with(r"\\"))
        .then(|| root.join("OtohaTSF"))
}
impl Preferences {
    pub fn read() -> Self {
        home().map(|dir| Self::read_from(&dir)).unwrap_or_default()
    }
    pub fn read_from(dir: &std::path::Path) -> Self {
        std::fs::File::open(dir.join("settings.json"))
            .ok()
            .and_then(|file| serde_json::from_reader::<_, Self>(file.take(262145)).ok())
            .unwrap_or_default()
    }
    pub fn size(&self) -> u8 {
        if (3..=9).contains(&self.page_size) {
            self.page_size
        } else {
            5
        }
    }
}
impl UserPhraseLookup for Preferences {
    fn lookup(&self, code: &str, scheme: &str) -> Vec<UserPhrase> {
        let mut found: Vec<_> = self
            .phrases
            .iter()
            .filter(|p| {
                p.enabled
                    && p.code == code
                    && !p.text.is_empty()
                    && p.text.len() <= 512
                    && !p.text.chars().any(char::is_control)
                    && (p.scheme_filter.is_empty()
                        || p.scheme_filter == "all"
                        || p.scheme_filter == scheme)
            })
            .cloned()
            .collect();
        found.sort_by_key(|p| std::cmp::Reverse(p.weight));
        found.truncate(9);
        found
    }
}
