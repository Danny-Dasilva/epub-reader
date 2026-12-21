package test;

import android.view.accessibility.AccessibilityNodeInfo;
import com.android.uiautomator.core.UiObject;
import com.android.uiautomator.core.UiSelector;
import com.android.uiautomator.testrunner.UiAutomatorTestCase;

/** Requires the heading-parity fixture at 360x640 and a staged voice. */
public final class HeadingTapTest extends UiAutomatorTestCase {
    static final class Slider extends UiObject {
        Slider() { super(new UiSelector().description("Chapter progress")); }
        AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(5000); }
    }

    private void waitForSentence(int target) {
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 5000;
        float last = -1;
        do {
            AccessibilityNodeInfo node = slider.node();
            if (node != null && node.getRangeInfo() != null) {
                last = node.getRangeInfo().getCurrent();
                if (last == target) return;
            }
            sleep(100);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("expected sentence " + target + ", last observed " + last);
    }

    public void testHeadingAndBodyTap() {
        waitForSentence(1);
        if (!getUiDevice().click(115, 240)) throw new AssertionError("body tap failed");
        waitForSentence(2);
        // Starting playback changes the status panel height on this viewport,
        // so the heading moves up from y=185 to y=154.
        if (!getUiDevice().click(180, 154)) throw new AssertionError("heading tap failed");
        waitForSentence(1);
        System.out.println("PASS tapped body sentence 2, then centered heading sentence 1");
    }
}
