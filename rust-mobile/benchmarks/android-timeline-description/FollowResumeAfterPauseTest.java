package test;

import android.view.accessibility.AccessibilityNodeInfo;
import com.android.uiautomator.core.UiObject;
import com.android.uiautomator.core.UiSelector;
import com.android.uiautomator.testrunner.UiAutomatorTestCase;

/** Requires a staged voice and a long multi-paragraph disposable chapter. */
public final class FollowResumeAfterPauseTest extends UiAutomatorTestCase {
    static final class Node extends UiObject {
        Node(String label) { super(new UiSelector().description(label)); }
        AccessibilityNodeInfo find() { return findAccessibilityNodeInfo(5000); }
    }
    private AccessibilityNodeInfo require(String label) {
        AccessibilityNodeInfo node = new Node(label).find();
        if (node == null) throw new AssertionError("missing " + label);
        return node;
    }
    private void click(String label) {
        if (!require(label).performAction(AccessibilityNodeInfo.ACTION_CLICK)) throw new AssertionError("click rejected: " + label);
    }
    private int sentence() {
        AccessibilityNodeInfo.RangeInfo range = require("Chapter progress").getRangeInfo();
        if (range == null) throw new AssertionError("missing range");
        return (int) range.getCurrent();
    }
    private boolean mediaPlaying() throws Exception {
        Process process = Runtime.getRuntime().exec(new String[]{"dumpsys", "media_session"});
        StringBuilder text = new StringBuilder();
        try (java.io.BufferedReader reader = new java.io.BufferedReader(new java.io.InputStreamReader(process.getInputStream()))) {
            for (String line; (line = reader.readLine()) != null;) text.append(line).append('\n');
        }
        process.waitFor();
        int app = text.indexOf("package=app.narrator.reader");
        int state = app < 0 ? -1 : text.indexOf("state=PlaybackState", app);
        if (state < 0 || state - app > 2000) return false;
        int end = text.indexOf("\n", state);
        String line = text.substring(state, end < 0 ? text.length() : end);
        java.util.regex.Matcher position = java.util.regex.Pattern.compile("position=(\\d+)").matcher(line);
        return line.contains("PLAYING(3)") && position.find() && Long.parseLong(position.group(1)) > 0;
    }
    public void testResumeReleasesGraceWithoutImmediateScroll() throws Exception {
        click("Play");
        long startDeadline = System.currentTimeMillis() + 60000;
        while (System.currentTimeMillis() < startDeadline && !mediaPlaying()) sleep(250);
        if (!mediaPlaying()) throw new AssertionError("playback did not start");
        require("Pause playback");
        require("Follow on");
        if (!require("Book text").performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) throw new AssertionError("scroll rejected");
        require("Resume follow");
        click("Pause playback");
        require("Resume playback");
        int initial = sentence();
        sleep(500);
        click("Resume playback");
        require("Pause playback");
        sleep(2500);
        if (sentence() != initial) throw new AssertionError("sentence advanced before the grace period elapsed");
        require("Resume follow"); // timeout itself must not scroll
        long deadline = System.currentTimeMillis() + 45000;
        while (System.currentTimeMillis() < deadline) {
            int current = sentence();
            if (current > initial) {
                require("Follow on");
                System.out.println("PASS followed first advance after pause/resume " + initial + " -> " + current);
                return;
            }
            sleep(100);
        }
        throw new AssertionError("sentence did not advance");
    }
}
