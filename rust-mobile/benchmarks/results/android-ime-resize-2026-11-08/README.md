# Android keyboard inset probe

An opt-in debug-only Java probe applied the keyboard inset as padding to the NativeActivity content view on the Android emulator in portrait. With the keyboard open, Android reported an 809 px bottom IME inset; the NativeActivity child view shrank from 1080 × 1920 to 1080 × 1111. GPUI did not reflow, and the playback controls remained covered by the keyboard. See `probe.log` and `keyboard.png`.

The pinned Android GPUI backend calculates safe-area insets from the Android content rectangle, but its resize handler uses native window dimensions to resize the renderer. This experiment did not establish a working Java-only fix. A follow-up should evaluate exposing content-rectangle changes through GPUI's visual viewport and inset APIs and updating layout appropriately; surface-buffer resizing has not been tested.

The probe source is preserved in `../../android-ime-resize-probe/ImeResizeProbe.java`. It was temporarily called after `super.onCreate` and activated only by a debug build with the `narrator_test_ime_resize` intent extra. The hook and helper were removed from the app after the experiment. The original image baseline APK was restored without clearing application data.

This was a single emulator layout experiment, not a performance measurement. Physical devices, keyboard animation, landscape, and accessibility were not tested.
