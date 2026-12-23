package dev.gpui.mobile;

/** Release versions are major.minor.build; build.gradle.kts derives the same version code. */
final class AppVersion {
    private AppVersion() {}

    /** The Android version code of a release name such as 0.2.14, or 0 if it is not one. */
    static int code(String name) {
        String[] parts = name.split("\\.", -1);
        if (parts.length != 3) return 0;
        int[] value = new int[3];
        for (int i = 0; i < 3; i++) {
            if (!parts[i].matches("[0-9]{1,5}")) return 0;
            value[i] = Integer.parseInt(parts[i]);
        }
        if (value[0] > 200 || value[1] > 99 || value[2] > 99_999) return 0;
        return value[0] * 10_000_000 + value[1] * 100_000 + value[2];
    }
}
