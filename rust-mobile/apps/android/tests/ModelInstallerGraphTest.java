import java.io.File;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicBoolean;

/** Host-side graph patch regression test; requires Android API stubs on classpath. */
public final class ModelInstallerGraphTest {
    public static void main(String[] args) throws Exception {
        if (args.length != 3) throw new IllegalArgumentException("ORIGINAL.onnx ALIGNED.onnx TEMP_DIR");
        Method patch = Class.forName("dev.gpui.mobile.ModelInstaller").getDeclaredMethod(
            "patchLeokani", File.class, File.class, AtomicBoolean.class);
        patch.setAccessible(true);
        File output = new File(args[2], "patched.onnx");
        patch.invoke(null, new File(args[0]), output, new AtomicBoolean(false));
        if (!Arrays.equals(Files.readAllBytes(output.toPath()), Files.readAllBytes(new File(args[1]).toPath())))
            throw new AssertionError("Instrumented graph differs from reference");
        File cancelled = new File(args[2], "cancelled.onnx");
        try { patch.invoke(null, new File(args[0]), cancelled, new AtomicBoolean(true)); throw new AssertionError("Expected cancellation"); }
        catch (InvocationTargetException e) { if (!(e.getCause() instanceof IOException)) throw e; }
        if (cancelled.exists()) throw new AssertionError("Cancelled graph was published");
        byte[] broken = Files.readAllBytes(new File(args[0]).toPath()); broken[broken.length - 1] ^= 1;
        File altered = new File(args[2], "altered.onnx"); Files.write(altered.toPath(), broken);
        File rejected = new File(args[2], "rejected.onnx");
        try { patch.invoke(null, altered, rejected, new AtomicBoolean(false)); throw new AssertionError("Expected checksum rejection"); }
        catch (InvocationTargetException e) { if (!(e.getCause() instanceof IOException)) throw e; }
        if (rejected.exists()) throw new AssertionError("Invalid graph was published");
        System.out.println("Graph equivalence, cancellation and altered-output rejection passed.");
    }
}
