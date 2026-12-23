package dev.gpui.mobile;

import android.app.Activity;
import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.media.AudioTimestamp;
import android.media.PlaybackParams;
import java.io.File;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Single streaming speech output, called from a Rust worker, never the UI thread. */
public final class NarratorAudio {
    private static final CacheTrimScheduler trimScheduler = new CacheTrimScheduler();
    // AudioTrack.stop may cross into the audio service. Keep interruption off
    // the caller (which can be the UI thread) and capture the old track object.
    private static final ExecutorService interruptExecutor = Executors.newSingleThreadExecutor(task -> {
        Thread thread = new Thread(task, "narrator-audio-interrupt");
        thread.setDaemon(true);
        return thread;
    });
    private static native void nativeTrimCaches();

    /** Main-thread safe: an active playback keeps its model until it stops. */
    static void requestCacheTrim(int level) {
        if (level < android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) return;
        try {
            trimScheduler.request(task -> new Thread(task, "narrator-cache-trim").start(), () -> {
                try { nativeTrimCaches(); }
                catch (RuntimeException | LinkageError error) { android.util.Log.w("Narrator", "Could not trim voice cache", error); }
            });
        } catch (RuntimeException | OutOfMemoryError error) {
            android.util.Log.w("Narrator", "Could not schedule voice cache trim", error);
        }
    }
    private static volatile AudioTrack track;
    private static AudioManager manager;
    private static AudioFocusRequest focus;
    private static final FocusLossGate focusLossGate = new FocusLossGate();
    private static final OutputIdentityGate outputIdentityGate = new OutputIdentityGate();
    private static volatile boolean interrupted;
    private static volatile long submitted;
    private static volatile int sampleRate;
    private static volatile int outputSpeed = 100;
    private static volatile Context serviceContext;
    private static final AudioPlaybackControl playbackControl = new AudioPlaybackControl(android.os.SystemClock::elapsedRealtime);
    private static final PlaybackHeadTracker headTracker = new PlaybackHeadTracker();
    private static final PresentedFrameClock presentedClock = new PresentedFrameClock();
    private static final HighlightFrameClock highlightClock = new HighlightFrameClock();
    private static final JobClockFence jobClockFence = new JobClockFence();
    private static final ActiveJobClock activeJobClock = new ActiveJobClock();
    private static synchronized void resetHead(AudioTrack output) {
        headTracker.bind(output);
        presentedClock.reset();
        highlightClock.reset();
        outputSpeed = 100;
    }
    private static long extendedHead(AudioTrack output) {
        return headTracker.sample(output, () -> track,
            () -> Integer.toUnsignedLong(output.getPlaybackHeadPosition()));
    }
    private static synchronized long confirmedPosition(AudioTrack output, long candidate) {
        return track == output ? presentedClock.observe(candidate, submitted) : 0;
    }
    private static synchronized long confirmedPosition(AudioTrack output, long candidate, long revision) {
        // Keep the track/clock lock outside the short revision fence. The fence
        // must never wait on AudioTrack, including a stalled playback-head read.
        return track == output
            ? playbackControl.observePosition(revision, candidate, presentedClock, submitted) : 0;
    }
    static void attachService(Context context) { serviceContext=context.getApplicationContext(); }
    static void detachService(Context context) { serviceContext=null; }
    static void prepareSession(long job) {
        interrupted=false;
        NarratorPlaybackService.outputPrepared(job);
    }
    static boolean isInterrupted() { return interrupted; }
    static void newSession(long job) {
        focusLossGate.advance();
        playbackControl.reset();
        activeJobClock.bind(job);
    }
    static long activeMillisForJob(long job, java.util.function.LongSupplier currentJob,
            java.util.function.BooleanSupplier serviceCurrent) {
        return activeJobClock.sampleIfCurrent(job, currentJob, serviceCurrent, playbackControl::activeElapsedMillis);
    }
    static FocusLossGate.Ticket captureFocusLoss(long generation) {
        return focusLossGate.capture(generation);
    }
    static void runIfFocusCurrent(FocusLossGate.Ticket ticket, Runnable action) {
        focusLossGate.runIfCurrent(ticket, action);
    }
    static int configuredPlaybackSpeed(Context context) {
        int value = context.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
            .getInt("playback_speed_percent", 100);
        return PlaybackSpeedPolicy.valid(value) ? value : 100;
    }
    public static int playbackSpeed(Activity activity) { return configuredPlaybackSpeed(activity); }
    private static int configuredVolume(Context context) {
        int value = context.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
            .getInt("playback_volume_percent", 100);
        return value >= 0 && value <= 100 ? value : 100;
    }
    public static int playbackVolume(Activity activity) { return configuredVolume(activity); }
    public static int lastAudibleVolume(Activity activity) {
        int value = activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
            .getInt("last_audible_volume_percent", 100);
        return value > 0 && value <= 100 ? value : 100;
    }
    private static void applyVolume(AudioTrack output, int percent) {
        if (output.setVolume(percent / 100f) != AudioTrack.SUCCESS)
            throw new IllegalStateException("AudioTrack rejected volume");
    }
    /** Run off the UI thread; changes only this app's output volume. */
    public static boolean setPlaybackVolume(Activity activity, int percent) {
        if (percent < 0 || percent > 100) return false;
        return playbackControl.changeVolume(() -> {
            AudioTrack output = track;
            try {
                if (output != null) {
                    if (interrupted) return false;
                    applyVolume(output, percent);
                    if (track != output || interrupted) return false;
                }
                android.content.SharedPreferences.Editor editor = activity
                    .getSharedPreferences("narrator_settings", Context.MODE_PRIVATE).edit()
                    .putInt("playback_volume_percent", percent);
                int audible = percent > 0 ? percent : configuredVolume(activity);
                if (audible > 0) editor.putInt("last_audible_volume_percent", audible);
                editor.apply();
                return true;
            } catch (RuntimeException error) {
                android.util.Log.w("Narrator", "Playback volume rejected", error);
                return false;
            }
        });
    }
    private static void applyPlaybackSpeed(AudioTrack output, int percent) {
        output.setPlaybackParams(new PlaybackParams().setSpeed(percent / 100f).setPitch(1f)
            .setAudioFallbackMode(PlaybackParams.AUDIO_FALLBACK_MODE_FAIL));
        outputIdentityGate.updateIf(() -> track == output, () -> outputSpeed = percent);
    }
    /** Run off the UI thread; a paused or absent output applies the selection at its next start/resume. */
    public static boolean setPlaybackSpeed(Activity activity, int percent) {
        if (!PlaybackSpeedPolicy.valid(percent)) return false;
        boolean changed = playbackControl.changeRate(() -> {
            AudioTrack output = track;
            try {
                if (output != null && !playbackControl.isPaused()) {
                    if (interrupted) return false;
                    applyPlaybackSpeed(output, percent);
                    if (track != output || interrupted) return false;
                }
                activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                    .edit().putInt("playback_speed_percent", percent).apply();
                return true;
            } catch (RuntimeException error) {
                android.util.Log.w("Narrator", "Playback speed rejected", error);
                return false;
            }
        });
        if (changed) NarratorPlaybackService.playbackSpeedChanged();
        return changed;
    }
    public static boolean isPaused() {
        return playbackControl.isPaused() && !NarratorPlaybackService.resumePendingForCurrentJob();
    }
    /** Read the system animator setting afresh; errors leave highlights static. */
    public static boolean highlightAnimationsEnabled() {
        try { return android.animation.ValueAnimator.areAnimatorsEnabled(); }
        catch (RuntimeException | LinkageError error) { return false; }
    }
    /** Called from a background worker; never decode a cover on the UI thread. */
    public static byte[] coverThumbnail(String dataUrl) { return MediaArtwork.thumbnail(dataUrl); }
    public static byte[] coverThumbnailFile(String path) { return MediaArtwork.thumbnailFile(path); }
    public static String createCoverTemp(Activity activity) {
        try {
            File cache = activity.getCacheDir();
            if (cache == null || cache.getUsableSpace() < 576L * 1024 * 1024) return "";
            long cutoff = System.currentTimeMillis() - 24L * 60 * 60 * 1000;
            File[] stale = cache.listFiles((dir, name) -> name.startsWith("narrator-cover-") && name.endsWith(".tmp"));
            if (stale != null) for (File file : stale) {
                long modified = file.lastModified();
                if (file.isFile() && modified > 0 && modified < cutoff) file.delete();
            }
            return File.createTempFile("narrator-cover-", ".tmp", cache).getAbsolutePath();
        }
        catch (java.io.IOException | SecurityException error) { return ""; }
    }
    public static void pauseOutput() {
        playbackControl.pause(() -> {
            AudioTrack output=track;
            if(output!=null) try {output.pause();} catch(IllegalStateException ignored) {}
        });
    }
    public static boolean resumeOutput() {
        // Always acquire the focus gate before playbackControl, matching the
        // focus-loss delivery path and preventing a lock-order inversion.
        return focusLossGate.resume(() -> playbackControl.resume(() -> {
            final AudioManager currentManager = manager;
            final AudioFocusRequest currentFocus = focus;
            return AudioResumeGate.resume(
                () -> interrupted,
                () -> currentManager == null || currentFocus == null || currentManager.requestAudioFocus(currentFocus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED,
                () -> { AudioTrack output = track; if (output != null) {
                    Context context = serviceContext;
                    if (context != null) {
                        applyVolume(output, configuredVolume(context));
                        applyPlaybackSpeed(output, configuredPlaybackSpeed(context));
                    }
                    output.play();
                } },
                () -> { if (currentManager != null && currentFocus != null) currentManager.abandonAudioFocusRequest(currentFocus); }
            );
        }));
    }
    /** Media3 calls this on its main thread; playback workers sample AudioTrack. */
    public static long positionMillis(){
        AudioTrack before = track;
        if (before == null) return 0;
        int rate = sampleRate;
        long frame = presentedClock.lastConfirmed();
        // resetHead occurs before a replacement is published. If publication
        // occurred during this read, do not attach either epoch's frame to a
        // media state calculated across the change.
        return MediaPositionFence.millis(before, track, rate, frame);
    }

    /** Identity only: Media3 must not sample the previous job's track. */
    static Object currentTrackIdentity() { return track; }

    /** Diagnostic snapshot; -1 means that the current output could not be read. */
    public static int underrunCount() {
        AudioTrack output = track;
        if (output == null) return -1;
        try {
            int count = output.getUnderrunCount();
            return track == output ? count : -1;
        } catch (IllegalStateException error) { return -1; }
    }


    public static String deviceFingerprint() {return android.os.Build.FINGERPRINT;}
    public static void probeThreadPriority(boolean low) {android.os.Process.setThreadPriority(low ? android.os.Process.THREAD_PRIORITY_BACKGROUND : android.os.Process.THREAD_PRIORITY_DEFAULT);}
    public static String getVoicePreference(Activity activity) {
        return activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE).getString("voice", "auto");
    }
    public static void setVoicePreference(Activity activity, String voice) {
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE).edit().putString("voice", voice).apply();
    }
    private static File internalModel(Activity activity, String name) {
        File installed = new File(activity.getFilesDir(), "models/" + name);
        try { ModelDirectorySwap.recover(installed); }
        catch (java.io.IOException | SecurityException error) { android.util.Log.e("Narrator", "Could not recover model " + name, error); }
        return installed;
    }
    public static String modelPath(Activity activity) {
        File installed = internalModel(activity, "phonon-31m-en");
        if (installed.isDirectory()) return installed.getAbsolutePath();
        File base = activity.getExternalFilesDir(null);
        return base == null ? installed.getAbsolutePath() : new File(base, "models/phonon-31m-en").getAbsolutePath();
    }

    public static String alignModelPath(Activity activity) {
        File installed = internalModel(activity, "wav2vec2-ctc");
        if (installed.isDirectory()) return installed.getAbsolutePath();
        File base = activity.getExternalFilesDir(null);
        return base == null ? installed.getAbsolutePath() : new File(base, "models/wav2vec2-ctc").getAbsolutePath();
    }

    public static String leokaniPath(Activity activity) {
        File installed = internalModel(activity, "leokani-tts-7m");
        if (installed.isDirectory()) return installed.getAbsolutePath();
        File base = activity.getExternalFilesDir(null);
        return base == null ? installed.getAbsolutePath() : new File(base, "models/leokani-tts-7m").getAbsolutePath();
    }
    public static String paradeePath(Activity activity) {
        return internalModel(activity, "paradee-8m-v1.3").getAbsolutePath();
    }
    public static String skyPath(Activity activity) {
        return internalModel(activity, "sky-v3").getAbsolutePath();
    }
    public static String espeakPath(Activity activity) {
        return new File(activity.getApplicationInfo().nativeLibraryDir, "libespeak-ng.so").getAbsolutePath();
    }
    public static String espeakDataPath(Activity activity) {
        File installed = internalModel(activity, "espeak-ng");
        if (installed.isDirectory()) return installed.getAbsolutePath();
        File base = activity.getExternalFilesDir(null);
        return base == null ? installed.getAbsolutePath() : new File(base, "models/espeak-ng").getAbsolutePath();
    }
    public static String libraryPath(Activity activity) {
        return new File(activity.getFilesDir(), "library").getAbsolutePath();
    }

    /** App-private temporary audio spool; never reserve the last 512 MiB. */
    public static String prefetchCachePath(Activity activity) {
        File cache = activity.getCacheDir();
        return cache == null ? "" : cache.getAbsolutePath();
    }
    public static long prefetchCacheBudget(Activity activity) {
        File cache = activity.getCacheDir();
        if (cache == null) return 0;
        long remaining = Math.max(0L, cache.getUsableSpace() - 512L * 1024 * 1024);
        return Math.min(1024L * 1024 * 1024, remaining) & ~3L;
    }

    public static boolean start(int rate) { return startInternal(rate, 0); }

    /** Benchmark-only deferred alignment requests a job-qualified clock. */
    public static boolean startForJob(int rate, long job) { return startInternal(rate, job); }

    private static boolean startInternal(int rate, long job) {
        stop();
        Context context=serviceContext; if(context==null)return false;
        manager = (AudioManager) context.getSystemService(Context.AUDIO_SERVICE);
        AudioAttributes attrs = new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build();
        long focusGeneration = focusLossGate.advance();
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attrs).setWillPauseWhenDucked(true)
            .setOnAudioFocusChangeListener(change -> {
                if (change < 0) NarratorPlaybackService.focusLost(focusGeneration, change == AudioManager.AUDIOFOCUS_LOSS);
                else if (change == AudioManager.AUDIOFOCUS_GAIN) NarratorPlaybackService.focusGained(focusGeneration);
            }).build();
        try {
            if (!AudioStartGate.acquireFocus(() -> playbackControl.acquireFocusForStart(() ->
                    manager.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED), NarratorAudio::stop)) return false;
            int minimum = AudioTrack.getMinBufferSize(rate, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_FLOAT);
            if (minimum <= 0) { stop(); return false; }
            AudioTrack next = new AudioTrack.Builder().setAudioAttributes(attrs)
                .setAudioFormat(new AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                    .setSampleRate(rate).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                .setTransferMode(AudioTrack.MODE_STREAM).setBufferSizeInBytes(PlaybackSpeedPolicy.bufferBytes(minimum, rate)).build();
            if (!AudioStartGate.initialized(() -> next.getState() == AudioTrack.STATE_INITIALIZED,
                    next::release)) { stop(); return false; }
            return AudioStartGate.start(() -> interrupted,
                () -> { synchronized (NarratorAudio.class) { outputIdentityGate.publish(() -> {
                    submitted = 0; sampleRate = rate; resetHead(next); track = next;
                    jobClockFence.bind(job, next);
                }); }},
                () -> playbackControl.start(() -> {
                    applyVolume(next, configuredVolume(context));
                    int speed = configuredPlaybackSpeed(context);
                    if (speed != 100) applyPlaybackSpeed(next, speed);
                    next.play();
                }),
                () -> {
                    if (track != next) next.release();
                    stop();
                });
        } catch (RuntimeException error) { android.util.Log.e("Narrator", "Audio start failed", error); stop(); return false; }
    }

    public static boolean write(float[] samples) {
        AudioTrack output = track;
        if (output == null || interrupted) return false;
        // At 24 kHz each successful write accounts for at most 10 ms. A full
        // AudioTrack queue returns zero immediately so cancellation and pause
        // never wait for a whole sentence's blocking write to complete.
        int chunk = Math.max(1, sampleRate / 100);
        try {
            return PcmWriteLoop.writeWithPauseWait(samples.length, chunk,
                (offset, count) -> output.write(samples, offset, count, AudioTrack.WRITE_NON_BLOCKING),
                playbackControl::isPaused, () -> interrupted || track != output,
                count -> outputIdentityGate.updateIf(() -> track == output, () -> submitted += count),
                playbackControl::revision, playbackControl::isCurrentUnpaused,
                android.os.SystemClock::elapsedRealtime, playbackControl::awaitResume);
        } catch (IllegalStateException | IllegalArgumentException error) {
            android.util.Log.e("Narrator", "Audio write failed", error);
            return false;
        }
    }

    /** One nonblocking attempt, so the timer can be armed between retries. */
    public static int writeChapterPrefix(long job, float[] samples) {
        AudioTrack output = track;
        if (output == null) return -1;
        try {
            return (int) jobClockFence.sample(job, () -> track, () -> {
                if (output != track || interrupted) return -1;
                if (playbackControl.isPaused()) return 0;
                int written = output.write(samples, 0, samples.length, AudioTrack.WRITE_NON_BLOCKING);
                if (written > 0 && !outputIdentityGate.updateIf(() -> track == output,
                        () -> submitted += written)) return -1;
                return written;
            });
        } catch (IllegalStateException | IllegalArgumentException error) {
            android.util.Log.e("Narrator", "Chapter boundary write failed", error);
            return -1;
        }
    }

    public static boolean awaitChapterOutput() {
        return playbackControl.isPaused() ? playbackControl.awaitResume() : PcmWriteLoop.waitBriefly();
    }

    /** Source frames of silence potentially covered by the built-in speaker delay. */
    public static long chapterSilenceBudget(long job) {
        AudioTrack output = track;
        if (output == null || interrupted || playbackControl.isPaused()) return 0;
        try {
            return jobClockFence.sample(job, () -> track, () -> {
                if (output != track || output.getPlayState() != AudioTrack.PLAYSTATE_PLAYING) return 0;
                long revision = playbackControl.revision();
                android.media.AudioDeviceInfo route = output.getRoutedDevice();
                if (route == null || route.getType() != android.media.AudioDeviceInfo.TYPE_BUILTIN_SPEAKER) return 0;
                int speed = outputSpeed;
                long head = extendedHead(output);
                AudioTimestamp timestamp = new AudioTimestamp();
                if (head > submitted || !output.getTimestamp(timestamp)) return 0;
                long now = System.nanoTime();
                android.media.AudioDeviceInfo currentRoute = output.getRoutedDevice();
                if (currentRoute == null || currentRoute.getId() != route.getId() || interrupted) return 0;
                return playbackControl.runningClockSample(revision, 0, () ->
                    PresentedFrameClock.speakerSilenceBudget(head, timestamp.framePosition,
                        timestamp.nanoTime, now, sampleRate, speed));
            });
        } catch (RuntimeException error) {
            return 0;
        }
    }

    public static void interrupt() {
        interrupted = true;
        AudioTrack output=track;
        if(output!=null) try {
            interruptExecutor.execute(() -> {
                try { output.stop(); } catch (IllegalStateException ignored) {}
            });
        } catch (RuntimeException | OutOfMemoryError error) {
            // The writer observes interrupted even if scheduling fails.
            android.util.Log.w("Narrator", "Could not schedule audio interruption", error);
        }
    }

    /** Best-effort presented frame position, not guaranteed Bluetooth acoustic time. */
    public static long positionFrames() {
        return samplePosition(null);
    }

    private static long samplePosition(long[] uiPositions) {
        AudioTrack output = track;
        if (output == null) return 0;
        long revision = playbackControl.revision();
        try {
            // Sample even when timestamps are available so fallback retains
            // the playback-head wrap count across long listening sessions.
            long head=extendedHead(output);
            AudioTimestamp timestamp = new AudioTimestamp();
            boolean timestampAvailable = !playbackControl.isPaused() && output.getTimestamp(timestamp);
            if (timestampAvailable) {
                // Extrapolating through an underrun assumes samples continued
                // to play when they may not have; prefer the last confirmed
                // timestamp even if it is slightly behind the audible output.
                // Android can also report a frame committed for a future time;
                // in that case use the playback head until it is presented.
                long now = System.nanoTime();
                long candidate = PresentedFrameClock.candidate(head, true,
                    timestamp.framePosition, timestamp.nanoTime, now);
                long confirmed = confirmedPosition(output, candidate, revision);
                if (uiPositions != null && outputSpeed >= 150) {
                    int underruns = -1;
                    try { underruns = output.getUnderrunCount(); }
                    catch (IllegalStateException ignored) {}
                    long visualTimestamp = confirmed == candidate ? timestamp.nanoTime : 0;
                    uiPositions[1] = projectHighlight(output, revision, confirmed, head, visualTimestamp, now, underruns);
                }
                return confirmed;
            }
            return confirmedPosition(output, head, revision);
        } catch (IllegalStateException error) {
            // A failed timestamp/head read is not evidence that playback jumped
            // back to frame zero. Preserve the last confirmed frame only while
            // this is still the active track; confirmedPosition returns zero
            // if the track was concurrently replaced or stopped.
            return confirmedPosition(output, 0);
        }
    }

    private static synchronized long projectHighlight(AudioTrack output, long revision, long confirmed,
            long head, long timestamp, long now, int underruns) {
        if (interrupted || track != output || outputSpeed < 150) return confirmed;
        return playbackControl.runningClockSample(revision, confirmed, () -> highlightClock.sample(
            confirmed, head, submitted, timestamp, now, sampleRate, outputSpeed, underruns, revision));
    }

    /** Return -1 if the original job's output was removed or replaced. */
    public static long positionFramesForJob(long job) {
        return jobClockFence.sample(job, () -> track, NarratorAudio::positionFrames);
    }

    /** Independently confirm a drained chapter when the normal timestamp stalls. */
    public static long confirmChapterDrainForJob(long job, long boundary) {
        AudioTrack output = track;
        if (output == null || interrupted || playbackControl.isPaused()) return -1;
        try {
            return jobClockFence.sample(job, () -> track, () -> {
                if (track != output || interrupted) return -1;
                long revision = playbackControl.revision();
                long head = extendedHead(output);
                return confirmDrainedTail(output, revision, boundary, head);
            });
        } catch (IllegalStateException error) {
            return -1;
        }
    }

    private static synchronized long confirmDrainedTail(AudioTrack output, long revision, long boundary, long head) {
        if (track != output || interrupted) return -1;
        return playbackControl.runningClockSample(revision, -1, () ->
            presentedClock.confirmDrainedTail(boundary, head, submitted, revision, System.nanoTime()));
    }

    public static long[] uiPositionsForJob(long job) {
        long[] positions = new long[2];
        long confirmed = jobClockFence.sample(job, () -> track, () -> samplePosition(positions));
        if (confirmed < 0) return null;
        positions[0] = confirmed;
        if (positions[1] == 0) positions[1] = confirmed;
        return positions;
    }

    /** Partial writes accepted by the current job's AudioTrack, or -1 if replaced. */
    public static long submittedFramesForJob(long job) {
        return jobClockFence.sample(job, () -> track, () -> submitted);
    }

    /** Experimental chapter fence: allow a short queued chapter to start. */
    public static boolean prepareChapterBoundary(long job) {
        try {
            return jobClockFence.sample(job, () -> track, () -> {
                AudioTrack output = track;
                if (output == null || interrupted) return -1;
                if (android.os.Build.VERSION.SDK_INT >= 31) {
                    return Api31ShortStream.adjustTail(output, submitted, extendedHead(output)) ? 0 : -1;
                }
                return 0;
            }) >= 0;
        } catch (RuntimeException | LinkageError error) {
            android.util.Log.w("Narrator", "Could not prepare chapter boundary", error);
            return false;
        }
    }

    public static boolean finish() {
        AudioTrack output = track;
        // Keep the normal full-buffer startup threshold throughout playback.
        // At natural end-of-stream only, a very short stream may have queued
        // less than that threshold and never started. On API 31+ lower it to
        // the existing frame count, without inserting silence or shrinking the
        // output buffer. If paused, retry after resume.
        boolean[] shortStreamHandled = { android.os.Build.VERSION.SDK_INT < 31 };
        return AudioDrainGate.drainWithPauseWait(
            () -> output == null || interrupted || track != output,
            () -> {
                long head = extendedHead(output);
                if (!shortStreamHandled[0]) {
                    try {
                        shortStreamHandled[0] = Api31ShortStream.adjust(output, submitted, head);
                    } catch (RuntimeException | LinkageError error) {
                        // The ordinary drain watchdog and finally cleanup still apply.
                        android.util.Log.w("Narrator", "Could not adjust short-stream threshold", error);
                        shortStreamHandled[0] = true;
                    }
                }
                return head;
            }, () -> submitted,
            playbackControl::isPaused, playbackControl::revision, playbackControl::isCurrentUnpaused,
            android.os.SystemClock::elapsedRealtime,
            () -> {
                try { Thread.sleep(20); return true; }
                catch (InterruptedException error) { Thread.currentThread().interrupt(); return false; }
            }, playbackControl::awaitResume, () -> stopIfCurrent(output));
    }

    /** Isolate API 31 methods so earlier Android releases retain their path. */
    private static final class Api31ShortStream {
        static boolean adjustTail(AudioTrack output, long frames, long head) {
            return AudioShortStreamStart.adjustTail(frames, head,
                () -> !interrupted && track == output && !playbackControl.isPaused(),
                output::getStartThresholdInFrames, output::setStartThresholdInFrames);
        }
        static boolean adjust(AudioTrack output, long frames, long head) {
            return AudioShortStreamStart.adjust(frames, head,
                () -> !interrupted && track == output && !playbackControl.isPaused(),
                output::getStartThresholdInFrames, output::setStartThresholdInFrames);
        }
    }

    private static final class DetachedOutput {
        final AudioTrack track;
        final AudioManager manager;
        final AudioFocusRequest focus;
        DetachedOutput(AudioTrack track, AudioManager manager, AudioFocusRequest focus) {
            this.track = track; this.manager = manager; this.focus = focus;
        }
    }

    public static void stop() {
        // Detach under the same gate as resumeOutput, then perform potentially
        // blocking platform cleanup without making later controls wait on it.
        DetachedOutput old = focusLossGate.stop(() -> outputIdentityGate.detachIf(() -> true,
            NarratorAudio::detachOutput));
        releaseDetached(old);
    }

    /** A finished or cancelled old drain cannot detach a replacement track. */
    private static void stopIfCurrent(AudioTrack expected) {
        if (expected == null) return;
        DetachedOutput old = focusLossGate.stopIfPresent(() -> outputIdentityGate.detachIf(
            () -> track == expected, NarratorAudio::detachOutput));
        if (old != null) releaseDetached(old);
    }

    // Caller holds outputIdentityGate; platform calls happen after unlocking.
    private static DetachedOutput detachOutput() {
        DetachedOutput detached = new DetachedOutput(track, manager, focus);
        track = null;
        manager = null; focus = null;
        return detached;
    }

    private static void releaseDetached(DetachedOutput old) {
        try {
            if (old.track != null) { try { old.track.pause(); old.track.flush(); } catch (IllegalStateException ignored) {} old.track.release(); }
        } finally {
            if (old.manager != null && old.focus != null) old.manager.abandonAudioFocusRequest(old.focus);
        }
    }
}
