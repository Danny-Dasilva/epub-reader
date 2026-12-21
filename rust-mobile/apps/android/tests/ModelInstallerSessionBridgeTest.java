import dev.gpui.mobile.ModelInstaller;

/** Verify the real prepared entry points retain cancellation before dispatch. */
public final class ModelInstallerSessionBridgeTest {
    public static void main(String[] args) {
        if (!ModelInstaller.beginInstall() || ModelInstaller.beginInstall())
            throw new AssertionError("install reservation");
        ModelInstaller.cancel();
        String phonon = ModelInstaller.installPreparedPhonon(null);
        if (!"Model installation cancelled".equals(phonon))
            throw new AssertionError("Phonon early cancellation: " + phonon);
        if (!ModelInstaller.beginInstall()) throw new AssertionError("Phonon reservation retained");
        ModelInstaller.cancel();
        String leokani = ModelInstaller.installPreparedLeokani(null, true);
        if (!"Model installation cancelled".equals(leokani))
            throw new AssertionError("Leokani early cancellation: " + leokani);
        if (!ModelInstaller.beginInstall()) throw new AssertionError("Leokani reservation retained");
        ModelInstaller.abandonInstall();
    }
}
