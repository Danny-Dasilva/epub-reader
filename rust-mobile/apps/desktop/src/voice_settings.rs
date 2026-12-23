//! Persist the desktop voice independently of model paths and environment overrides.
use crate::audio::VoiceChoice;
use std::{fs, path::Path, sync::{Mutex, atomic::{AtomicU64, Ordering}}};

pub fn load(path: &Path) -> Option<VoiceChoice> {
    let value: serde_json::Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    VoiceChoice::from_setting(Some(value.get("voice")?.as_str()?)).ok()
}

pub fn initial(
    env: Option<&str>,
    saved: Option<VoiceChoice>,
    default_voice: impl FnOnce() -> VoiceChoice,
) -> Result<VoiceChoice, &'static str> {
    if let Some(value) = env {
        return VoiceChoice::from_setting(Some(value));
    }
    Ok(saved.unwrap_or_else(default_voice))
}

pub fn save(path: &Path, voice: VoiceChoice) -> Result<(), String> {
    crate::volume_settings::save_json(path, &serde_json::json!({ "voice": voice.setting() }))
}

pub fn flush_on_close(path: &Path, voice: VoiceChoice, order: &(Mutex<()>, AtomicU64)) -> Result<(), String> {
    if order.1.fetch_add(1, Ordering::AcqRel) == 0 { return Ok(()); }
    let _guard = order.0.lock().map_err(|_| "Voice settings lock unavailable".to_string())?;
    save(path, voice)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_choice_and_respects_explicit_override() {
        let dir = std::env::temp_dir().join(format!("narrator-voice-{}", std::process::id()));
        let path = dir.join("voice.json");
        save(&path, VoiceChoice::Leokani).unwrap();
        assert_eq!(load(&path), Some(VoiceChoice::Leokani));
        assert_eq!(initial(None, load(&path), || panic!("saved choice takes precedence")), Ok(VoiceChoice::Leokani));
        assert_eq!(initial(Some("phonon"), load(&path), || VoiceChoice::PARADEE), Ok(VoiceChoice::Phonon));
        save(&path, VoiceChoice::PARADEE).unwrap();
        assert_eq!(load(&path), Some(VoiceChoice::PARADEE));
        for voice in VoiceChoice::ALL.into_iter().flat_map(|voice| voice.speakers()) {
            save(&path, voice).unwrap();
            assert_eq!(load(&path), Some(voice));
        }
        assert!(initial(Some("invalid"), load(&path), || VoiceChoice::PARADEE).is_err());
        fs::write(&path, b"{\"voice\":\"unknown\"}").unwrap();
        assert_eq!(load(&path), None);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn fresh_profiles_use_the_provisioned_voice() {
        assert_eq!(initial(None, None, || VoiceChoice::PARADEE), Ok(VoiceChoice::PARADEE));
        assert_eq!(initial(None, None, || VoiceChoice::Sky), Ok(VoiceChoice::Sky));
        assert_eq!(initial(None, None, || VoiceChoice::Phonon), Ok(VoiceChoice::Phonon));
    }
    #[test]
    fn closing_fences_an_older_pending_voice_save() {
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("narrator-voice-close-{}", std::process::id()));
        let path = dir.join("voice.json");
        let order = Arc::new((Mutex::new(()), AtomicU64::new(1)));
        let guard = order.0.lock().unwrap();
        let old_order = order.clone();
        let old_path = path.clone();
        let old = std::thread::spawn(move || {
            let _guard = old_order.0.lock().unwrap();
            if old_order.1.load(Ordering::Acquire) == 1 { save(&old_path, VoiceChoice::Phonon).unwrap(); }
        });
        let close_order = order.clone();
        let close_path = path.clone();
        let closing = std::thread::spawn(move || flush_on_close(&close_path, VoiceChoice::Leokani, &close_order).unwrap());
        while order.1.load(Ordering::Acquire) == 1 { std::thread::yield_now(); }
        drop(guard);
        old.join().unwrap(); closing.join().unwrap();
        assert_eq!(load(&path), Some(VoiceChoice::Leokani));
        fs::remove_dir_all(dir).unwrap();
    }
}
