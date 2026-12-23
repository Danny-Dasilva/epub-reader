package dev.gpui.mobile;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import java.io.IOException;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/** Files that the reader chooses for a library backup. Called from Rust, off the UI thread. */
public final class LibraryBackup {
    private static final long MAX_BYTES = 64L * 1024 * 1024 * 1024;

    private LibraryBackup() {}

    /** The chosen document's URI, or null if cancelled. */
    public static String choose(Activity activity) {
        return GpuiFilePicker.getSavePath(activity, "application/zip",
                "Narrator backup " + new SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(new Date()) + ".zip");
    }

    /** Providers record the new size only when this is closed, not when a detached copy is. */
    private static ParcelFileDescriptor opened;

    /** A file descriptor that the caller owns. */
    public static synchronized int open(Activity activity, String uri) throws IOException {
        ParcelFileDescriptor file = activity.getContentResolver().openFileDescriptor(Uri.parse(uri), "wt");
        if (file == null) throw new IOException("Document provider returned no file");
        opened = file;
        return ParcelFileDescriptor.dup(file.getFileDescriptor()).detachFd();
    }

    /** An unfinished backup must not stay behind and look like a good one. */
    public static synchronized void finish(Activity activity, String uri, boolean complete) {
        Uri document = Uri.parse(uri);
        if (opened != null) {
            try { opened.close(); }
            catch (IOException error) { android.util.Log.w("Narrator", "Could not close the backup file", error); }
            opened = null;
        }
        if (!complete) {
            try { DocumentsContract.deleteDocument(activity.getContentResolver(), document); }
            catch (IOException | RuntimeException error) { android.util.Log.w("Narrator", "Could not delete the unfinished backup", error); }
        }
        try {
            activity.getContentResolver().releasePersistableUriPermission(document,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        } catch (SecurityException ignored) { /* The provider gave a transient grant. */ }
    }

    /** A private copy of the chosen backup, or null if cancelled. */
    public static String pick(Activity activity) throws IOException {
        String uri = GpuiFilePicker.pick(activity,
                "application/zip|application/json|application/x-zip-compressed|application/octet-stream");
        return uri == null ? null : GpuiFilePicker.copySelectedFile(activity, Uri.parse(uri), MAX_BYTES);
    }

    /** The settings text for a backup. */
    public static String settings(Context context) { return ReaderPreferences.exported(context); }

    public static void restoreSettings(Context context, String settings) { ReaderPreferences.restore(context, settings); }
}
