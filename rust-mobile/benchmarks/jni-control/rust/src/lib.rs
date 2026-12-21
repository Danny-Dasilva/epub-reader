use android_activity::AndroidApp;
use jni::{errors::Error, jni_str, JavaVM};
#[no_mangle]
fn android_main(app: AndroidApp) {
    eprintln!("JNI_CONTROL: ANDROID_MAIN_ENTERED");
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let result = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        let clean = !env.exception_check();
        let thrown = env.throw_new(jni_str!("java/lang/RuntimeException"), jni_str!("control"));
        let pending = env.exception_check();
        env.exception_clear();
        let cleared = !env.exception_check();
        eprintln!("JNI_CONTROL: EXCEPTION_SEMANTICS clean={clean} thrown={} pending={pending} cleared={cleared}", matches!(thrown, Err(Error::JavaException)));
        Ok(())
    });
    eprintln!("JNI_CONTROL: CHECK_RESULT {result:?}");
    loop { std::thread::sleep(std::time::Duration::from_secs(60)); }
}
