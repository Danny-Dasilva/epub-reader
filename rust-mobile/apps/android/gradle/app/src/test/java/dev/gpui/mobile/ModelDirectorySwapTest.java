package dev.gpui.mobile;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.UUID;

/** Filesystem regression for an interrupted model-directory replacement. */
public final class ModelDirectorySwapTest {
    public static void main(String[] args) throws Exception {
        Path root = Files.createTempDirectory("narrator-model-recovery-");
        Path target = root.resolve("phonon-31m-en");
        Path backup = root.resolve(".phonon-31m-en-backup-" + UUID.randomUUID());
        Files.createDirectory(backup);
        Files.writeString(backup.resolve("model"), "previous verified model");
        Path stage = Files.createDirectory(root.resolve(".phonon-31m-en-incomplete"));
        Files.writeString(stage.resolve("model"), "partial download");
        ModelDirectorySwap.recover(target.toFile());
        if (!Files.readString(target.resolve("model")).equals("previous verified model"))
            throw new AssertionError("previous model not restored");
        if (!Files.exists(stage.resolve("model"))) throw new AssertionError("unrelated stage changed");

        Path stale = Files.createDirectory(root.resolve(".phonon-31m-en-backup-" + UUID.randomUUID()));
        Files.writeString(stale.resolve("model"), "stale model");
        ModelDirectorySwap.recover(target.toFile());
        if (!Files.readString(target.resolve("model")).equals("previous verified model"))
            throw new AssertionError("existing target was replaced");

        Path missing = root.resolve("wav2vec2-ctc");
        Path first = Files.createDirectory(root.resolve(".wav2vec2-ctc-backup-" + UUID.randomUUID()));
        Path second = Files.createDirectory(root.resolve(".wav2vec2-ctc-backup-" + UUID.randomUUID()));
        try {
            ModelDirectorySwap.recover(missing.toFile());
            throw new AssertionError("ambiguous backups must not be guessed");
        } catch (IOException expected) {
            if (!Files.isDirectory(first) || !Files.isDirectory(second) || Files.exists(missing))
                throw new AssertionError("ambiguous recovery changed files");
        }
        System.out.println("Model backup recovery tests passed");
    }
}
