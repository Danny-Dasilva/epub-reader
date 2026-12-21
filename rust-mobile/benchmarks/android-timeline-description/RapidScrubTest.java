package test;

import android.graphics.Rect;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import com.android.uiautomator.core.UiObject;
import com.android.uiautomator.core.UiSelector;
import com.android.uiautomator.testrunner.UiAutomatorTestCase;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RapidScrubTest extends UiAutomatorTestCase {
    private final Pattern target = Pattern.compile("Seek (\\d+) of (\\d+)");
    private int rapidOvershoots;

    AccessibilityNodeInfo named(String label) throws Exception {
        class Finder extends UiObject {
            Finder() { super(new UiSelector().description(label)); }
            AccessibilityNodeInfo get() { return findAccessibilityNodeInfo(8000); }
        }
        AccessibilityNodeInfo result = new Finder().get();
        if (result == null) throw new AssertionError("Missing " + label);
        return result;
    }
    String description(AccessibilityNodeInfo node) {
        CharSequence value = node.getStateDescription();
        return value == null ? "" : value.toString();
    }
    AccessibilityNodeInfo slider() throws Exception {
        return named("Chapter progress");
    }
    void motion(String action, int x, int y) throws Exception {
        Process proc = new ProcessBuilder("/system/bin/input", "motionevent", action,
                Integer.toString(x), Integer.toString(y)).start();
        if (proc.waitFor() != 0) throw new AssertionError("Unable to inject " + action);
    }
    void scrub(int percentStart, int percentEnd, long beforeMove, boolean commit) throws Exception {
        AccessibilityNodeInfo previous = slider();
        int committedBefore = (int) previous.getRangeInfo().getCurrent();
        Rect track = new Rect();
        previous.getBoundsInScreen(track);
        int from = track.left + track.width() * percentStart / 100;
        int to = track.left + track.width() * percentEnd / 100;
        int y = track.centerY();
        int total = (int) previous.getRangeInfo().getMax();
        int expected = 1 + (to - track.left) * total / track.width();
        motion("DOWN", from, y);
        try {
            if (beforeMove > 0) sleep(beforeMove);
            motion("MOVE", to, y);
            sleep(360);
            AccessibilityNodeInfo held = slider();
            String value = description(held);
            Matcher readout = target.matcher(value);
            if (!readout.find() || !value.contains("After seek"))
                throw new AssertionError("Held target or remaining time missing: " + value);
            int preview = Integer.parseInt(readout.group(1));
            if (held.getRangeInfo().getCurrent() != committedBefore)
                throw new AssertionError("Held seek changed the committed slider value: " + value);
            System.out.println("SCRUB wait_ms=" + beforeMove + " from=" + from + " to=" + to +
                    " expected=" + expected + " preview=" + preview + " release=" + commit + " " + value);
            if (preview != expected && beforeMove == 0 && !commit) {
                rapidOvershoots++;
            }
            if (beforeMove > 0 && preview != expected)
                throw new AssertionError("Paced preview received wrong coordinate");
            if (commit && preview != expected)
                throw new AssertionError("Preview disagrees with the release target");
        } finally {
            motion(commit ? "UP" : "CANCEL", to, y);
        }
        sleep(130);
        AccessibilityNodeInfo after = slider();
        float selected = after.getRangeInfo().getCurrent();
        if (description(after).contains("Seek ")) throw new AssertionError("Preview remains after event");
        if (commit) {
            if (selected < expected || selected > expected + 1)
                throw new AssertionError("Released selection " + selected + " at target " + expected);
            System.out.println("PASS release committed " + selected + " for target " + expected);
        } else if (selected != committedBefore) {
            throw new AssertionError("Cancel moved selection " + committedBefore + " to " + selected);
        }
    }
    private void awaitPrepared() throws Exception {
        long deadline = System.currentTimeMillis() + 100000;
        while (!description(slider()).contains("Prepared so far 24/24")) {
            if (System.currentTimeMillis() >= deadline) throw new AssertionError("Preparation did not finish");
            sleep(250);
        }
    }
    public void testRapidAndPacedTouch() throws Exception {
        awaitPrepared();
        for (int i = 0; i < 12; i++) {
            if (i % 2 == 0) scrub(15, 66, 0, false);
            else scrub(82, 25, 0, false);
        }
        scrub(15, 66, 1000, false);
        scrub(82, 25, 1000, false);
        scrub(15, 66, 0, true);
        if (rapidOvershoots != 0) throw new AssertionError("Rapid previews outside target: " + rapidOvershoots + "/12");
        System.out.println("PASS rapid previews outside target " + rapidOvershoots + "/12; cancel and release checks passed");
    }

    public void testKeyboardCancelsHeldSeek() throws Exception {
        com.android.uiautomator.core.Configurator.getInstance().setWaitForIdleTimeout(0);
        awaitPrepared();
        AccessibilityNodeInfo current = slider();
        float committed = current.getRangeInfo().getCurrent();
        Rect bounds = new Rect();
        current.getBoundsInScreen(bounds);
        int x = bounds.left + bounds.width() * 2 / 3;
        int y = bounds.centerY();
        motion("DOWN", x, y);
        boolean cancelled = false;
        try {
            long deadline = System.currentTimeMillis() + 4000;
            while (!target.matcher(description(slider())).find()) {
                if (System.currentTimeMillis() >= deadline) throw new AssertionError("Held seek preview did not appear");
                sleep(60);
            }
            if (!getUiDevice().pressKeyCode(KeyEvent.KEYCODE_ESCAPE)) throw new AssertionError("Escape injection failed");
            deadline = System.currentTimeMillis() + 2000;
            while (target.matcher(description(slider())).find()) {
                if (System.currentTimeMillis() >= deadline) throw new AssertionError("Escape did not clear the held seek");
                sleep(60);
            }
            cancelled = true;
        } finally {
            motion(cancelled ? "UP" : "CANCEL", x, y);
        }
        sleep(250);
        if (slider().getRangeInfo().getCurrent() != committed || !new UiObject(new UiSelector().description("Play")).exists()) {
            throw new AssertionError("Late release moved the position or started playback");
        }
        System.out.println("PASS Escape cleared the held seek and ignored release at sentence " + committed);
    }

    private void awaitSentence(float targetSentence) throws Exception {
        long deadline = System.currentTimeMillis() + 5000;
        do {
            if (slider().getRangeInfo().getCurrent() == targetSentence) return;
            sleep(50);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("Keyboard seek did not reach sentence " + targetSentence + ": " + description(slider()));
    }

    /** Open the typography fixture at the start of chapter one with local audio. */
    public void testDirectTapWithHiddenChapterTitle() throws Exception {
        com.android.uiautomator.core.Configurator.getInstance().setWaitForIdleTimeout(0);
        UiObject chapter = new UiObject(new UiSelector().description("Typography. Chapter 1 of 3"));
        UiObject play = new UiObject(new UiSelector().description("Play"));
        UiObject pause = new UiObject(new UiSelector().description("Pause playback"));
        UiObject resume = new UiObject(new UiSelector().description("Resume playback"));
        AccessibilityNodeInfo initial = slider();
        if (!chapter.exists() || !play.exists() || initial.getRangeInfo().getCurrent() != 1
                || initial.getRangeInfo().getMax() != 6) {
            throw new AssertionError("Open the prepared typography fixture at the first visible sentence");
        }
        int total = (int) initial.getRangeInfo().getMax();
        String coverage = "TTS " + total + "/" + total;
        long prepareDeadline = System.currentTimeMillis() + 90000;
        while (!description(slider()).contains(coverage)) {
            if (System.currentTimeMillis() >= prepareDeadline) throw new AssertionError("Audio preparation timed out");
            sleep(200);
        }
        Rect track = new Rect();
        slider().getBoundsInScreen(track);
        for (int sentence : new int[] {2, 4, 2, 5}) {
            int x = track.left + Math.round(track.width() * (sentence - 0.5f) / total);
            if (!getUiDevice().click(x, track.centerY())) throw new AssertionError("Could not tap the track");
            long deadline = System.currentTimeMillis() + 5000;
            AccessibilityNodeInfo selected;
            String readout;
            do {
                selected = slider();
                readout = description(selected);
                if (selected.getRangeInfo().getCurrent() == sentence && readout.contains("queued") && pause.exists()) break;
                if (System.currentTimeMillis() >= deadline) {
                    throw new AssertionError("Tap did not start playback at sentence " + sentence + ": " + readout);
                }
                sleep(40);
            } while (true);
            Rect actual = new Rect();
            selected.getBoundsInScreen(actual);
            if (!chapter.exists() || !track.equals(actual) || readout.contains("Seek ") || !readout.contains(coverage)) {
                throw new AssertionError("Tap changed the chapter, track or preparation readout: " + readout);
            }
            if (!pause.click() || !resume.waitForExists(5000)) throw new AssertionError("Could not pause after the tap");
            System.out.println("PASS direct tap selected sentence " + sentence + " with " + readout);
        }
    }

    private AccessibilityNodeInfo focusTrack() throws Exception {
        AccessibilityNodeInfo track = slider();
        if (!track.isFocused() && !track.performAction(AccessibilityNodeInfo.ACTION_FOCUS)) {
            throw new AssertionError("Could not focus the chapter track");
        }
        long deadline = System.currentTimeMillis() + 4000;
        while (!slider().isFocused()) {
            if (System.currentTimeMillis() >= deadline) throw new AssertionError("Chapter track did not receive keyboard focus");
            sleep(60);
        }
        return slider();
    }

    public void testKeyboardChapterBoundaries() throws Exception {
        com.android.uiautomator.core.Configurator.getInstance().setWaitForIdleTimeout(0);
        awaitPrepared();
        AccessibilityNodeInfo track = focusTrack();
        if (!getUiDevice().pressKeyCode(KeyEvent.KEYCODE_MOVE_END)) throw new AssertionError("End injection failed");
        awaitSentence(track.getRangeInfo().getMax());
        if (!getUiDevice().pressKeyCode(KeyEvent.KEYCODE_MOVE_HOME)) throw new AssertionError("Home injection failed");
        awaitSentence(1);
        System.out.println("PASS End and Home reached both chapter boundaries through the focused slider");
    }

    /** Use a 24-sentence fixture whose first stored sentence is a hidden duplicate title. */
    public void testKeyboardBoundaryWithHiddenTitle() throws Exception {
        com.android.uiautomator.core.Configurator.getInstance().setWaitForIdleTimeout(0);
        AccessibilityNodeInfo track = focusTrack();
        if (track.getRangeInfo().getCurrent() != 1 || track.getRangeInfo().getMax() != 23) {
            throw new AssertionError("The duplicate title must be outside the visible range");
        }
        UiObject play = new UiObject(new UiSelector().description("Play"));
        for (int key : new int[] {KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_MOVE_HOME}) {
            if (!getUiDevice().pressKeyCode(key)) throw new AssertionError("Key injection failed: " + key);
            sleep(250);
            if (slider().getRangeInfo().getCurrent() != 1 || !play.exists()) {
                throw new AssertionError("Boundary key started playback or changed the visible sentence: " + key);
            }
        }
        System.out.println("PASS Left and Home at the first visible sentence kept the reader stopped");
    }
}
