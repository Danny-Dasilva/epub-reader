package dev.gpui.mobile;

import android.app.Activity;
import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.os.Build;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Keeps the app current from the project's GitHub releases. A new version is
 * downloaded whenever there is a connection and installed once the reader is
 * out of sight and silent. Android accepts it only if it carries the same
 * signature as the installed app.
 */
public final class AppUpdate {
    private static final String RELEASES =
            "https://api.github.com/repos/Danny-Dasilva/epub-reader/releases?per_page=10";
    static final int CHECK_JOB = 4101;
    static final int INSTALL_JOB = 4102;
    private static final long CHECK_INTERVAL = 6 * 60 * 60 * 1000L;
    private static final long LAUNCH_INTERVAL = 30 * 60 * 1000L;
    private static final long MAX_BYTES = 1024L * 1024 * 1024;
    private static final ExecutorService WORK = Executors.newSingleThreadExecutor(task -> {
        Thread thread = new Thread(task, "narrator-update");
        thread.setPriority(Thread.MIN_PRIORITY);
        return thread;
    });

    private static volatile String phase = "idle";
    private static volatile int percent;
    private static volatile String message = "";
    private static volatile boolean busy;
    private static volatile boolean stopped;

    private AppUpdate() {}

    // Called by the reader. None of these block.

    /** version, phase, new version, percent, automatic, needs a tap, not permitted, minutes since the last check, message. */
    public static String snapshot(Activity activity) {
        SharedPreferences saved = prefs(activity);
        String ready = readyName(activity);
        long checked = saved.getLong("checked", 0);
        long minutes = checked == 0 ? -1 : Math.max(0, (System.currentTimeMillis() - checked) / 60_000);
        String shown = busy ? phase : ready != null ? "ready" : message.isEmpty() ? "idle" : "failed";
        return String.join("\t", installedName(activity), shown,
                busy ? saved.getString("found", "") : ready == null ? "" : ready,
                Integer.toString(percent), automatic(activity) ? "1" : "0",
                installsWithoutTap(activity) ? "0" : "1", permitted(activity) ? "0" : "1",
                Long.toString(minutes), message);
    }

    public static void checkNow(Activity activity) {
        Context context = activity.getApplicationContext();
        start(context, null);
    }

    public static void installNow(Activity activity) {
        Context context = activity.getApplicationContext();
        WORK.execute(() -> install(context, true));
    }

    /** Opens Android's own switch for this app. */
    public static void askPermission(Activity activity) {
        activity.runOnUiThread(() -> activity.startActivity(new Intent(
                android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                android.net.Uri.fromParts("package", activity.getPackageName(), null))));
    }

    public static void setAutomatic(Activity activity, boolean value) {
        Context context = activity.getApplicationContext();
        prefs(context).edit().putBoolean("automatic", value).apply();
        if (value) appShown(context); else context.getSystemService(JobScheduler.class).cancel(CHECK_JOB);
    }

    // Called by the activity, the job service and the receiver.

    static void appShown(Context context) {
        if (!automatic(context)) return;
        schedule(context);
        if (System.currentTimeMillis() - prefs(context).getLong("checked", 0) >= LAUNCH_INTERVAL) {
            start(context.getApplicationContext(), null);
        }
    }

    /** The grace period lets the reader return from another app to an uninterrupted book. */
    static void appHidden(Context context) {
        if (!mayInstallQuietly(context)) return;
        context.getSystemService(JobScheduler.class).schedule(
                new JobInfo.Builder(INSTALL_JOB, new ComponentName(context, AppUpdateJob.class))
                        .setMinimumLatency(60_000).setOverrideDeadline(15 * 60_000).build());
    }

    /** One check and download at a time. `done` runs when it ends, whatever the outcome. */
    static void start(Context context, Runnable done) {
        synchronized (AppUpdate.class) {
            if (busy) { if (done != null) done.run(); return; }
            busy = true;
            stopped = false;
            phase = "checking";
            percent = 0;
            message = "";
        }
        WORK.execute(() -> {
            try {
                find(context);
                prefs(context).edit().putLong("checked", System.currentTimeMillis()).apply();
            } catch (IOException | JSONException | RuntimeException error) {
                message = explain(error);
                android.util.Log.w("narrator", "update check failed: " + error);
            } finally {
                busy = false;
                if (done != null) done.run();
            }
        });
    }

    /** The system needs the job to end. A partial download continues next time. */
    static void stop() { stopped = true; }

    static void installQuietly(Context context, Runnable done) {
        WORK.execute(() -> {
            try { if (mayInstallQuietly(context) && !inUse()) install(context, false); } finally { done.run(); }
        });
    }

    static void installNeedsTap(Context context) { prefs(context).edit().putBoolean("needs_tap", true).apply(); }

    static void installFailed(Context context, String reason) {
        installNeedsTap(context);
        message = "The update could not be installed" + (reason == null ? "." : ": " + reason);
    }

