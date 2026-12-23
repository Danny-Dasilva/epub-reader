package dev.gpui.mobile;

import android.app.Activity;
import android.content.Context;
import android.content.res.AssetManager;
import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipInputStream;

/** Explicit, offline-friendly installation of pinned model assets.
 * Call on a background thread. Callbacks execute on that same thread.
 * Model payloads are stored under app-private filesDir/models, never uploaded.
 */
public final class ModelInstaller {
    public enum Model { PHONON, LEOKANI, ALIGNER }
    public interface Progress {
        void onProgress(String file, long bytesDownloaded, long bytesTotal);
        default void onStage(String stage) { }
    }
    private static final ModelInstallSession SESSION = new ModelInstallSession();
    private static final ModelInstallProgress INSTALL_PROGRESS = new ModelInstallProgress();
    private static final Progress INSTALL_LISTENER = new Progress() {
        public void onProgress(String file, long bytesDownloaded, long bytesTotal) {
            INSTALL_PROGRESS.file(file, bytesDownloaded, bytesTotal);
        }
        public void onStage(String stage) { INSTALL_PROGRESS.stage(stage); }
    };
    private static final long MAX_FILE_BYTES = 160L * 1024 * 1024;
    private static final String PHONON = "https://huggingface.co/gradium/phonon-31m-en/resolve/8c64b55ec301728e2d1695bfea87a08a267d0c2d/";
    private static final String LEOKANI = "https://huggingface.co/milliwattlabs/leokani-tts-7M/resolve/ba0beb24f7b124dc1eb297ffc28d01db892462bd/";
    private static final String ALIGNER = "https://huggingface.co/Xenova/wav2vec2-base-960h/resolve/a19f851b3d42865797e410752b4c570c871e4825/";
    private static final String G2P = "https://raw.githubusercontent.com/Milliwatt-Labs/leokani-g2p/df8bc119c0b45bc8bf885b1f5f8a6c19f3dee82c/src/leokani_g2p/";
    private static final String ALIGNED_HASH = "de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec";
    private ModelInstaller() {}

    /** These convenience methods must be called off the main thread. Null means success. */
    public static String installPhonon(Activity activity) { return invoke(activity, Model.PHONON, false); }
    public static String installLeokani(Activity activity, boolean accepted) { return invoke(activity, Model.LEOKANI, accepted); }
    public static String installAligner(Activity activity) { return invoke(activity, Model.ALIGNER, false); }
    public static boolean beginInstall() {
        return beginInstall(false);
    }
    public static boolean beginInstall(boolean bundledSky) {
        if (!SESSION.begin()) return false;
        INSTALL_PROGRESS.stage(bundledSky ? "Setting up bundled Sky…" : "Preparing download…");
        return true;
    }
    public static String installProgress() { return INSTALL_PROGRESS.snapshot(); }
    public static String installProgressSnapshot() { return INSTALL_PROGRESS.encodedSnapshot(); }
    public static void cancel() { SESSION.cancel(); }
    public static void abandonInstall() { SESSION.abandon(); }

    /** The UI reserves before starting its worker, so early cancellation is retained. */
    public static String installPreparedLeokani(Activity activity, boolean accepted) {
        return SESSION.run(token -> install(activity, Model.LEOKANI, accepted, token, INSTALL_LISTENER));
    }
    /** One token spans both Phonon and its alignment model. */
    public static String installPreparedPhonon(Activity activity) {
        return SESSION.run(token -> {
            install(activity, Model.PHONON, false, token, INSTALL_LISTENER);
            checkCancelled(token);
            INSTALL_PROGRESS.stage("Preparing word-timing model…");
            install(activity, Model.ALIGNER, false, token, INSTALL_LISTENER);
        });
    }

