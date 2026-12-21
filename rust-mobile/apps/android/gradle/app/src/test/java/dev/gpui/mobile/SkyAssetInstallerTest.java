package dev.gpui.mobile;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicBoolean;

public final class SkyAssetInstallerTest {
    public static void main(String[] args) throws Exception {
        Path root = Files.createTempDirectory("narrator-sky-install-");
        Path target = Files.createDirectory(root.resolve("sky-v3"));
        Files.writeString(target.resolve("old"), "keep");
        byte[] data = "abc".getBytes(StandardCharsets.UTF_8);
        SkyAssetInstaller.Asset good = new SkyAssetInstaller.Asset("onnx/test", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        SkyAssetInstaller.Opener opener = ignored -> new ByteArrayInputStream(data);
        try {
            SkyAssetInstaller.install(root.toFile(), opener, new AtomicBoolean(), null,
                new SkyAssetInstaller.Asset[] {new SkyAssetInstaller.Asset("onnx/test", "bad")});
            throw new AssertionError("corruption accepted");
        } catch (IOException expected) { }
        if (!Files.exists(target.resolve("old"))) throw new AssertionError("failure replaced old model");
        AtomicBoolean cancelled = new AtomicBoolean();
        try {
            SkyAssetInstaller.install(root.toFile(), opener, cancelled, bytes -> cancelled.set(true),
                new SkyAssetInstaller.Asset[] {good});
            throw new AssertionError("cancellation ignored");
        } catch (IOException expected) { }
        if (!Files.exists(target.resolve("old"))) throw new AssertionError("cancel replaced old model");
        try {
            SkyAssetInstaller.install(root.toFile(), opener, new AtomicBoolean(), null,
                new SkyAssetInstaller.Asset[] {new SkyAssetInstaller.Asset("../escape", good.sha256)});
            throw new AssertionError("path traversal accepted");
        } catch (IOException expected) { }
        ArrayList<Long> copied = new ArrayList<>();
        SkyAssetInstaller.install(root.toFile(), opener, new AtomicBoolean(), new SkyAssetInstaller.Progress() {
            public void copied(long bytes) { copied.add(bytes); }
            public void saving(long bytes) {
                if (!copied.equals(Arrays.asList(3L, 6L)) || bytes != 6) throw new AssertionError(copied);
                copied.add(bytes);
            }
        }, new SkyAssetInstaller.Asset[] {good, new SkyAssetInstaller.Asset("onnx/second", good.sha256)});
        if (copied.size() != 3) throw new AssertionError("missing save phase");
        if (!Files.readString(target.resolve("onnx/test")).equals("abc") || Files.exists(target.resolve("old")))
            throw new AssertionError("verified replacement failed");
        try (java.util.stream.Stream<Path> entries = Files.list(root)) {
            if (entries.count() != 1) throw new AssertionError("staging or backup was left behind");
        }
        if (args.length > 0) {
            Path assets = Path.of(args[0]);
            SkyAssetInstaller.install(root.toFile(), name -> Files.newInputStream(assets.resolve(name)),
                new AtomicBoolean(), null, SkyAssetInstaller.ASSETS);
            if (!Files.isRegularFile(target.resolve("onnx/decode.onnx")) || Files.exists(target.resolve("onnx/test")))
                throw new AssertionError("real model replacement failed");
        }
        try (java.util.stream.Stream<Path> paths = Files.walk(root)) {
            for (Path path : (Iterable<Path>) paths.sorted(java.util.Comparator.reverseOrder())::iterator) Files.delete(path);
        }
        System.out.println("Sky asset installation tests passed");
    }
}
