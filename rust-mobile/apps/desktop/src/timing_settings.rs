//! The alignment preference is kept separately from the current playback job.
use std::{fs, path::Path, sync::{Mutex, atomic::{AtomicU64, Ordering}}};

pub fn load(path: &Path) -> bool {
    fs::read(path).ok().and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
        .and_then(|value| value.get("precise").and_then(|value| value.as_bool())).unwrap_or(true)
}

pub fn save(path: &Path, enabled: bool) -> Result<(), String> {
    crate::volume_settings::save_json(path, &serde_json::json!({"precise": enabled}))
}

pub fn flush_on_close(path: &Path, enabled: bool, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Timing settings lock unavailable".to_string())?;
    save(path, enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retains_existing_enabled_default_and_persists_choice() {
        let dir = std::env::temp_dir().join(format!("narrator-timing-{}", std::process::id()));
        let path = dir.join("timing.json");
        assert!(load(&path));
        save(&path, false).unwrap();
        assert!(!load(&path));
        save(&path, true).unwrap();
        assert!(load(&path));
        fs::write(&path, b"invalid").unwrap();
        assert!(load(&path));
        fs::remove_dir_all(dir).unwrap();
    }
}
