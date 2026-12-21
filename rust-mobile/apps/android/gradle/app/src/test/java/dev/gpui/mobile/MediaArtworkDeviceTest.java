package dev.gpui.mobile;

import android.graphics.BitmapFactory;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;

/** Silent app_process smoke test for file-based Android thumbnail decoding. */
public final class MediaArtworkDeviceTest {
    public static void main(String[] args) throws Exception {
        File source = new File(args[0]);
        File large = File.createTempFile("narrator-artwork-test-", ".png", source.getParentFile());
        try {
            try (FileInputStream in = new FileInputStream(source); FileOutputStream out = new FileOutputStream(large)) {
                byte[] buffer = new byte[65536]; int count;
                while ((count = in.read(buffer)) != -1) out.write(buffer, 0, count);
                byte[] padding = new byte[65536];
                for (int i = 0; i < 97; i++) out.write(padding);
            }
            if (large.length() <= 5L * 1024 * 1024) throw new AssertionError("fixture is too small");
            byte[] result = MediaArtwork.thumbnailFile(large.getAbsolutePath());
            if (result == null || result.length < 3 || (result[0] & 255) != 255 || (result[1] & 255) != 216)
                throw new AssertionError("large image did not produce JPEG");
            BitmapFactory.Options options = new BitmapFactory.Options(); options.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(result, 0, result.length, options);
            if (options.outWidth <= 0 || options.outHeight <= 0 || options.outWidth > 256 || options.outHeight > 256)
                throw new AssertionError("invalid thumbnail dimensions");
            if (MediaArtwork.thumbnailFile(large.getAbsolutePath() + ".missing") != null)
                throw new AssertionError("missing image accepted");
            System.out.println("Large file thumbnail passed: " + options.outWidth + "x" + options.outHeight);
        } finally { if (!large.delete()) throw new AssertionError("could not remove temporary image"); }
    }
}
