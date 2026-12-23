package test;

import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.view.accessibility.AccessibilityNodeInfo;
import com.android.uiautomator.core.UiObject;
import com.android.uiautomator.core.UiSelector;
import com.android.uiautomator.testrunner.UiAutomatorTestCase;
import java.util.regex.Pattern;

/** Requires the reader to be open on a chapter with at least two sentences. */
public final class TimelineDescriptionTest extends UiAutomatorTestCase {
    private static final int SET_PROGRESS = 16908349;

    static final class Slider extends UiObject {
        Slider() { super(new UiSelector().descriptionStartsWith("Chapter progress")); }
        AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(5000); }
    }

    static final class Statistics extends UiObject {
        Statistics() { super(new UiSelector().description("Chapter statistics")); }
        AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(5000); }
    }

    /** Open the web-block-hierarchy EPUB on its first chapter on Android 9 or newer. */
    public void testVisibleEpubHeadings() throws Exception {
        class Heading extends UiObject {
            Heading(String title) { super(new UiSelector().description(title)); }
            AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(750); }
        }
        class BookText extends UiObject {
            BookText() { super(new UiSelector().description("Book text")); }
            AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(1000); }
        }
        BookText book = new BookText();
        for (String title : new String[] { "Typography", "Section heading", "Nested heading" }) {
            Heading heading = new Heading(title);
            boolean visible = false;
            for (int attempt = 0; attempt < 6; attempt++) {
                AccessibilityNodeInfo node = heading.node();
                if (node != null && !heading.getVisibleBounds().isEmpty()) {
                    if (!node.isHeading()) throw new AssertionError("missing EPUB heading semantics for " + title);
                    visible = true;
                    break;
                }
                AccessibilityNodeInfo viewport = book.node();
                if (viewport == null || !viewport.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) break;
                sleep(200);
            }
            if (!visible) throw new AssertionError("could not reach EPUB heading: " + title);
        }
        System.out.println("PASS EPUB title, section and nested heading are visible native headings");
    }

    static final class Transport extends UiObject {
        Transport(String action) { super(transportSelector(action)); }
        AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(1500); }
    }

    private static UiSelector transportSelector(String action) {
        UiSelector selector = new UiSelector();
        if (action.equals("Play")) return selector.description(action);
        if (action.equals("Playback speed ")) return selector.descriptionMatches("Playback speed [0-9.]+×");
        return selector.descriptionStartsWith(action);
    }

    private static String supplemental(AccessibilityNodeInfo node) {
        CharSequence text = Build.VERSION.SDK_INT >= 30 ? node.getStateDescription() : node.getContentDescription();
        return text == null ? "" : text.toString();
    }

    private static boolean hasPlaybackStatus(Transport transport, String expected) {
        AccessibilityNodeInfo node = transport.node();
        return (node != null && supplemental(node).contains(expected))
                || new UiObject(new UiSelector().description(expected)).exists();
    }

    private static boolean waitForPlaybackStatus(Transport transport, String expected) {
        long deadline = System.currentTimeMillis() + 5000;
        do {
            if (hasPlaybackStatus(transport, expected)) return true;
            android.os.SystemClock.sleep(100);
        } while (System.currentTimeMillis() < deadline);
        return false;
    }

    private static void checkDescription(AccessibilityNodeInfo node, int expected) {
        if (node == null || node.getRangeInfo() == null) throw new AssertionError("missing slider range");
        if (node.getRangeInfo().getCurrent() != expected) throw new AssertionError("unexpected slider value");
        CharSequence name = node.getContentDescription();
        if (name == null || !name.toString().startsWith("Chapter progress")) throw new AssertionError("missing slider name");
        String description = supplemental(node);
        if (!description.contains("Position") || !description.contains("Sentence " + expected)
                || !description.contains("Prepared so far")) {
            throw new AssertionError("missing current progress description: " + description);
        }
        System.out.println("SLIDER value=" + expected + " description=" + description);
    }

    public void testDescriptionTracksSeek() throws Exception {
        Slider slider = new Slider();
        AccessibilityNodeInfo node = slider.node();
        if (node == null || node.getRangeInfo() == null || node.getRangeInfo().getMax() < 2) {
            throw new AssertionError("open a chapter with at least two sentences first");
        }
        int initial = (int) node.getRangeInfo().getCurrent();
        checkDescription(node, initial);
        int target = initial == 1 ? 2 : 1;
        Bundle args = new Bundle();
        args.putFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE, target);
        if (!node.performAction(SET_PROGRESS, args)) throw new AssertionError("set progress rejected");
        long deadline = System.currentTimeMillis() + 10000;
        do {
            sleep(200);
            node = slider.node();
            if (node != null && node.getRangeInfo() != null && node.getRangeInfo().getCurrent() == target) {
                checkDescription(node, target);
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("seek did not update the slider");
    }

    /** Open the shared sample EPUB at its first prose sentence before running. */
    public void testRestoredDocumentTitlePosition() throws Exception {
        Slider slider = new Slider();
        AccessibilityNodeInfo node = slider.node();
        checkDescription(node, 3);
        if (node.getRangeInfo().getMax() != 13 || !supplemental(node).contains("Position 15%")) {
            throw new AssertionError("incorrect chapter extent or saved position: " + supplemental(node));
        }
        testDescriptionTracksSeek();
        if (!supplemental(slider.node()).contains("Position 0%")) {
            throw new AssertionError("seeking to the title did not return to the chapter start");
        }
    }

    /** Start the second sentence and pause after playback begins for a stable capture. */
    public void testPauseOnSecondSentence() throws Exception {
        testDescriptionTracksSeek();
        Slider slider = new Slider();
        Transport pause = new Transport("Pause playback");
        long deadline = System.currentTimeMillis() + 60000;
        while (System.currentTimeMillis() < deadline) {
            AccessibilityNodeInfo node = slider.node();
            if (node != null && node.getRangeInfo() != null && node.getRangeInfo().getCurrent() == 2
                    && pause.exists() && hasPlaybackStatus(pause, "Playing.")) {
                if (!pause.click()) throw new AssertionError("could not pause second sentence");
                if (!new UiObject(new UiSelector().description("Resume playback")).waitForExists(10000)) {
                    throw new AssertionError("resume control missing");
                }
                node = slider.node();
                if (node == null || node.getRangeInfo() == null || node.getRangeInfo().getCurrent() != 2) {
                    throw new AssertionError("sentence advanced before pause");
                }
                System.out.println("PAUSED_SECOND " + supplemental(node));
                return;
            }
            sleep(100);
        }
        throw new AssertionError("second sentence did not begin playback");
    }

    /** Invoke while a synthetic drag is held over the chapter track. */
    public void testHeldDragReportsPreviewValue() throws Exception {
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 10000;
        String description = "";
        do {
            AccessibilityNodeInfo node = slider.node();
            if (node != null && node.getRangeInfo() != null) {
                description = supplemental(node);
                java.util.regex.Matcher preview = Pattern.compile("Seek (\\d+) of (\\d+)").matcher(description);
                if (preview.find()) {
                    int target = Integer.parseInt(preview.group(1));
                    int total = Integer.parseInt(preview.group(2));
                    // The paired 24-sentence fixture starts the gesture in
                    // the first half, then moves it into the second half.
                    if (target <= total / 2) { sleep(200); continue; }
                    java.util.regex.Matcher current = Pattern.compile("Sentence (\\d+)(?:/| of )").matcher(description);
                    if (target < 1 || target > total || !current.find()
                            || node.getRangeInfo().getCurrent() != Integer.parseInt(current.group(1))) {
                        throw new AssertionError("held seek changed the committed slider value: " + description
                                + " value=" + node.getRangeInfo().getCurrent());
                    }
                    System.out.println("DRAG_PREVIEW value=" + target + " description=" + description);
                    return;
                }
            }
            sleep(200);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("held drag preview not observed: " + description);
    }

    /** Requires a staged voice and a disposable, multi-sentence chapter. */
    public void testDescriptionIncludesLiveQueue() throws Exception {
        UiObject play = new UiObject(new UiSelector().description("Play"));
        if (!play.click()) throw new AssertionError("could not start playback");
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 60000;
        String description = "";
        do {
            sleep(500);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            if (description.contains("Position") && description.contains("Sentence") && description.contains("Prepared so far")
                    && Pattern.compile("[1-9][0-9]* queued").matcher(description).find()
                    && Pattern.compile("[0-9]+ sent ahead").matcher(description).find()) {
                System.out.println("LIVE_SLIDER " + description);
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("live queue description not observed: " + description);
    }

    /** Check the stopped chapter's outstanding preparation before playback. */
    public void testStoppedPreparationDescription() throws Exception {
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 30000;
        String description = "";
        do {
            sleep(250);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            if (Pattern.compile("To prepare: [1-9][0-9]*").matcher(description).find()) {
                System.out.println("STOPPED_SLIDER " + description);
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("stopped preparation not observed: " + description);
    }

    /** Requires the diagnostic small-cache build and a disposable long chapter. */
    public void testStoppedCacheFullDescription() throws Exception {
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 180000;
        String description = "";
        do {
            sleep(500);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            if (description.contains("temporary audio cache full")
                    && Pattern.compile("To prepare: [1-9][0-9]*").matcher(description).find()) {
                System.out.println("CACHE_FULL_SLIDER " + description);
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("cache full status not observed: " + description);
    }

    /** Run with the 24-sentence fixture and a reduced metadata cache budget. */
    public void testStoppedPreparationRotatesCache() throws Exception {
        Slider slider = new Slider();
        Pattern prepared = Pattern.compile("Prepared so far 24/24 · retained (\\d+)");
        long deadline = System.currentTimeMillis() + 120000;
        String description = "";
        do {
            sleep(500);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            java.util.regex.Matcher match = prepared.matcher(description);
            if (match.find()) {
                int retained = Integer.parseInt(match.group(1));
                if (retained >= 10 && retained < 24 && description.contains(retained + " ready from here")) {
                    System.out.println("ROTATED_CACHE_SLIDER " + description);
                    android.graphics.Rect bounds = new android.graphics.Rect();
                    node.getBoundsInScreen(bounds);
                    System.out.printf("ROTATED_CACHE_BOUNDS %d %d %d %d%n",
                        bounds.left, bounds.top, bounds.right, bounds.bottom);
                    return;
                }
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("expected preparation beyond retained cache: " + description);
    }

    /** Run with all 24 short sentences retained by the standard build. */
    public void testReadyCountFollowsSeek() {
        Slider slider = new Slider();
        Pattern ready = Pattern.compile("(\\d+) ready from here");
        long deadline = System.currentTimeMillis() + 120000;
        AccessibilityNodeInfo node = null;
        String description = "";
        do {
            sleep(250);
            node = slider.node();
            if (node != null) description = supplemental(node);
            if (description.contains("retained 24 · 24 ready from here")) break;
        } while (System.currentTimeMillis() < deadline);
        if (node == null || !description.contains("retained 24 · 24 ready from here")) {
            throw new AssertionError("expected all 24 sentences ready: " + description);
        }
        System.out.println("READY_BEFORE_SEEK " + description);
        Bundle seek = new Bundle();
        seek.putFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE, 13f);
        if (!node.performAction(SET_PROGRESS, seek)) throw new AssertionError("seek action rejected");

        deadline = System.currentTimeMillis() + 12000;
        do {
            sleep(150);
            node = slider.node();
            if (node == null || node.getRangeInfo() == null || node.getRangeInfo().getCurrent() < 13f) continue;
            description = supplemental(node);
            java.util.regex.Matcher count = ready.matcher(description);
            if (count.find() && !description.contains("checking audio")) {
                int remaining = 25 - (int) node.getRangeInfo().getCurrent();
                int available = Integer.parseInt(count.group(1));
                if (available > 0 && available >= remaining - 1 && available <= remaining) {
                    System.out.println("READY_AFTER_SEEK " + description);
                    return;
                }
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("expected ready audio from the selected sentence: " + description);
    }

    /** Requires the standard cache, the short-sentence Leokani fixture, and stopped playback. */
    public void testTimeEstimateUsesFullyRetainedAudio() throws Exception {
        Slider slider = new Slider();
        Pattern estimate = Pattern.compile("Book left: ~([1-9][0-9]?)s");
        long deadline = System.currentTimeMillis() + 120000;
        String description = "";
        do {
            sleep(500);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            if (!description.contains("Prepared so far 24/24 · retained 24")) continue;
            java.util.regex.Matcher seconds = estimate.matcher(description);
            if (!seconds.find() || Integer.parseInt(seconds.group(1)) >= 60 || description.contains("(rough)")) {
                throw new AssertionError("expected the short cached chapter's duration: " + description);
            }
            int expectedAtDoubleSpeed = (Integer.parseInt(seconds.group(1)) + 1) / 2;
            System.out.println("CACHED_DURATION_SLIDER_AT_1X " + description);
            UiObject speed = new UiObject(new UiSelector().description("Playback speed 1×"));
            if (!speed.waitForExists(10000) || !speed.click()) throw new AssertionError("could not open playback speed");
            UiObject doubleSpeed = new UiObject(new UiSelector().description("Playback speed 2×"));
            if (!doubleSpeed.waitForExists(10000) || !doubleSpeed.click()) throw new AssertionError("could not select 2×");
            long speedDeadline = System.currentTimeMillis() + 10000;
            do {
                sleep(250);
                node = slider.node();
                if (node == null || node.getRangeInfo() == null) continue;
                description = supplemental(node);
                seconds = estimate.matcher(description);
                if (description.contains("Prepared so far 24/24 · retained 24")
                        && seconds.find() && Integer.parseInt(seconds.group(1)) == expectedAtDoubleSpeed) {
                    System.out.println("CACHED_DURATION_SLIDER_AT_2X " + description);
                    android.graphics.Rect bounds = new android.graphics.Rect();
                    node.getBoundsInScreen(bounds);
                    System.out.printf("CACHED_DURATION_BOUNDS %d %d %d %d%n",
                        bounds.left, bounds.top, bounds.right, bounds.bottom);
                    return;
                }
            } while (System.currentTimeMillis() < speedDeadline);
            throw new AssertionError("expected " + expectedAtDoubleSpeed + " seconds at 2×: " + description);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("chapter did not finish preparing: " + description);
    }

    /** Run with the standard cache and diagnostic-inventory-checking-delay. */
    public void testCachedDurationSurvivesPlayAndSeek() throws Exception {
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 120000;
        String description = "";
        do {
            sleep(250);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            if (description.contains("Prepared so far 24/24 · retained 24")) break;
        } while (System.currentTimeMillis() < deadline);
        if (!description.contains("Prepared so far 24/24 · retained 24")) {
            throw new AssertionError("chapter did not finish preparing: " + description);
        }
        UiObject play = new UiObject(new UiSelector().description("Play"));
        if (!play.click()) throw new AssertionError("could not start playback");
        expectDuringInventoryCheck(slider, 1, 30, "PLAY_DURATION");

        AccessibilityNodeInfo node = slider.node();
        if (node == null) throw new AssertionError("seek slider unavailable");
        Bundle seek = new Bundle();
        seek.putFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE, 13f);
        if (!node.performAction(SET_PROGRESS, seek)) throw new AssertionError("seek action rejected");
        expectDuringInventoryCheck(slider, 13, 16, "SEEK_DURATION");
    }

    private void expectDuringInventoryCheck(Slider slider, int firstSentence, int maxSeconds, String marker) {
        long deadline = System.currentTimeMillis() + 5000;
        Pattern estimate = Pattern.compile("Book left: ~([1-9][0-9]?)s");
        String description = "";
        do {
            AccessibilityNodeInfo node = slider.node();
            if (node != null && node.getRangeInfo() != null) {
                description = supplemental(node);
                if (node.getRangeInfo().getCurrent() >= firstSentence && description.contains("checking audio")) {
                    java.util.regex.Matcher seconds = estimate.matcher(description);
                    if (!seconds.find() || Integer.parseInt(seconds.group(1)) > maxSeconds || description.contains("(rough)")) {
                        throw new AssertionError("wrong cached estimate during inventory check: " + description);
                    }
                    System.out.println(marker + " " + description);
                    return;
                }
            }
            sleep(100);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("inventory check not observed: " + description);
    }

    /** The pinned summary must include unprepared work during live playback. */
    public void testDescriptionIncludesPendingWork() throws Exception {
        UiObject play = new UiObject(new UiSelector().description("Play"));
        if (!play.click()) throw new AssertionError("could not start playback");
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 60000;
        String description = "";
        do {
            sleep(250);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            if (Pattern.compile("[1-9][0-9]* to prepare").matcher(description).find()
                    && Pattern.compile("[0-9]+ queued").matcher(description).find()
                    && Pattern.compile("[0-9]+ sent ahead").matcher(description).find()) {
                System.out.println("PENDING_SLIDER " + description);
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("pending work with queue counts not observed: " + description);
    }

    /** Run immediately after the live pending-work check on the same fixture. */
    public void testPausedPlaybackKeepsQueueDescription() throws Exception {
        UiObject pause = new UiObject(new UiSelector().description("Pause playback"));
        if (!pause.waitForExists(10000) || !pause.click()) throw new AssertionError("could not pause playback");
        UiObject resume = new UiObject(new UiSelector().description("Resume playback"));
        if (!resume.waitForExists(10000)) throw new AssertionError("resume control did not appear");
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 10000;
        String description = "";
        do {
            sleep(250);
            AccessibilityNodeInfo node = slider.node();
            if (node == null || node.getRangeInfo() == null) continue;
            description = supplemental(node);
            if (Pattern.compile("[0-9]+ queued").matcher(description).find()
                    && Pattern.compile("[0-9]+ sent ahead").matcher(description).find()) {
                System.out.println("PAUSED_SLIDER " + description);
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("paused queue description not observed: " + description);
    }

    private static boolean hasPendingAndSubmittedAudio(String description) {
        return Pattern.compile("[1-9][0-9]* to prepare").matcher(description).find()
                && Pattern.compile("[0-9]+ queued").matcher(description).find()
                && Pattern.compile("[1-9][0-9]* sent ahead").matcher(description).find()
                && Pattern.compile("[0-9]+ ready ahead").matcher(description).find();
    }

    /** Open a long, freshly loaded chapter with the local voice installed and 175% system text at 160 dpi. */
    public void testPausedBacklogViewport() throws Exception {
        UiObject slow = new UiObject(new UiSelector().description("Playback speed 0.5×"));
        if (!new Transport("Playback speed ").click() || !slow.click() || !slow.waitForExists(5000)) {
            throw new AssertionError("could not set the comparison playback speed");
        }
        testExpandedStatisticsViewport();
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 60000;
        do {
            AccessibilityNodeInfo node = slider.node();
            String status = node == null ? "" : supplemental(node);
            java.util.regex.Matcher ready = Pattern.compile("([0-9]+) ready from here").matcher(status);
            if (ready.find() && Integer.parseInt(ready.group(1)) >= 8) break;
            sleep(150);
        } while (System.currentTimeMillis() < deadline);
        if (System.currentTimeMillis() >= deadline) throw new AssertionError("initial audio was not ready");
        UiObject play = new UiObject(new UiSelector().description("Play"));
        Rect transport = play.getVisibleBounds();
        UiObject resume = new UiObject(new UiSelector().description("Resume playback"));
        if (!play.click()) throw new AssertionError("could not start playback");
        deadline = System.currentTimeMillis() + 60000;
        String description = "";
        AccessibilityNodeInfo pausedNode = null;
        do {
            AccessibilityNodeInfo node = slider.node();
            if (node != null && node.getRangeInfo() != null) {
                description = supplemental(node);
                if (hasPendingAndSubmittedAudio(description)) {
                    if (!getUiDevice().click(transport.centerX(), transport.centerY()) || !resume.waitForExists(5000)) {
                        throw new AssertionError("transport did not pause");
                    }
                    node = slider.node();
                    description = node == null ? "" : supplemental(node);
                    if (node != null && hasPendingAndSubmittedAudio(description)) {
                        pausedNode = node;
                        break;
                    }
                    // The renderer may consume an ahead sentence between a live sample and the tap.
                    if (!resume.click()) throw new AssertionError("could not retry the paused sample");
                }
            }
            sleep(100);
        } while (System.currentTimeMillis() < deadline);
        if (pausedNode == null) {
            throw new AssertionError("could not pause with prepared work still pending: " + description);
        }
        if (!waitForPlaybackStatus(new Transport("Resume playback"), "Paused.")) {
            throw new AssertionError("paused state or Resume action missing");
        }
        Rect book = new UiObject(new UiSelector().description("Book text")).getVisibleBounds();
        Rect details = new UiObject(new UiSelector().descriptionContains("Collapse chapter statistics")).getVisibleBounds();
        Rect statistics = new Statistics().getVisibleBounds();
        if (book.isEmpty() || details.isEmpty() || statistics.isEmpty() || slider.getVisibleBounds().height() < 44
                || resume.getVisibleBounds().height() < 48) {
            throw new AssertionError("backlog hid the book or playback controls");
        }
        System.out.println("PAUSED_BACKLOG reading=" + book.height() + " summary=" + details.height()
                + " statistics=" + statistics.height() + " sentence=" + pausedNode.getRangeInfo().getCurrent()
                + " status=" + description);
        int width = getUiDevice().getDisplayWidth();
        if ((width == 320 || width == 375) && details.height() > 84) {
            throw new AssertionError(width + " dp chapter summary wrapped onto an extra row: " + details.height());
        }
    }

    /** Use the paused backlog from testPausedBacklogViewport on the compact-layout build. */
    public void testPausedBacklogStatisticsOverview() throws Exception {
        Statistics statistics = new Statistics();
        Rect bounds = statistics.getVisibleBounds();
        for (String label : new String[] { "TTS: ", "Sentence: ", "Chapter left: ", "Book left: " }) {
            UiObject item = new UiObject(new UiSelector().descriptionStartsWith(label));
            if (!item.waitForExists(2000)) throw new AssertionError("missing paused metric " + label);
            Rect itemBounds = item.getVisibleBounds();
            if (itemBounds.height() < 34 || !bounds.contains(itemBounds)) {
                throw new AssertionError("clipped paused metric " + label + " " + itemBounds + " in " + bounds);
            }
        }
        Slider slider = new Slider();
        float committed = slider.node().getRangeInfo().getCurrent();
        Rect track = slider.getVisibleBounds();
        UiObject preparing = new UiObject(new UiSelector().descriptionStartsWith("Preparing sentence"));
        UiObject prepared = new UiObject(new UiSelector().descriptionStartsWith("Prepared so far:"));
        for (int step = 0; step < 8; step++) {
            for (UiObject detail : new UiObject[] { preparing, prepared }) {
                if (!detail.exists()) continue;
                Rect item = detail.getVisibleBounds();
                if (!item.isEmpty() && bounds.contains(item)) {
                    if (!track.equals(slider.getVisibleBounds()) || slider.node().getRangeInfo().getCurrent() != committed
                            || !new UiObject(new UiSelector().description("Resume playback")).exists()) {
                        throw new AssertionError("scrolling moved the track or resumed audio");
                    }
                    System.out.println("PASS backlog metrics fit and detailed preparation remained reachable while paused");
                    return;
                }
            }
            if (!statistics.node().performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) break;
            sleep(250);
        }
        throw new AssertionError("could not reach the preparation details while paused");
    }

    /** Run on a compact screen with enlarged text, before playback. */
    public void testExpandedLargeTextDetails() throws Exception {
        UiObject expand = new UiObject(new UiSelector().descriptionContains("Expand chapter statistics"));
        if (!expand.waitForExists(10000) || !expand.click()) throw new AssertionError("could not expand statistics");
        Statistics statistics = new Statistics();
        if (!statistics.waitForExists(10000)) throw new AssertionError("statistics viewport missing");
        AccessibilityNodeInfo node = statistics.node();
        if (node == null) throw new AssertionError("statistics node missing");
        android.graphics.Rect bounds = new android.graphics.Rect();
        node.getBoundsInScreen(bounds);
        if (bounds.height() < 80) throw new AssertionError("statistics viewport too short: " + bounds);
        if (!node.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) {
            throw new AssertionError("statistics scrolling rejected");
        }
        System.out.println("DETAILS_BOUNDS " + bounds);
    }

    public void testCollapseLargeTextDetails() throws Exception {
        UiObject collapse = new UiObject(new UiSelector().descriptionContains("Collapse chapter statistics"));
        if (!collapse.waitForExists(10000) || !collapse.click()) throw new AssertionError("could not collapse statistics");
    }

    /** Report comparable viewport bounds without scrolling or changing the reading position. */
    public void testExpandedStatisticsViewport() throws Exception {
        UiObject expand = new UiObject(new UiSelector().descriptionContains("Expand chapter statistics"));
        if (!expand.waitForExists(10000) || !expand.click()) throw new AssertionError("could not expand statistics");
        Statistics statistics = new Statistics();
        if (!statistics.waitForExists(10000)) throw new AssertionError("statistics viewport missing");
        Rect book = new UiObject(new UiSelector().description("Book text")).getVisibleBounds();
        Rect stats = statistics.getVisibleBounds();
        Slider slider = new Slider();
        if (book.isEmpty() || stats.isEmpty() || slider.getVisibleBounds().height() < 44) {
            throw new AssertionError("details hid the book or chapter track");
        }
        System.out.println("EXPANDED reading=" + book.height() + " statistics=" + stats.height()
                + " track=" + slider.getVisibleBounds() + " status=" + supplemental(slider.node()));
    }

    public void testExpandedStatisticsDuringPlayback() throws Exception {
        Transport pause = new Transport("Pause playback");
        if (!new UiObject(new UiSelector().description("Play")).click()) throw new AssertionError("could not start Play");
        waitForPlaying(pause);
        testExpandedStatisticsViewport();
        if (!supplemental(new Slider().node()).contains(" queued") || pause.getVisibleBounds().height() < 48) {
            throw new AssertionError("queue or Pause disappeared with live details open");
        }
        System.out.println("PASS live Details kept queue and Pause available");
    }

    /** Run stopped with 24 prepared sentences and the statistics at their initial position. */
    public void testCompactStatisticsOverview() throws Exception {
        Statistics statistics = new Statistics();
        Rect bounds = statistics.getVisibleBounds();
        Rect text = new UiObject(new UiSelector().description("Book text")).getVisibleBounds();
        if (bounds.height() > 112 || text.height() < 215) throw new AssertionError("statistics used too much reading space");
        for (String label : new String[] {"TTS: 24/24 (100%)", "Sentence: 1/24", "Chapter left: ~", "Book left: ~"}) {
            UiObject item = new UiObject(new UiSelector().descriptionStartsWith(label));
            if (!item.waitForExists(2000)) throw new AssertionError("missing metric " + label);
            Rect itemBounds = item.getVisibleBounds();
            if (itemBounds.height() < 34 || !bounds.contains(itemBounds)) {
                throw new AssertionError("clipped metric " + label + " " + itemBounds + " in " + bounds);
            }
        }
        Slider slider = new Slider();
        Rect originalTrack = slider.getVisibleBounds();
        UiObject key = new UiObject(new UiSelector().description("Timeline key"));
        for (int step = 0; step < 16; step++) {
            if (key.exists()) {
                Rect keyBounds = key.getVisibleBounds();
                if (!keyBounds.isEmpty() && bounds.contains(keyBounds)) {
                    if (!originalTrack.equals(slider.getVisibleBounds()) || slider.node().getRangeInfo().getCurrent() != 1f
                            || !supplemental(slider.node()).contains("24 ready from here")) {
                        throw new AssertionError("scrolling moved the track or changed reading progress");
                    }
                    System.out.println("PASS accessible statistics scroll reached the key while track and ready count stayed pinned");
                    return;
                }
            }
            if (!statistics.node().performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) break;
            sleep(250);
        }
        throw new AssertionError("could not scroll to the timeline key");
    }

    public void testCompactCollapsedViewport() throws Exception {
        UiObject text = new UiObject(new UiSelector().description("Book text"));
        UiObject details = new UiObject(new UiSelector().descriptionContains("Expand chapter statistics"));
        UiObject play = new UiObject(new UiSelector().description("Play"));
        Rect viewport = text.getVisibleBounds();
        if (viewport.isEmpty() || details.getVisibleBounds().height() < 44 || play.getVisibleBounds().height() < 48) {
            throw new AssertionError("reading viewport or footer targets are clipped");
        }
        System.out.println("COMPACT viewport=" + viewport + " height=" + viewport.height()
                + " details=" + details.getVisibleBounds() + " play=" + play.getVisibleBounds());
    }

    /** Use the stopped 24-sentence fixture with a staged voice for comparable bounds. */
    public void testCompactPreparedViewport() throws Exception {
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 120000;
        do {
            AccessibilityNodeInfo node = slider.node();
            if (node != null && supplemental(node).contains("retained 24 · 24 ready from here")) {
                testCompactCollapsedViewport();
                return;
            }
            sleep(300);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("preparation did not finish");
    }

    /** Open the repository sample EPUB and wait for all of Chapter 1. */
    public void testPrepareSampleFromLibrary() throws Exception {
        UiObject open = new UiObject(new UiSelector().description("Open Test Book for Playwright, by Test Author"));
        if (!open.waitForExists(10000) || !open.click()) throw new AssertionError("sample EPUB did not open");
        long started = System.currentTimeMillis();
        Slider slider = new Slider();
        String description = "";
        while (System.currentTimeMillis() - started < 120000) {
            AccessibilityNodeInfo node = slider.node();
            description = node == null ? "" : supplemental(node);
            if (description.contains("13 ready from here") && description.contains("TTS 13/13")) {
                checkDescription(node, 1);
                testCompactCollapsedViewport();
                System.out.println("SAMPLE_READY millis=" + (System.currentTimeMillis() - started) + " " + description);
                return;
            }
            sleep(150);
        }
        throw new AssertionError("sample chapter readiness did not finish: " + description);
    }

    /** Run after verifying the sample chapter's stopped state. */
    public void testRemovePreparedSample() throws Exception {
        if (!new UiObject(new UiSelector().description("Back to books")).click()) throw new AssertionError("could not open the library");
        UiObject library = new UiObject(new UiSelector().description("Library"));
        if (!library.waitForExists(10000)) throw new AssertionError("library did not appear");
        Transport remove = new Transport("Remove Test Book for Playwright");
        boolean selected = false;
        for (int step = 0; step < 8; step++) {
            AccessibilityNodeInfo node = remove.node();
            if (node != null && node.performAction(AccessibilityNodeInfo.ACTION_CLICK)) { selected = true; break; }
            getUiDevice().swipe(80, 525, 80, 265, 14);
            sleep(200);
        }
        if (!selected) throw new AssertionError("could not select sample removal");
        UiObject confirm = new UiObject(new UiSelector().description("Confirm removal of Test Book for Playwright"));
        for (int step = 0; step < 4 && (!confirm.exists() || confirm.getVisibleBounds().height() < 32); step++) {
            getUiDevice().swipe(80, 525, 80, 355, 12);
            sleep(200);
        }
        if (!confirm.waitForExists(5000) || !confirm.click() || !confirm.waitUntilGone(10000)) {
            throw new AssertionError("could not confirm sample removal");
        }
    }

    /** Run with a stopped book at its first sentence on a compact screen. */
    public void testCompactSentenceNavigation() throws Exception {
        testCompactCollapsedViewport();
        UiObject previous = new UiObject(new UiSelector().description("Previous sentence"));
        UiObject next = new UiObject(new UiSelector().description("Next sentence"));
        UiObject expand = new UiObject(new UiSelector().descriptionContains("Expand chapter statistics"));
        if (previous.exists() || next.exists()) throw new AssertionError("sentence controls appear while collapsed");
        if (!expand.click() || !next.waitForExists(5000) || previous.getVisibleBounds().height() < 44
                || next.getVisibleBounds().height() < 44) throw new AssertionError("sentence controls are unreachable");
        Slider slider = new Slider();
        if (slider.node().getRangeInfo().getCurrent() != 1f) throw new AssertionError("start on the first sentence");
        if (!next.click()) throw new AssertionError("could not select the next sentence");
        checkDescription(slider.node(), 2);
        if (!previous.click()) throw new AssertionError("could not select the previous sentence");
        checkDescription(slider.node(), 1);
        testCollapseLargeTextDetails();
        if (!previous.waitUntilGone(5000) || next.exists()) throw new AssertionError("sentence controls stay expanded");
        testCompactCollapsedViewport();
        System.out.println("PASS compact Details revealed both sentence controls and hid them on collapse");
    }

    public void testCompactResumeFollowWhilePaused() throws Exception {
        UiObject play = new UiObject(new UiSelector().description("Play"));
        Transport pause = new Transport("Pause playback");
        if (!play.click()) throw new AssertionError("could not start the prepared chapter");
        waitForPlaying(pause);
        if (!pause.click()) {
            throw new AssertionError("could not pause the prepared chapter");
        }
        UiObject resume = new UiObject(new UiSelector().description("Resume playback"));
        if (!resume.waitForExists(10000)) throw new AssertionError("playback did not pause");
        Slider slider = new Slider();
        float paused = slider.node().getRangeInfo().getCurrent();
        UiObject resumeFollow = new UiObject(new UiSelector().description("Resume follow"));
        if (resumeFollow.exists()) throw new AssertionError("follow already suspended");
        Rect text = new UiObject(new UiSelector().description("Book text")).getVisibleBounds();
        getUiDevice().swipe(text.centerX(), text.bottom - 20, text.centerX(), text.top + 20, 12);
        if (!resumeFollow.waitForExists(10000) || !resumeFollow.click() || !resumeFollow.waitUntilGone(10000)) {
            throw new AssertionError("manual scroll did not expose a working Resume follow control");
        }
        if (!resume.exists() || slider.node().getRangeInfo().getCurrent() != paused) {
            throw new AssertionError("resuming follow changed the paused audio position");
        }
        System.out.println("PASS manual scroll exposed Resume follow with Details collapsed; playback stayed paused");
    }

    private void waitForPlaying(Transport pause) {
        long deadline = System.currentTimeMillis() + 60000;
        do {
            if (hasPlaybackStatus(pause, "Playing.")) return;
            sleep(150);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("narration never reached the playing status");
    }

    /** All seven one-tap controls must fit on a 320 dp screen at large text. */
    public void testCompactTransportBounds() throws Exception {
        String[] labels = { "Playback speed ", "Previous chapter", "Skip back approximately 15 seconds", "Play",
                "Skip forward approximately 15 seconds", "Next chapter", "Settings" };
        Rect preceding = null;
        for (String label : labels) {
            Transport control = new Transport(label);
            Rect bound = control.getVisibleBounds();
            if (bound.width() < 44 || bound.height() < 48 || bound.left < 0 || bound.right > getUiDevice().getDisplayWidth()
                    || preceding != null && (bound.left < preceding.right || bound.top != preceding.top)) {
                throw new AssertionError(label + " has clipped or overlapping bounds " + bound + " after " + preceding);
            }
            preceding = bound;
            System.out.println("TRANSPORT " + label + " " + bound);
        }
        System.out.println("PASS all seven controls fit on one row");
    }

    /** Starts from the shared fully prepared chapter with Details collapsed. */
    public void testCompactPlayingViewport() throws Exception {
        Transport pause = new Transport("Pause playback");
        if (!new UiObject(new UiSelector().description("Play")).click()) throw new AssertionError("Play failed");
        waitForPlaying(pause);
        UiObject text = new UiObject(new UiSelector().description("Book text"));
        Slider slider = new Slider();
        Rect viewport = text.getVisibleBounds();
        AccessibilityNodeInfo node = slider.node();
        if (viewport.isEmpty() || pause.getVisibleBounds().height() < 48 || node == null || !supplemental(node).contains("queued")) {
            throw new AssertionError("reader or queue disappeared while playing");
        }
        System.out.println("PLAYING_VIEWPORT " + viewport + " height=" + viewport.height() + " supplement=" + supplemental(pause.node())
                + " queue=" + supplemental(node));
    }

    public void testCompactPauseNotice() throws Exception {
        Transport pause = new Transport("Pause playback");
        if (!pause.click() || !new UiObject(new UiSelector().description("Resume playback")).waitForExists(5000)
                || !waitForPlaybackStatus(new Transport("Resume playback"), "Paused.")) {
            throw new AssertionError("the resumed transport or its pause status disappeared");
        }
        System.out.println("PASS paused narration still has an explicit notice and a Resume action");
    }

    /** Requires exactly two chapters and starts in the first. */
    public void testCompactChapterAndSettings() throws Exception {
        Transport previous = new Transport("Previous chapter");
        Transport next = new Transport("Next chapter");
        if (previous.isEnabled() || !next.isEnabled() || !next.click()) throw new AssertionError("next chapter unavailable");
        long deadline = System.currentTimeMillis() + 5000;
        while (!previous.isEnabled() && System.currentTimeMillis() < deadline) sleep(100);
        if (!previous.isEnabled() || next.isEnabled() || !previous.click()) throw new AssertionError("next chapter did not commit");
        deadline = System.currentTimeMillis() + 5000;
        while (!next.isEnabled() && System.currentTimeMillis() < deadline) sleep(100);
        if (previous.isEnabled() || !next.isEnabled()) throw new AssertionError("previous chapter did not commit");
        UiObject close = new UiObject(new UiSelector().description("Close settings"));
        if (!new Transport("Settings").click() || !close.waitForExists(5000) || !close.click()) {
            throw new AssertionError("Settings did not open and close");
        }
        if (!new Transport("Playback speed ").click() || !new UiObject(new UiSelector().description("Playback speed 1.25×")).click()) {
            throw new AssertionError("Playback speed did not open and select 1.25×");
        }
        if (!new UiObject(new UiSelector().description("Playback speed 1.25×")).waitForExists(5000)) {
            throw new AssertionError("Playback speed did not update");
        }
        testCompactTransportBounds();
        System.out.println("PASS previous and next chapter, Settings and playback speed remained one tap away");
    }

    /** Run at the start of the 24-sentence fixture with the reduced audio cache. */
    public void testTtsShowsReadyAudioAfterEviction() throws Exception {
        testStoppedPreparationRotatesCache();
        String description = supplemental(new Slider().node());
        java.util.regex.Matcher retained = Pattern.compile("retained (\\d+)").matcher(description);
        if (!retained.find()) throw new AssertionError("missing cache count: " + description);
        int ready = Integer.parseInt(retained.group(1));
        openAndCheckTts("TTS: " + ready + "/24 (" + Math.round(ready * 100.0 / 24) + "%)");
    }

    /** Run before playback on the standard build with the short chapter loaded. */
    public void testTtsShowsFullStandardChapter() throws Exception {
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 120000;
        do {
            sleep(500);
            AccessibilityNodeInfo node = slider.node();
            if (node != null && supplemental(node).contains("retained 24 · 24 ready from here")) {
                openAndCheckTts("TTS: 24/24 (100%)");
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("standard chapter preparation did not finish");
    }

    /** Run after opening Details at the start of the fully prepared fixture. */
    public void testTtsIncludesPreviouslyPlayedAudio() throws Exception {
        testCollapseLargeTextDetails();
        UiObject play = new UiObject(new UiSelector().description("Play"));
        if (!play.waitForExists(10000) || !play.click()) throw new AssertionError("could not start playback");
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 120000;
        String description = "";
        do {
            sleep(500);
            AccessibilityNodeInfo node = slider.node();
            if (node == null) continue;
            description = supplemental(node);
            if (description.contains("Position 100%") && play.exists()) {
                openAndCheckTts("TTS: 24/24 (100%)");
                UiObject toggle = new UiObject(new UiSelector().descriptionContains("Collapse chapter statistics"));
                android.graphics.Rect header = toggle.getVisibleBounds();
                android.graphics.Rect transport = play.getVisibleBounds();
                if (!toggle.getContentDescription().contains("Position 100% in chapter · Sentence 24 of 24")
                        || header.height() < 44 || transport.height() < 44
                        || header.bottom >= transport.top || transport.bottom > getUiDevice().getDisplayHeight()) {
                    throw new AssertionError("chapter header or playback controls clipped: " + header + " " + transport);
                }
                System.out.println("COMPLETED_HEADER " + header + " PLAY " + transport);
                return;
            }
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("chapter playback did not complete: " + description);
    }

    /** Open the shared sample EPUB stopped at its first prose sentence. */
    public void testWholeChapterPreparationAtSavedPosition() throws Exception {
        com.android.uiautomator.core.Configurator.getInstance().setWaitForIdleTimeout(0);
        Slider slider = new Slider();
        Transport play = new Transport("Play");
        String status = "";
        long deadline = System.currentTimeMillis() + 90000;
        do {
            AccessibilityNodeInfo node = slider.node();
            checkDescription(node, 3);
            status = supplemental(node);
            if (node.getRangeInfo().getMax() != 13f || !status.contains("Position 15%")) {
                throw new AssertionError("saved chapter position changed: " + status);
            }
            if (status.contains("Prepared so far 13/13 · retained 13 · 11 ready from here")) {
                if (!play.exists()) throw new AssertionError("preparation started playback");
                System.out.println("RESTORED " + status);
                openAndCheckTts("TTS: 13/13 (100%)");
                checkDescription(slider.node(), 3);
                if (!play.exists()) throw new AssertionError("opening Details started playback");
                return;
            }
            sleep(300);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("whole chapter was not prepared: " + status);
    }

    /** Use the one-time preparation failure build with the same saved EPUB. */
    public void testRetryPreparationBeforeSavedPosition() throws Exception {
        com.android.uiautomator.core.Configurator.getInstance().setWaitForIdleTimeout(0);
        Slider slider = new Slider();
        Transport play = new Transport("Play");
        String status = "";
        long deadline = System.currentTimeMillis() + 90000;
        do {
            AccessibilityNodeInfo node = slider.node();
            checkDescription(node, 3);
            status = supplemental(node);
            if (status.contains("Prepared so far 12/13 · retained 12 · 11 ready from here")
                    && status.contains("1 not prepared earlier")) break;
            sleep(250);
        } while (System.currentTimeMillis() < deadline);
        if (!status.contains("1 not prepared earlier") || !status.contains("11 ready from here") || !play.exists()) {
            throw new AssertionError("missing earlier failure or ready audio: " + status);
        }
        System.out.println("EARLIER_FAILURE " + status);
        openAndCheckTts("TTS: 12/13 (92%)");
        UiSelector retrySelector = new UiSelector().description("Retry failed chapter preparation");
        UiObject retry = new UiObject(retrySelector);
        if (!retry.waitForExists(5000) || retry.getVisibleBounds().height() < 44) {
            throw new AssertionError("missing full-sized Retry action for an earlier sentence");
        }
        class AccessibleRetry extends UiObject {
            AccessibleRetry() { super(retrySelector); }
            AccessibilityNodeInfo node() { return findAccessibilityNodeInfo(5000); }
        }
        AccessibilityNodeInfo action = new AccessibleRetry().node();
        if (action == null || !action.performAction(AccessibilityNodeInfo.ACTION_CLICK)) {
            throw new AssertionError("accessible Retry action was rejected");
        }
        deadline = System.currentTimeMillis() + 20000;
        do {
            AccessibilityNodeInfo node = slider.node();
            checkDescription(node, 3);
            status = supplemental(node);
            if (status.contains("Prepared so far 13/13 · retained 13 · 11 ready from here") && !retry.exists()) {
                if (!play.exists() || !status.contains("Position 15%")) {
                    throw new AssertionError("retry changed the reading position or started playback: " + status);
                }
                System.out.println("EARLIER_RECOVERED " + status);
                return;
            }
            sleep(250);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("earlier sentence was not recovered: " + status);
    }

    /** Open a disposable chapter with no voice installed at 320 dp and 175% text. */
    public void testColdChapterPace() throws Exception {
        Slider slider = new Slider();
        checkDescription(slider.node(), 1);
        openAndCheckTimelineStat("Estimated pace: 12.0 sentences/min");
        testCollapseLargeTextDetails();
        UiObject speed = new UiObject(new UiSelector().description("Playback speed 1×"));
        UiObject doubleSpeed = new UiObject(new UiSelector().description("Playback speed 2×"));
        if (!speed.waitForExists(5000) || !speed.click() || !doubleSpeed.waitForExists(5000) || !doubleSpeed.click()) {
            throw new AssertionError("could not set 2× playback");
        }
        openAndCheckTimelineStat("Estimated pace: 24.0 sentences/min");
        checkDescription(slider.node(), 1);
        System.out.println("PASS cold pace 12.0 at 1× and 24.0 at 2× without moving the playhead");
    }

    private void checkChapterCompletion(String expected, boolean startPlayback) throws Exception {
        UiObject play = new UiObject(new UiSelector().description("Play"));
        if (startPlayback && (!play.waitForExists(10000) || !play.click())) {
            throw new AssertionError("could not start chapter playback");
        }
        Slider slider = new Slider();
        long deadline = System.currentTimeMillis() + 60000;
        String description = "";
        do {
            AccessibilityNodeInfo node = slider.node();
            description = node == null ? "" : supplemental(node);
            if (description.contains("Position 100% in chapter") && description.contains(expected) && play.exists()) {
                System.out.println("PASS completion " + description);
                return;
            }
            sleep(200);
        } while (System.currentTimeMillis() < deadline);
        throw new AssertionError("missing " + expected + " on the chapter track: " + description);
    }

    public void testFinishBook() throws Exception { checkChapterCompletion("Book complete", true); }

    public void testFinishNarration() throws Exception {
        checkChapterCompletion("Narration complete · later chapters available", true);
    }

    public void testRestoreBookCompletion() throws Exception { checkChapterCompletion("Book complete", false); }

    public void testRestoreNarrationCompletion() throws Exception {
        checkChapterCompletion("Narration complete · later chapters available", false);
    }

    public void testReadCompletedChapterClock() throws Exception {
        String clock = openTimelineStat(new UiSelector().descriptionStartsWith("Time: "), "Time");
        if (!clock.matches("Time: ~([0-9]+:[0-9]{2}) / ~\\1")) {
            throw new AssertionError("expected two matching times at completion: " + clock);
        }
        System.out.println("COMPLETED_TIME " + clock);
    }

    private void openAndCheckTts(String expected) throws Exception {
        openAndCheckTimelineStat(expected);
        System.out.println("CHAPTER_TTS " + expected);
    }

    private void openAndCheckTimelineStat(String expected) throws Exception {
        openTimelineStat(new UiSelector().description(expected), expected);
    }

    private String openTimelineStat(UiSelector selector, String expected) throws Exception {
        UiObject expand = new UiObject(new UiSelector().descriptionContains("Expand chapter statistics"));
        if (!expand.waitForExists(10000) || !expand.click()) throw new AssertionError("could not expand statistics");
        UiObject stat = new UiObject(selector);
        Statistics statistics = new Statistics();
        for (int attempt = 0; attempt < 8; attempt++) {
            if (stat.waitForExists(750)) {
                Rect bounds = stat.getVisibleBounds();
                if (!bounds.isEmpty() && statistics.getVisibleBounds().contains(bounds)) return stat.getContentDescription();
            }
            AccessibilityNodeInfo viewport = statistics.node();
            if (viewport == null || !viewport.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) break;
            sleep(200);
        }
        throw new AssertionError("missing chapter statistic: " + expected);
    }
}