    private static final SkyAssetInstaller.Asset[] PARADEE_ASSETS = {
        new SkyAssetInstaller.Asset("paradee_int8.onnx", "f68ed87562d040693dd0dd34e99c11b35ca24294e2149b840503bd1f25a2199f"),
        new SkyAssetInstaller.Asset("config.json", "021428dbdf35d2cc1d25f66e012ca2fef0439326eb3d60bea79955e223fdd713"),
        new SkyAssetInstaller.Asset("tokenizer.json", "77a02c8e164413299b4b4c403b14f8e0e1c1b727db4d46a09d6327b861060a34"),
        new SkyAssetInstaller.Asset("g2p.onnx", "121609f7860de960e329b882695b46b208232af0b05f8a00918dbd91bc3c5be8"),
        new SkyAssetInstaller.Asset("g2p.json.gz", "021865a4b25641c47f110eec78d8f2bcab30dd8e5ebe6ca363e96624327234a5"),
        new SkyAssetInstaller.Asset("LICENSE", "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"),
        new SkyAssetInstaller.Asset("us_gold.json", "dc414872a49a28ae6c141463d502fd945f3b2fde040484fdc47d00cc4612686f"),
        new SkyAssetInstaller.Asset("us_silver.json", "de8f67be911bb6c659187b4a65fd966b6a30e56350e0f790d763210b053ac475"),
        new SkyAssetInstaller.Asset("LICENSE-misaki", "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4"),
    };

    public static boolean hasBundledParadee(Activity activity) {
        try (InputStream model = activity.getAssets().open("paradee-8m-v1.3/paradee_int8.onnx")) {
            return model.read() != -1;
        } catch (IOException missing) {
            return false;
        }
    }

    /** Installs pinned bundled Paradee assets. Call off the main thread; null means success. */
    public static String installBundledParadee(Activity activity) {
        if (!SESSION.begin()) return "Another model install is already in progress.";
        return SESSION.run(token -> SkyAssetInstaller.install(
            new File(activity.getFilesDir(), "models"), name -> activity.getAssets().open(
                name.endsWith("/g2p.json.gz") ? name + ".bin" : name),
            token, null, PARADEE_ASSETS, "paradee-8m-v1.3"));
    }

    /** Installs the bundled web voice and its eSpeak data using the reserved token. */
    public static String installPreparedSky(Activity activity) {
        return SESSION.run(token -> {
            File root = new File(activity.getFilesDir(), "models");
            if (!root.isDirectory() && !root.mkdirs()) throw new IOException("Cannot create private model directory");
            ModelDirectorySwap.recover(new File(root, "espeak-ng"));
            long total = bundledSkyCopySize(activity);
            long[] pronunciationBytes = {0};
            INSTALL_PROGRESS.bundledCopy("Preparing pronunciation data", 0, total);
            installEspeak(activity.getAssets(), root, token, (name, bytes, ignored) -> {
                pronunciationBytes[0] = bytes;
                INSTALL_PROGRESS.bundledCopy("Preparing pronunciation data", bytes, total);
            });
            checkCancelled(token);
            long prefix = pronunciationBytes[0];
            INSTALL_PROGRESS.bundledCopy("Copying bundled Sky", prefix, total);
            SkyAssetInstaller.install(root, activity.getAssets()::open, token, new SkyAssetInstaller.Progress() {
                public void copied(long bytes) { INSTALL_PROGRESS.bundledCopy("Copying bundled Sky", prefix + bytes, total); }
                public void saving(long bytes) { INSTALL_PROGRESS.bundledCopy("Saving bundled Sky", prefix + bytes, total); }
            }, SkyAssetInstaller.ASSETS);
        });
    }
    // The APK directory records the byte lengths delivered by AssetManager,
    // including compressed entries. If assets aren't all in the base APK,
    // the installer can still report stages without a byte percentage.
    private static long bundledSkyCopySize(Context context) {
        try (ZipFile apk = new ZipFile(context.getApplicationInfo().sourceDir)) {
            ZipEntry archive = apk.getEntry("assets/espeak-ng-data.zip");
            if (archive == null || archive.getSize() < 0) return -1;
            long total = archive.getSize();
            for (SkyAssetInstaller.Asset asset : SkyAssetInstaller.ASSETS) {
                ZipEntry entry = apk.getEntry("assets/sky-v3/" + asset.name);
                if (entry == null || entry.getSize() < 0) return -1;
                total += entry.getSize();
            }
            return total;
        } catch (IOException error) { return -1; }
    }
    public static String installPreparedAligner(Activity activity) {
        return SESSION.run(token -> install(activity, Model.ALIGNER, false, token, INSTALL_LISTENER));
    }

