package dev.gpui.mobile;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTimestamp;
import android.media.AudioTrack;
import android.media.PlaybackParams;
import android.os.SystemClock;
import org.json.JSONObject;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.security.MessageDigest;
import java.util.function.Consumer;

/** One explicitly requested, bounded AudioTrack; does not change the reader. */
final class AudioTrackSpeedProbe {
    private static final int RATE = 24_000;
    private static final int FRAMES = RATE * 3;
    private static final long TIMEOUT_MS = 20_000;

    static JSONObject run(float speed, float nextSpeed, Consumer<JSONObject> sampleSink) {
        JSONObject result = new JSONObject();
        AudioTrack track = null;
        String phase = "validate";
        try {
            result.put("requested_speed", speed).put("requested_next_speed", nextSpeed).put("sample_rate", RATE)
                .put("source_frames", FRAMES).put("complete", false);
            if (!SpeedProbePolicy.allowed(speed) || !SpeedProbePolicy.allowed(nextSpeed))
                throw new IllegalArgumentException("unsupported probe speed");
            float[] pcm = makePcm();
            result.put("pcm_f32le_sha256", hash(pcm));
            int minimum = AudioTrack.getMinBufferSize(RATE, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_FLOAT);
            int buffer = SpeedProbePolicy.bufferBytes(minimum, RATE);
            result.put("minimum_buffer_bytes", minimum).put("buffer_bytes", buffer);
            phase = "create";
            track = new AudioTrack.Builder()
                .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
                .setAudioFormat(new AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                    .setSampleRate(RATE).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                .setTransferMode(AudioTrack.MODE_STREAM).setBufferSizeInBytes(buffer).build();
            if (track.getState() != AudioTrack.STATE_INITIALIZED) throw new IllegalStateException("track unavailable");
            phase = "apply_params";
            track.setPlaybackParams(new PlaybackParams().allowDefaults().setSpeed(speed).setPitch(1f)
                .setAudioFallbackMode(PlaybackParams.AUDIO_FALLBACK_MODE_FAIL));
            PlaybackParams actual = track.getPlaybackParams();
            result.put("applied_speed", actual.getSpeed()).put("applied_pitch", actual.getPitch())
                .put("applied_fallback_mode", actual.getAudioFallbackMode());
            if (!SpeedProbePolicy.confirmed(speed, actual.getSpeed(), actual.getPitch(), actual.getAudioFallbackMode(), PlaybackParams.AUDIO_FALLBACK_MODE_FAIL))
                throw new IllegalStateException("playback parameter readback mismatch");
            phase = "play";
            int baseline = track.getUnderrunCount();
            track.play();
            long started = SystemClock.elapsedRealtime();
            long nextSample = 0;
            boolean paused = false;
            boolean transitioned = speed == nextSpeed;
            int submitted = 0;
            while (true) {
                long elapsed = SystemClock.elapsedRealtime() - started;
                if (elapsed > TIMEOUT_MS) throw new IllegalStateException("probe timed out");
                long head = Integer.toUnsignedLong(track.getPlaybackHeadPosition());
                if (elapsed >= nextSample) {
                    sampleSink.accept(snapshot(track, elapsed, submitted));
                    nextSample = elapsed + 100;
                }
                if (!transitioned && head >= RATE / 4) {
                    phase = "rate_transition";
                    JSONObject change = new JSONObject().put("requested_speed", nextSpeed)
                        .put("before", snapshot(track, elapsed, submitted));
                    result.put("transition", change);
                    track.setPlaybackParams(new PlaybackParams().allowDefaults().setSpeed(nextSpeed).setPitch(1f)
                        .setAudioFallbackMode(PlaybackParams.AUDIO_FALLBACK_MODE_FAIL));
                    PlaybackParams after = track.getPlaybackParams();
                    change.put("applied_speed", after.getSpeed()).put("applied_pitch", after.getPitch())
                        .put("applied_fallback_mode", after.getAudioFallbackMode())
                        .put("after", snapshot(track, SystemClock.elapsedRealtime() - started, submitted));
                    if (!SpeedProbePolicy.confirmed(nextSpeed, after.getSpeed(), after.getPitch(), after.getAudioFallbackMode(), PlaybackParams.AUDIO_FALLBACK_MODE_FAIL))
                        throw new IllegalStateException("transition parameter readback mismatch");
                    transitioned = true;
                }
                if (!paused && head >= RATE / 2) {
                    phase = "pause";
                    track.pause();
                    result.put("paused_before", snapshot(track, elapsed, submitted));
                    Thread.sleep(250);
                    result.put("paused_after", snapshot(track, SystemClock.elapsedRealtime() - started, submitted));
                    phase = "resume";
                    track.play();
                    result.put("resumed", snapshot(track, SystemClock.elapsedRealtime() - started, submitted));
                    paused = true;
                }
                if (submitted < pcm.length) {
                    phase = "write";
                    int count = Math.min(RATE / 100, pcm.length - submitted);
                    int written = track.write(pcm, submitted, count, AudioTrack.WRITE_NON_BLOCKING);
                    if (written < 0 || written > count) throw new IllegalStateException("write failed: " + written);
                    submitted += written;
                } else if (head >= submitted) {
                    phase = "drain";
                    result.put("drained", true).put("drain_head_frames", head)
                        .put("drain_submitted_frames", submitted).put("elapsed_ms", elapsed)
                        .put("underrun_baseline", baseline).put("underrun_final", track.getUnderrunCount())
                        .put("complete", true);
                    break;
                }
                Thread.sleep(5);
            }
        } catch (Exception error) {
            try { result.put("error_phase", phase).put("error", error.toString()); }
            catch (Exception ignored) {}
        } finally {
            if (track != null) {
                try { track.pause(); track.flush(); } catch (IllegalStateException ignored) {}
                track.release();
            }
        }
        return result;
    }

    private static JSONObject snapshot(AudioTrack track, long elapsed, int submitted) throws Exception {
        AudioTimestamp timestamp = new AudioTimestamp();
        boolean available = track.getPlayState() == AudioTrack.PLAYSTATE_PLAYING && track.getTimestamp(timestamp);
        JSONObject result = new JSONObject().put("elapsed_ms", elapsed).put("monotonic_ns", System.nanoTime())
            .put("submitted_frames", submitted).put("head_frames", Integer.toUnsignedLong(track.getPlaybackHeadPosition()))
            .put("play_state", track.getPlayState()).put("timestamp_available", available);
        if (available) result.put("timestamp_frames", timestamp.framePosition).put("timestamp_ns", timestamp.nanoTime);
        return result;
    }

    private static float[] makePcm() {
        float[] pcm = new float[FRAMES];
        for (int i = 0; i < pcm.length; i++) {
            // Quiet deterministic pulses and tone mark known source locations.
            double envelope = (i % RATE < RATE / 100) ? 1.0 : 0.25;
            pcm[i] = (float) (0.08 * envelope * Math.sin(2.0 * Math.PI * 440.0 * i / RATE));
        }
        return pcm;
    }

    private static String hash(float[] pcm) throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        ByteBuffer bytes = ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN);
        for (float sample : pcm) { bytes.clear(); bytes.putFloat(sample); digest.update(bytes.array()); }
        StringBuilder out = new StringBuilder();
        for (byte b : digest.digest()) out.append(String.format(java.util.Locale.ROOT, "%02x", b & 255));
        return out.toString();
    }
    private AudioTrackSpeedProbe() {}
}
