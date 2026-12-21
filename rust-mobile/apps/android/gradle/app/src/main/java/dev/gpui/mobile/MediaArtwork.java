package dev.gpui.mobile;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.util.Base64;
import java.io.ByteArrayOutputStream;

/** Decode untrusted EPUB covers away from the playback and UI threads. */
final class MediaArtwork {
    static final int MAX_DATA_URL_CHARS = 8 * 1024 * 1024;
    private static final int MAX_SOURCE_DIMENSION = 65536;
    private static final int THUMBNAIL_SIZE = 256;
    private static final int MAX_RESULT_BYTES = 128 * 1024;

    static byte[] thumbnail(String dataUrl) {
        if (dataUrl == null || dataUrl.length() > MAX_DATA_URL_CHARS
                || !dataUrl.regionMatches(true, 0, "data:image/", 0, 11)) return null;
        int comma = dataUrl.indexOf(',');
        if (comma < 0 || comma > 100 || !dataUrl.substring(0, comma).toLowerCase(java.util.Locale.ROOT).endsWith(";base64")) return null;
        Bitmap source = null, thumbnail = null;
        try {
            byte[] encoded = Base64.decode(dataUrl.substring(comma + 1), Base64.DEFAULT);
            BitmapFactory.Options bounds = new BitmapFactory.Options();
            bounds.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(encoded, 0, encoded.length, bounds);
            int width = bounds.outWidth, height = bounds.outHeight;
            if (width <= 0 || height <= 0 || width > MAX_SOURCE_DIMENSION || height > MAX_SOURCE_DIMENSION) return null;
            BitmapFactory.Options options = new BitmapFactory.Options();
            options.inSampleSize = 1;
            while (Math.max(width, height) / options.inSampleSize > THUMBNAIL_SIZE * 2) options.inSampleSize *= 2;
            source = BitmapFactory.decodeByteArray(encoded, 0, encoded.length, options);
            if (source == null) return null;
            float scale = Math.min(1f, (float) THUMBNAIL_SIZE / Math.max(source.getWidth(), source.getHeight()));
            thumbnail = Bitmap.createScaledBitmap(source, Math.max(1, Math.round(source.getWidth() * scale)),
                    Math.max(1, Math.round(source.getHeight() * scale)), true);
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            if (!thumbnail.compress(Bitmap.CompressFormat.JPEG, 80, bytes) || bytes.size() > MAX_RESULT_BYTES) return null;
            return bytes.toByteArray();
        } catch (IllegalArgumentException | OutOfMemoryError error) {
            return null;
        } finally {
            if (thumbnail != null && thumbnail != source) thumbnail.recycle();
            if (source != null) source.recycle();
        }
    }

    /** Decode an app-private staged cover without retaining the source image in memory. */
    static byte[] thumbnailFile(String path) {
        if (path == null || path.isEmpty()) return null;
        Bitmap source = null, thumbnail = null;
        try {
            BitmapFactory.Options bounds = new BitmapFactory.Options();
            bounds.inJustDecodeBounds = true;
            BitmapFactory.decodeFile(path, bounds);
            int width = bounds.outWidth, height = bounds.outHeight;
            if (width <= 0 || height <= 0 || width > MAX_SOURCE_DIMENSION || height > MAX_SOURCE_DIMENSION) return null;
            BitmapFactory.Options options = new BitmapFactory.Options();
            options.inSampleSize = 1;
            while (Math.max(width, height) / options.inSampleSize > THUMBNAIL_SIZE * 2) options.inSampleSize *= 2;
            source = BitmapFactory.decodeFile(path, options);
            if (source == null) return null;
            float scale = Math.min(1f, (float) THUMBNAIL_SIZE / Math.max(source.getWidth(), source.getHeight()));
            thumbnail = Bitmap.createScaledBitmap(source, Math.max(1, Math.round(source.getWidth() * scale)),
                    Math.max(1, Math.round(source.getHeight() * scale)), true);
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            if (!thumbnail.compress(Bitmap.CompressFormat.JPEG, 80, bytes) || bytes.size() > MAX_RESULT_BYTES) return null;
            return bytes.toByteArray();
        } catch (RuntimeException | OutOfMemoryError error) {
            return null;
        } finally {
            if (thumbnail != null && thumbnail != source) thumbnail.recycle();
            if (source != null) source.recycle();
        }
    }
    private MediaArtwork() {}
}
