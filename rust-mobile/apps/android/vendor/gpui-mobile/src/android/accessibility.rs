//! Opt-in Android bridge from GPUI's AccessKit callbacks to a NativeActivity view.
use accesskit_android::{InjectingAdapter, jni::{objects::{JObject, JValue}, JavaVM}};
use gpui::{accesskit, A11yCallbacks};

struct Activation(Box<dyn Fn() -> Option<accesskit::TreeUpdate> + Send>);
impl accesskit::ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> { (self.0)() }
}

struct Actions(Box<dyn Fn(accesskit::ActionRequest) + Send>);
impl accesskit::ActionHandler for Actions {
    fn do_action(&mut self, request: accesskit::ActionRequest) { (self.0)(request) }
}

pub(super) struct Bridge {
    vm: JavaVM,
    adapter: InjectingAdapter,
    deactivate: Box<dyn Fn() + Send>,
}

impl Bridge {
    pub(super) fn new(callbacks: A11yCallbacks) -> Result<Self, String> {
        let vm_ptr = crate::android::jni::java_vm();
        let activity_ptr = crate::android::jni::activity_as_ptr();
        if vm_ptr.is_null() || activity_ptr.is_null() { return Err("Android activity is unavailable".into()); }
        // android-activity owns both pointers; this wrapper does not destroy the VM
        // or delete the activity's global reference.
        let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }.map_err(|e| e.to_string())?;
        let adapter = {
            let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
            let activity = unsafe { JObject::from_raw(activity_ptr.cast()) };
            let content = env.call_method(&activity, "findViewById", "(I)Landroid/view/View;",
                &[JValue::Int(0x01020002)]).and_then(|v| v.l()).map_err(|e| e.to_string())?;
            if content.is_null() { return Err("Android content view is unavailable".into()); }
            let host = env.call_method(&content, "getChildAt", "(I)Landroid/view/View;",
                &[JValue::Int(0)]).and_then(|v| v.l()).map_err(|e| e.to_string())?;
            if host.is_null() { return Err("Android native view is unavailable".into()); }
            InjectingAdapter::new(&mut env, &host, Activation(callbacks.activation), Actions(callbacks.action))
        };
        Ok(Self { vm, adapter, deactivate: callbacks.deactivation })
    }

    pub(super) fn update(&mut self, tree: accesskit::TreeUpdate) {
        // GPUI already emits accessibility bounds in physical pixels.
        // The older adapter requires its update caller to be attached.
        match self.vm.attach_current_thread() {
            Ok(_guard) => self.adapter.update_if_active(|| tree),
            Err(error) => log::warn!("Could not attach Android accessibility update: {error}"),
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) { (self.deactivate)(); }
}
