# Experimental desktop reader

This is a GPUI Kit desktop prototype sharing `reader-epub`, `reader-search`,
and `reader-tts` with Android. It opens an EPUB through the platform file picker,
shows virtualized paragraph and image blocks, preserves bold, italic and
underline spans, supports chapter navigation, a virtualized chapter list and click-to-play a sentence,
previous/next sentence controls across chapters, approximate 15-second skip controls, and searches the book. Search
updates as you type, pages through all matches and shows match context; selecting
a result reveals it and starts playback. A CPAL
native output stream plays successive sentences through the default audio
device. Fresh profiles prefer mesm-tts, then Paradee, when their local assets are available.
The application uses locally provisioned voice models.

The most recently saved book also appears in **Continue Reading**. Open restores
the saved position; Resume restores it and starts audio. A bounded background
read can recover missing chapter and progress previews. See the
[Continue Reading check](../../benchmarks/results/desktop-continue-reading/README.md).

The library uses a responsive cover grid with title, author and saved progress.
Cover thumbnails load in the background in a bounded window around the visible
library area. Unsupported or oversized covers use placeholders. See the
[scrolling check](../../benchmarks/results/desktop-cover-window/README.md) and
[EPUB cover check](../../benchmarks/results/desktop-epub-cover/README.md).

Drop an EPUB from the file manager onto the library to open it through the same
import path as **Open EPUB**. The drop path has been verified on Linux X11.
`narrator-desktop BOOK.epub` opens a book at launch.

Reader-only search, chapter and playback controls appear while a book is open;
the library view keeps the import and library controls. A synthetic
[library-to-reader check](../../benchmarks/results/desktop-library-toolbar/README.md)
covered the visible and accessible controls.

The reader embeds the same Crimson Pro reading and DM Sans interface fonts used
by Android, with platform font fallback if registration fails. The font license
texts are in the Android asset notices and must accompany desktop distributions:
[Crimson Pro](../android/gradle/app/src/main/assets/licenses/CrimsonPro-OFL.txt)
and [DM Sans](../android/gradle/app/src/main/assets/licenses/DMSans-OFL.txt).
Heading levels and blockquote styling follow the original reader. Selecting a
sentence starts playback; selecting a chapter stops it.

The reading content begins with the chapter title and its number in the book.
The A− and A+ controls adjust reading text from 14 to 30 pixels and save the
choice. The virtualized list remeasures when the size changes.
At the end of each chapter, a footer offers **Continue to next chapter**;
the final chapter shows an end-of-book message. Manual chapter changes stop
playback, matching the original reader.

The reader includes an app-volume slider and mute control. The last audible
level is restored on unmute, and both settings persist in the desktop data
directory. The output callback ramps changes over five milliseconds. This is
independent of the operating-system mixer; see the [volume validation](../../benchmarks/results/desktop-volume/README.md).

The chapter track shows the selected sentence, position-based progress,
in-flight preparation, completed synthesis waiting for output, and sentences
fully sent to the output ring. Hover to preview a sentence
and its state, or click to seek and start playback. Hover and held-seek previews
use the same state colors as the track. The slider also exposes seek actions to
desktop accessibility clients.
Timeline seek, sentence navigation, search results and saved positions reveal the selected text inside long paragraphs. Selecting a sentence can reveal it independently of Follow or voice availability.
At widths above 900 px, the left margin shows the selected sentence's estimated page. It shares the search index's 250-word pagination, and the timeline statistics show the page at narrow widths too.
Queued Phonon sentences with successful speech-recognition alignment are shown
in green and counted separately. Leokani uses its own model timings and is not
counted as ASR aligned. Presented words use the matching timing-source color;
the color indicates the source, not a measured accuracy guarantee. The producer
validates word and audio ranges before displaying them and falls back to audio
without invalid marks; see [the validation](../../benchmarks/results/desktop-word-validation/README.md).
The current model-timed word fades in over 120 ms when the palette permits it;
reduced motion and contrast floors keep the mark static where appropriate.
No outgoing word is retained across an unverified timing gap.
For Leokani, the final mark uses the shared Rust correction when the trailing
PCM is quiet. The same corrected range is used for fresh and prepared speech.
[Cross-client validation](../../benchmarks/results/parity-ux-audit-2026-11-17/shared-terminal-highlight-verification.txt)
The prepared count and fully queued count are separate; the latter excludes a
sentence still being generated or sent. Some of a counted sentence may already
have been consumed by the output device. Desktop uses a bounded 8 MiB prefetch
budget for queued PCM and metadata, plus the current inference, resampling and
output buffers. This is an
initial desktop timeline, not yet the full Android timeline or web UI. See the
[desktop validation](../../benchmarks/results/desktop-timeline/README.md).

