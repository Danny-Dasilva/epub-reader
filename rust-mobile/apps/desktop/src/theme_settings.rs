//! Persist the desktop reading palette.
use crate::reader_theme::Theme;
use std::{fs, path::Path, sync::{Mutex, atomic::{AtomicU64, Ordering}}};

pub fn load(path: &Path) -> Theme {
    let value = fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
    value.as_ref().and_then(|value| value.get("theme")).and_then(|value| value.as_str())
        .map(Theme::from_name).unwrap_or(Theme::Dark)
}
pub fn save(path: &Path, theme: Theme) -> Result<(), String> {
    crate::volume_settings::save_json(path, &serde_json::json!({"theme": theme.name()}))
}
pub fn flush_on_close(path: &Path, theme: Theme, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Theme settings lock unavailable".to_string())?;
    save(path, theme)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_each_theme_and_falls_back_to_dark_on_bad_data() {
        let dir = std::env::temp_dir().join(format!("narrator-theme-{}", std::process::id()));
        let path = dir.join("theme.json");
        for theme in [Theme::Dark, Theme::Sepia, Theme::Light] { save(&path, theme).unwrap(); assert_eq!(load(&path), theme); }
        fs::write(&path, b"not json").unwrap(); assert_eq!(load(&path), Theme::Dark);
        fs::remove_dir_all(dir).unwrap();
    }
}
