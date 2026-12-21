package dev.gpui.mobile;

import androidx.media3.common.Player;
import androidx.media3.common.SimpleBasePlayer;
import java.util.concurrent.atomic.AtomicLong;

/** Run on Android with the pinned Media3 library, not a stubbed State class. */
public final class Media3PositionSupplierIntegrationTest {
    public static void main(String[] args) {
        AtomicLong confirmed = new AtomicLong(100);
        SimpleBasePlayer.State state = new SimpleBasePlayer.State.Builder()
                .setPlayWhenReady(true, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
                .setPlaybackState(Player.STATE_READY)
                .setPlaylist(java.util.List.of(new SimpleBasePlayer.MediaItemData.Builder(new Object()).build()))
                .setContentPositionMs(confirmed::get)
                .build();
        if (state.contentPositionMsSupplier.get() != 100) throw new AssertionError("initial sample");
        confirmed.set(250);
        if (state.contentPositionMsSupplier.get() != 250) throw new AssertionError("dynamic sample");
        confirmed.set(250);
        if (state.contentPositionMsSupplier.get() != 250) throw new AssertionError("extrapolated stall");
        System.out.println("Pinned Media3 dynamic supplier passed");
    }
}
