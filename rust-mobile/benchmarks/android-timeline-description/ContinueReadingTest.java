package test;

import android.graphics.Rect;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityNodeInfo;
import com.android.uiautomator.core.Configurator;
import com.android.uiautomator.core.UiObject;
import com.android.uiautomator.core.UiSelector;
import com.android.uiautomator.testrunner.UiAutomatorTestCase;
import java.io.File;

public final class ContinueReadingTest extends UiAutomatorTestCase {
    private static final String OPEN = "Open Narration sample at saved position";
    private static final String RESUME = "Resume Narration sample with audio";

    private static AccessibilityNodeInfo find(String pattern, long timeout) {
        class Finder extends UiObject {
            Finder() { super(new UiSelector().descriptionMatches(pattern)); }
            AccessibilityNodeInfo findNode() { return findAccessibilityNodeInfo(timeout); }
        }
        return new Finder().findNode();
    }

    private static AccessibilityNodeInfo requireNode(String pattern, long timeout) {
        AccessibilityNodeInfo node = find(pattern, timeout);
        assertNotNull("Missing " + pattern, node);
        return node;
    }

    private static String state(AccessibilityNodeInfo node) {
        return String.valueOf(node.getStateDescription());
    }

    private void checkActionBounds(AccessibilityNodeInfo action) {
        Rect bounds = new Rect();
        action.getBoundsInScreen(bounds);
        assertTrue("Continue reading action is clipped: " + bounds,
            bounds.left >= 0 && bounds.right <= getUiDevice().getDisplayWidth() &&
            bounds.top >= 24 && bounds.bottom <= getUiDevice().getDisplayHeight() - 21 &&
            bounds.width() >= 44 && bounds.height() >= 44);
        System.out.println("CONTINUE " + action.getContentDescription() + " " + bounds);
    }

    private void checkBothActions() {
        Configurator.getInstance().setWaitForIdleTimeout(0);
        checkActionBounds(requireNode(OPEN, 12000));
        checkActionBounds(requireNode(RESUME, 12000));
    }

    private void openFromCard(String name, String suffix) {
        checkBothActions();
        final AccessibilityNodeInfo action = requireNode(name, 1000);
        getUiDevice().takeScreenshot(new File("/data/local/tmp/continue-" + suffix + "-card.png"));
        assertTrue("Accessibility click rejected: " + name, action.performAction(AccessibilityNodeInfo.ACTION_CLICK));
    }

    public void testPortraitActionsFit() {
        checkBothActions();
        getUiDevice().takeScreenshot(new File("/data/local/tmp/continue-portrait-card.png"));
    }

    private static AccessibilityNodeInfo track() {
        return requireNode("Chapter progress.*", 5000);
    }

    private static void requireSavedSentence() {
        AccessibilityNodeInfo initial = track();
        assertNotNull(initial.getRangeInfo());
        assertEquals("Restored track value: " + state(initial), 3f, initial.getRangeInfo().getCurrent(), 0f);
        System.out.println("SAVED " + state(initial));
    }

    private void awaitCompletion(String suffix) {
        long deadline = SystemClock.uptimeMillis() + 70000;
        do {
            AccessibilityNodeInfo node = track();
            String text = state(node);
            if (text.contains("Position 100%") || text.contains("Book finished")) {
                System.out.println("COMPLETE " + text);
                getUiDevice().takeScreenshot(new File("/data/local/tmp/continue-" + suffix + "-complete.png"));
                return;
            }
            SystemClock.sleep(100);
        } while (SystemClock.uptimeMillis() < deadline);
        throw new AssertionError("Chapter did not complete: " + state(track()));
    }

    public void testOpenQuietlyAtSavedSentence() {
        openFromCard(OPEN, "open");
        requireSavedSentence();
        requireNode("Play", 3000);
        getUiDevice().takeScreenshot(new File("/data/local/tmp/continue-open-reader.png"));
        long deadline = SystemClock.uptimeMillis() + 30000;
        do {
            AccessibilityNodeInfo node = track();
            assertEquals("Position moved without Play", 3f, node.getRangeInfo().getCurrent(), 0f);
            requireNode("Play", 1000);
            if (state(node).contains("3 ready from here")) break;
            SystemClock.sleep(100);
        } while (SystemClock.uptimeMillis() < deadline);
        assertTrue("Saved sentences did not prepare: " + state(track()), state(track()).contains("3 ready from here"));
        SystemClock.sleep(1600);
        requireSavedSentence();
        requireNode("Play", 1000);
    }

    public void testPlayAfterOpen() {
        Configurator.getInstance().setWaitForIdleTimeout(0);
        requireSavedSentence();
        assertTrue(requireNode("Play", 1000).performAction(AccessibilityNodeInfo.ACTION_CLICK));
        awaitCompletion("manual");
    }

    public void testResumeFromSavedSentence() {
        openFromCard(RESUME, "resume");
        requireSavedSentence();
        requireNode("(?:Pause playback|Cancel playback startup)", 10000);
        requireSavedSentence();
        getUiDevice().takeScreenshot(new File("/data/local/tmp/continue-resume-reader.png"));
        awaitCompletion("resume");
    }
}
