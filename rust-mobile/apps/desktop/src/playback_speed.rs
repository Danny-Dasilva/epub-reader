//! Desktop playback-rate presets, independent of speech generation speed.
use std::{fs, path::Path, sync::{Mutex, atomic::{AtomicU64, Ordering}}};

pub const DEFAULT: u32 = 100;
pub const PRESETS: [u32; 6] = [50, 75, 100, 125, 150, 200];
pub fn valid(value: u32) -> bool { PRESETS.contains(&value) }
pub fn load(path: &Path) -> u32 {
    fs::read(path).ok().and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
        .and_then(|value| value.get("percent").and_then(|value| value.as_u64()))
        .and_then(|value| u32::try_from(value).ok()).filter(|value| valid(*value)).unwrap_or(DEFAULT)
}
pub fn save(path: &Path, percent: u32) -> Result<(), String> {
    if !valid(percent) { return Err("Invalid playback speed".into()); }
    crate::volume_settings::save_json(path, &serde_json::json!({"percent": percent}))
}
pub fn flush_on_close(path: &Path, percent: u32, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Playback speed settings lock unavailable".to_string())?;
    save(path, percent)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_persist_and_invalid_data_falls_back() {
        let dir = std::env::temp_dir().join(format!("narrator-playback-speed-{}", std::process::id()));
        let path = dir.join("speed.json");
        assert_eq!(load(&path), 100);
        save(&path, 125).unwrap();
        assert_eq!(load(&path), 125);
        assert!(save(&path, 123).is_err());
        fs::write(&path, b"{\"percent\":123}").unwrap();
        assert_eq!(load(&path), 100);
        fs::remove_dir_all(dir).unwrap();
    }
}
