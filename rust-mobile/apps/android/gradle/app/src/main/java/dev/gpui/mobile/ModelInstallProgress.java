package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicReference;

/** Atomic snapshots for a single reserved installation. */
final class ModelInstallProgress {
    private static final class Snapshot {
        final String label;
        final int percent;
        final boolean bundled;
        Snapshot(String label, int percent, boolean bundled) {
            this.label = label;
            this.percent = percent;
            this.bundled = bundled;
        }
        String message() { return bundled && percent >= 0 ? label + " · " + percent + "% copied" : label; }
    }
    private final AtomicReference<Snapshot> current = new AtomicReference<>(new Snapshot("Preparing download…", -1, false));

    void stage(String stage) { current.set(new Snapshot(stage, -1, false)); }

    void file(String name, long downloaded, long total) {
        long safeDownloaded = Math.max(0, downloaded);
        if (total > 0) {
            int percent = (int) Math.min(100, (double) safeDownloaded * 100.0 / total);
            current.set(new Snapshot("Downloading " + name + " · " + percent + "% of this file", percent, false));
        } else {
            current.set(new Snapshot("Preparing " + name + " · " + (safeDownloaded / 1024) + " KiB", -1, false));
        }
    }

    void bundledCopy(String stage, long copied, long total) {
        int percent = total > 0 ? (int) Math.min(100, (double) Math.max(0, copied) * 100.0 / total) : -1;
        Snapshot prior = current.get();
        if (!prior.bundled || prior.percent != percent || !prior.label.equals(stage)) {
            current.set(new Snapshot(stage, percent, true));
        }
    }

    String snapshot() { return current.get().message(); }
    String encodedSnapshot() {
        Snapshot snapshot = current.get();
        return snapshot.percent + "\n" + snapshot.message();
    }
}