    /** Returns the version to announce when the reader asked for this update, otherwise null. */
    static String replaced(Context context) {
        boolean announce = prefs(context).getBoolean("by_user", false);
        prefs(context).edit().remove("ready").remove("found").remove("needs_tap").remove("by_user").apply();
        deleteExcept(context, null);
        if (automatic(context)) schedule(context);
        return announce ? installedName(context) : null;
    }

    private static boolean inUse() {
        return GpuiInputActivity.isVisible() || PlaybackState.active;
    }

    private static boolean mayInstallQuietly(Context context) {
        return automatic(context) && installsWithoutTap(context) && readyName(context) != null;
    }

    /** Android 12 and later let an app replace itself without asking, once it may install apps at all. */
    private static boolean installsWithoutTap(Context context) {
        return Build.VERSION.SDK_INT >= 31 && permitted(context) && automatic(context)
                && !prefs(context).getBoolean("needs_tap", false);
    }

    private static boolean permitted(Context context) {
        return context.getPackageManager().canRequestPackageInstalls();
    }

    private static boolean automatic(Context context) {
        // A local build is newer than any release, and only its developer knows.
        return prefs(context).getBoolean("automatic", true) && !installedName(context).endsWith("-dev");
    }

    private static void schedule(Context context) {
        JobScheduler jobs = context.getSystemService(JobScheduler.class);
        if (jobs.getPendingJob(CHECK_JOB) != null) return;
        jobs.schedule(new JobInfo.Builder(CHECK_JOB, new ComponentName(context, AppUpdateJob.class))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setRequiresBatteryNotLow(true)
                .setPeriodic(CHECK_INTERVAL).setPersisted(true).build());
    }

    private static void find(Context context) throws IOException, JSONException {
        JSONObject newest = null;
        String newestName = null;
        JSONArray releases = new JSONArray(text(RELEASES));
        for (int i = 0; i < releases.length(); i++) {
            JSONObject release = releases.getJSONObject(i);
            if (release.optBoolean("draft") || release.optBoolean("prerelease")) continue;
            String name = release.getString("tag_name").replaceFirst("^v", "");
            JSONObject asset = asset(release, "narrator-" + name + ".apk");
            if (asset == null || AppVersion.code(name) <= (newestName == null ? 0 : AppVersion.code(newestName))) continue;
            newest = asset;
            newestName = name;
        }
        if (newest == null || AppVersion.code(newestName) <= installedCode(context)) { deleteExcept(context, null); return; }
        if (newestName.equals(readyName(context))) {
            // Speech was playing when it was last due to be installed.
            if (!inUse()) appHidden(context);
            return;
        }
        prefs(context).edit().putString("found", newestName).apply();
        phase = "downloading";
        download(context, newest, newestName);
        prefs(context).edit().putString("ready", newestName).remove("needs_tap").apply();
        if (!GpuiInputActivity.isVisible()) appHidden(context);
    }

    private static JSONObject asset(JSONObject release, String name) throws JSONException {
        JSONArray assets = release.getJSONArray("assets");
        for (int i = 0; i < assets.length(); i++) {
            if (name.equals(assets.getJSONObject(i).getString("name"))) return assets.getJSONObject(i);
        }
        return null;
    }

    private static void download(Context context, JSONObject asset, String name) throws IOException, JSONException {
        long size = asset.getLong("size");
        if (size <= 0 || size > MAX_BYTES) throw new IOException("unexpected download size");
        File apk = file(context, name);
        File part = new File(apk.getPath() + ".part");
        deleteExcept(context, part);
        if (!apk.getParentFile().isDirectory() && !apk.getParentFile().mkdirs()) throw new IOException("storage is unavailable");
        if (part.length() > size) part.delete();
        // The installer needs room for its own copy as well.
        if (apk.getParentFile().getUsableSpace() < size * 2 - part.length() + 64L * 1024 * 1024) {
            throw new IOException("not enough free storage");
        }
        long have = part.length();
        if (have < size) {
            HttpURLConnection connection = open(asset.getString("browser_download_url"));
            try {
                if (have > 0) connection.setRequestProperty("Range", "bytes=" + have + "-");
                int status = connection.getResponseCode();
                if (status == 200) have = 0;
                else if (status != 206) throw new IOException("the server answered " + status);
                try (InputStream in = connection.getInputStream(); FileOutputStream out = new FileOutputStream(part, status == 206)) {
                    byte[] buffer = new byte[64 * 1024];
                    for (int read; (read = in.read(buffer)) >= 0;) {
                        if (stopped) throw new IOException("paused");
                        have += read;
                        if (have > size) throw new IOException("unexpected download size");
                        out.write(buffer, 0, read);
                        percent = (int) (have * 100 / size);
                    }
                    out.getFD().sync();
                }
            } finally { connection.disconnect(); }
        }
        if (part.length() != size) throw new IOException("the download was cut short");
        String digest = asset.isNull("digest") ? "" : asset.optString("digest");
        PackageInfo info = context.getPackageManager().getPackageArchiveInfo(part.getPath(), 0);
        if ((!digest.isEmpty() && !digest.equals("sha256:" + sha256(part))) || info == null
                || !context.getPackageName().equals(info.packageName) || code(info) != AppVersion.code(name)) {
            part.delete();
            throw new IOException("the download was damaged");
        }
        if (!part.renameTo(apk)) throw new IOException("storage is unavailable");
    }

