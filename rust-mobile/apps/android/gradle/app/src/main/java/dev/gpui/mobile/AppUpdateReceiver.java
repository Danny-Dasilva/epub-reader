package dev.gpui.mobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Build;

/** Receives the installer's answer, and the news that this version just replaced an older one. */
public final class AppUpdateReceiver extends BroadcastReceiver {
    static final String INSTALL_RESULT = "app.narrator.reader.INSTALL_RESULT";

    @Override public void onReceive(Context context, Intent intent) {
        if (Intent.ACTION_MY_PACKAGE_REPLACED.equals(intent.getAction())) {
            String version = AppUpdate.replaced(context);
            if (version != null) announce(context, version);
            return;
        }
        if (!INSTALL_RESULT.equals(intent.getAction())) return;
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            AppUpdate.installNeedsTap(context);
            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm != null && GpuiInputActivity.isVisible()) {
                context.startActivity(confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            }
        } else if (status == PackageInstaller.STATUS_FAILURE_ABORTED) {
            AppUpdate.installNeedsTap(context);
        } else if (status != PackageInstaller.STATUS_SUCCESS) {
            AppUpdate.installFailed(context, status == PackageInstaller.STATUS_FAILURE_STORAGE
                    ? "This phone needs more free storage. Free some space and try again."
                    : intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
        }
    }

    /** Android closes the app to replace it, so say when it can be opened again. */
    private static void announce(Context context, String version) {
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (Build.VERSION.SDK_INT >= 24 && !manager.areNotificationsEnabled()) return;
        manager.createNotificationChannel(new NotificationChannel("updates", "App updates", NotificationManager.IMPORTANCE_DEFAULT));
        Intent open = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        manager.notify(AppUpdate.INSTALL_JOB, new Notification.Builder(context, "updates")
                .setSmallIcon(app.narrator.reader.R.drawable.ic_notification)
                .setContentTitle("Narrator " + version + " is installed").setContentText("Tap to keep reading")
                .setContentIntent(PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE))
                .setAutoCancel(true).build());
    }
}
