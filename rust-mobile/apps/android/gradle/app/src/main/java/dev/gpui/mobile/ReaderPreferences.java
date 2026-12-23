package dev.gpui.mobile;

import android.app.Activity;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.os.Build;
import android.view.View;
import android.view.WindowInsetsController;

/** Small reader preferences kept separately from imported book data. */
public final class ReaderPreferences {
    private static final int MIN_TEXT_SIZE = 14;
    private static final int MAX_TEXT_SIZE = 30;
    private static final int DEFAULT_TEXT_SIZE = 20;

    /** Format a projected finish using the device locale, zone and 12/24-hour preference. */
    public static String estimatedFinishTime(Activity activity, long remainingSeconds) {
        long now = System.currentTimeMillis();
        if (now < 0 || remainingSeconds <= 0 || remainingSeconds > (Long.MAX_VALUE - now) / 1000) return null;
        long finishMillis = now + remainingSeconds * 1000;
        return android.text.format.DateFormat.getTimeFormat(activity).format(new java.util.Date(finishMillis));
    }

    public static int generationSpeed(Activity activity) {
        int value = activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getInt("generation_speed_percent", 105);
        return validGenerationSpeed(value) ? value : 105;
    }

    public static boolean setGenerationSpeed(Activity activity, int value) {
        if (!validGenerationSpeed(value)) return false;
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putInt("generation_speed_percent", value).apply();
        return true;
    }

    private static boolean validGenerationSpeed(int value) {
        return value == 90 || value == 100 || value == 105 || value == 110 || value == 125 || value == 150;
    }

    public static boolean backgroundPlayback(Context context) {
        return context.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getBoolean("background_playback", true);
    }

    public static void setBackgroundPlayback(Activity activity, boolean value) {
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putBoolean("background_playback", value).apply();
    }

    public static boolean preciseWordTiming(Activity activity) {
        return activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getBoolean("precise_word_timing", true);
    }

    public static void setPreciseWordTiming(Activity activity, boolean value) {
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putBoolean("precise_word_timing", value).apply();
    }

    public static boolean followReading(Activity activity) {
        return activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getBoolean("follow_reading", true);
    }

    public static void setFollowReading(Activity activity, boolean value) {
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putBoolean("follow_reading", value).apply();
    }

    public static boolean followAtTop(Activity activity) {
        return activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getBoolean("follow_at_top", false);
    }

    public static void setFollowAtTop(Activity activity, boolean value) {
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putBoolean("follow_at_top", value).apply();
    }

    /** Apply explicitly selected imported follow settings as one preference edit. */
    public static void setFollowSettings(Activity activity, boolean enabled, boolean atTop) {
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE).edit()
                .putBoolean("follow_reading", enabled).putBoolean("follow_at_top", atTop).apply();
    }

    public static int textSize(Activity activity) {
        int value = activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getInt("reading_text_size", DEFAULT_TEXT_SIZE);
        return value >= MIN_TEXT_SIZE && value <= MAX_TEXT_SIZE ? value : DEFAULT_TEXT_SIZE;
    }

    public static void setTextSize(Activity activity, int value) {
        if (value < MIN_TEXT_SIZE || value > MAX_TEXT_SIZE) return;
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putInt("reading_text_size", value).apply();
    }

    public static String theme(Activity activity) {
        String value = activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getString("reading_theme", "dark");
        String theme = "system".equals(value) ? (systemDark(activity) ? "dark" : "light")
                : "sepia".equals(value) || "light".equals(value) ? value : "dark";
        applySystemBars(activity, theme);
        return theme;
    }

    public static boolean themeFollowsSystem(Activity activity) {
        return "system".equals(activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .getString("reading_theme", "dark"));
    }

    static boolean systemDark(Context context) {
        return (context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
    }

    public static void setTheme(Activity activity, String value) {
        if (!"dark".equals(value) && !"sepia".equals(value) && !"light".equals(value) && !"system".equals(value)) return;
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putString("reading_theme", value).apply();
        theme(activity);
    }

    /** Apply explicitly selected imported appearance as one preference edit. */
    public static boolean setAppearance(Activity activity, String theme, int size) {
        if ((!"dark".equals(theme) && !"sepia".equals(theme) && !"light".equals(theme))
                || size < MIN_TEXT_SIZE || size > MAX_TEXT_SIZE) return false;
        activity.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE)
                .edit().putString("reading_theme", theme).putInt("reading_text_size", size).apply();
        applySystemBars(activity, theme);
        return true;
    }

    private static void applySystemBars(Activity activity, String theme) {
        boolean lightBackground = !"dark".equals(theme);
        activity.runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController controller = activity.getWindow().getInsetsController();
                if (controller != null) {
                    int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                            | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                    controller.setSystemBarsAppearance(lightBackground ? mask : 0, mask);
                }
            } else {
                View decor = activity.getWindow().getDecorView();
                int mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                int flags = decor.getSystemUiVisibility();
                decor.setSystemUiVisibility(lightBackground ? flags | mask : flags & ~mask);
            }
        });
    }

    /** Settings that a backup carries. Everything else belongs to this device. */
    private static final String[] PORTABLE = {"reading_theme", "reading_text_size", "follow_reading", "follow_at_top",
            "background_playback", "precise_word_timing", "generation_speed_percent", "playback_speed_percent", "voice"};

    static String exported(Context context) {
        java.util.Map<String, ?> saved = context.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE).getAll();
        org.json.JSONObject settings = new org.json.JSONObject();
        try { for (String key : PORTABLE) if (saved.containsKey(key)) settings.put(key, saved.get(key)); }
        catch (org.json.JSONException error) { throw new IllegalStateException(error); }
        return settings.toString();
    }

    /** Values are checked again wherever they are read, as they are for every start. */
    static void restore(Context context, String text) {
        SharedPreferences.Editor edit = context.getSharedPreferences("narrator_settings", Context.MODE_PRIVATE).edit();
        try {
            org.json.JSONObject settings = new org.json.JSONObject(text);
            for (String key : PORTABLE) {
                Object value = settings.opt(key);
                boolean number = key.endsWith("_percent") || key.endsWith("_size");
                boolean name = key.equals("reading_theme") || key.equals("voice");
                if (number && value instanceof Integer) edit.putInt(key, (Integer) value);
                else if (name && value instanceof String && ((String) value).length() < 100) edit.putString(key, (String) value);
                else if (!number && !name && value instanceof Boolean) edit.putBoolean(key, (Boolean) value);
            }
        } catch (org.json.JSONException error) { return; }
        edit.commit();
    }

    private ReaderPreferences() {}
}