When stopped chapter preparation exceeds its cache, the track distinguishes
**Prepared earlier** from playable audio. The footer and accessible slider
report both the ready and previously prepared counts. The held seek preview
uses the same state as the painted track. [Cache rotation validation](../../benchmarks/results/parity-ux-audit-2026-11-17/desktop-rolling-prepare-verification.txt)

During playback or pause, **ready ahead** includes fully queued sentences and
complete prepared audio later in the chapter. **Fully queued** counts the
subset already submitted to the audio output. Both counts appear in narrow
and wide layouts and are exposed to accessibility tools.

While dragging the track, the preview reports listening time after the
target through the remaining chapters in the playback order. It uses
**Narration left** if that order skips supplementary material. The current
chapter time, queue and committed sentence remain visible until release.

Opening a saved position prepares upcoming audio first. Earlier sentences use
spare space in the 4 MiB chapter cache. The footer and accessible slider report
the remaining count if that cache fills. [Saved-position validation](../../benchmarks/results/parity-ux-audit-2026-11-17/resumed-preparation-web-desktop-verification.txt)

Desktop saves eligible complete sentences, including word timings and chunk
boundaries, in the library's cache. Reopening reads those records before starting
the voice. Playback can also use them after the working chapter cache fills.
Upcoming sentences can be saved even when the working cache has no room for
them. The track counts those sentences as prepared earlier until they become
live-ready.
The disk cache is capped at 256 MiB and 4,096 records of 16-bit PCM, with a
2 MiB limit per record. Changing the voice or relevant timing settings uses a separate entry.
Removing a book clears its saved audio.

When a single sentence exceeds the cache, its preview reads **Too large to
cache**, and preparation continues with the next sentence. Play can generate
and stream the long sentence directly. Remaining time shows a minimum based on
measured audio until the full duration is available. [Duration and seek validation](../../benchmarks/results/parity-ux-audit-2026-11-17/oversized-time-verification.txt)

Voice initialization shows its current setup stage above the chapter player
during stopped preparation or playback. The transport stays in place when the
meter clears. The chapter track continues to report position and ready audio.
[Initialization validation](../../benchmarks/results/parity-ux-audit-2026-11-17/reader-parity-confirmation-2026-11-19.md)

At chapter sleep, the presented audio boundary sets chapter progress to 100%
and saves the completed sentence. Resume continues into the next unread chapter.
Reopening the book preserves the completed chapter until playback starts again.

The track also shows book position and approximate chapter and remaining
narration times. Estimates use generated sentence durations as they become
available; the initial five-second-per-sentence estimate is marked rough.
The current chapter and estimated page are shown alongside those statistics;
pages use the web reader's 250-words-per-page calculation, not fixed EPUB pages.
Follow keeps the spoken line at the top or center of the reading area and
glides to the next line. A manual scroll temporarily suspends follow for one sentence
advance; the follow control resumes it immediately. The enabled state and
position are saved locally.
See the [statistics validation](../../benchmarks/results/desktop-stats-final/README.md).

