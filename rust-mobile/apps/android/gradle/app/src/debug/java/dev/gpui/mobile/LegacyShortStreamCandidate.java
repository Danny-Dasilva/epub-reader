package dev.gpui.mobile;

import java.util.function.BooleanSupplier;
import java.util.function.IntSupplier;
import java.util.function.IntUnaryOperator;
import java.util.function.LongSupplier;

/** Unwired debug-only experiment. This does not establish audible behavior. */
final class LegacyShortStreamCandidate {
    enum Result { DISABLED, DEFERRED, NOT_NEEDED, UNSUPPORTED, RESTARTED, CANCELLED, STALE, FAILED }

    /**
     * Try the API 30 emulator's resize/pause/play sequence at natural EOS.
     * This class is not called by the app. The caller must serialize output
     * ownership, fence the old track, and stop output on FAILED; successful
     * return does not prove that a speaker presented any particular frame.
     */
    static Result attempt(boolean enabled, AudioPlaybackControl control, long submitted,
            LongSupplier head, BooleanSupplier current, BooleanSupplier cancelled,
            IntSupplier bufferSize, IntUnaryOperator resize, Runnable pause, Runnable play) {
        if (!enabled) return Result.DISABLED;
        synchronized (control) {
            try {
                if (!current.getAsBoolean()) return Result.STALE;
                if (cancelled.getAsBoolean()) return Result.CANCELLED;
                if (control.isPaused()) return Result.DEFERRED;
                long presented = head.getAsLong();
                if (presented < 0) return Result.FAILED;
                if (submitted <= 0 || submitted > Integer.MAX_VALUE || presented != 0)
                    return Result.NOT_NEEDED;
                if (!current.getAsBoolean()) return Result.STALE;
                if (cancelled.getAsBoolean()) return Result.CANCELLED;
                int original = bufferSize.getAsInt();
                if (original <= 0) return Result.FAILED;
                if (submitted >= original) return Result.NOT_NEEDED;
                int actual = resize.applyAsInt((int) submitted);
                if (!current.getAsBoolean()) return Result.STALE;
                if (cancelled.getAsBoolean()) return Result.CANCELLED;
                if (actual != submitted) {
                    // A platform clamp is not the condition observed in the
                    // emulator. Restore the original effective size if possible.
                    return resize.applyAsInt(original) == original ? Result.UNSUPPORTED : Result.FAILED;
                }
                pause.run();
                if (!current.getAsBoolean()) return Result.STALE;
                if (cancelled.getAsBoolean()) return Result.CANCELLED;
                play.run();
                // interrupt() is deliberately nonblocking and can race even
                // while control is locked. Do not claim atomic audible stop.
                if (!current.getAsBoolean()) return Result.STALE;
                if (cancelled.getAsBoolean()) {
                    pause.run();
                    return Result.CANCELLED;
                }
                return Result.RESTARTED;
            } catch (RuntimeException error) {
                return Result.FAILED;
            }
        }
    }
    private LegacyShortStreamCandidate() {}
}
