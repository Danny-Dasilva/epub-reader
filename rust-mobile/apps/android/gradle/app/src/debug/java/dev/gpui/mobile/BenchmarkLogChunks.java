package dev.gpui.mobile;

import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Base64;

/** Bounded wire format for debug logcat messages. No Android dependency. */
final class BenchmarkLogChunks {
    static final int DIRECT_BYTES = 2800;
    static final int CHUNK_BYTES = 1024;
    static final int MAX_BYTES = 1024 * 1024;

    final byte[] bytes;
    final int count;
    final String sha256;

    BenchmarkLogChunks(byte[] json) {
        bytes = json;
        if (bytes.length > MAX_BYTES) throw new IllegalArgumentException("event exceeds transport limit");
        count = (bytes.length + CHUNK_BYTES - 1) / CHUNK_BYTES;
        try {
            byte[] hash = MessageDigest.getInstance("SHA-256").digest(bytes);
            char[] hex = "0123456789abcdef".toCharArray();
            StringBuilder result = new StringBuilder(64);
            for (byte b : hash) { result.append(hex[(b & 255) >>> 4]); result.append(hex[b & 15]); }
            sha256 = result.toString();
        } catch (NoSuchAlgorithmException impossible) {
            throw new IllegalStateException(impossible);
        }
    }

    String part(int index) {
        if (index < 0 || index >= count) throw new IndexOutOfBoundsException();
        int start = index * CHUNK_BYTES;
        int length = Math.min(CHUNK_BYTES, bytes.length - start);
        byte[] part = new byte[length];
        System.arraycopy(bytes, start, part, 0, length);
        return Base64.getEncoder().encodeToString(part);
    }
}