    private static String invoke(Context context, Model model, boolean accepted) {
        if (!SESSION.begin()) return "Another model install is already in progress.";
        return SESSION.run(token -> install(context, model, accepted, token, null));
    }

    private static final java.util.regex.Pattern UNFINISHED = java.util.regex.Pattern.compile(
            "\\.(?!.*-backup-).+-[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}");

    /** Delete downloads that an earlier process left unfinished. Installs of this process are newer. */
    static void removeUnfinished(Context context) {
        long started = System.currentTimeMillis() - 60_000;
        File root = new File(context.getFilesDir(), "models");
        new Thread(() -> {
            File[] files = root.listFiles();
            if (files == null) return;
            for (File file : files) {
                if (UNFINISHED.matcher(file.getName()).matches() && file.lastModified() < started) deleteTree(file);
            }
        }, "narrator-model-cleanup").start();
    }

    /** Caller supplies a cancellation token and optional progress listener. */
    public static void install(Context context, Model model, boolean acceptNonCommercial,
                               AtomicBoolean cancelled, Progress progress) throws IOException {
        if (model == null || cancelled == null) throw new IllegalArgumentException("model and cancellation token are required");
        if (model == Model.LEOKANI && !acceptNonCommercial)
            throw new IOException("Leokani is CC BY-NC 4.0: noncommercial use only. Consent is required before installation.");
        File root = new File(context.getFilesDir(), "models");
        if (!root.isDirectory() && !root.mkdirs()) throw new IOException("Cannot create private model directory");
        final String name = model == Model.PHONON ? "phonon-31m-en" : model == Model.LEOKANI ? "leokani-tts-7m" : "wav2vec2-ctc";
        ModelDirectorySwap.recover(new File(root, name));
        if (model == Model.LEOKANI) ModelDirectorySwap.recover(new File(root, "espeak-ng"));
        if (model == Model.LEOKANI) installEspeak(context.getAssets(), root, cancelled, progress);
        checkCancelled(cancelled);
        File stage = new File(root, "." + name + "-" + UUID.randomUUID());
        if (!stage.mkdir()) throw new IOException("Cannot create model staging directory");
        try {
            if (model == Model.PHONON) {
                download(PHONON + "config.json", stage, "config.json", "7062ea376e6b158543c8abec8e5af67df171c49ad70eb7e2a0fb25c16f265e06", cancelled, progress);
                download(PHONON + "tokenizer.json", stage, "tokenizer.json", "691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936", cancelled, progress);
                download(PHONON + "default-voice.safetensors", stage, "default-voice.safetensors", "f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18", cancelled, progress);
                download(PHONON + "model.q8.gguf", stage, "model.q8.gguf", "a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae", cancelled, progress);
            } else if (model == Model.LEOKANI) {
                download(LEOKANI + "config.json", stage, "config.json", "9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff", cancelled, progress);
                File original = download(LEOKANI + "leokani-tts-int8.onnx", stage, "leokani-tts-int8.onnx", "b68ebd5df4e2ac24ed8eddae9519db0b3766b1bf5999ddcff0779be036c14a54", cancelled, progress);
                if (progress != null) progress.onStage("Preparing voice model…");
                patchLeokani(original, new File(stage, "leokani-aligned.onnx"), cancelled);
                File g2p = new File(stage, "g2p");
                if (!g2p.mkdir()) throw new IOException("Cannot create G2P staging directory");
                download(G2P + "context.onnx", g2p, "context.onnx", "b525b8e290004d33f5996c4954bcf289654806133b32289b7842c49da5ac1d20", cancelled, progress);
                download(G2P + "oov-encoder.onnx", g2p, "oov-encoder.onnx", "4a91d053c5cba5b910bc8aa4c1301e2db4dd33f47b9e3841df9e4596efb7ef3a", cancelled, progress);
                download(G2P + "oov-decoder.onnx", g2p, "oov-decoder.onnx", "fe951d01dc9f2b8e1e3a6bba224ba74ea256713029c8512a02c4192ca503619e", cancelled, progress);
                download(G2P + "leokani-g2p.data", g2p, "leokani-g2p.data", "b25d3baf82efc5da668b47bf34a86e7900378b2236d56bcf75cfd4a167d61a1b", cancelled, progress);
                download(G2P + "leokani-g2p-words.data", g2p, "leokani-g2p-words.data", "fa88a96b7e42c61b8e7b9acaf9787e8537d3d1e8dd4e06764e05e75537fc2aa2", cancelled, progress);
            } else {
                // Keep the on-device filename for compatibility with existing
                // readers; the upstream weights are unsigned INT8. The older
                // signed-weight model cannot load in ORT's CPU ConvInteger kernel.
                download(ALIGNER + "onnx/model_uint8.onnx", stage, "model_int8.onnx", "cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3", cancelled, progress);
                download(ALIGNER + "vocab.json", stage, "vocab.json", "4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5", cancelled, progress);
            }
            checkCancelled(cancelled);
            if (progress != null) progress.onStage("Finishing model installation…");
            replaceDirectory(stage, new File(root, name));
        } finally { deleteTree(stage); }
    }

