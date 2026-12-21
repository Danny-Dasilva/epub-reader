package dev.gpui.mobile;

public final class PlaybackSpeedPolicyTest {
    private static void require(boolean value, String message) { if (!value) throw new AssertionError(message); }
    public static void main(String[] args) {
        for (int speed : new int[]{50,75,100,125,150,200}) require(PlaybackSpeedPolicy.valid(speed), "preset rejected");
        for (int speed : new int[]{-1,0,51,175,201,Integer.MAX_VALUE}) require(!PlaybackSpeedPolicy.valid(speed), "invalid preset accepted");
        require(PlaybackSpeedPolicy.bufferBytes(16000,24000) > 2 * 16000, "2x buffer too small");
        require(PlaybackSpeedPolicy.bufferBytes(1000,24000) == 48000, "baseline buffer changed");
        try { PlaybackSpeedPolicy.bufferBytes(Integer.MAX_VALUE,24000); throw new AssertionError("overflow accepted"); }
        catch (ArithmeticException expected) { }
        try { PlaybackSpeedPolicy.bufferBytes(0,24000); throw new AssertionError("invalid minimum accepted"); }
        catch (IllegalArgumentException expected) { }
    }
}
