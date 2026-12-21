package dev.gpui.mobile;

import java.util.function.LongSupplier;
import java.util.function.BooleanSupplier;

/** Job-qualified active-time samples, independent of AudioTrack creation. */
final class ActiveJobClock {
    private final JobClockFence fence = new JobClockFence();
    private volatile Object identity;

    /** Call after the corresponding active clock has been reset. */
    void bind(long job) {
        Object next = new Object();
        identity = next;
        fence.bind(job, next);
    }

    /** Returns -1 if the job or clock epoch changed while sampling. */
    long sample(long job, LongSupplier read) {
        return fence.sample(job, () -> identity, read);
    }
    /** Also fence service lifetime and the service's current-job gate. */
    long sampleIfCurrent(long job, LongSupplier currentJob, BooleanSupplier serviceCurrent, LongSupplier read) {
        if (job == 0 || !serviceCurrent.getAsBoolean() || currentJob.getAsLong() != job) return -1;
        long elapsed = sample(job, read);
        return serviceCurrent.getAsBoolean() && currentJob.getAsLong() == job ? elapsed : -1;
    }
}
