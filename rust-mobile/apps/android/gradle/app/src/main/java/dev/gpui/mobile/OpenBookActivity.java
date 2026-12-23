package dev.gpui.mobile;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.widget.Toast;

import java.io.IOException;

/**
 * Receives an EPUB opened with or shared to Narrator.
 *
 * <p>The reader is a NativeActivity that must exist only once, and a caller may
 * start this activity inside its own task. It copies the book while it holds
 * the caller's read grant, hands the copy to the reader and brings the reader's
 * own task forward exactly as its launcher icon does. The manifest gives it no
 * task affinity: were it the root of the reader's task, that launch would add a
 * second reader instead of finding the first.</p>
 */
public final class OpenBookActivity extends Activity {
    static { System.loadLibrary("narrator_android"); }
    private static final int SLOW_COPY_MS = 600;
    private static native void nativeOpenBook(String path, String error);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        final Uri book = sharedBook(getIntent());
        final Handler main = new Handler(Looper.getMainLooper());
        final Runnable slow = () -> Toast.makeText(getApplicationContext(), "Opening book…", Toast.LENGTH_SHORT).show();
        main.postDelayed(slow, SLOW_COPY_MS);
        new Thread(() -> {
            String path = null;
            String error = null;
            try {
                if (book == null) throw new IOException("The other app did not share a readable book.");
                path = GpuiFilePicker.copySelectedFile(this, book);
            } catch (IOException | RuntimeException failure) {
                error = failure.getMessage() == null ? "The shared book could not be read." : failure.getMessage();
            }
            nativeOpenBook(path, error);
            main.post(() -> {
                main.removeCallbacks(slow);
                Intent reader = getPackageManager().getLaunchIntentForPackage(getPackageName());
                if (reader != null) startActivity(reader.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP));
                finish();
            });
        }, "narrator-open-book").start();
    }

    /** Only provider streams: a file path could name this app's private data. */
    private static Uri sharedBook(Intent intent) {
        if (intent == null) return null;
        Uri uri = Intent.ACTION_SEND.equals(intent.getAction())
                ? (Uri) intent.getParcelableExtra(Intent.EXTRA_STREAM) : intent.getData();
        return uri != null && ContentResolver.SCHEME_CONTENT.equals(uri.getScheme()) ? uri : null;
    }
}
