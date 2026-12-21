//! Desktop follow preference, independent of temporary manual-scroll suspension.
use crate::reading_follow::FollowPosition;
use std::{fs, path::Path, sync::{Mutex, atomic::{AtomicU64, Ordering}}};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FollowSettings { pub enabled: bool, pub position: FollowPosition }
impl Default for FollowSettings { fn default() -> Self { Self { enabled: true, position: FollowPosition::Center } } }
pub fn load(path: &Path) -> FollowSettings {
    let Some(value) = fs::read(path).ok().and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok()) else { return FollowSettings::default(); };
    let enabled = value.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    let position = match value.get("position").and_then(|v| v.as_str()) { Some("top") => FollowPosition::Top, _ => FollowPosition::Center };
    FollowSettings { enabled, position }
}
pub fn save(path: &Path, settings: FollowSettings) -> Result<(), String> {
    let position = match settings.position { FollowPosition::Top => "top", FollowPosition::Center => "center" };
    crate::volume_settings::save_json(path, &serde_json::json!({"enabled":settings.enabled,"position":position}))
}
pub fn flush_on_close(path: &Path, settings: FollowSettings, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Follow settings lock unavailable".to_string())?;
    save(path, settings)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stores_preference_without_manual_scroll_state() {
        let dir=std::env::temp_dir().join(format!("narrator-follow-{}",std::process::id())); let path=dir.join("follow.json");
        let settings=FollowSettings{enabled:false,position:FollowPosition::Top}; save(&path,settings).unwrap();assert_eq!(load(&path),settings);
        fs::write(&path,b"invalid").unwrap();assert_eq!(load(&path),FollowSettings::default());fs::remove_dir_all(dir).unwrap();
    }
}
