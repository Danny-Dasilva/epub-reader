//! Bounded desktop app-volume preferences, independent of the system mixer.
use std::{fs, io::Write, path::Path, sync::{Mutex, atomic::{AtomicU64, Ordering}}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeSettings { pub level: u32, pub last_audible: u32 }
impl Default for VolumeSettings {
    fn default() -> Self { Self { level: 100, last_audible: 100 } }
}
impl VolumeSettings {
    pub fn set(&mut self, level: u32) {
        self.level = level.min(100);
        if self.level > 0 { self.last_audible = self.level; }
    }
    pub fn mute_target(self) -> u32 { if self.level == 0 { self.last_audible } else { 0 } }
}

pub fn load(path: &Path) -> VolumeSettings {
    let Some(value) = fs::read(path).ok().and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok()) else { return VolumeSettings::default(); };
    let level = value.get("volume").and_then(|v| v.as_u64()).filter(|v| *v <= 100);
    let last = value.get("last_audible").and_then(|v| v.as_u64()).filter(|v| (1..=100).contains(v));
    match (level, last) {
        (Some(level), Some(last)) => VolumeSettings { level: level as u32, last_audible: last as u32 },
        _ => VolumeSettings::default(),
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
pub fn save(path: &Path, value: VolumeSettings) -> Result<(), String> {
    save_json(path, &serde_json::json!({ "volume": value.level, "last_audible": value.last_audible }))
}

/// Atomic settings writes share a unique temporary-file sequence.
pub fn save_json(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    let parent = path.parent().ok_or("Invalid settings path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    let temp = parent.join(format!(".desktop-setting-{}-{}.tmp", std::process::id(), TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)));
    let result = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        file.write_all(&data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() { let _ = fs::remove_file(&temp); }
    result.map_err(|e| e.to_string())
}

/// Fence queued saves and persist the latest setting during a normal close.
/// A writer already holding the gate completes before this final write.
pub fn flush_on_close(path: &Path, value: VolumeSettings, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Volume settings lock unavailable".to_string())?;
    save(path, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_mute_and_restores_last_audible_level() {
        let dir = std::env::temp_dir().join(format!("narrator-volume-test-{}-{}", std::process::id(), TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)));
        let path = dir.join("volume.json");
        let mut value = VolumeSettings::default();
        value.set(37); value.set(value.mute_target());
        save(&path, value).unwrap();
        let mut restored = load(&path);
        assert_eq!(restored.level, 0);
        restored.set(restored.mute_target());
        assert_eq!(restored.level, 37);
        save(&path, restored).unwrap();
        assert_eq!(load(&path), restored);
        fs::write(&path, b"{\"volume\":999,\"last_audible\":0}").unwrap();
        assert_eq!(load(&path), VolumeSettings::default());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn close_fences_an_older_save_and_persists_the_latest_setting() {
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("narrator-volume-close-{}-{}", std::process::id(), TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)));
        let path = dir.join("volume.json");
        let order = Arc::new((Mutex::new(()), AtomicU64::new(1)));
        let guard = order.0.lock().unwrap();
        let worker_order = order.clone();
        let worker_path = path.clone();
        let worker = std::thread::spawn(move || {
            let _guard = worker_order.0.lock().unwrap();
            if worker_order.1.load(Ordering::Acquire) == 1 {
                save(&worker_path, VolumeSettings { level: 25, last_audible: 25 }).unwrap();
            }
        });
        let closing_order = order.clone();
        let closing_path = path.clone();
        let closing = std::thread::spawn(move || flush_on_close(&closing_path,
            VolumeSettings { level: 80, last_audible: 80 }, &closing_order).unwrap());
        while order.1.load(Ordering::Acquire) == 1 { std::thread::yield_now(); }
        drop(guard);
        worker.join().unwrap(); closing.join().unwrap();
        assert_eq!(load(&path), VolumeSettings { level: 80, last_audible: 80 });
        fs::remove_dir_all(dir).unwrap();
    }
}
