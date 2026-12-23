package dev.gpui.mobile;

import android.app.Activity;
import android.content.pm.ApplicationInfo;
import android.os.Build;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsAnimation;
import java.util.List;

/** App-level IME occlusion and status bar updates for Android API 30 and later. */
final class ImeViewportProbe {
    private static native void nativeImeHeight(float logicalPixels);
    private static native void nativeTopInset(float logicalPixels);
    private static native void nativeSafeInsets(float left, float right, float bottom);
    private static native void nativeSystemDark(boolean dark);

    /** The reader's theme can follow the system, which changes without a restart. */
    static void systemDark(Activity activity) {
        try { nativeSystemDark(ReaderPreferences.systemDark(activity)); }
        catch (UnsatisfiedLinkError ignored) { /* Custom builds may omit the feature. */ }
    }

    static void install(Activity activity) {
        systemDark(activity);
        if (Build.VERSION.SDK_INT < 30) return;
        boolean trace = (activity.getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0
                && activity.getIntent().getBooleanExtra("narrator_test_ime_trace", false);
        Api30.install(activity, trace);
    }

    private static final class Api30 {
        static void install(Activity activity, boolean trace) {
            // The reader draws the whole window, so follow the window's root view.
            // Before Android 15 its content view is already inset, and hears nothing.
            View content = activity.getWindow().getDecorView();
            ImeAnimationGate gate = new ImeAnimationGate();
            ImeInsetDeduplicator samples = new ImeInsetDeduplicator();
            content.setWindowInsetsAnimationCallback(new WindowInsetsAnimation.Callback(
                    WindowInsetsAnimation.Callback.DISPATCH_MODE_CONTINUE_ON_SUBTREE) {
                @Override public void onPrepare(WindowInsetsAnimation animation) {
                    gate.prepare(animation,
                            (animation.getTypeMask() & WindowInsets.Type.ime()) != 0);
                }
                @Override public WindowInsets onProgress(WindowInsets insets,
                        List<WindowInsetsAnimation> runningAnimations) {
                    if (gate.active()) publish("progress", activity, content, insets, samples, trace);
                    return insets;
                }
                @Override public void onEnd(WindowInsetsAnimation animation) {
                    if (gate.end(animation)) {
                        WindowInsets insets = content.getRootWindowInsets();
                        if (insets != null) publish("end", activity, content, insets, samples, trace);
                        else content.requestApplyInsets();
                    }
                }
            });
            content.setOnApplyWindowInsetsListener((view, insets) -> {
                if (!gate.active()) publish("apply", activity, view, insets, samples, trace);
                return view.onApplyWindowInsets(insets);
            });
            content.getViewTreeObserver().addOnWindowFocusChangeListener(hasFocus -> {
                if (hasFocus) content.requestApplyInsets();
            });
            content.requestApplyInsets();
        }

        private static void logInsets(String event, WindowInsets insets) {
            android.util.Log.i("NarratorImeViewport", event + " visible="
                    + insets.isVisible(WindowInsets.Type.ime()) + " bottom="
                    + insets.getInsets(WindowInsets.Type.ime()).bottom);
        }

        private static void publish(String event, Activity activity, View view, WindowInsets insets,
                ImeInsetDeduplicator samples, boolean trace) {
            if (trace) logInsets(event, insets);
            int bottom = insets.isVisible(WindowInsets.Type.ime())
                    ? insets.getInsets(WindowInsets.Type.ime()).bottom : 0;
            int[] position = new int[2];
            view.getLocationOnScreen(position);
            android.graphics.Rect window = activity.getWindowManager().getCurrentWindowMetrics().getBounds();
            int occlusion = ImeOcclusion.overlap(position[1], view.getHeight(), window.bottom, bottom);
            if (trace) android.util.Log.i("NarratorImeViewport", "geometry viewTop=" + position[1]
                    + " viewHeight=" + view.getHeight() + " windowBottom=" + window.bottom
                    + " imeBottom=" + bottom + " overlap=" + occlusion);
            float density = view.getResources().getDisplayMetrics().density;
            float logicalPixels = occlusion / density;
            int top = insets.getInsets(WindowInsets.Type.statusBars()
                    | WindowInsets.Type.displayCutout()).top;
            // Navigation buttons sit at the bottom, or at a side in landscape.
            android.graphics.Insets safe = insets.getInsets(WindowInsets.Type.navigationBars()
                    | WindowInsets.Type.displayCutout());
            try {
                nativeTopInset(Math.max(0, top - (position[1] - window.top)) / density);
                nativeSafeInsets(Math.max(0, safe.left - (position[0] - window.left)) / density,
                        Math.max(0, safe.right - (window.right - position[0] - view.getWidth())) / density,
                        Math.max(0, safe.bottom - (window.bottom - position[1] - view.getHeight())) / density);
                if (!samples.changed(logicalPixels)) return;
                nativeImeHeight(logicalPixels);
            } catch (UnsatisfiedLinkError ignored) {
                // Custom builds may omit the reader IME viewport feature.
            }
        }
    }

    private ImeViewportProbe() {}
}
