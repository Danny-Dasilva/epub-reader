package dev.gpui.mobile;

import java.io.File;
import java.io.IOException;
import java.util.UUID;
import java.util.function.Consumer;

/** Recover the old installed model if the process dies during replacement. */
final class ModelDirectorySwap {
    static synchronized void recover(File target) throws IOException {
        if (target.exists()) return;
        File parent = target.getParentFile();
        if (parent == null || !parent.isDirectory()) return;
        File[] files = parent.listFiles();
        if (files == null) throw new IOException("Cannot inspect model backups");
        String prefix = "." + target.getName() + "-backup-";
        File found = null;
        for (File file : files) {
            if (!file.isDirectory() || !file.getName().startsWith(prefix)) continue;
            try { UUID.fromString(file.getName().substring(prefix.length())); }
            catch (IllegalArgumentException error) { continue; }
            if (found != null) throw new IOException("Multiple model backups require manual recovery");
            found = file;
        }
        if (found != null && !found.renameTo(target))
            throw new IOException("Cannot restore previous model from " + found);
    }

    static synchronized void replace(File stage, File target, Consumer<File> deleteTree) throws IOException {
        // A previous process may have died after moving the installed model.
        recover(target);
        File backup = new File(target.getParentFile(), "." + target.getName() + "-backup-" + UUID.randomUUID());
        boolean hadTarget = target.exists();
        if (hadTarget && !target.renameTo(backup)) throw new IOException("Cannot back up existing model");
        if (!stage.renameTo(target)) {
            if (hadTarget && !backup.renameTo(target)) throw new IOException("Model install failed and backup could not be restored: " + backup);
            throw new IOException("Cannot install verified model");
        }
        if (hadTarget) deleteTree.accept(backup);
    }

    private ModelDirectorySwap() {}
}
