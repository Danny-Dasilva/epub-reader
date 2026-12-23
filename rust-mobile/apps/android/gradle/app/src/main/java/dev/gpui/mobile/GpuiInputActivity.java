package dev.gpui.mobile;

import android.app.NativeActivity;
import android.content.pm.PackageManager;
import android.media.AudioManager;
import android.os.Bundle;
import android.os.Build;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.text.TextWatcher;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputConnectionWrapper;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;

/** NativeActivity with a UI-thread InputConnection for multistage IMEs. */
public class GpuiInputActivity extends NativeActivity {
    private InputProxy input;
    private View focusBeforeInput;
    // Activity callbacks run on Android's main thread. A count handles a new
    // activity starting before a previous instance finishes stopping.
    private static int startedActivities;
    private static volatile boolean visible;
    private boolean reportedStarted;
    private boolean timelineInputUnbuffered;
    private static native void nativePreloadForeground(boolean visible);

    static boolean isVisible() { return visible; }

    @Override protected void onStart() {
        super.onStart();
        if (!reportedStarted) {
            reportedStarted = true;
            if (startedActivities++ == 0) {
                visible = true;
                nativePreloadForeground(true);
                NarratorPlaybackService.readerVisibilityChanged(this, true);
                AppUpdate.appShown(this);
            }
        }
    }

    @Override protected void onStop() {
        applyTimelineInput(false);
        if (reportedStarted) {
            reportedStarted = false;
            if (--startedActivities == 0) {
                visible = false;
                nativePreloadForeground(false);
                NarratorPlaybackService.readerVisibilityChanged(this, false);
                AppUpdate.appHidden(this);
            }
        }
        super.onStop();
    }