On the reading surface, Space toggles playback, Left/Right skip approximately
15 seconds, Up/Down select sentences, [ and ] step playback speed, M toggles
mute, and T cycles the dark, sepia and light themes. The theme selection is
saved locally and starts in dark mode. Focused controls keep their own keys.
Up/Down, the sentence buttons and Linux system Previous/Next can step into
supplementary chapters. Automatic playback follows the EPUB’s linear order.
Escape closes the search, chapter list, or speed panel.

The speed button in the transport opens six playback presets. Choosing one
applies it during playback, saves it, and returns focus to the speed button.
Escape dismisses the presets and returns focus to the same control.

The track, chapter progress, and playback controls share the bottom of the
reader. The seven transport buttons follow the browser player's order.
Settings includes EPUB import, text size, theme, sentence navigation, voice,
volume, follow, and sleep controls. The panel opens above the track and
supports Page Up and Page Down. The header keeps the library, chapter picker,
and search available while reading.

The primary playback, voice and sentence-navigation controls expose button
roles, labels and accessibility activation. A Linux AT-SPI smoke check is
recorded [here](../../benchmarks/results/desktop-a11y-controls/README.md);
spoken screen-reader and keyboard traversal checks remain open.

Library, search and chapter controls also expose accessibility actions; a
[two-chapter AT-SPI check](../../benchmarks/results/desktop-nav-a11y/README.md)
covered navigation and boundary labels. Disabled-state semantics and spoken
screen-reader behavior remain open.

```sh
cd rust-mobile/apps/desktop
export NARRATOR_PARADEE_MODEL=/absolute/path/to/paradee-8m-v1.3
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
cargo +1.97.1 run --release
```

For Phonon, set `NARRATOR_PHONON_MODEL` to the complete Phonon 31m checkpoint directory.
`rust-mobile/scripts/download-phonon.sh` provisions a pinned checkpoint.

Choose Mesm, Paradee, Phonon, Leokani or Sky v3 under **Voice** in the reader
settings. Mesm and Paradee also offer the same **Speaker** choices as Android. Changing
voices during a session restarts at the current sentence and preserves whether
the session was playing or paused. Changing voices while stopped waits for Play.
For Mesm, Paradee, Leokani and Sky, **TTS** cycles generation speed through the Android presets from
0.9× to 1.5×, with 1.05× as the default; the setting is saved locally. Changing
it during a session restarts the current sentence and regenerates its word
timings. This controls speech generation, not playback speed. Phonon
does not support this generation setting. A muted PipeWire smoke test covered a paused change and resume; the ALSA null
output rejected native pause. See [the validation record](../../benchmarks/results/desktop-pipewire-pause/README.md).

The selected voice is saved in the desktop data directory. The optional
`NARRATOR_TTS_VOICE` launch setting overrides the saved choice without
changing it. Supported values are `mesm`, `paradee`, `phonon`, `leokani` and
`sky`; a speaker can follow the first two, as in `mesm:hugh`.
A fresh profile prefers mesm-tts Heart when provisioned. Set `NARRATOR_MESM_MODEL`
to the directory prepared by `rust-mobile/scripts/download-mesm.sh`, or place it
beside the Phonon directory as `mesm-tts`. It also needs the Paradee
directory for its pronunciation files. Set
`NARRATOR_PARADEE_MODEL` to the directory prepared by
`rust-mobile/assets/android/download-paradee.sh`, or place it beside the
Phonon directory as `paradee-8m-v1.3`. Paradee uses the same English voice and
pronunciation files as Android. Mesm and Paradee time words from their own
models. Precise timing for Phonon and Sky uses `NARRATOR_ALIGNMENT_MODEL`
or the `wav2vec2-ctc` directory beside the Paradee directory. Without mesm-tts or
Paradee, a fresh profile selects provisioned Sky v3 or Phonon. Set
`NARRATOR_SKY_MODEL` to the Sky v3 directory
containing `config.json`, `symbols.json` and the `onnx` models, and provision
the eSpeak bundle described below. To use Leokani, set
`NARRATOR_LEOKANI_MODEL` to a directory containing `leokani-aligned.onnx` and
`config.json`. On Linux, provision the eSpeak bundle described below. The app
looks for an `espeak` directory next to its executable, or in
`NARRATOR_ESPEAK_BUNDLE` if set. Alternatively, set
`NARRATOR_ESPEAK_LIBRARY` to a specific eSpeak NG shared library; this takes
precedence over the bundle. Optionally set `NARRATOR_ESPEAK_DATA` to the
directory containing `espeak-ng-data`. With an explicit library and no data
setting, eSpeak uses its default data; with a bundle it uses the matching
bundled data unless explicitly overridden. If
the model directory also contains the provisioned `g2p` files, supported
phrases use that contextual frontend; other phrases use eSpeak. Leokani,
eSpeak NG, and the optional G2P assets have separate license terms; see the
repository's notices before distributing them. Paths must be configured before
starting the app; missing model or eSpeak files produce an error when playing.

