package dev.gpui.mobile;

public final class ActivePlaybackClockTest {
    private static void require(boolean condition, String message) { if (!condition) throw new AssertionError(message); }
    public static void main(String[] args) {
        ActivePlaybackClock clock = new ActivePlaybackClock();
        clock.reset(100, true);
        require(clock.sample(200) == 100, "playing time");
        require(clock.transition(250, false), "pause transition");
        require(clock.sample(900) == 150, "paused time must not count");
        require(clock.transition(1000, true), "resume transition");
        require(clock.sample(1050) == 200, "resumed time");
        require(!clock.transition(1049, false), "regressed transition accepted");
        require(clock.sample(1051) == 201, "regressed transition changed state");
        clock.reset(1100, false);
        require(clock.sample(1200) == 0, "new epoch retained old elapsed time");
        require(clock.transition(1200, true), "new epoch play");
        require(clock.sample(1300) == 100, "new epoch play time");
        clock.reset(0, true);
        require(clock.sample(Long.MAX_VALUE) == Long.MAX_VALUE, "long duration");
        try { clock.reset(-1, true); throw new AssertionError("negative clock accepted"); }
        catch (IllegalArgumentException expected) { }
    }
}