    private static File download(String url, File stage, String name, String expected, AtomicBoolean cancel, Progress progress) throws IOException {
        File part = new File(stage, name + ".part");
        File output = new File(stage, name);
        URL next = new URL(url);
        HttpURLConnection connection = null;
        try {
            for (int redirects = 0; redirects < 6; redirects++) {
                checkCancelled(cancel);
                if (!"https".equalsIgnoreCase(next.getProtocol())) throw new IOException("Insecure model download URL");
                connection = (HttpURLConnection) next.openConnection();
                connection.setInstanceFollowRedirects(false);
                connection.setConnectTimeout(15000); connection.setReadTimeout(15000);
                connection.setRequestProperty("Accept-Encoding", "identity");
                int code = connection.getResponseCode();
                if (code >= 300 && code < 400) {
                    String location = connection.getHeaderField("Location");
                    connection.disconnect(); connection = null;
                    if (location == null) throw new IOException("Redirect missing destination");
                    next = new URL(next, location); continue;
                }
                if (code != 200) throw new IOException("Model download failed (HTTP " + code + ") for " + name);
                long length = connection.getContentLengthLong();
                if (length > MAX_FILE_BYTES) throw new IOException("Model file exceeds size limit");
                MessageDigest digest = digest(); long count = 0;
                try (InputStream in = new BufferedInputStream(connection.getInputStream()); FileOutputStream raw = new FileOutputStream(part); BufferedOutputStream out = new BufferedOutputStream(raw)) {
                    byte[] buffer = new byte[65536]; int read;
                    while ((read = in.read(buffer)) != -1) {
                        checkCancelled(cancel); count += read;
                        if (count > MAX_FILE_BYTES) throw new IOException("Model file exceeds size limit");
                        digest.update(buffer, 0, read); out.write(buffer, 0, read);
                        if (progress != null) progress.onProgress(name, count, length);
                    }
                    out.flush(); raw.getFD().sync();
                }
                if (!expected.equals(hex(digest.digest()))) throw new IOException("Checksum mismatch for " + name);
                if (!part.renameTo(output)) throw new IOException("Cannot finalize " + name);
                return output;
            }
            throw new IOException("Too many model download redirects");
        } finally { if (connection != null) connection.disconnect(); if (part.exists()) part.delete(); }
    }

