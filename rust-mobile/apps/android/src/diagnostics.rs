//! Errors kept on the device, for the reader to share from About.
use gpui_mobile::android::jni as bridge;
use jni::objects::JValue;

const CLASS: &str = "dev.gpui.mobile.Diagnostics";

/// Record panics in addition to what the current hook does.
pub fn record_panics() {
    let next = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        next(info);
        let payload = info.payload();
        let message = payload.downcast_ref::<&str>().map(|text| text.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = info.location().map(|at| format!("{}:{}", at.file(), at.line())).unwrap_or_default();
        let thread = std::thread::current();
        record(&format!("panic {} at {place}\n{}", thread.name().unwrap_or("unnamed"), without_quoted_text(&message)));
    }));
}

/// Panic messages can quote what they failed on, which may be text from a book.
fn without_quoted_text(message: &str) -> String {
    let quote = |c| matches!(c, '`' | '"' | '\'');
    let mut kept = String::new();
    for (index, part) in message.splitn(20, quote).enumerate() {
        // Type and method names are short, single words.
        if index > 0 && (part.len() > 40 || part.contains(' ') && index % 2 == 1) { kept.push('…'); break; }
        if index > 0 { kept.push(' '); }
        kept.push_str(part);
    }
    kept.chars().take(300).collect()
}

fn record(problem: &str) {
    let _ = bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let problem = env.new_string(problem).map_err(|error| error.to_string())?;
        env.call_static_method(&class, jni::jni_str!("record"), jni::jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Object(&problem)]).map_err(|error| { env.exception_clear(); error.to_string() })?;
        Ok(())
    });
}

pub fn share() -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("share"), jni::jni_sig!("(Landroid/app/Activity;)V"),
            &[JValue::Object(&activity)]).map_err(|error| { env.exception_clear(); error.to_string() })?;
        Ok(())
    })
}
