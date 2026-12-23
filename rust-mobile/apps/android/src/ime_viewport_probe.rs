//! IME occlusion updates from Android's UI thread to the GPUI thread.
use std::sync::{atomic::{AtomicU32, Ordering}, OnceLock};

static HEIGHT: AtomicU32 = AtomicU32::new(0);
static TOP: AtomicU32 = AtomicU32::new(0);
static CHANGED: OnceLock<(async_channel::Sender<()>, async_channel::Receiver<()>)> = OnceLock::new();

fn channel() -> &'static (async_channel::Sender<()>, async_channel::Receiver<()>) {
    CHANGED.get_or_init(|| async_channel::bounded(1))
}

pub fn changes() -> async_channel::Receiver<()> {
    channel().1.clone()
}

pub fn height_bits() -> u32 {
    HEIGHT.load(Ordering::Relaxed)
}

pub fn height() -> f32 {
    f32::from_bits(height_bits())
}

/// Status bar or camera cutout height, or 0 until Android reports it.
pub fn top() -> f32 {
    f32::from_bits(TOP.load(Ordering::Relaxed))
}

#[no_mangle]
pub extern "system" fn Java_dev_gpui_mobile_ImeViewportProbe_nativeTopInset(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    logical_pixels: f32,
) {
    let bits = if logical_pixels.is_finite() { logical_pixels.max(0.0) } else { 0.0 }.to_bits();
    if TOP.swap(bits, Ordering::Relaxed) != bits {
        let _ = channel().0.try_send(());
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_gpui_mobile_ImeViewportProbe_nativeImeHeight(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    logical_pixels: f32,
) {
    let bits = if logical_pixels.is_finite() { logical_pixels.max(0.0) } else { 0.0 }.to_bits();
    if HEIGHT.swap(bits, Ordering::Relaxed) != bits {
        // The latest height is authoritative; one pending wake coalesces bursts.
        let _ = channel().0.try_send(());
    }
}