Some older Linux system eSpeak libraries suppress repeated one-letter words,
which can omit speech. For example, Ubuntu eSpeak NG 1.52 on the test host
emitted only three phoneme groups for ten consecutive `I` words. Build a Linux
bundle from the same fixed eSpeak revision pinned for Android. The script checks
the revision and clean checkout, builds matching data, records hashes and
licenses, and refuses to overwrite an existing destination. From the repository
root:

```sh
git clone https://github.com/espeak-ng/espeak-ng.git /tmp/narrator-espeak-source
git -C /tmp/narrator-espeak-source checkout c644946a0f59c7d21a120d220aba475d6916e1f1
bash rust-mobile/scripts/build-espeak-desktop.sh /tmp/narrator-espeak-source /tmp/narrator-espeak-bundle
export NARRATOR_ESPEAK_BUNDLE=/tmp/narrator-espeak-bundle
```

On the test Linux host, the pinned library retained the repeated `I` and `w`
examples and passed both Leokani native-output functional tests using a null
sink. That sink discards sound; this is not a listening or timing test. The
bundle is local and must be included deliberately when packaging. Repeated symbols
may still be deliberately limited by eSpeak.

Leokani displays model-derived word intervals only when provenance and token
timings can be mapped safely; missing mappings do not stop speech. Long
phrases are split at safe phoneme boundaries and may sound different at the
cuts. When the tokenizer drops phoneme graphemes that its vocabulary does not
support, the affected sentence displays a warning about possible speech changes;
incomplete highlighting is reported alongside it. Playback continues, so the
warning does not guarantee pronunciation. All voices are checked for the 24 kHz model output required by the
desktop resampler and word clock; incompatible model assets show an error.
Timing and transitions have not been validated by listening on desktop.

Development and test builds omit debug symbols to reduce disk usage. Set
`CARGO_PROFILE_DEV_DEBUG=2` or `CARGO_PROFILE_TEST_DEBUG=2` when full symbols
are needed; those builds use more storage.

On Linux, build prerequisites include the development packages for xkbcommon and xkbcommon-x11 in addition to the GPUI platform dependencies; audio also needs ALSA development headers and a working audio device. File picker support requires a working desktop portal. The source compiles on this Linux host with Rust 1.97.1. Where only versioned xkbcommon runtime libraries are installed, link verification can use local symlinks in a temporary directory and `LIBRARY_PATH`; production builds should install the development packages.

Set `NARRATOR_ALIGNMENT_MODEL` to a local wav2vec2 CTC model directory and
`ORT_DYLIB_PATH` to a compatible ONNX Runtime library to enable experimental
word alignment. If the model or runtime is unavailable, or the spoken text
cannot be mapped safely to source text, playback continues without word timing
and displays a warning. Sentence-specific warnings follow the presented audio
and clear on a later aligned sentence; model-loading failures remain global.
Model provisioning is described in the repository's
`rust-mobile/README.md` and scripts. No automatic model download occurs.

