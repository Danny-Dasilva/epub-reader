package dev.gpui.mobile;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicBoolean;

/** Install a pinned set of bundled assets without replacing a working model on failure. */
final class SkyAssetInstaller {
    interface Opener { InputStream open(String name) throws IOException; }
    interface Progress {
        void copied(long bytes);
        default void saving(long bytes) { }
    }
    static final class Asset {
        final String name, sha256;
        Asset(String name, String sha256) { this.name = name; this.sha256 = sha256; }
    }
    static final Asset[] ASSETS = {
        new Asset("config.json", "9a1a4c62016ba36d7952e1472da9c772055119d479ab1d25c6570271bf232eb3"),
        new Asset("symbols.json", "69d6d41a0b4e0392f897d3a186f3059f498c0ac16b9b411ec6fd428fc16e0de3"),
        new Asset("frontend.json", "c44719439ab2e6d9500efb46fc2674d9c1204116842f3606ece66db8f9634314"),
        new Asset("LICENSE", "12c48c640d1d0baf158d45175a4238b9227c71c77f50b0d15791b8efc08cd793"),
        new Asset("THIRD_PARTY_NOTICES.md", "2ead63b7d9cddd6c1d12a96d88de0ade6fd3eabd1278825c0a3a2c1d3647ab4b"),
        new Asset("onnx/duration.onnx", "24a79171f37c63123de067b87eb223dcc0d79dfa9ece5a05f4fe43a2de023af7"),
        new Asset("onnx/decode.onnx", "f812a3cc4af764a5c84dcc5660673bdbb5a0a8365e523466af67b2113c8c5526"),
    };
    private static final long MAX_FILE_BYTES = 160L * 1024 * 1024;

    static void install(File root, Opener opener, AtomicBoolean cancelled, Progress progress, Asset[] assets) throws IOException {
        install(root, opener, cancelled, progress, assets, "sky-v3");
    }

    static void install(File root, Opener opener, AtomicBoolean cancelled, Progress progress, Asset[] assets, String name) throws IOException {
        if (!root.isDirectory() && !root.mkdirs()) throw new IOException("Cannot create model directory");
        File target = new File(root, name);
        ModelDirectorySwap.recover(target);
        File stage = new File(root, "." + name + "-" + UUID.randomUUID());
        if (!stage.mkdir()) throw new IOException("Cannot create Sky staging directory");
        try {
            String allowedRoot = stage.getCanonicalPath() + File.separator;
            long copied = 0;
            for (Asset asset : assets) {
                checkCancelled(cancelled);
                File output = new File(stage, asset.name);
                if (!output.getCanonicalPath().startsWith(allowedRoot)) throw new IOException("Invalid Sky asset path");
                File parent = output.getParentFile();
                if (!parent.isDirectory() && !parent.mkdirs()) throw new IOException("Cannot create Sky asset directory");
                if (!output.createNewFile()) throw new IOException("Duplicate Sky asset");
                MessageDigest digest;
                try { digest = MessageDigest.getInstance("SHA-256"); }
                catch (NoSuchAlgorithmException error) { throw new IOException("SHA-256 unavailable", error); }
                long count = 0;
                try (InputStream in = new BufferedInputStream(opener.open(name + "/" + asset.name));
                     FileOutputStream raw = new FileOutputStream(output);
                     BufferedOutputStream out = new BufferedOutputStream(raw)) {
                    byte[] buffer = new byte[65536]; int read;
                    while ((read = in.read(buffer)) != -1) {
                        checkCancelled(cancelled);
                        count += read;
                        if (count > MAX_FILE_BYTES) throw new IOException("Sky asset exceeds size limit");
                        digest.update(buffer, 0, read); out.write(buffer, 0, read);
                        if (progress != null) progress.copied(copied + count);
                    }
                    out.flush(); raw.getFD().sync();
                }
                StringBuilder actual = new StringBuilder(64);
                for (byte b : digest.digest()) actual.append(String.format(java.util.Locale.ROOT, "%02x", b & 255));
                if (!asset.sha256.equals(actual.toString())) throw new IOException("Checksum mismatch for " + asset.name);
                copied += count;
            }
            checkCancelled(cancelled);
            if (progress != null) progress.saving(copied);
            ModelDirectorySwap.replace(stage, target, SkyAssetInstaller::deleteTree);
        } finally { deleteTree(stage); }
    }
    private static void checkCancelled(AtomicBoolean cancelled) throws IOException {
        if (cancelled.get() || Thread.currentThread().isInterrupted()) throw new IOException("Model installation cancelled");
    }
    private static void deleteTree(File file) {
        if (file == null || !file.exists()) return;
        File[] children = file.listFiles();
        if (children != null) for (File child : children) deleteTree(child);
        file.delete();
    }
    private SkyAssetInstaller() {}
}
