//! Android reader preferences. Values are bounded before use in layout.
use gpui_mobile::android::jni as bridge;
use jni::objects::JValue;
use crate::reader_theme::Theme;

const CLASS: &str = "dev.gpui.mobile.ReaderPreferences";
pub const DEFAULT_TEXT_SIZE: u32 = 20;
const MIN_TEXT_SIZE: u32 = 14;
const MAX_TEXT_SIZE: u32 = 30;

/// Called off the UI thread; None means the platform could not format a safe estimate.
pub fn estimated_finish_time(remaining_seconds: u64) -> Option<String> {
    let remaining = i64::try_from(remaining_seconds).ok()?;
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env.call_static_method(&class, jni::jni_str!("estimatedFinishTime"),
            jni::jni_sig!("(Landroid/app/Activity;J)Ljava/lang/String;"),
            &[JValue::Object(&activity), JValue::Long(remaining)])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        if value.is_null() { return Ok(None); }
        Ok(Some(bridge::get_string(env, &value)))
    }).ok().flatten()
}

const UPDATE_CLASS: &str = "dev.gpui.mobile.AppUpdate";

pub fn app_update() -> Option<crate::app_update::AppUpdate> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, UPDATE_CLASS)?;
        let value = env.call_static_method(&class, jni::jni_str!("snapshot"),
            jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"), &[JValue::Object(&activity)])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        Ok(crate::app_update::parse(&bridge::get_string(env, &value)))
    }).ok().flatten()
}

pub fn check_for_app_update() -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, UPDATE_CLASS)?;
        env.call_static_method(&class, jni::jni_str!("checkNow"),
            jni::jni_sig!("(Landroid/app/Activity;)V"), &[JValue::Object(&activity)])
            .map_err(|error| error.to_string())?;
        Ok(())
    })
}

pub fn install_app_update() -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, UPDATE_CLASS)?;
        env.call_static_method(&class, jni::jni_str!("installNow"),
            jni::jni_sig!("(Landroid/app/Activity;)V"), &[JValue::Object(&activity)])
            .map_err(|error| error.to_string())?;
        Ok(())
    })
}

pub fn allow_app_updates() -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, UPDATE_CLASS)?;
        env.call_static_method(&class, jni::jni_str!("askPermission"),
            jni::jni_sig!("(Landroid/app/Activity;)V"), &[JValue::Object(&activity)])
            .map_err(|error| error.to_string())?;
        Ok(())
    })
}

pub fn set_automatic_app_updates(value: bool) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, UPDATE_CLASS)?;
        env.call_static_method(&class, jni::jni_str!("setAutomatic"),
            jni::jni_sig!("(Landroid/app/Activity;Z)V"), &[JValue::Object(&activity), JValue::Bool(value)])
            .map_err(|error| error.to_string())?;
        Ok(())
    })
}

pub fn generation_speed() -> u32 {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("generationSpeed"),
            jni::jni_sig!("(Landroid/app/Activity;)I"), &[JValue::Object(&activity)])
            .and_then(|value| value.i()).map_err(|e| e.to_string())
    }).ok().and_then(|value| u32::try_from(value).ok())
        .filter(|value| crate::generation_speed::valid(*value)).unwrap_or(crate::generation_speed::DEFAULT)
}

pub fn set_generation_speed(value: u32) -> Result<(), String> {
    if !crate::generation_speed::valid(value) { return Err("Unsupported generation speed".into()); }
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let saved = env.call_static_method(&class, jni::jni_str!("setGenerationSpeed"),
            jni::jni_sig!("(Landroid/app/Activity;I)Z"),
            &[JValue::Object(&activity), JValue::Int(value as i32)])
            .and_then(|value| value.z()).map_err(|e| e.to_string())?;
        if saved { Ok(()) } else { Err("Generation speed was rejected".into()) }
    })
}

pub fn background_playback() -> bool {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("backgroundPlayback"),
            jni::jni_sig!("(Landroid/content/Context;)Z"), &[JValue::Object(&activity)])
            .and_then(|value| value.z()).map_err(|e| e.to_string())
    }).unwrap_or(false)
}

pub fn set_background_playback(value: bool) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("setBackgroundPlayback"),
            jni::jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(&activity), JValue::Bool(value)])
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn follow_reading() -> bool {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(
            &class, jni::jni_str!("followReading"), jni::jni_sig!("(Landroid/app/Activity;)Z"),
            &[JValue::Object(&activity)],
        ).and_then(|value| value.z()).map_err(|e| e.to_string())
    }).unwrap_or(true)
}

