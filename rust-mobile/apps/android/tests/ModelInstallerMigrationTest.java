import java.io.File;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;

/** Host-only test for the installer's existing model-directory replacement. */
public final class ModelInstallerMigrationTest {
    public static void main(String[] args) throws Exception {
        Path root = Files.createTempDirectory(Path.of(args[0]), "migration-");
        Path target = root.resolve("wav2vec2-ctc"), stage = root.resolve("staged"), other = root.resolve("other");
        Files.createDirectory(target); Files.createDirectory(stage);
        Files.writeString(target.resolve("model_int8.onnx"), "signed-model");
        Files.writeString(stage.resolve("model_int8.onnx"), "verified-unsigned-model");
        Files.writeString(other, "unrelated-user-data");
        Class<?> installer = Class.forName("dev.gpui.mobile.ModelInstaller");
        Method replace = installer.getDeclaredMethod("replaceDirectory", File.class, File.class);
        replace.setAccessible(true);
        replace.invoke(null, stage.toFile(), target.toFile());
        if (!Files.readString(target.resolve("model_int8.onnx")).equals("verified-unsigned-model")
                || !Files.readString(other).equals("unrelated-user-data"))
            throw new AssertionError("model replacement or unrelated file preservation failed");
        try {
            replace.invoke(null, root.resolve("missing-stage").toFile(), target.toFile());
            throw new AssertionError("missing stage should fail");
        } catch (InvocationTargetException expected) {
            if (!(expected.getCause() instanceof java.io.IOException)) throw expected;
        }
        if (!Files.readString(target.resolve("model_int8.onnx")).equals("verified-unsigned-model"))
            throw new AssertionError("failed update did not restore the previous model");
        System.out.println("Model migration replacement and failure rollback passed");
    }
}
