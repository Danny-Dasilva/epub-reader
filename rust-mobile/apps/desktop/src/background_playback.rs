use std::{
    fs,
    path::Path,
    sync::{atomic::{AtomicU64, Ordering}, Mutex},
};

pub fn load(path: &Path) -> bool {
    fs::read(path).ok()
        .and_then(|data| serde_json::from_slice::<bool>(&data).ok())
        .unwrap_or(false)
}

pub fn save(path: &Path, enabled: bool) -> Result<(), String> {
    crate::volume_settings::save_json(path, &serde_json::Value::Bool(enabled))
}

pub fn flush_on_close(path: &Path, enabled: bool, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Background playback settings lock unavailable".to_string())?;
    save(path, enabled)
}
