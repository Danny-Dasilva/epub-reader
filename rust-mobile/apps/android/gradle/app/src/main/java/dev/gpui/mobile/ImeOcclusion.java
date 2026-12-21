package dev.gpui.mobile;
/** Bottom-docked IME overlap with a view already adjusted by the window. */
final class ImeOcclusion {
    static int overlap(int viewTop, int viewHeight, int windowBottom, int imeBottom) {
        if (viewHeight <= 0 || imeBottom <= 0) return 0;
        long viewBottom = (long) viewTop + viewHeight;
        long imeTop = (long) windowBottom - imeBottom;
        return (int) Math.max(0, Math.min((long) viewHeight, viewBottom - imeTop));
    }
    private ImeOcclusion() {}
}
