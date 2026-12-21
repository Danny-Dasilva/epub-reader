package dev.gpui.mobile;

import android.app.Activity;
import android.content.pm.ApplicationInfo;
import android.os.Build;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;

/** Explicitly enabled debug probe; never changes normal window behavior. */
final class ImeResizeProbe {
    static void installIfRequested(Activity activity) {
        if ((activity.getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) == 0
                || !activity.getIntent().getBooleanExtra("narrator_test_ime_resize", false)
                || Build.VERSION.SDK_INT < 30) return;
        Api30.install(activity);
    }

    // Isolate API 30 symbols from class loading on older Android versions.
    private static final class Api30 {
      static void install(Activity activity) {
        View content = activity.findViewById(android.R.id.content);
        if (content == null) return;
        int left = content.getPaddingLeft(), top = content.getPaddingTop();
        int right = content.getPaddingRight(), bottom = content.getPaddingBottom();
        content.setOnApplyWindowInsetsListener((view, insets) -> {
            int ime = insets.isVisible(WindowInsets.Type.ime())
                    ? insets.getInsets(WindowInsets.Type.ime()).bottom : 0;
            view.setPadding(left, top, right, Math.max(bottom, ime));
            android.util.Log.i("NarratorImeProbe", "ime=" + ime + " content="
                    + view.getWidth() + "x" + view.getHeight());
            view.postOnAnimation(() -> {
                if (view instanceof ViewGroup) {
                    ViewGroup group = (ViewGroup) view;
                    if (group.getChildCount() > 0) {
                        View child = group.getChildAt(0);
                        android.util.Log.i("NarratorImeProbe", "child=" + child.getClass().getName()
                                + " " + child.getWidth() + "x" + child.getHeight());
                    }
                }
            });
            return insets;
        });
        content.requestApplyInsets();
      }
    }

    private ImeResizeProbe() {}
}
