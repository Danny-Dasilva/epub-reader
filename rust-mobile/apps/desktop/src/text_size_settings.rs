//! Bounded reader text size, matching the mobile reader's controls.
use std::{fs, path::Path, sync::{Mutex, atomic::{AtomicU64, Ordering}}};
pub const DEFAULT: u32 = 20;
pub fn step(value: u32, increase: bool) -> u32 {
    if increase { value.saturating_add(2).min(30) } else { value.saturating_sub(2).max(14) }
}
pub fn load(path: &Path) -> u32 {
    fs::read(path).ok().and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
        .and_then(|value| value.get("size").and_then(|size| size.as_u64()))
        .filter(|value| (14..=30).contains(value)).map(|value| value as u32).unwrap_or(DEFAULT)
}
pub fn save(path: &Path, size: u32) -> Result<(), String> {
    if !(14..=30).contains(&size) { return Err("Invalid text size".into()); }
    crate::volume_settings::save_json(path, &serde_json::json!({"size": size}))
}
pub fn flush_on_close(path: &Path, size: u32, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Text size settings lock unavailable".to_string())?;
    save(path, size)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_steps_and_persistence() {
        assert_eq!(step(14, false), 14); assert_eq!(step(30, true), 30);
        assert_eq!(step(20, true), 22); assert_eq!(step(20, false), 18);
        let dir = std::env::temp_dir().join(format!("narrator-text-size-{}", std::process::id()));
        let path = dir.join("size.json"); save(&path, 24).unwrap(); assert_eq!(load(&path), 24);
        fs::write(&path, b"{\"size\":999}").unwrap(); assert_eq!(load(&path), DEFAULT);
        assert!(save(&path, 13).is_err()); fs::remove_dir_all(dir).unwrap();
    }
}