    private static void installEspeak(AssetManager assets, File root, AtomicBoolean cancel, Progress progress) throws IOException {
        File target = new File(root, "espeak-ng");
        // Existing data is not trusted merely because the directory exists. Reinstall
        // from the signed APK asset on each explicit Leokani installation.
        File stage = new File(root, ".espeak-ng-" + UUID.randomUUID());
        if (!stage.mkdir()) throw new IOException("Cannot create eSpeak staging directory");
        File archive = new File(stage, "data.zip");
        try {
            String expected;
            try (InputStream hash = assets.open("espeak-ng-data.sha256")) {
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buf = new byte[128]; int n;
                while ((n = hash.read(buf)) != -1) { bytes.write(buf, 0, n); if (bytes.size() > 256) throw new IOException("Invalid eSpeak asset checksum"); }
                expected = bytes.toString("UTF-8").trim();
            }
            if (!expected.matches("[0-9a-f]{64}")) throw new IOException("Invalid eSpeak asset checksum");
            MessageDigest hash = digest(); long copied = 0;
            try (InputStream in = assets.open("espeak-ng-data.zip"); FileOutputStream raw = new FileOutputStream(archive); BufferedOutputStream out = new BufferedOutputStream(raw)) {
                byte[] buf = new byte[65536]; int n;
                while ((n = in.read(buf)) != -1) {
                    checkCancelled(cancel); copied += n; if (copied > MAX_FILE_BYTES) throw new IOException("eSpeak data asset is too large");
                    hash.update(buf, 0, n); out.write(buf, 0, n);
                    if (progress != null) progress.onProgress("espeak-ng-data.zip", copied, -1);
                }
                out.flush(); raw.getFD().sync();
            }
            if (!expected.equals(hex(hash.digest()))) throw new IOException("eSpeak data asset checksum mismatch");
            long total = 0; int count = 0;
            String allowedRoot = new File(stage, "espeak-ng-data").getCanonicalPath() + File.separator;
            try (ZipInputStream zip = new ZipInputStream(new BufferedInputStream(new FileInputStream(archive)))) {
                ZipEntry entry;
                byte[] buf = new byte[65536];
                while ((entry = zip.getNextEntry()) != null) {
                    checkCancelled(cancel);
                    if (++count > 10000) throw new IOException("Too many eSpeak data files");
                    File file = new File(stage, entry.getName());
                    if (!file.getCanonicalPath().startsWith(allowedRoot)) throw new IOException("Invalid eSpeak asset path");
                    if (entry.isDirectory()) { if (!file.isDirectory() && !file.mkdirs()) throw new IOException("Cannot create eSpeak data folder"); }
                    else {
                        File parent = file.getParentFile();
                        if (!parent.isDirectory() && !parent.mkdirs()) throw new IOException("Cannot create eSpeak data folder");
                        if (!file.createNewFile()) throw new IOException("Duplicate eSpeak data file");
                        try (FileOutputStream out = new FileOutputStream(file)) {
                            int n; while ((n = zip.read(buf)) != -1) {
                                checkCancelled(cancel); total += n; if (total > 128L * 1024 * 1024) throw new IOException("eSpeak data exceeds size limit");
                                out.write(buf, 0, n);
                            }
                            out.getFD().sync();
                        }
                    }
                    zip.closeEntry();
                }
            }
            File data = new File(stage, "espeak-ng-data");
            if (!new File(data, "en_dict").isFile() || !new File(data, "phondata").isFile()) throw new IOException("Incomplete eSpeak voice data");
            if (!archive.delete()) throw new IOException("Cannot remove temporary eSpeak archive");
            checkCancelled(cancel);
            replaceDirectory(stage, target);
        } catch (IOException e) {
            if (e instanceof java.io.FileNotFoundException) throw new IOException("eSpeak data not packaged in APK; rebuild with provisioned Android assets", e);
            throw e;
        } finally { deleteTree(stage); }
    }