During playback, a bounded PCM ring feeds the native audio callback. The reader
uses CPAL's estimated output presentation timestamps to advance the sentence,
save progress, and highlight aligned words. The timestamp is an output-device
estimate: physical speaker and Bluetooth latency and alignment accuracy have
not been measured here. Sentence generation and alignment happen ahead of
playback, with automatic transitions through subsequent chapters. Pause and
resume use the native output stream. Immediately after resume, highlighting waits
for a fresh output callback; the previously queued audio may play without a
word highlight during that interval.

If playback fails after audio has started, the reader saves the latest sentence
supported by its sampled presentation clock, including a short sentence that
finished between interface updates. A missing clock sample cannot prove that a
later sentence played. This recovery policy has host tests; device output and
actual failure timing have not been validated.

If queued audio makes no output-callback progress for two uninterrupted minutes
while unpaused, playback ends with an error. Pause/resume transitions, newly
consumed frames, and an empty queue reset this watchdog; model loading and slow
synthesis with no queued audio do not start it. A prolonged output-route
interruption can therefore end playback. An in-progress model or platform call
cannot be interrupted by the watchdog. Synthetic stalled-ring tests and a
Linux null-sink functional test passed; physical devices, Bluetooth routes and
audio quality remain unverified.

Narration walks the shared book lazily rather than cloning the remaining text.
The UI retains a short history of presented sentence ranges and redraws when
the observed sentence, word or status changes. This limits those specific
allocations and avoids unconditional timer-driven redraws; it does not bound
all model, sentence, or GPU memory, and desktop performance remains unmeasured.
The **Auto-scroll** control is on by default. It follows the active word when
available, or the current sentence otherwise, including within a paragraph
taller than the viewport. Turning it off allows manual scrolling within a
chapter; narration still changes the displayed chapter at chapter boundaries.
The sentence fallback has been exercised in a synthetic Linux GUI test; word
following, scrolling smoothness and other desktop platforms need validation.
The setting lasts for the current app session and does not yet persist.
Changing sentences during playback cancels the old session and restarts at the
new sentence. Output sessions are serialized, so a synchronous model inference
that is already running can delay the restart. When playback is paused or
stopped, selecting a sentence waits for Play.

The `--smoke BOOK.epub MODEL_DIR` entrypoint tests synthesis through a separate
legacy Linux pipe without opening the GUI. The repository script
`rust-mobile/scripts/test-desktop-smoke.sh` captures PCM with a fake player;
it does not exercise CPAL or validate physical audio output.

There is a separate ignored `phonon_runs_through_native_output_on_explicit_test_device`
test for the CPAL stream and real Phonon inference. It requires
`NARRATOR_DESKTOP_NULL_SMOKE=1`, a staged `NARRATOR_PHONON_MODEL`, and a
deliberately configured disposable audio sink. On Linux it has been run with
an ALSA `pcm.!default { type null }` configuration. That discards audio; it is
a native-pipeline functional test, not a speaker, timing, or listening test.

Books and reading positions are stored in the local library. The library's
Remove action asks for confirmation before deleting the stored book and its
saved progress. Saved entries show their chapter and book progress when a
matching preview is available. **Import web backup** imports the JSON produced
by the web exporter, preserving existing native progress on duplicate books.
The library offers explicit actions to apply recognized imported appearance
and auto-scroll settings. Other imported web preferences are retained but not
applied. Set
`NARRATOR_DATA_DIR` to select its directory. Library listings load on a
background executor at startup and when returning to the library; opening the
library itself still occurs at startup. The app still lacks feature parity,
settings, polished error handling and desktop packaging.
Search is capped at 100 matches and cannot span sentences. Images use fixed-height
contained boxes. GUI rendering, accessibility, audible transitions, timing,
CPU use and performance require real-device validation. macOS and Windows CPAL
backends are intended but have not been compiled or tested in this project.
