package test;

import android.view.accessibility.AccessibilityNodeInfo;
import com.android.uiautomator.core.UiObject;
import com.android.uiautomator.core.UiSelector;
import com.android.uiautomator.testrunner.UiAutomatorTestCase;

/** Requires an open multi-paragraph chapter and staged voice. */
public final class FollowResumeTest extends UiAutomatorTestCase {
    static final class Node extends UiObject {
        Node(String label) { super(new UiSelector().description(label)); }
        AccessibilityNodeInfo find(long timeout) { return findAccessibilityNodeInfo(timeout); }
    }
    private AccessibilityNodeInfo require(String label) {
        AccessibilityNodeInfo node = new Node(label).find(5000);
        if (node == null) throw new AssertionError("missing " + label);
        return node;
    }
    private int sentence() {
        AccessibilityNodeInfo node = require("Chapter progress");
        if (node.getRangeInfo() == null) throw new AssertionError("missing range");
        return (int) node.getRangeInfo().getCurrent();
    }
    public void testManualScrollResumesAfterOneAdvance() {
        if (!require("Play").performAction(AccessibilityNodeInfo.ACTION_CLICK)) throw new AssertionError("play rejected");
        long startDeadline = System.currentTimeMillis() + 60000;
        while (System.currentTimeMillis() < startDeadline && new Node("Pause playback").find(200) == null) sleep(100);
        require("Follow on");
        if (!require("Book text").performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) throw new AssertionError("scroll rejected");
        require("Resume follow");
        int initial = sentence();
        long deadline = System.currentTimeMillis() + 45000;
        boolean skipped = false;
        while (System.currentTimeMillis() < deadline) {
            int current = sentence();
            if (!skipped && current == initial + 1) {
                require("Resume follow");
                skipped = true;
                System.out.println("SKIPPED transition " + initial + " -> " + current);
            }
            if (skipped && current >= initial + 2) {
                require("Follow on");
                System.out.println("PASS follow resumed at sentence " + current);
                return;
            }
            sleep(100);
        }
        throw new AssertionError("follow did not resume after skipping one transition, initial=" + initial + " current=" + sentence());
    }
}
