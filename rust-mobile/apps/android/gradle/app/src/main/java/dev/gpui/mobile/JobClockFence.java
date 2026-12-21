package dev.gpui.mobile;

import java.util.function.LongSupplier;
import java.util.function.Supplier;

/** Associates an output-clock read with the track created for one job. */
final class JobClockFence {
    private long job;
    private Object output;

    synchronized void bind(long job, Object output) {
        this.job = job;
        this.output = output;
    }

    /** A negative value means that the output identity could not be qualified. */
    long sample(long expectedJob, Supplier<Object> current, LongSupplier read) {
        final Object captured;
        synchronized (this) {
            captured = output;
            if (expectedJob == 0 || job != expectedJob || captured == null || current.get() != captured) return -1;
        }
        // Platform clock calls can block. Do not hold the fence while sampling.
        long frame = read.getAsLong();
        synchronized (this) {
            if (job != expectedJob || output != captured || current.get() != captured) return -1;
            return frame;
        }
    }
}