    private static void install(Context context, boolean byUser) {
        String name = readyName(context);
        if (name == null) return;
        prefs(context).edit().putBoolean("by_user", byUser).commit();
        message = "";
        File apk = file(context, name);
        PackageInstaller installer = context.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(context.getPackageName());
        params.setSize(apk.length());
        if (Build.VERSION.SDK_INT >= 31) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        }
        int id = -1;
        try {
            for (PackageInstaller.SessionInfo old : installer.getMySessions()) installer.abandonSession(old.getSessionId());
            id = installer.createSession(params);
            try (PackageInstaller.Session session = installer.openSession(id)) {
                try (InputStream in = new FileInputStream(apk); OutputStream out = session.openWrite("narrator.apk", 0, apk.length())) {
                    byte[] buffer = new byte[256 * 1024];
                    for (int read; (read = in.read(buffer)) >= 0;) out.write(buffer, 0, read);
                    session.fsync(out);
                }
                // Copying takes a moment, and the reader may have come back.
                if (!byUser && inUse()) { session.abandon(); return; }
                int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
                Intent result = new Intent(context, AppUpdateReceiver.class).setAction(AppUpdateReceiver.INSTALL_RESULT);
                session.commit(PendingIntent.getBroadcast(context, id, result, flags).getIntentSender());
            }
        } catch (IOException | RuntimeException error) {
            android.util.Log.w("narrator", "update install failed", error);
            if (id >= 0) try { installer.abandonSession(id); } catch (RuntimeException ignored) { }
            installFailed(context, explain(error));
        }
    }

    private static String text(String url) throws IOException {
        HttpURLConnection connection = open(url);
        try {
            connection.setRequestProperty("Accept", "application/vnd.github+json");
            int status = connection.getResponseCode();
            if (status != 200) throw new IOException("GitHub answered " + status);
            java.io.ByteArrayOutputStream body = new java.io.ByteArrayOutputStream();
            try (InputStream in = connection.getInputStream()) {
                byte[] buffer = new byte[16 * 1024];
                for (int read; (read = in.read(buffer)) >= 0;) {
                    body.write(buffer, 0, read);
                    if (body.size() > 4 * 1024 * 1024) throw new IOException("unexpected answer from GitHub");
                }
            }
            return new String(body.toByteArray(), StandardCharsets.UTF_8);
        } finally { connection.disconnect(); }
    }

    private static HttpURLConnection open(String url) throws IOException {
        if (!url.startsWith("https://")) throw new IOException("insecure address");
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setConnectTimeout(20_000);
        connection.setReadTimeout(30_000);
        connection.setRequestProperty("User-Agent", "Narrator-Android");
        return connection;
    }

    private static String explain(Exception error) {
        if (error instanceof java.net.UnknownHostException || error instanceof java.net.ConnectException
                || error instanceof java.net.SocketTimeoutException) return "no internet connection";
        String reason = error.getMessage();
        return reason == null ? "unexpected error" : reason.replace('\t', ' ').replace('\n', ' ');
    }

    private static String sha256(File file) throws IOException {
        try (InputStream in = new FileInputStream(file)) {
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            byte[] buffer = new byte[256 * 1024];
            for (int read; (read = in.read(buffer)) >= 0;) digest.update(buffer, 0, read);
            StringBuilder hex = new StringBuilder(64);
            for (byte value : digest.digest()) hex.append(String.format(java.util.Locale.ROOT, "%02x", value));
            return hex.toString();
        } catch (java.security.NoSuchAlgorithmException error) { throw new IOException(error); }
    }

    private static File file(Context context, String name) {
        return new File(new File(context.getFilesDir(), "update"), "narrator-" + name + ".apk");
    }

    private static void deleteExcept(Context context, File keep) {
        File[] files = new File(context.getFilesDir(), "update").listFiles();
        if (files == null) return;
        for (File file : files) if (!file.equals(keep)) file.delete();
    }

    /** The version downloaded and waiting, or null. */
    private static String readyName(Context context) {
        String name = prefs(context).getString("ready", null);
        return name != null && AppVersion.code(name) > installedCode(context) && file(context, name).isFile() ? name : null;
    }

    private static PackageInfo installed(Context context) {
        try { return context.getPackageManager().getPackageInfo(context.getPackageName(), 0); }
        catch (PackageManager.NameNotFoundException error) { throw new IllegalStateException(error); }
    }

    private static String installedName(Context context) { return installed(context).versionName; }

    private static long installedCode(Context context) { return code(installed(context)); }

    private static long code(PackageInfo info) {
        return Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode;
    }

    private static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences("narrator_update", Context.MODE_PRIVATE);
    }
}