    /**
     * The native side starts once per process, so a later reader could not open
     * in this one. End the process with the reader; speech stops with it.
     */
    @Override protected void onDestroy() {
        super.onDestroy();
        NarratorPlaybackService.end(this);
        // A change that no activity can handle itself, such as another
        // navigation style. Start again instead of closing under the reader.
        if (isChangingConfigurations() && !isFinishing()) {
            startActivity(new android.content.Intent(this, GpuiInputActivity.class)
                    .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK | android.content.Intent.FLAG_ACTIVITY_CLEAR_TASK));
        }
        android.os.Process.killProcess(android.os.Process.myPid());
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (!focused) applyTimelineInput(false);
    }

    @Override public void onConfigurationChanged(android.content.res.Configuration next) {
        super.onConfigurationChanged(next);
        ImeViewportProbe.systemDark(this);
    }

    /** A short tick for the main transport buttons. Android skips it when touch feedback is off. */
    public void gpuiTick() {
        runOnUiThread(() -> getWindow().getDecorView().performHapticFeedback(android.view.HapticFeedbackConstants.VIRTUAL_KEY));
    }

    public void gpuiSetTimelineInputUnbuffered(boolean active) {
        runOnUiThread(() -> applyTimelineInput(active && reportedStarted && hasWindowFocus()));
    }

    /** Default Back action, once the reader has nothing left to close. Speech keeps playing. */
    public void gpuiLeaveReader() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    private void applyTimelineInput(boolean active) {
        if (Build.VERSION.SDK_INT >= 30 && timelineInputUnbuffered != active) {
            Api30.timelineInput(getWindow().getDecorView(), active);
            timelineInputUnbuffered = active;
        }
    }

    @Override public void onTrimMemory(int level) {
        super.onTrimMemory(level);
        NarratorAudio.requestCacheTrim(level);
    }

    @Override public void onLowMemory() {
        super.onLowMemory();
        NarratorAudio.requestCacheTrim(android.content.ComponentCallbacks2.TRIM_MEMORY_COMPLETE);
    }

    @Override protected void onCreate(Bundle state) {
        Diagnostics.install(this);
        ModelInstaller.removeUnfinished(this);
        // NativeActivity's dlopen alone does not register JNI native methods.
        try {
            String library = getPackageManager().getActivityInfo(getComponentName(),
                    PackageManager.GET_META_DATA).metaData.getString("android.app.lib_name");
            if (library != null) System.loadLibrary(library);
        } catch (PackageManager.NameNotFoundException error) {
            throw new IllegalStateException(error);
        }
        super.onCreate(state);
        setVolumeControlStream(AudioManager.STREAM_MUSIC);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM);
        ImeViewportProbe.install(this);
    }

    public void gpuiShowKeyboard(int keyboardType, long session) {
        runOnUiThread(() -> {
            if (input == null) {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM);
                focusBeforeInput = getCurrentFocus();
                input = new InputProxy();
                input.setAlpha(0f);
                input.setPadding(0, 0, 0, 0);
                addContentView(input, new ViewGroup.LayoutParams(1, 1));
            }
            input.reset(session);
            int type = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE;
            switch (keyboardType) {
                case 1: type = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS; break;
                case 2: type = InputType.TYPE_CLASS_PHONE; break;
                case 3: type = InputType.TYPE_CLASS_NUMBER; break;
                case 4: type = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI; break;
                case 5: type = InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL; break;
            }
            input.setInputType(type);
            input.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI);
            input.setFocusableInTouchMode(true);
            input.showKeyboardPending = true;
            input.requestFocus();
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            imm.restartInput(input);
        });
    }

    public void gpuiHideKeyboard(long session) {
        runOnUiThread(() -> {
            if (input == null) return;
            input.showKeyboardPending = false;
            input.reset(session);
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            imm.hideSoftInputFromWindow(input.getWindowToken(), 0);
            // Detach the editor so the IME releases its served connection and
            // subsequent hardware keys go back to the native reader window.
            if (input.getParent() instanceof ViewGroup) {
                ((ViewGroup) input.getParent()).removeView(input);
            }
            input = null;
            // In reading mode the Android window owns hardware keys even if
            // the last IME remains running after its editor has detached.
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM);
            if (focusBeforeInput != null && focusBeforeInput.requestFocus()) {
                imm.restartInput(focusBeforeInput);
            }
            focusBeforeInput = null;
        });
    }

    /** Reopen a hidden IME without replacing its input session or composition. */
    public void gpuiReopenKeyboardIfHidden() {
        runOnUiThread(() -> {
            if (input == null || !input.hasFocus() || !hasWindowFocus()) return;
            if (Build.VERSION.SDK_INT >= 30 && Api30.imeVisible(input)) return;
            input.showKeyboardPending = true;
            input.showKeyboardAfterConnection();
        });
    }

    private static final class Api30 {
        static void timelineInput(View decor, boolean active) {
            decor.requestUnbufferedDispatch(active ? InputDevice.SOURCE_CLASS_POINTER : 0);
        }

        static boolean imeVisible(EditText view) {
            WindowInsets insets = view.getRootWindowInsets();
            return insets != null && insets.isVisible(WindowInsets.Type.ime());
        }

    }

    public void gpuiResetComposition(long session) {
        runOnUiThread(() -> {
            if (input == null) return;
            input.reset(session);
            ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE)).restartInput(input);
        });
    }

    private final class InputProxy extends EditText {
        private long session;
        private int depth;
        private boolean marked;
        private boolean showKeyboardPending;

        InputProxy() {
            super(GpuiInputActivity.this);
            addTextChangedListener(new TextWatcher() {
                public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
                public void onTextChanged(CharSequence s, int start, int before, int count) {}
                public void afterTextChanged(Editable text) {
                    // Hardware keyboards edit the widget directly, outside its
                    // InputConnection. IME mutations are batched by depth below.
                    if (depth == 0) { depth++; endEdit(); }
                }
            });
        }

        private void showKeyboardAfterConnection() {
            if (!showKeyboardPending) return;
            final long requestedSession = session;
            // Let Android finish serving the InputConnection before asking for the IME.
            post(() -> {
                if (!showKeyboardPending || input != this || requestedSession != session
                        || !isAttachedToWindow() || !hasFocus() || !hasWindowFocus()) return;
                InputMethodManager imm = getSystemService(InputMethodManager.class);
                if (imm.isActive(this) && imm.showSoftInput(this, InputMethodManager.SHOW_IMPLICIT)) {
                    showKeyboardPending = false;
                }
            });
        }

        @Override public void onWindowFocusChanged(boolean focused) {
            super.onWindowFocusChanged(focused);
            if (focused) showKeyboardAfterConnection();
        }

        @Override public boolean onKeyDown(int code, KeyEvent event) {
            if (code == KeyEvent.KEYCODE_DEL && getText().length() == 0 && !marked) {
                nativeIme(session, 3, "", 1, 0);
                return true;
            }
            return super.onKeyDown(code, event);
        }

        void reset(long nextSession) {
            depth++;
            getText().clear();
            marked = false;
            session = nextSession;
            depth = 0;
        }

        private void endEdit() {
            if (--depth != 0) return;
            Editable text = getText();
            boolean composing = BaseInputConnection.getComposingSpanStart(text) >= 0;
            if (composing || marked || text.length() > 0) {
                nativeIme(session, composing ? 0 : 1, text.toString(),
                        Math.max(0, Selection.getSelectionStart(text)),
                        Math.max(0, Selection.getSelectionEnd(text)));
                marked = composing;
                if (!composing) {
                    depth++;
                    text.clear();
                    depth--;
                }
            }
        }

        @Override public boolean onKeyPreIme(int code, KeyEvent event) {
            if (code == KeyEvent.KEYCODE_ESCAPE && event.hasNoModifiers()) {
                if (event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0) {
                    nativeIme(session, 4, "", 0, 0);
                }
                return true;
            }
            if (code == KeyEvent.KEYCODE_TAB && (event.hasNoModifiers()
                    || event.hasModifiers(KeyEvent.META_SHIFT_ON))) {
                if (event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0) {
                    nativeIme(session, 5, "", event.isShiftPressed() ? 1 : 0, 0);
                }
                return true;
            }
            if (code == KeyEvent.KEYCODE_BACK && event.getAction() == KeyEvent.ACTION_UP) {
                nativeIme(session, 4, "", 0, 0);
            }
            return super.onKeyPreIme(code, event);
        }

        @Override public InputConnection onCreateInputConnection(EditorInfo info) {
            InputConnection connection = super.onCreateInputConnection(info);
            if (connection == null) return null;
            showKeyboardAfterConnection();
            final long connectionSession = session;
            return new InputConnectionWrapper(connection, false) {
                @Override public boolean beginBatchEdit() {
                    if (connectionSession != session) return false;
                    depth++;
                    return super.beginBatchEdit();
                }
                @Override public boolean endBatchEdit() {
                    if (connectionSession != session) return false;
                    boolean result = super.endBatchEdit();
                    if (depth > 0) endEdit();
                    return result;
                }
                @Override public boolean setComposingText(CharSequence text, int cursor) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.setComposingText(text, cursor); }
                    finally { endEdit(); }
                }
                @Override public boolean setComposingRegion(int start, int end) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.setComposingRegion(start, end); }
                    finally { endEdit(); }
                }
                @Override public boolean finishComposingText() {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.finishComposingText(); }
                    finally { endEdit(); }
                }
                @Override public boolean commitText(CharSequence text, int cursor) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.commitText(text, cursor); }
                    finally { endEdit(); }
                }
                @Override public boolean setSelection(int start, int end) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.setSelection(start, end); }
                    finally { endEdit(); }
                }
                @Override public boolean deleteSurroundingText(int before, int after) {
                    if (connectionSession != session) return false;
                    if (getText().length() == 0 && !marked) {
                        nativeIme(session, 2, "", before, after);
                        return true;
                    }
                    depth++;
                    try { return super.deleteSurroundingText(before, after); }
                    finally { endEdit(); }
                }
                @Override public boolean deleteSurroundingTextInCodePoints(int before, int after) {
                    if (connectionSession != session) return false;
                    if (getText().length() == 0 && !marked) {
                        nativeIme(session, 3, "", before, after);
                        return true;
                    }
                    depth++;
                    try { return super.deleteSurroundingTextInCodePoints(before, after); }
                    finally { endEdit(); }
                }
                @Override public boolean sendKeyEvent(KeyEvent event) {
                    if (connectionSession != session) return false;
                    if (event.getKeyCode() == KeyEvent.KEYCODE_DEL) {
                        if (event.getAction() == KeyEvent.ACTION_DOWN) deleteSurroundingText(1, 0);
                        return true;
                    }
                    if (event.getKeyCode() == KeyEvent.KEYCODE_ENTER) {
                        if (event.getAction() == KeyEvent.ACTION_DOWN) commitText("\n", 1);
                        return true;
                    }
                    return super.sendKeyEvent(event);
                }
                @Override public boolean performEditorAction(int action) {
                    if (connectionSession != session) return false;
                    if (action == EditorInfo.IME_ACTION_DONE) {
                        finishComposingText();
                        nativeIme(session, 4, "", 0, 0);
                        return true;
                    }
                    return commitText("\n", 1);
                }
            };
        }
    }

    private static native void nativeIme(long session, int kind, String text, int start, int end);
}
