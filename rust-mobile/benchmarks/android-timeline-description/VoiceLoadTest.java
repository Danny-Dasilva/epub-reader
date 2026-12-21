package test;

import android.graphics.Rect;
import android.os.Build;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityNodeInfo;
import com.android.uiautomator.core.Configurator;
import com.android.uiautomator.core.UiObject;
import com.android.uiautomator.core.UiSelector;
import com.android.uiautomator.testrunner.UiAutomatorTestCase;
import java.io.File;

public final class VoiceLoadTest extends UiAutomatorTestCase {
    AccessibilityNodeInfo matching(String pattern, long timeout) {
        class Finder extends UiObject {
            Finder() { super(new UiSelector().descriptionMatches(pattern)); }
            AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(timeout); }
        }
        return new Finder().node();
    }

    AccessibilityNodeInfo need(String pattern, long timeout) {
        AccessibilityNodeInfo node = matching(pattern, timeout);
        if (node == null) throw new AssertionError("Missing " + pattern);
        return node;
    }

    void click(String pattern) {
        if (!need(pattern, 10000).performAction(AccessibilityNodeInfo.ACTION_CLICK))
            throw new AssertionError("Click rejected: " + pattern);
    }

    void checkMeter(String name, int[] expected, String control) {
        long deadline = SystemClock.uptimeMillis() + 10000;
        AccessibilityNodeInfo meter;
        do {
            meter = matching("Voice loading.*", 0);
            if (meter == null) SystemClock.sleep(20);
        } while (meter == null && SystemClock.uptimeMillis() < deadline);
        assertNotNull("Missing Voice loading progress range", meter);
        AccessibilityNodeInfo action = need(control, 1000);
        if (Build.VERSION.SDK_INT >= 30) {
            CharSequence stage = action.getStateDescription();
            assertTrue("Missing loading stage on " + control + ": " + stage,
                stage != null && stage.toString().startsWith("Loading"));
        }
        getUiDevice().takeScreenshot(new File("/data/local/tmp/voice-loading-" + name + ".png"));
        AccessibilityNodeInfo.RangeInfo range = meter.getRangeInfo();
        assertNotNull(range);
        assertTrue(range.getMin() == 0 && range.getMax() == 100);
        int percent = (int) range.getCurrent();
        boolean valid = false;
        for (int stage : expected) valid |= stage == percent;
        assertTrue(meter.getContentDescription() + " " + percent, valid);
        Rect meterBounds = new Rect();
        meter.getBoundsInScreen(meterBounds);
        Rect trackBounds = new Rect();
        need("Chapter progress.*", 1000).getBoundsInScreen(trackBounds);
        Rect controlBounds = new Rect();
        action.getBoundsInScreen(controlBounds);
        assertTrue("meter " + meterBounds + " control " + controlBounds + " track " + trackBounds,
            !meterBounds.isEmpty() && meterBounds.bottom <= getUiDevice().getDisplayHeight() &&
            meterBounds.top >= controlBounds.bottom && controlBounds.top >= trackBounds.bottom &&
            controlBounds.width() >= 44 && controlBounds.height() >= 44);
        System.out.println("METER " + name + " " + percent + " " + meter.getContentDescription() +
            " bounds " + meterBounds + " control " + controlBounds + " track " + trackBounds);
    }

    public void testStoppedInitialization() {
        Configurator.getInstance().setWaitForIdleTimeout(0);
        for (int attempt = 0; attempt < 4 && matching("Open Queue test.*", 0) == null; attempt++) {
            AccessibilityNodeInfo library = need("Library", 1000);
            assertTrue("Library rejected accessible scrolling", library.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD));
            sleep(250);
        }
        click("Open Queue test.*");
        checkMeter("stopped", new int[]{0, 33, 67}, "Play");
        need(".*24 ready from here.*Expand chapter statistics.*", 60000);
        assertNull(matching("Voice loading.*", 500));
        System.out.println("Stopped voice initialization cleared before chapter preparation completed");
    }

    public void testPlaybackInitialization() {
        Configurator.getInstance().setWaitForIdleTimeout(0);
        click("Play");
        checkMeter("playing", new int[]{0, 25, 50, 75}, "Pause.*");
        need(".*Position [1-9][0-9]*% in chapter.*(?:Expand|Collapse) chapter statistics.*", 60000);
        assertNull(matching("Voice loading.*", 500));
        System.out.println("Playback voice initialization cleared and narration started");
    }
}
