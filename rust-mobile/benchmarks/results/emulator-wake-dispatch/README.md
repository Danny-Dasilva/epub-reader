# Android looper wake experiment

A disposable Android 35 x86 emulator using software graphics and ARM translation was used with a synthetic two-chapter EPUB. The baseline APK was copied from the Moto without changing its data (SHA-256 `1962af124e12131f21cc1cd0d2fc5e2fae0f2465f4aabafa450e02cd10d44e04`). The opt-in wake-dispatch candidate was `f6b007c14d70ab08a6025571059018235b3f90fa11dd3ee09996b0ef924f512c`; the later diagnostic APK was `dc2b5634987e5dfd9083fd1f435f941a5b446d81369c3669f1896a53dbf1c750`. Neither candidate was installed on the Moto.

Both builds opened the book, changed chapters and returned from Home. A baseline interaction log contained 277 `Spurious ALOOPER_POLL_CALLBACK` diagnostics; a separate candidate interaction log contained none. A baseline idle sample contained none. Runs differed in timing and interactions on a heavily loaded emulator, so this is not evidence of improved performance or battery use.

In the first candidate search attempt, Gboard suggested `hi` while the search field remained empty; the baseline accepted the same keys and found a result. A repeat with metadata-only diagnostic logging succeeded: the field contained `hi`, the expected result appeared, and both events were enqueued for the current session and drained with an input handler present. Screenshots document all three observations. The initial failure is unresolved and could be timing or test dependent. Diagnostic logging was removed from source after the test.

The feature remains disabled by default. Audio, timing accuracy, rotations, long-running lifecycle behavior and physical-device performance were not tested. The emulator had no voice model and was under significant system pressure. Prior device reader ANRs remain unresolved.
