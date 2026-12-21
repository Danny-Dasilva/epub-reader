//! Explicitly selected, bounded appearance settings from a PWA export.
//! Importing a library never applies these settings by itself.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebTheme { Dark, Light, Sepia }

impl WebTheme {
    pub fn name(self) -> &'static str {
        match self { Self::Dark => "dark", Self::Light => "light", Self::Sepia => "sepia" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebAppearance {
    pub theme: Option<WebTheme>,
    pub text_size: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebScrollPosition { Top, Center }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebVoice { SkyV3 }

/// Only map the voice whose model identity is shared with the PWA. Unknown
/// or legacy voice IDs remain in the backup rather than being guessed.
pub fn voice_from_preferences(preferences: &Value) -> Option<WebVoice> {
    match preferences.get("epub-reader-tts")?.get("state")?.get("currentVoice")?.as_str()? {
        "sky-v3" => Some(WebVoice::SkyV3),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebFollow {
    pub enabled: Option<bool>,
    pub position: Option<WebScrollPosition>,
}

/// Playback settings with direct Android equivalents. Volume is quantized to
/// a whole percent; unsupported speed values remain in the original backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebPlayback {
    pub volume: Option<u32>,
    pub speed: Option<u32>,
    pub background: Option<bool>,
    pub generation_speed: Option<u32>,
    pub word_timing: Option<bool>,
}

pub fn playback_from_preferences(preferences: &Value) -> Option<WebPlayback> {
    let state = preferences.get("epub-reader-playback")?.get("state")?.as_object()?;
    let volume = state.get("volume").and_then(Value::as_f64)
        .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
        .map(|v| (v * 100.0).round() as u32);
    let speed = state.get("audioPlaybackRate").and_then(Value::as_f64)
        .filter(|v| v.is_finite()).and_then(|v| {
            [50, 75, 100, 125, 150, 200].into_iter()
                .find(|rate| (v - *rate as f64 / 100.0).abs() < 0.000001)
        });
    let background = state.get("allowBackgroundPlayback").and_then(Value::as_bool);
    let generation_speed = state.get("speechRate").and_then(Value::as_f64)
        .filter(|v| v.is_finite()).and_then(|v| {
            [90, 100, 105, 110, 125, 150].into_iter()
                .find(|rate| (v - *rate as f64 / 100.0).abs() < 0.000001)
        });
    let word_timing = state.get("enableASR").and_then(Value::as_bool);
    (volume.is_some() || speed.is_some() || background.is_some() || generation_speed.is_some() || word_timing.is_some())
        .then_some(WebPlayback { volume, speed, background, generation_speed, word_timing })
}

/// Preserve unrecognized or absent fields rather than applying defaults.
pub fn follow_from_preferences(preferences: &Value) -> Option<WebFollow> {
    let state = preferences.get("epub-reader-ui")?.get("state")?.as_object()?;
    let enabled = state.get("autoScroll").and_then(Value::as_bool);
    let position = match state.get("scrollPosition").and_then(Value::as_str) {
        Some("top") => Some(WebScrollPosition::Top),
        Some("center") => Some(WebScrollPosition::Center),
        _ => None,
    };
    (enabled.is_some() || position.is_some()).then_some(WebFollow { enabled, position })
}

/// Extract only values understood by the Android reader. Invalid or absent
/// fields are not replaced with defaults: applying a partial backup preserves
/// the user's current setting for each missing field.
pub fn from_preferences(preferences: &Value) -> Option<WebAppearance> {
    let state = preferences.get("epub-reader-ui")?.get("state")?.as_object()?;
    let theme = match state.get("theme").and_then(Value::as_str) {
        Some("dark") => Some(WebTheme::Dark),
        Some("light") => Some(WebTheme::Light),
        Some("sepia") => Some(WebTheme::Sepia),
        _ => None,
    };
    let text_size = state.get("fontSize").and_then(Value::as_u64)
        .filter(|v| (14..=30).contains(v)).map(|v| v as u32);
    (theme.is_some() || text_size.is_some()).then_some(WebAppearance { theme, text_size })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn imports_only_the_matching_web_voice() {
        let prefs = |voice| json!({"epub-reader-tts":{"state":{"currentVoice":voice}}});
        assert_eq!(voice_from_preferences(&prefs(json!("sky-v3"))), Some(WebVoice::SkyV3));
        for voice in [json!("F5"), json!("sky"), json!(null), json!(42)] {
            assert_eq!(voice_from_preferences(&prefs(voice)), None);
        }
        assert_eq!(voice_from_preferences(&json!({})), None);
    }

    #[test]
    fn reads_supported_playback_settings_without_inventing_defaults() {
        let prefs = |state| json!({"epub-reader-playback": {"state": state}});
        assert_eq!(playback_from_preferences(&prefs(json!({"volume":0.35,"audioPlaybackRate":1.25,"allowBackgroundPlayback":false,"speechRate":1.05,"enableASR":true}))),
            Some(WebPlayback { volume: Some(35), speed: Some(125), background: Some(false), generation_speed: Some(105), word_timing: Some(true) }));
        assert_eq!(playback_from_preferences(&prefs(json!({"volume":0,"audioPlaybackRate":1.33,"enableASR":true}))),
            Some(WebPlayback { volume: Some(0), speed: None, background: None, generation_speed: None, word_timing: Some(true) }));
        assert_eq!(playback_from_preferences(&prefs(json!({"volume":1.01,"audioPlaybackRate":0.4,"allowBackgroundPlayback":"true","speechRate":1.03,"enableASR":null}))), None);
        assert_eq!(playback_from_preferences(&json!({})), None);
    }

    #[test]
    fn reads_follow_settings_without_inventing_missing_values() {
        let state = |value| json!({"epub-reader-ui":{"state":value}});
        assert_eq!(follow_from_preferences(&state(json!({"autoScroll":false,"scrollPosition":"top"}))),
            Some(WebFollow { enabled: Some(false), position: Some(WebScrollPosition::Top) }));
        assert_eq!(follow_from_preferences(&state(json!({"scrollPosition":"center"}))),
            Some(WebFollow { enabled: None, position: Some(WebScrollPosition::Center) }));
        assert_eq!(follow_from_preferences(&state(json!({"autoScroll":true,"scrollPosition":"bottom"}))),
            Some(WebFollow { enabled: Some(true), position: None }));
        assert_eq!(follow_from_preferences(&state(json!({"autoScroll":"true","scrollPosition":null}))), None);
        assert_eq!(follow_from_preferences(&json!({})), None);
    }

    #[test]
    fn extracts_current_export_shape_and_preserves_partial_settings() {
        let p = json!({"epub-reader-ui":{"state":{"theme":"sepia","fontSize":20,"autoScroll":true},"version":0}});
        assert_eq!(from_preferences(&p), Some(WebAppearance { theme: Some(WebTheme::Sepia), text_size: Some(20) }));
        let p = json!({"epub-reader-ui":{"state":{"theme":"light"}}});
        assert_eq!(from_preferences(&p), Some(WebAppearance { theme: Some(WebTheme::Light), text_size: None }));
        let p = json!({"epub-reader-ui":{"state":{"fontSize":30}}});
        assert_eq!(from_preferences(&p), Some(WebAppearance { theme: None, text_size: Some(30) }));
    }

    #[test]
    fn valid_backup_survives_reopen_without_applying_or_mutating_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let library = crate::Library::open(dir.path()).unwrap();
        let preferences = json!({"epub-reader-tts":{"state":{"currentVoice":"sky-v3"}},
            "epub-reader-ui":{"state":{"theme":"light","fontSize":24,"autoScroll":false}},
            "epub-reader-playback":{"state":{"volume":0.42,"audioPlaybackRate":1.5,"allowBackgroundPlayback":true}}});
        let backup = json!({"format":"narrator-web-library", "version":1, "books":[], "progress":{}, "preferences":preferences});
        library.import_web_backup(&serde_json::to_vec(&backup).unwrap()).unwrap();
        drop(library);
        let reopened = crate::Library::open(dir.path()).unwrap();
        let stored = reopened.web_preferences().unwrap().unwrap();
        assert_eq!(stored, preferences);
        assert_eq!(voice_from_preferences(&stored), Some(WebVoice::SkyV3));
        assert_eq!(from_preferences(&stored), Some(WebAppearance { theme: Some(WebTheme::Light), text_size: Some(24) }));
        assert_eq!(follow_from_preferences(&stored), Some(WebFollow { enabled: Some(false), position: None }));
        assert_eq!(playback_from_preferences(&stored), Some(WebPlayback { volume: Some(42), speed: Some(150), background: Some(true), generation_speed: None, word_timing: None }));
        assert!(reopened.import_web_backup(br#"{"format":"narrator-web-library","version":2,"books":[]}"#).is_err());
        assert_eq!(reopened.web_preferences().unwrap(), Some(preferences));
    }

    #[test]
    fn ignores_invalid_or_unrecognized_values_without_inventing_defaults() {
        for p in [json!(null), json!({}), json!({"epub-reader-ui": "bad"}),
            json!({"epub-reader-ui":{"state":{"theme":"ocean","fontSize":31}}}),
            json!({"epub-reader-ui":{"state":{"theme":null,"fontSize":13}}}),
            json!({"epub-reader-ui":{"state":{"theme":false,"fontSize":20.5}}}),
            json!({"epub-reader-ui":{"state":{"fontSize":-1}}})] {
            assert_eq!(from_preferences(&p), None, "{p}");
        }
        let p = json!({"epub-reader-ui":{"state":{"theme":"dark","fontSize":"20"}}});
        assert_eq!(from_preferences(&p), Some(WebAppearance { theme: Some(WebTheme::Dark), text_size: None }));
    }
}
