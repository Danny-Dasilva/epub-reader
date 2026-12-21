package app.narrator.vkretire;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;

/** Private diagnostic: three sequential surfaces, never used by the reader. */
public final class MainActivity extends Activity {
    static { System.loadLibrary("vkretire"); }
    private static native int runPresent(Surface surface, int cycle);
    private int cycle;

    @Override public void onCreate(Bundle state) { super.onCreate(state); next(); }
    private void next() {
        SurfaceView view = new SurfaceView(this);
        view.getHolder().addCallback(new SurfaceHolder.Callback() {
            private Thread worker;
            @Override public void surfaceCreated(SurfaceHolder holder) {
                final int current = ++cycle;
                Log.i("VkRetire", "surfaceCreated cycle=" + current + " surface=" + System.identityHashCode(holder.getSurface()));
                worker = new Thread(() -> {
                    int result = runPresent(holder.getSurface(), current);
                    Log.i("VkRetire", "cycle=" + current + " result=" + result);
                    runOnUiThread(() -> {
                        if (result != 0) { Log.e("VkRetire", "FAIL cycle=" + current); return; }
                        if (current == 3) Log.i("VkRetire", "COMPLETE cycles=3");
                        else next();
                    });
                }, "vk-retire-probe");
                worker.start();
            }
            @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}
            @Override public void surfaceDestroyed(SurfaceHolder holder) {
                Log.i("VkRetire", "surfaceDestroyed surface=" + System.identityHashCode(holder.getSurface()));
                // No surface use after this callback. On timeout the isolated
                // diagnostic process exits rather than destroying live state.
                Thread active = worker;
                if (active != null && active.isAlive()) {
                    try { active.join(8000); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
                    if (active.isAlive()) android.os.Process.killProcess(android.os.Process.myPid());
                }
            }
        });
        setContentView(view);
    }
}
