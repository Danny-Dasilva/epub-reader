//! Saving and restoring the library through Android's document picker.
use gpui_mobile::android::jni as bridge;
use jni::objects::JValue;
use reader_library::{BackupReport, Library, RestoreReport, is_backup};
use std::{fs::File, io::{BufReader, BufWriter, Seek}, os::fd::FromRawFd};

const CLASS: &str = "dev.gpui.mobile.LibraryBackup";
/// Web backups are one JSON text and must fit in memory.
const MAX_WEB_BACKUP: u64 = 256 * 1024 * 1024;

/// Clear a Java exception so that later calls on this thread work, and keep its message.
fn failure(env: &mut jni::Env<'_>, error: jni::errors::Error) -> String {
    let cause = env.exception_occurred();
    env.exception_clear();
    cause.and_then(|cause| env.call_method(&cause, jni::jni_str!("getMessage"), jni::jni_sig!("()Ljava/lang/String;"), &[])
        .and_then(|value| value.l()).map(|value| bridge::get_string(env, &value)).map_err(|_| env.exception_clear()).ok())
        .filter(|message| !message.is_empty()).unwrap_or_else(|| error.to_string())
}

/// Blocks until the reader has chosen or cancelled.
fn choose(picker: &'static jni::strings::JNIStr) -> Result<Option<String>, String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let chosen = env.call_static_method(&class, picker,
            jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"), &[JValue::Object(&activity)])
            .and_then(|value| value.l()).map_err(|error| failure(env, error))?;
        Ok(if chosen.is_null() { None } else { Some(bridge::get_string(env, &chosen)) })
    })
}

fn open(uri: &str) -> Result<File, String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let uri = env.new_string(uri).map_err(|error| error.to_string())?;
        let descriptor = env.call_static_method(&class, jni::jni_str!("open"),
            jni::jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)I"), &[JValue::Object(&activity), JValue::Object(&uri)])
            .and_then(|value| value.i()).map_err(|error| failure(env, error))?;
        // Java detached the descriptor, so this is its only owner.
        Ok(unsafe { File::from_raw_fd(descriptor) })
    })
}

fn finish(uri: &str, complete: bool) {
    let result = bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let uri = env.new_string(uri).map_err(|error| error.to_string())?;
        env.call_static_method(&class, jni::jni_str!("finish"),
            jni::jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Z)V"),
            &[JValue::Object(&activity), JValue::Object(&uri), JValue::Bool(complete)]).map_err(|error| failure(env, error))?;
        Ok(())
    });
    if let Err(error) = result { log::warn!("Could not finish the backup file: {error}"); }
}

fn settings() -> Option<String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let text = env.call_static_method(&class, jni::jni_str!("settings"),
            jni::jni_sig!("(Landroid/content/Context;)Ljava/lang/String;"), &[JValue::Object(&activity)])
            .and_then(|value| value.l()).map_err(|error| failure(env, error))?;
        Ok(bridge::get_string(env, &text))
    }).ok()
}

fn restore_settings(text: &str) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let text = env.new_string(text).map_err(|error| error.to_string())?;
        env.call_static_method(&class, jni::jni_str!("restoreSettings"),
            jni::jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Object(&text)]).map_err(|error| failure(env, error))?;
        Ok(())
    })
}

/// None when the reader cancelled.
pub fn save(library: &Library) -> Result<Option<BackupReport>, String> {
    let Some(uri) = choose(jni::jni_str!("choose"))? else { return Ok(None); };
    let result = open(&uri).and_then(|file| library.export_backup(BufWriter::new(file), settings().as_deref()));
    finish(&uri, result.is_ok());
    result.map(Some)
}

pub struct Restored {
    pub report: RestoreReport,
    /// The settings came from the backup too.
    pub settings: bool,
}

/// Restore a Narrator backup or one from the web reader. None when the reader cancelled.
pub fn restore(library: &Library) -> Result<Option<Restored>, String> {
    let Some(path) = choose(jni::jni_str!("pick"))? else { return Ok(None); };
    let result = restore_file(library, &path);
    let _ = std::fs::remove_file(&path);
    result.map(Some)
}

fn restore_file(library: &Library, path: &str) -> Result<Restored, String> {
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    if !is_backup(&file) {
        if file.metadata().map_err(|error| error.to_string())?.len() > MAX_WEB_BACKUP { return Err(reader_epub::problem::BACKUP_TOO_LARGE.into()); }
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let report = library.import_web_backup(&bytes).map_err(|error| format!("{}: {error}", reader_epub::problem::BACKUP_DAMAGED))?;
        return Ok(Restored { report: RestoreReport { added: report.added, already_present: report.already_present, ..Default::default() }, settings: false });
    }
    // A library in use has its own settings. An empty one is a new installation.
    let new_library = library.books()?.is_empty();
    file.rewind().map_err(|error| error.to_string())?;
    let report = library.import_backup(BufReader::new(file))?;
    let settings = new_library && report.settings.as_deref().is_some_and(|text| restore_settings(text)
        .inspect_err(|error| log::warn!("Could not restore settings: {error}")).is_ok());
    Ok(Restored { report, settings })
}
