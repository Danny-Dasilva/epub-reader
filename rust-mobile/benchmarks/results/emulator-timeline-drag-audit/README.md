# First large drag move investigation

On the current debug APK (`c653f72dacbdf12e078614f0de6658c4312dfc0556ec88feb6e492efd8697939`), a disposable silent Android 15 emulator opened a fixture at completed sentence 6/24. On its 320×640 dp screen the track spans approximately x=20–300. The test sent a touch down at x=80 followed immediately by moves at x=230, 80, 230, 80, 100 and 230, capturing each preview.

The marker centers measured at x=295, 85, 237, 85, 97 and 237 respectively. Thus the first x=230 move previewed the last sentence, while later moves to the same coordinate previewed sentence 19. In a separate [run with a one-second delay after touch-down](../emulator-timeline-drag-delayed/preview-0-230.png), the first x=230 move placed the marker at x=237. These are two runs of synthetic shell-injected events; the coordinates observed by the app have not been logged, and this does not determine whether injection, Android event processing or the app caused the jump. It does not validate real finger input.

The [test script](run.py) and delayed variant use a synthetic book, private ADB server and disposable AVD. Further work should capture the app-received touch and track geometry for the first event and test actual device gestures before selecting a fix.
