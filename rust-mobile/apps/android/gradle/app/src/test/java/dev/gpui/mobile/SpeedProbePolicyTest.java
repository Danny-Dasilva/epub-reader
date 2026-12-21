package dev.gpui.mobile;

public final class SpeedProbePolicyTest {
    public static void main(String[] args) {
        for (float speed : new float[]{0.5f, 1.0f, 1.5f, 2.0f})
            if (!SpeedProbePolicy.allowed(speed)) throw new AssertionError("valid speed rejected");
        for (float speed : new float[]{0f, -1f, 3f, Float.NaN, Float.POSITIVE_INFINITY})
            if (SpeedProbePolicy.allowed(speed)) throw new AssertionError("invalid speed accepted");
        if (SpeedProbePolicy.bufferBytes(24_000, 24_000) <= 48_000)
            throw new AssertionError("buffer must exceed two times minimum");
        try { SpeedProbePolicy.bufferBytes(Integer.MAX_VALUE, 24_000); throw new AssertionError("overflow accepted"); }
        catch (IllegalArgumentException expected) {}
        if (!SpeedProbePolicy.confirmed(1.5f, 1.5f, 1f, 2, 2)) throw new AssertionError("matching readback rejected");
        if (SpeedProbePolicy.confirmed(1.5f, 1f, 1f, 2, 2)
                || SpeedProbePolicy.confirmed(1.5f, Float.NaN, 1f, 2, 2)
                || SpeedProbePolicy.confirmed(1.5f, 1.5f, 1.2f, 2, 2)
                || SpeedProbePolicy.confirmed(1.5f, 1.5f, 1f, 0, 2))
            throw new AssertionError("mismatched readback accepted");
        System.out.println("Speed probe policy passed");
    }
}
