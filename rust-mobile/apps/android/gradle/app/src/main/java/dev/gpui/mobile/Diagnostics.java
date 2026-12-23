package dev.gpui.mobile;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * What went wrong, for the reader to pass on. Nothing is sent by the app, and
 * the report holds no titles, text or file names of books.
 */
public final class Diagnostics {
    private static final int MAX_LOG = 64 * 1024;
    private static boolean installed;

    private Diagnostics() {}

    static synchronized void install(Context context) {
        if (installed) return;
        installed = true;
        Context app = context.getApplicationContext();
        Thread.UncaughtExceptionHandler next = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            StringWriter trace = new StringWriter();
            error.printStackTrace(new PrintWriter(trace));
            record(app, "java " + thread.getName() + "\n" + trace);
            if (next != null) next.uncaughtException(thread, error);
        });
    }

    /** Also called by the native panic hook. */
    public static void record(Context context, String problem) {
        try {
            File log = log(context);
            boolean fresh = log.length() > MAX_LOG;
            try (FileOutputStream out = new FileOutputStream(log, !fresh)) {
                String entry = time(System.currentTimeMillis()) + " " + version(context) + " "
                        + problem.substring(0, Math.min(problem.length(), 8000)) + "\n\n";
                out.write(entry.getBytes(StandardCharsets.UTF_8));
                out.getFD().sync();
            }
        } catch (IOException | RuntimeException ignored) { /* Reporting must not add a second failure. */ }
    }

    public static void share(Activity activity) {
        new Thread(() -> {
            String report = report(activity);
            activity.runOnUiThread(() -> activity.startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND)
                    .setType("text/plain").putExtra(Intent.EXTRA_SUBJECT, "Narrator diagnostics")
                    .putExtra(Intent.EXTRA_TEXT, report), "Share diagnostics")));
        }, "narrator-diagnostics").start();
    }

    static String report(Context context) {
        StringBuilder text = new StringBuilder("Narrator ").append(version(context))
                .append("\n").append(Build.MANUFACTURER).append(' ').append(Build.MODEL)
                .append(", Android ").append(Build.VERSION.RELEASE).append(" (").append(Build.VERSION.SDK_INT).append(")\n");
        long free = context.getFilesDir().getUsableSpace() / (1024 * 1024);
        text.append("Free storage ").append(free).append(" MB\n\nRecent exits\n");
        if (Build.VERSION.SDK_INT >= 30) {
            for (ApplicationExitInfo exit : context.getSystemService(ActivityManager.class)
                    .getHistoricalProcessExitReasons(context.getPackageName(), 0, 12)) {
                text.append(time(exit.getTimestamp())).append(' ').append(reason(exit.getReason()))
                        .append(" status ").append(exit.getStatus()).append(", ").append(exit.getRss() / 1024).append(" MB");
                if (exit.getDescription() != null) text.append(", ").append(exit.getDescription());
                text.append('\n');
            }
        }
        text.append("\nErrors\n");
        try {
            File log = log(context);
            text.append(log.isFile() ? new String(Files.readAllBytes(log.toPath()), StandardCharsets.UTF_8) : "none recorded");
        } catch (IOException error) { text.append("could not be read"); }
        return text.toString();
    }

    private static String reason(int reason) {
        switch (reason) {
            case ApplicationExitInfo.REASON_CRASH: return "crash";
            case ApplicationExitInfo.REASON_CRASH_NATIVE: return "native crash";
            case ApplicationExitInfo.REASON_ANR: return "not responding";
            case ApplicationExitInfo.REASON_LOW_MEMORY: return "low memory";
            case ApplicationExitInfo.REASON_EXIT_SELF: return "closed";
            case ApplicationExitInfo.REASON_USER_REQUESTED: return "closed by user";
            case ApplicationExitInfo.REASON_SIGNALED: return "ended by signal";
            default: return "reason " + reason;
        }
    }

    private static File log(Context context) { return new File(context.getFilesDir(), "errors.txt"); }

    private static String time(long at) { return new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(new Date(at)); }

    private static String version(Context context) {
        try { return context.getPackageManager().getPackageInfo(context.getPackageName(), 0).versionName; }
        catch (android.content.pm.PackageManager.NameNotFoundException error) { return "unknown"; }
    }
}
