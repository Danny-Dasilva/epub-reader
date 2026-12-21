package dev.gpui.mobile;
public class ImeOcclusionTest {
  static void check(int expected, int top, int h, int bottom, int inset) {
    int actual = ImeOcclusion.overlap(top,h,bottom,inset);
    if(actual != expected) throw new AssertionError(expected + " != " + actual);
  }
  public static void main(String[] a) {
    check(300, 0, 800, 800, 300); // unchanged content, keyboard overlays it
    check(0, 0, 500, 800, 300); // platform has already resized it
    check(100, 100, 500, 800, 300); // partial overlap with moved content
    check(0, 100, 500, 800, 0); // hidden/floating inset
    check(0, 0, 0, 800, 300); // not laid out
    check(500, Integer.MAX_VALUE - 10, 500, 800, 300); // saturate, not overflow
  }
}
