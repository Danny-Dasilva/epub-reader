# Desktop chapter selection during playback startup

On an isolated Linux Xvfb display with an ALSA null output, [this scripted run](chapter-playback-test.py) opened a synthetic 20-chapter book, selected chapter 20, started playback and then selected chapter 15 while the voice was loading. The [loading screen](loading.png) showed an active session; the [screen after navigation](after-navigation.png) showed chapter 15 selected and the Play control restored. The test display and temporary library were removed.

This is a UI-state check during one startup interleaving. It does not prove that audio already presented on a physical device stops promptly, measure audible transitions, test rapid replacement races, or validate another desktop platform.