pub fn set_follow_reading(value: bool) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(
            &class, jni::jni_str!("setFollowReading"), jni::jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(&activity), JValue::Bool(value)],
        ).map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn precise_word_timing() -> bool {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("preciseWordTiming"),
            jni::jni_sig!("(Landroid/app/Activity;)Z"), &[JValue::Object(&activity)])
            .and_then(|value| value.z()).map_err(|e| e.to_string())
    }).unwrap_or(true)
}

pub fn set_precise_word_timing(value: bool) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("setPreciseWordTiming"),
            jni::jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(&activity), JValue::Bool(value)]).map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn follow_position() -> crate::reading_follow::FollowPosition {
    let top = bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("followAtTop"),
            jni::jni_sig!("(Landroid/app/Activity;)Z"), &[JValue::Object(&activity)])
            .and_then(|value| value.z()).map_err(|e| e.to_string())
    }).unwrap_or(false);
    if top { crate::reading_follow::FollowPosition::Top }
    else { crate::reading_follow::FollowPosition::Center }
}

pub fn set_follow_position(position: crate::reading_follow::FollowPosition) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("setFollowAtTop"),
            jni::jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(&activity), JValue::Bool(position == crate::reading_follow::FollowPosition::Top)])
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn set_follow_settings(enabled: bool, position: crate::reading_follow::FollowPosition) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("setFollowSettings"),
            jni::jni_sig!("(Landroid/app/Activity;ZZ)V"),
            &[JValue::Object(&activity), JValue::Bool(enabled),
              JValue::Bool(position == crate::reading_follow::FollowPosition::Top)])
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn text_size() -> u32 {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env.call_static_method(
            &class, jni::jni_str!("textSize"), jni::jni_sig!("(Landroid/app/Activity;)I"),
            &[JValue::Object(&activity)],
        ).and_then(|v| v.i()).map_err(|e| e.to_string())?;
        Ok(u32::try_from(value).ok().filter(|v| (MIN_TEXT_SIZE..=MAX_TEXT_SIZE).contains(v))
            .unwrap_or(DEFAULT_TEXT_SIZE))
    }).unwrap_or(DEFAULT_TEXT_SIZE)
}

pub fn set_text_size(value: u32) -> Result<(), String> {
    if !(MIN_TEXT_SIZE..=MAX_TEXT_SIZE).contains(&value) {
        return Err("Text size outside supported range".into());
    }
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(
            &class, jni::jni_str!("setTextSize"), jni::jni_sig!("(Landroid/app/Activity;I)V"),
            &[JValue::Object(&activity), JValue::Int(value as i32)],
        ).map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn stepped_text_size(value: u32, increase: bool) -> u32 {
    if increase { value.saturating_add(2).min(MAX_TEXT_SIZE) }
    else { value.saturating_sub(2).max(MIN_TEXT_SIZE) }
}

pub fn theme() -> Theme {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env.call_static_method(
            &class, jni::jni_str!("theme"), jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"),
            &[JValue::Object(&activity)],
        ).and_then(|v| v.l()).map_err(|e| e.to_string())?;
        if value.is_null() { return Ok(Theme::Dark); }
        Ok(Theme::from_name(&bridge::get_string(env, &value)))
    }).unwrap_or(Theme::Dark)
}

pub fn set_theme(theme: Theme) -> Result<(), String> { save_theme(theme.name()) }

pub fn follow_system_theme() -> Result<(), String> { save_theme("system") }

fn save_theme(name: &str) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env.new_string(name).map_err(|e| e.to_string())?;
        env.call_static_method(
            &class, jni::jni_str!("setTheme"), jni::jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Object(&value)],
        ).map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn theme_follows_system() -> bool {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("themeFollowsSystem"),
            jni::jni_sig!("(Landroid/app/Activity;)Z"), &[JValue::Object(&activity)])
            .and_then(|value| value.z()).map_err(|e| e.to_string())
    }).unwrap_or(false)
}

/// Persist a user-selected imported appearance in one SharedPreferences edit.
pub fn set_appearance(theme: Theme, text_size: u32) -> Result<(), String> {
    if !(MIN_TEXT_SIZE..=MAX_TEXT_SIZE).contains(&text_size) {
        return Err("Text size outside supported range".into());
    }
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let name = env.new_string(theme.name()).map_err(|e| e.to_string())?;
        let saved = env.call_static_method(
            &class, jni::jni_str!("setAppearance"),
            jni::jni_sig!("(Landroid/app/Activity;Ljava/lang/String;I)Z"),
            &[JValue::Object(&activity), JValue::Object(&name), JValue::Int(text_size as i32)],
        ).and_then(|value| value.z()).map_err(|e| e.to_string())?;
        if !saved { return Err("Invalid appearance".into()); }
        Ok(())
    })
}
