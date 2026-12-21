package dev.gpui.mobile;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Base64;

/** Standalone host test; execute with javac/java. */
public final class BenchmarkLogChunksTest {
    public static void main(String[] args) throws Exception {
        String text = "é🐈".repeat(1000);
        byte[] original = text.getBytes(StandardCharsets.UTF_8);
        BenchmarkLogChunks chunks = new BenchmarkLogChunks(original);
        if (chunks.count != (original.length + 1023) / 1024) throw new AssertionError();
        ByteArrayOutputStream result = new ByteArrayOutputStream();
        for (int i = 0; i < chunks.count; i++) {
            String encoded = chunks.part(i);
            if (encoded.length() > 1368) throw new AssertionError();
            result.write(Base64.getDecoder().decode(encoded));
        }
        if (!Arrays.equals(original, result.toByteArray())) throw new AssertionError();
        byte[] digest = MessageDigest.getInstance("SHA-256").digest(original);
        StringBuilder expected = new StringBuilder();
        for (byte b : digest) expected.append(String.format("%02x", b & 255));
        if (!expected.toString().equals(chunks.sha256)) throw new AssertionError();
        try { chunks.part(chunks.count); throw new AssertionError(); }
        catch (IndexOutOfBoundsException expectedError) { }
        try { new BenchmarkLogChunks(new byte[BenchmarkLogChunks.MAX_BYTES + 1]); throw new AssertionError(); }
        catch (IllegalArgumentException expectedError) { }
    }
}
