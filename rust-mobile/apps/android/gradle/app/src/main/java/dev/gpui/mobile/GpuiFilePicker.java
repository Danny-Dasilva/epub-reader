package dev.gpui.mobile;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.provider.DocumentsContract;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.concurrent.CountDownLatch;

/**
 * File picker helper using the Storage Access Framework.
 *
 * <p>All public methods are static and called from Rust via JNI.
 * They block the calling thread until the user completes or cancels the picker.</p>
 */
public final class GpuiFilePicker {
    private static final long MAX_FILE_BYTES = 256L * 1024 * 1024;

    /**
     * Open a single file picker.
     *
     * @param activity The current Activity.
     * @param mimeTypes Pipe-separated MIME types (e.g. "image/jpeg|image/png") or "*\/*" for all.
     * @return The path of a private copy, or null if cancelled.
     * @throws IOException if Android cannot copy the selected file.
     */
    public static String openFile(final Activity activity, final String mimeTypes) throws IOException {
        String uri = pick(activity, mimeTypes);
        return uri == null ? null : copySelectedFile(activity, Uri.parse(uri));
    }

    /** The chosen document's URI, or null if cancelled. */
    static String pick(Activity activity, String mimeTypes) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        applyMimeTypes(intent, mimeTypes);

        ArrayList<String> result = launchPicker(activity, intent);
        return result == null || result.isEmpty() ? null : result.get(0);
    }

    static String copySelectedFile(Activity activity, Uri uri) throws IOException {
        return copySelectedFile(activity, uri, MAX_FILE_BYTES);
    }

    static String copySelectedFile(Activity activity, Uri uri, long limit) throws IOException {
        File destination = null;
        boolean complete = false;
        try {
            // Copy the provider stream into private cache before passing a path to Rust.
            long total = 0;
            try (InputStream input = activity.getContentResolver().openInputStream(uri)) {
                if (input == null) throw new IOException("Document provider returned no stream");
                destination = File.createTempFile("narrator-book-", ".epub", activity.getCacheDir());
                try (FileOutputStream output = new FileOutputStream(destination)) {
                    byte[] buffer = new byte[65536];
                    int read;
                    while ((read = input.read(buffer)) != -1) {
                        total += read;
                        if (total > limit) break;
                        output.write(buffer, 0, read);
                    }
                }
            } catch (IOException | SecurityException error) {
                android.util.Log.w("Narrator", "Could not copy the selected document", error);
                throw new IOException("Android could not read or copy the selected file.", error);
            }
            if (total > limit) throw new IOException("The selected file exceeds the " + limit / (1024 * 1024) + " MiB limit.");
            complete = true;
            return destination.getAbsolutePath();
        } finally {
            if (!complete && destination != null) destination.delete();
            try { activity.getContentResolver().releasePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION); }
            catch (SecurityException ignored) { /* This provider may offer a transient grant. */ }
        }
    }

    /**
     * Open a multi-file picker.
     *
     * @param activity The current Activity.
     * @param mimeTypes Pipe-separated MIME types.
     * @return Array of selected file URIs, or null if cancelled.
     */
    public static String[] openFiles(final Activity activity, final String mimeTypes) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        applyMimeTypes(intent, mimeTypes);

        ArrayList<String> result = launchPicker(activity, intent);
        if (result != null) {
            return result.toArray(new String[0]);
        }
        return null;
    }

    /**
     * Open a save-file dialog (ACTION_CREATE_DOCUMENT).
     *
     * @param activity The current Activity.
     * @param mimeType MIME type for the file to create.
     * @param suggestedName Suggested file name.
     * @return The chosen save URI as a string, or null if cancelled.
     */
    public static String getSavePath(final Activity activity, final String mimeType, final String suggestedName) {
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(mimeType != null ? mimeType : "*/*");
        if (suggestedName != null) {
            intent.putExtra(Intent.EXTRA_TITLE, suggestedName);
        }

        ArrayList<String> result = launchPicker(activity, intent);
        if (result != null && !result.isEmpty()) {
            return result.get(0);
        }
        return null;
    }

    /**
     * Open a directory picker (ACTION_OPEN_DOCUMENT_TREE).
     *
     * @param activity The current Activity.
     * @return The chosen directory URI as a string, or null if cancelled.
     */
    public static String getDirectoryPath(final Activity activity) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);

        ArrayList<String> result = launchPicker(activity, intent);
        if (result != null && !result.isEmpty()) {
            return result.get(0);
        }
        return null;
    }

    // ── Internal ─────────────────────────────────────────────────────────

    private static ArrayList<String> launchPicker(Activity activity, Intent intent) {
        CountDownLatch latch = new CountDownLatch(1);
        GpuiPickerActivity.sLatch = latch;
        GpuiPickerActivity.sResult.set(null);
        GpuiPickerActivity.sPendingIntent = intent;

        Intent proxy = new Intent(activity, GpuiPickerActivity.class);
        proxy.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        activity.startActivity(proxy);

        try {
            latch.await();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return null;
        }

        return GpuiPickerActivity.sResult.get();
    }

    private static void applyMimeTypes(Intent intent, String mimeTypes) {
        if (mimeTypes == null || mimeTypes.isEmpty() || mimeTypes.equals("*/*")) {
            intent.setType("*/*");
            return;
        }

        String[] types = mimeTypes.split("\\|");
        if (types.length == 1) {
            intent.setType(types[0]);
        } else {
            intent.setType("*/*");
            intent.putExtra(Intent.EXTRA_MIME_TYPES, types);
        }
    }

    private GpuiFilePicker() {}
}
