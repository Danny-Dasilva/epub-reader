package dev.gpui.mobile;

import android.app.job.JobParameters;
import android.app.job.JobService;

/** Runs update checks and quiet installs while the reader is closed. */
public final class AppUpdateJob extends JobService {
    @Override public boolean onStartJob(JobParameters params) {
        Runnable done = () -> jobFinished(params, false);
        if (params.getJobId() == AppUpdate.INSTALL_JOB) AppUpdate.installQuietly(getApplicationContext(), done);
        else AppUpdate.start(getApplicationContext(), done);
        return true;
    }

    @Override public boolean onStopJob(JobParameters params) {
        if (params.getJobId() == AppUpdate.CHECK_JOB) AppUpdate.stop();
        return true;
    }
}
