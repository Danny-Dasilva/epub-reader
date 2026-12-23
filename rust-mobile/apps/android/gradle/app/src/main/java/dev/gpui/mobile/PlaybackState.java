package dev.gpui.mobile;

/** Whether speech is running. Kept apart from classes that load the native library, so updates work without it. */
final class PlaybackState {
    static volatile boolean active;
    private PlaybackState() {}
}