    /** Add the known duration output to the exact SHA-verified Leokani graph.
     * The pinned source and resulting graph are checked byte-for-byte by SHA-256.
     */
    private static void patchLeokani(File source, File destination, AtomicBoolean cancel) throws IOException {
        checkCancelled(cancel);
        byte[] original = Files.readAllBytes(source.toPath());
        if (original.length > 16 * 1024 * 1024) throw new IOException("Unexpected Leokani model size");
        byte[] valueInfo = fromHex("0a102f4d756c5f31385f6f75747075745f3012080a06080712020a00");
        ByteArrayOutputStream add = new ByteArrayOutputStream();
        add.write(0x62); writeVarint(add, valueInfo.length); add.write(valueInfo);
        byte[] extension = add.toByteArray();
        int position = 0; boolean found = false;
        ByteArrayOutputStream result = new ByteArrayOutputStream(original.length + extension.length + 8);
        while (position < original.length) {
            int fieldStart = position;
            long[] key = readVarint(original, position); position = (int) key[1];
            int field = (int) (key[0] >>> 3), wire = (int) (key[0] & 7);
            if (wire == 2) {
                int lengthStart = position;
                long[] length = readVarint(original, position); position = (int) length[1];
                if (length[0] < 0 || length[0] > original.length - position) throw new IOException("Invalid ONNX graph length");
                int end = position + (int) length[0];
                if (field == 7) {
                    if (found) throw new IOException("Duplicate ONNX graph"); found = true;
                    result.write(original, fieldStart, lengthStart - fieldStart);
                    writeVarint(result, length[0] + extension.length);
                    result.write(original, position, (int) length[0]); result.write(extension);
                } else result.write(original, fieldStart, end - fieldStart);
                position = end;
            } else {
                if (wire == 0) position = (int) readVarint(original, position)[1];
                else if (wire == 1) position += 8;
                else if (wire == 5) position += 4;
                else throw new IOException("Unsupported ONNX wire type");
                if (position > original.length) throw new IOException("Truncated ONNX model");
                result.write(original, fieldStart, position - fieldStart);
            }
        }
        if (!found) throw new IOException("ONNX graph missing");
        byte[] patched = result.toByteArray();
        if (!ALIGNED_HASH.equals(hex(digest().digest(patched)))) throw new IOException("Instrumented ONNX checksum mismatch");
        checkCancelled(cancel);
        File part = new File(destination.getParentFile(), destination.getName() + ".part");
        try (FileOutputStream out = new FileOutputStream(part)) { out.write(patched); out.getFD().sync(); }
        checkCancelled(cancel);
        if (!part.renameTo(destination)) throw new IOException("Cannot finalize instrumented model");
    }

    private static long[] readVarint(byte[] bytes, int offset) throws IOException {
        long value = 0; int shift = 0;
        while (offset < bytes.length && shift < 64) {
            int b = bytes[offset++] & 255; value |= (long) (b & 127) << shift;
            if ((b & 128) == 0) return new long[] { value, offset };
            shift += 7;
        }
        throw new IOException("Invalid protobuf varint");
    }
    private static void writeVarint(ByteArrayOutputStream out, long value) {
        while (value > 127) { out.write((int) (value & 127) | 128); value >>>= 7; }
        out.write((int) value);
    }
    private static byte[] fromHex(String text) {
        byte[] value = new byte[text.length()/2];
        for (int i=0; i<value.length; i++) value[i] = (byte) Integer.parseInt(text.substring(i*2, i*2+2), 16);
        return value;
    }
    private static MessageDigest digest() throws IOException {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException e) { throw new IOException("SHA-256 unavailable", e); }
    }
    private static String hex(byte[] data) {
        final char[] alphabet = "0123456789abcdef".toCharArray(); char[] out = new char[data.length * 2];
        for (int i=0; i<data.length; i++) { out[2*i] = alphabet[(data[i] >>> 4) & 15]; out[2*i+1] = alphabet[data[i] & 15]; }
        return new String(out);
    }
    private static void checkCancelled(AtomicBoolean cancel) throws IOException {
        if (cancel.get() || Thread.currentThread().isInterrupted()) throw new IOException("Model installation cancelled");
    }
    private static void replaceDirectory(File stage, File target) throws IOException {
        ModelDirectorySwap.replace(stage, target, ModelInstaller::deleteTree);
    }
    private static void deleteTree(File root) {
        if (root == null || !root.exists()) return;
        File[] children = root.listFiles(); if (children != null) for (File child : children) deleteTree(child);
        root.delete();
    }
}
