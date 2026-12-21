package dev.gpui.mobile;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.SystemClock;
import android.util.Log;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;

/** Debug-only control channel. The receiver never does inference or fabricates events. */
public final class NarratorBenchmark extends BroadcastReceiver {
    private static final ConcurrentLinkedQueue<String> commands = new ConcurrentLinkedQueue<>();
    private static volatile boolean nativeReady;
    private static final AtomicBoolean speedProbeRunning = new AtomicBoolean();
    private static final AtomicLong nextChunkId = new AtomicLong();

    /** Called by the benchmark-feature Rust reader after its control poll is active. */
    public static void markNativeReady() { nativeReady = true; }

    /** Called by the benchmark-feature Rust reader on the UI thread. */
    public static String takeCommand() { return commands.poll(); }

    /** Emit only after the named real operation has actually occurred. */
    public static void emit(String runId, String event, String attributes) {
        try {
            JSONObject body = attributes == null || attributes.isEmpty() ? new JSONObject() : new JSONObject(attributes);
            body.put("run_id", runId);
            body.put("event", event);
            body.put("monotonic_ns", SystemClock.elapsedRealtimeNanos());
            String json = body.toString();
            byte[] bytes = json.getBytes(StandardCharsets.UTF_8);
            if (bytes.length <= BenchmarkLogChunks.DIRECT_BYTES) {
                Log.i("NarratorBench", json);
            } else {
                BenchmarkLogChunks chunks = new BenchmarkLogChunks(bytes);
                String id = Long.toUnsignedString(nextChunkId.getAndIncrement());
                for (int i = 0; i < chunks.count; i++) {
                    JSONObject packet = new JSONObject().put("event", "__chunk")
                        .put("run_id", runId).put("source_event", event).put("chunk_id", id)
                        .put("index", i).put("total", chunks.count).put("bytes", chunks.bytes.length)
                        .put("sha256", chunks.sha256).put("data", chunks.part(i));
                    Log.i("NarratorBench", packet.toString());
                }
            }
        } catch (IllegalArgumentException error) {
            try {
                Log.i("NarratorBench", new JSONObject().put("event", "__transport_error")
                    .put("run_id", runId).put("source_event", event)
                    .put("error", "event exceeds transport limit").toString());
            } catch (Exception ignored) { Log.e("NarratorBench", "Could not encode transport error", ignored); }
        } catch (Exception error) {
            Log.e("NarratorBench", "Could not encode benchmark event", error);
        }
    }

    @Override public void onReceive(Context context, Intent intent) {
        String run = intent.getStringExtra("run_id");
        String command = intent.getStringExtra("command");
        if (run == null || !run.matches("[0-9a-f-]{36}") || command == null) return;
        try {
            if ("speed_probe".equals(command)) {
                float speed;
                try { speed = Float.parseFloat(intent.getStringExtra("speed")); }
                catch (RuntimeException error) { return; }
                if (!SpeedProbePolicy.allowed(speed)) return;
                String nextValue = intent.getStringExtra("next_speed");
                float nextSpeed;
                try { nextSpeed = nextValue == null ? speed : Float.parseFloat(nextValue); }
                catch (RuntimeException error) { return; }
                if (!SpeedProbePolicy.allowed(nextSpeed)) return;
                if (NarratorPlaybackService.isServiceActive() || !speedProbeRunning.compareAndSet(false, true)) {
                    emit(run, "speed_probe_result", "{\"complete\":false,\"error\":\"playback service or probe already active\"}");
                    return;
                }
                PendingResult pending = goAsync();
                try {
                    new Thread(() -> {
                        try {
                            JSONObject result = AudioTrackSpeedProbe.run(speed, nextSpeed,
                                sample -> emit(run, "speed_probe_sample", sample.toString()));
                            emit(run, "speed_probe_result", result.toString());
                        } finally { speedProbeRunning.set(false); pending.finish(); }
                    }, "narrator-speed-probe").start();
                } catch (RuntimeException | OutOfMemoryError error) {
                    speedProbeRunning.set(false);
                    pending.finish();
                    emit(run, "speed_probe_result", "{\"complete\":false,\"error\":\"could not start probe\"}");
                }
                return;
            }
            if ("capabilities".equals(command)) {
                if (!nativeReady) return; // Missing Rust hooks must fail closed.
                JSONArray features = new JSONArray();
                features.put("import"); features.put("model_load"); features.put("tts"); features.put("first_pcm");
                features.put("first_output_write_start");
                emit(run, "capabilities", new JSONObject().put("features", features).toString());
                return;
            }
            if (!"run".equals(command) || !nativeReady || !commands.isEmpty()) return;
            String name = intent.getStringExtra("fixture_path");
            String sha = intent.getStringExtra("fixture_sha256");
            String model = intent.getStringExtra("model");
            if (name == null || !name.matches("narrator-bench-[0-9a-f]{32}\\.epub") ||
                sha == null || !sha.matches("[0-9a-f]{64}") ||
                !("phonon".equals(model) || "leokani".equals(model) || "paradee".equals(model) ||
                  "chotu".equals(model) || "sky".equals(model))) return;
            File fixture = new File(context.getFilesDir(), name);
            if (!fixture.isFile() || fixture.length() > 100L * 1024L * 1024L) return;
            JSONObject request = new JSONObject().put("run_id", run)
                .put("fixture_path", fixture.getAbsolutePath()).put("fixture_sha256", sha).put("model", model);
            commands.add(request.toString());
        } catch (Exception error) {
            Log.e("NarratorBench", "Could not prepare benchmark command", error);
        }
    }
}
