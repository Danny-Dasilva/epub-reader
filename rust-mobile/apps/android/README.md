# Experimental Android reader

This Android-first GPUI reader provides a persistent library, EPUB and web
backup import, search, voice models, word highlighting, and a
Media3 playback service. The service owns synthesis and lazily traverses the shared book;
the interface follows sentence boundaries and allows manual scrolling. Voice
preference persists. Auto uses the bundled mesm-tts Heart voice, then bundled
Paradee Heart. Without either bundle it uses a saved idle Phonon speed probe
when available, and otherwise chooses the conservative available model. The versioned probe
measures warmed full-sentence synthesis plus CTC alignment against the actual
generated audio; missing or failed alignment cannot yield a passing result.
It invalidates old synthesis-only results and caches the model and alignment
file identities. The probe is low-priority and cooperatively cancelled by
playback; model loading and an ongoing alignment call are not preemptible and
could temporarily compete for resources. After an Auto playback session ends,
the app waits three seconds and attempts a probe only if that session is still
current and playback remains idle. A probe is a single-phrase device
observation, not a guarantee of real-time playback under heat or load.
The normal pre-alpha build also exposes the web reader's Sky voice as an
explicit selection; its model is installed from the packaged web assets. Sky
is not selected by Auto. A short, silent emulator run exercised preparation
and playback, but audible quality, word timing and physical-device performance
remain unverified. Its CTC word-timing model is a separate download; without
it, Sky falls back to sentence highlighting with a warning. Diagnostic
Phonon pipeline features that conflict with `experimental-sky` require
`--no-default-features` and the desired compatible features explicitly.
After installing Phonon, the interface reports that the voice is ready before
starting this optional probe. An Auto-mode probe is attempted only after a
three-second idle period, and a new playback session can cancel it.
Download progress and results have their own dismissible notice, so an
installation finishing in the background does not overwrite the current
playback state or its alignment warning.
The installer reserves its cancellation token before the background task is
queued, and the same token covers both Phonon and its aligner. Cancellation
between those downloads can leave the already installed Phonon files in place;
the two model-directory replacements are individually staged, not one atomic
transaction.

Settings, **About** shows the version, which is also at the end of the library,
and has the updates, backup, diagnostics and licenses. **Back up** saves the
books, reading positions and settings in one ZIP file. **Restore a backup**, also
in the library, adds what the file has and removes nothing; it changes the
settings only when the library is empty. It also opens a JSON backup from the
[original web library export helper](../../tools/export-web-library.js); use the
**Apply imported** controls in Settings to bring over its supported preferences.
**Share diagnostics** offers recent errors and device details to another app,
without book titles or text. If the library's index is damaged, the app restores
its last good copy or rebuilds it from the stored books, which loses positions.

The reader's secondary controls offer text sizes from 14 to 30 in two-point
steps. The Android preference persists across restarts; changing it remeasures
the reading list while preserving the approximate proportional position within
the first visible row. Small screens expose the controls through
**Settings**. Physical-device layout and accessibility remain unverified.
The same controls select Dark, Sepia, Light or the system's theme and persist the selection. The
light palettes keep the active-word background opaque during its transition
to maintain text contrast; the previous word can still fade out. Android
system-bar icon appearance follows the selected theme.

Short or narrow windows use a compact reader layout. The primary playback and
chapter controls stay visible, while **Settings** opens a scrollable panel
with the voice, sleep timer and model actions. Landscape phones, below 480 dp of
height, show the text and the player side by side. There, chapter **Details**
scrolls separately from the timeline and queue. In the shortest landscape
windows, Details uses the reading pane until it closes. The landscape seek
preview also uses that pane so the current position and live queue stay visible
while the seek is held. In compact search, sentence
controls return after search closes. On Android API 30 and later, an
application-level inset bridge adjusts the reader for a bottom-docked keyboard
and the measured status bar or cutout. It listens on the window's root view,
because Android 14 and earlier consume those insets before the content view.
In tight landscape search, the player bar is hidden until the keyboard closes.
An API 34 emulator and a Pixel 9 Pro XL covered search and dismissal in
portrait, and one API 35 emulator covered rotation; floating keyboards and other
OEM behavior remain unverified. API 26–29 retains the previous layout and its
keyboard-overlap limitation, with 24 dp of status bar padding. See the [IME candidate report](../../benchmarks/results/android-ime-normal-candidate-2026-11-09/README.md).

At 320 dp and wider the player labels the chapter and Settings buttons. The
centered Play button measures 56 × 52 dp at 320 dp and grows to 72 × 52 dp
as space allows. All seven controls fit on one row from 312 dp wide. The
compact reader announces steady playback on the Pause button and uses that
space for book text. Portrait phones announce the paused and stopped labels there
too. Playback warnings still appear in the reader.

The portrait phone footer shows the time and percentage left in the chapter and
in the book, then the sentence number and how many of the sentences ahead are
preloaded. The solid track follows the web timeline: purple for played, orange
for preloaded, green once words are aligned. Time left covers narrated chapters;
the book percentage also counts supplementary ones. **Details** keeps that summary
above a scrollable panel with TTS coverage and the queue counts.
Scroll the panel for the rest of the chapter and queue statistics and
the timeline key. The footer uses the compact arrangement at 375 dp with
175% system text. Below 340 dp at that text size, the time estimate uses
**Book** or **Narration** beside the duration in landscape. The track and Details announce
the full remaining-time label. Opening Details reveals the sentence controls
alongside the chapter slider and transport. Sentence buttons, hardware Up/Down
keys and system Next/Previous follow all readable chapters, including
supplementary material. System −15/+15 skip four visible sentences within the
chapter. Automatic playback follows the EPUB’s linear order.

The reading position is saved on every pause, seek and chapter change, and every
five seconds during playback. Scrolling while nothing is playing moves the
position to the first full sentence on screen once the scroll settles, so silent
reading is saved too. Paused speech keeps its place while you look around.

The chapter title opens **Contents**: the publisher's own table of contents, with
an estimated length for each entry, opened at the current one. Lines of a
contents page inside the book are links too. **Previous** first returns to the
start of a chapter under way, then goes to the one before. After any jump, a
**Back to …** button returns to the earlier place for ten seconds. Files the
publisher leaves out of the contents are named from their opening words when
their title is only a filename, and that filename is not shown or read out.

On phones, search fills the screen down to the keyboard. Results are grouped by
chapter, each with its page and percentage through the book. Scrolling them hides
the keyboard. Back closes the open panel first and then leaves the app, with
speech still playing.

After reopening a saved position, Android prepares the selected sentence and
the rest of the chapter ahead first. Earlier sentences can then use spare
space in the same bounded cache. The chapter total includes earlier audio.
While stopped, **ready from here** includes the selected sentence. During
playback and pause, **ready ahead** counts complete audio after the playhead,
including retained audio and complete queued audio. **Queued** counts complete
sentences in the handoff or the player. **Sent ahead** counts upcoming
sentences that have reached the player with only part of their audio
available. Held seek previews say **Partly sent** for those sentences.
**Retry preparation** in Chapter Details can retry earlier failures while
leaving the selected sentence and cached audio in place.

If a sentence exceeds the preparation limit on its own, the chapter track
reports **Too large to cache** and preparation continues with the rest of the
chapter. The time estimate and seek preview show a minimum calculated from
measured audio. Play streams the sentence and replaces the minimum when its
full duration is known. [Android verification](../../benchmarks/results/parity-ux-audit-2026-11-17/android-oversized-verification.txt)

When audio preparation is pending during playback or pause, the compact
summary fits the waiting, queued, and sent counts on one row where space
permits. The slider’s accessibility description keeps the full “sent ahead”
label. The sentence currently being prepared is available below the overview
in expanded Details.

The playback transport queues at most sixteen 12,000-frame mono PCM chunks
(at most 768 KB, or eight seconds at 24 kHz), plus one sender chunk and one in
the output writer. Sentence metadata uses queue slots too. The additional
lookahead lets the producer begin synthesizing the next sentence earlier; it
does not guarantee uninterrupted playback on a given device. The pipeline still
holds each complete synthesized sentence (or long Leokani chunk) for timing/alignment, and the
aligner and model allocate separately. The book itself remains in memory, and
timeline retention discards consumed prefixes behind a two-second presented
frame margin while preserving the most recent prior segment. Paused, zero, and
backward clock observations never advance pruning. A large backward clock jump
can leave old highlights unavailable until the timeline catches up; a future
in-session seek must create a fresh timeline. Oversized sentences and future
timeline entries can still consume substantial memory; this is not a total cap.
Phonon waits for the sentence and its alignment before submitting audio.

When Play selects a Leokani sentence whose chunked preparation began within
the last 500 ms, the reader cancels that preparation and streams the sentence.
Use the `experimental-long-preload-interrupt` feature to reproduce this
default behavior in a build with a custom feature set.

When the queue is full, the producer waits for space or for its session's
cancellation signal instead of retrying on a timer. Stop and navigation wake
blocked queue operations. Host tests and one instrumented disposable-emulator
Stop covered a full queue; physical-device latency and power remain unmeasured.
See the [queue experiment](../../benchmarks/results/android-queue-full-stop-2026-11-09/README.md).
Output fails if nonblocking writes make no progress for two minutes while
unpaused, or if the playback head does not advance for two minutes while
draining unpaused. Pauses, pause/resume transitions and advancing frames reset
the corresponding watchdog. The drain ignores regressed and out-of-range
playback heads rather than treating them as proof that queued audio played;
short-stream startup retries after an invalid head. This avoids holding the playback service
indefinitely on a stalled output; an unusually long route interruption can
therefore end playback with an error. A platform call that itself blocks cannot
be preempted by these checks. The watchdogs have host tests but need
physical-device and Bluetooth validation.
Drain cleanup also checks the exact output identity before detaching resources,
so a delayed old drain cannot release a replacement track or abandon its audio
focus. A host race test covers the gate; real Android lifecycle behavior still
needs device validation.
On Android 12 / API 31 and newer, a natural end-of-stream with fewer queued
frames than the track's startup threshold lowers that threshold to the
existing queued frame count before draining. The normal buffer and threshold
are retained for longer streams, and no silence is inserted. If playback is
paused, the check retries after resume. Older Android releases do not expose
the same threshold API and retain the previous behavior; short-stream startup
on those releases and audible route timing still need device validation.
While paused, the PCM writer and drain wait on playback controls instead of
polling at their active-output intervals. Resume signals the wait; a 100 ms
fallback allows cancellation to be observed even if no resume occurs. Host
tests cover the wakeup and cancellation paths, but phone power and latency have
not been measured.
The default Android build prepares text rows and image placeholders on the UI
thread, then converts image data one at a time
on a background executor. One active chapter job and one replaceable pending
job are retained; older results are rejected after a book, chapter or row-plan
change. A fixed-height parent keeps loaded images and pending placeholders at
the same row height, and each result is applied without resetting the list or
scroll position. Square, portrait and landscape synthetic images were checked
in a translated emulator; real-book coverage and physical-device behavior need
validation. One in-flight decode is
not preemptible, and the queue does not cap EPUB size, image size, model memory,
GPUI's later image decoding, or total process memory. First/all-image benchmark
events measure handoff to UI state, not actual visible pixels. Physical-device
responsiveness, memory and audio contention remain unmeasured. Use
`--no-default-features` to retain synchronous preparation for comparison.
The separate `benchmark-background-image-batches` feature includes that worker
and hands off its first image individually, then prepares up to four images
per background task and applies each batch in one UI update. It checks for a
superseding job between conversions and validates the book, chapter and row
generation before applying a batch. A batch can delay later images and retain
up to four encoded buffers; there is no byte-size or process-memory cap and a
single conversion cannot be interrupted. Conversion here is base64 to encoded
image bytes, not bitmap decoding or GPU upload. Batch queue and UI-apply events
are diagnostic scheduler/state timings, not visible-pixel or frame measurements.
This is an opt-in comparison, not a production performance recommendation.
The optional `benchmark-phonon-pipeline` build instead overlaps synthesis of
the following sentence with alignment and queueing of the current sentence.
It uses a zero-capacity handoff, so at most the worker's sentence and the
producer's current sentence are retained across this handoff. Each generated
PCM vector is rejected if its length or observed allocated capacity exceeds
480,000 frames (20 seconds at 24 kHz); allocation can temporarily exceed that
threshold before the capacity check. Source input is limited to 64 KiB and handed-off normalized word
metadata to 512 KiB. These limits do not cap model internals, temporary
normalization/alignment allocations, output queues, book memory or total
process memory. Oversized input fails explicitly, and in-progress inference or
alignment cannot be preempted. This diagnostic feature is incompatible with
the separate cold-alignment and staging features. It can be combined with
`benchmark-sentence-trace`; the alignment worker carries the sentence index
across the handoff so its timings remain associated with the generated PCM.
It is not enabled by default and requires device, acoustic and memory tests.
Benchmark builds hash the first Phonon sentence as little-endian f32 PCM;
hashing adds work to the measured synthesis-complete boundary.
The opt-in `benchmark-phonon-windowed-align` feature adds an Android
diagnostic for full-sentence Phonon audio over 20 seconds and up to 60 seconds.
It uses the experimental bounded windowed CTC algorithm, shows an experimental
timing warning, and rejects longer inputs or alignment errors without guessing.
Shorter sentences retain the normal aligner. This feature requires the
assertion-enabled benchmark profile and cannot be combined with the lazy,
cold-overlap, pipelined, or long-stream alignment experiments. It is not
enabled in ordinary builds. One translated-emulator diagnostic produced
structurally valid intervals with a long alignment delay. Phone memory,
cancellation latency, presentation timing, and acoustic accuracy remain
unknown. See the [experiment](../../benchmarks/results/android-phonon-windowed-path-2026-11-09/README.md).
If the aligner is missing or cannot initialize on the current device, Phonon
still plays and reports that word highlighting is unavailable; it does not
invent timestamps.
For Leokani, a sentence can retain word highlights for source groups with
complete phoneme coverage and structurally valid intervals while omitting
unsafe groups. The reader warns when any groups were omitted; these checks do
not establish acoustic word-boundary accuracy.
On Android, Leokani uses one inference thread with a single available CPU,
two threads with two or three CPUs, and three threads with four or more CPUs.
Multithreaded sessions let the workers sleep between inference calls.
At the end of a complete model-timed sentence, the reader can clear the final
mark earlier when the PCM tail stays below a conservative amplitude threshold.
It keeps a 65 ms guard after the last detected peak and cuts at most 180 ms or
one third of the mark's duration. Playback uses the original audio samples and
the correction applies when previously cached audio is queued. [Timing comparison](../../benchmarks/results/parity-ux-audit-2026-11-17/android-terminal-highlight-holdout.json)

For consecutive sentences within a paragraph, Leokani playback can shorten
the quiet tail after the final mapped word. The cut is 20–60 ms, with at least
120 ms of quiet tail retained. It applies to PCM at or below −120 dBFS. The
player keeps paragraph, heading and chapter transitions at their synthesized
length. The output clock uses the submitted frame counts.
If the frontend emits phoneme graphemes outside the Leokani vocabulary, the
native tokenizer omits them and the reader warns that some text may not be
spoken as expected. Speech continues, and a combined warning also reports
incomplete highlighting when applicable. A synthetic emulator check covered
the warning; pronunciation and physical-device behavior remain unverified.
For a phrase exceeding Leokani's 400-token limit, the reader plans cuts at
phoneme word boundaries and synthesizes chunks in order. Complete provenance
preserves eligible word highlights; otherwise audio continues without them.
An unsplittable phrase still reports an error, and splitting resets model
context, so naturalness across chunk boundaries has not yet been validated by
listening on a device.

`benchmark-leokani-primed` is a separate, debug-benchmark-only experiment. It
starts every playback session and chapter with an independent sentence, then
may synthesize adjacent paragraph-labeled pairs together, requiring an exact
single-space separator in validated original body text as well as the block
flags. Flattened legacy text can still conceal an original block break; the
candidate avoids known headings, images, chapter boundaries and seeks. It validates the complete model
word mapping before queuing either part, divides the unchanged waveform at the
next sentence's first model-word onset, and falls back to independent sentences
if validation fails. Cancellation is checked before and after inference and
while queueing; an in-progress ONNX call cannot be interrupted. Candidate
inputs are capped at 8 KiB of source and grouped PCM at 20 seconds; these are
not total process-memory bounds. The first attempted group that reaches model
inference emits `experimental_leokani_primed_start` followed by either
`experimental_leokani_primed_group` or `experimental_leokani_primed_fallback`.
These debug events cover only that first attempted group, and generation
timings do not establish speaker presentation. The feature cannot be combined
with `benchmark-sentence-trace`, whose sentence indexing assumes one request
per sentence. Model-derived transitions and speech naturalness remain
unverified; the feature is not a production recommendation.

The service retains at most one voice engine across play/seek operations and
reuses its loaded voice and frontend when their files are unchanged. Replacing
model files invalidates the cache; changing voices drops the previous voice
before loading the next. Switching to Leokani also releases the Phonon
aligner. The G2P out-of-vocabulary memoization table is capped at 1,024
entries. An Android memory/visibility callback queues eviction on a background
thread, waiting for any active playback to finish before freeing its models.
The cached engine may remain resident while idle until such a callback or process
exit, and these bounds do not cover model, sentence, book, runtime or platform
allocations. Cache behavior and memory use need physical-device validation.

Current installers use unsigned wav2vec2 weights. Older installations may
still contain the previously downloaded signed model, which the packaged ORT
CPU convolution kernel cannot load. The app reports the alignment failure and
continues playback; choose **Download Phonon** again to download and replace its
alignment model. The installer stages and checks the replacement before
swapping the model directory, with rollback if the swap fails. It does not
replace an existing model merely on app startup. See `../../crates/reader-align/README.md`
for model provenance and remaining accuracy limits.

These integrations are experimental and **have not been validated on physical
Android devices**. Test audio seams, alignment, background/resumption, Bluetooth
latency, notification controls, focus changes, storage failures, search and
accessibility before release.
The active word gets a short background transition through GPUI's own styled-text
decoration. The newly selected word is immediately dominant; a faint outgoing
background fades away while the foreground selection changes immediately. It
does not estimate word rectangles or modify the audio timeline. GPUI's reduced-motion
flag and Android's animator setting use the static final style. The setting is
checked at most every 500 ms during playback, and an unavailable JNI/setting
falls back to static. Host Cosmic tests cover layout reuse for alpha-only
changes, two-word paint bounds, transition reset and reduced motion. A
reader-owned monotonic deadline prevents recycled rows from resurrecting an
expired outgoing mark. Android UI latency,
accessibility behavior, scrolling/frame cost and real device performance remain
untested. This does not validate acoustic alignment. The current transition
still rebuilds visible elements and is not a proven paint-only update.

The reader includes an OFL-licensed Noto Naskh Arabic fallback and retains the
inherited primary font for other text. This addresses a script-only font being
rejected for lacking Latin glyphs; it does not fix all missing-font cases. Font provenance and the packaged notice
are described in `assets/fonts/README.md`. Physical-device font rendering and
startup cost remain unmeasured.

The Android workspace also uses a pre-alpha GPUI mixed-bidi layout and
decoration candidate. When RTL glyphs have complete cluster metadata and a
paragraph has a wrap width, no paragraph separators, and no line cap or a cap
that fits the entire shaped result, it
uses the same Cosmic shaping result for wrapping, glyphs and decorations.
Partial shaped clusters do not receive a guessed highlight. Overflowing clamped text,
paragraph separators and metadata-free backends retain the upstream layout
path and may still render or highlight incorrectly. The public
`LineLayout::split_at` API remains unsafe for some mixed-bidi text and caret
affinity is unresolved. This does not add Arabic speech or validate acoustic
timings. See `vendor/gpui-pre/ANDROID-RTL.md` for tests and remaining risks.

The Android reader has adjustable playback speed, but it still lacks complete
feature parity with the current PWA and full data/settings migration. After
importing a web backup, reader settings can explicitly apply recognized theme,
text size, follow, volume, playback speed, background playback, speech
generation speed, word timing and the matching Sky v3 voice. Other web
preferences remain preserved but unapplied. Importing does not automatically
change current settings; Sky still requires its voice files to be installed.
Synthetic emulator checks cover some of these actions; the full migration and
physical-device behavior remain unverified. Desktop and web clients for the
Rust core remain incomplete. Do not treat this debug or benchmark APK as a
production release.

The reader offers Off, 5-, 10-, 15-, 30-, 45- and 60-minute and end-of-chapter
sleep presets. The service also handles headphone-disconnect events and tracks
playback-head rollover. Timer expiry can be delayed by polling and scheduling;
headphone handling and the full lifecycle still need physical-device testing.
The service also claims playback jobs once before starting a worker, so a
cancelled or duplicate start intent does not replace a newer active session.
Host tests cover the intent and completion ordering, but Android service
lifecycle and rapid navigation still need device validation.

Sentence controls move within and across chapters, skipping confirmed duplicate
synthetic headings. While playing they cancel the old session and start at the
new sentence; a paused or stopped selection waits for Play. A running sleep
countdown carries its remaining playback time into the new epoch. During
sentence stepping, crossing the chapter boundary can expire the chapter timer.
The chapter arrows keep speech playing, or paused, in the new chapter and move an
armed chapter timer to it. Opening a search result also moves the timer to the selected chapter
and starts narration at the matching sentence. The handoff uses the latest
background-sampled playback frame
before requesting asynchronous output stop. The adaptive 8–33 ms watcher, 100 ms tracker,
and device scheduling can therefore affect the exact cutoff. New controls,
timer handoff, and cancellation transitions need physical-device testing.
The default watcher samples near known word boundaries on a background timer
independent of the render loop. One pending snapshot holds the newest clock
and queue state for the next foreground update. At 1.5× or faster, word
highlighting uses bounded audio-clock smoothing. Chapter progress and sleep
use the confirmed clock. The earlier emulator cadence comparison is in
[the polling report](../../benchmarks/results/emulator-highlight-poll-comparison/README.md).
Phone CPU, battery, underruns, rendered timing and acoustic accuracy remain
unmeasured.

When restoring a saved sentence or explicitly selecting a later sentence,
the normal reader uses the painted text layout to reveal its first line within
an oversized paragraph. A manual scroll cancels a pending reveal, and callbacks
are fenced against book, selection and viewport changes. A synthetic emulator
smoke test covers saved progress and stopped Next; physical-device behavior is
unverified. Tapping **Follow** also requests that measured sentence reveal, so
returning to a saved sentence inside an oversized paragraph works when the
paragraph itself already intersects the viewport. A synthetic stopped-reader
emulator check covers this control; see the [Follow report](../../benchmarks/results/android-follow-return-2026-11-09/README.md).
Starting playback also requests a measured reveal, including when no word timing
is available and an alignment warning changes the viewport. A synthetic
emulator test covers Play after scrolling away; see the [playback-follow
report](../../benchmarks/results/android-play-follow-2026-11-09/README.md).
When automatic narration enters a chapter with leading images, Following
positions the current sentence's row before measured word or sentence follow.
A synthetic translated-emulator comparison covers an unaligned chapter with
three leading images; see the [chapter-follow report](../../benchmarks/results/android-chapter-leading-image-follow-2026-11-09/README.md).
Sentence tapping is enabled in the normal reader and shares this measured
reveal path. One diagnostic translated-emulator sample observed the raw-touch
guard reject a tap after playback-follow scrolling, but broader touch and
device behavior remain unverified. See the
[playback-follow touch test](../../benchmarks/results/android-touch-playback-follow-2026-11-09/README.md).

When an imported chapter starts with a heading identical to the synthetic
chapter-title sentence, narration and the displayed row plan both omit the
synthetic duplicate. The real heading, images, original source offsets and
stored progress indices remain intact. Ambiguous cases are left unchanged;
physical-device display and navigation still need testing.

## Build and provision

The highlight clock uses Android's `AudioTrack` frame timestamps when they
refer to a time at or before the current monotonic clock. A future committed
timestamp falls back to the playback head; candidates are extended across
32-bit rollover, rejected if outside the submitted frame range and kept
monotonic within one playback session. An impossible future sample leaves the
last confirmed frame in place rather than jumping to the end of the queue.
Playback-head fallback is approximate, may be ahead of the
physical speaker, and is not calibrated for Bluetooth. Route changes, audio
underruns, timestamp jitter and the effective output delay still require
physical-device and acoustic testing. These rules follow Android's documented
[AudioTrack timestamp behavior](https://developer.android.com/reference/android/media/AudioTrack#getTimestamp(android.media.AudioTimestamp))
and [AudioTimestamp timebase and frame width](https://developer.android.com/reference/android/media/AudioTimestamp).

Install Rust 1.97.1 with the `aarch64-linux-android` target, Android SDK 36,
NDK 27.1.12297006, Java, libclang, and `cargo-ndk`. From the repository root, stage the
exact eSpeak native library and voice data using the provisioning procedure in
[`../../scripts/ANDROID-ASSETS.md`](../../scripts/ANDROID-ASSETS.md), including
`provision-android-assets.sh --stage-jni`. The official ONNX Runtime Android
AAR is pulled by Gradle. Bundle the models with `bash rust-mobile/assets/android/download-paradee.sh`,
`bash rust-mobile/assets/android/download-kale.sh` and
`bash rust-mobile/scripts/download-mesm.sh` from the repository
root before assembling the APK. The scripts pin and verify the model and
pronunciation assets. In **Settings → Voice**, choose **Mesm**,
**Paradee 8M v1.3** or **Kale Nano**, then choose a speaker. The app saves the
selected model and speaker and prepares matching speech for the current
reading position. **Auto** starts with mesm-tts Heart when the bundled model is
available, then Paradee Heart.

mesm-tts (Apache-2.0) offers ten English voices: Heart (the default), Wren, Everly,
Hadley, Miles and Trevor with US accents, and Bryony, Maeve, Edwin and Hugh with UK
accents. All read with Paradee's US Misaki dictionaries and G2P, which they were
trained on, so the Paradee bundle is required. Heart is the v4 model and runs in its
own engine (`crates/reader-tts/vendor/pdn`); the others are ONNX models. A Chotu
voice saved by an earlier version becomes the mesm-tts voice with the same accent and gender.
Levels were matched to Paradee by integrated loudness over 60 book sentences. On one
desktop, those sentences took Heart about 1/375 of their playing time, the ONNX
voices about 1/100 and Paradee 1/40. Physical-device speed is unverified.
[mesm-tts release](https://huggingface.co/mesmertech/mesm-tts)

Paradee and mesm-tts read years ("1969" as "nineteen sixty nine"), decades
("1990s") and dollar, pound and euro amounts ("$12.50", "$2.5 million") as
words before synthesis.

Paradee offers US English, UK English, Hindi, French, and Spanish across its
eight speakers. Kale offers ten English speakers, with UK pronunciation for
Amy and Jack. Mesm-tts and Paradee highlight words in every language from the
durations their own models predict, without a download. The other voices use the
separate English word-timing model available from Settings. [Paradee release](https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.3) ·
[Kale Nano release](https://huggingface.co/KaleComputer/kale-tts-1-nano)

Leokani is CC BY-NC 4.0 (noncommercial only).

Other apps can open or share an EPUB to the reader. `OpenBookActivity` copies
the file into private storage, then the reader imports it like a picked file.

```sh
cd rust-mobile/apps/android
export ANDROID_HOME=/path/to/android-sdk
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.1.12297006"
# The checkout defaults to rust-mobile/target; avoid copying it per build.
# -P 26 matches minSdk; cargo-ndk 4 otherwise links against an older API that lacks libnativewindow.
cargo +1.97.1 ndk -t arm64-v8a -P 26 -o gradle/app/src/main/jniLibs build --release
cd gradle
./gradlew assembleDebug
```

While a voice initializes, the reader shows its setup progress above the
chapter track in portrait and in the reading pane in short landscape.
The chapter track stays visible and the transport targets stay in place.
The percentage tracks completed local setup stages. File downloads have their
own progress indicator.

For isolated source snapshots or benchmark variants, point `CARGO_TARGET_DIR`
at the same absolute cache directory instead of copying `target` into every
snapshot. Reuse the usual `GRADLE_USER_HOME` as well. Cargo serializes access
to its target cache, but package separate Gradle output directories when builds
run concurrently. Keep the final APK, source revision and verification results
for an experiment rather than archiving its entire compiler cache. Debug/test
experiments default to disabled incremental compilation to save space; set
`CARGO_INCREMENTAL=1` if faster debug rebuilds are worth the extra disk use.
Release builds already disable incremental compilation by default.

Cargo discovers configuration from the current directory, not from
`--manifest-path`. When invoking Cargo from the repository root or a snapshot
outside `rust-mobile`, explicitly set `CARGO_TARGET_DIR` to the absolute
`rust-mobile/target` path; otherwise a separate target directory can be created.

Retired Gradle snapshots can also retain large duplicate intermediates. Once
their builds have stopped, remove only their generated
`gradle/app/build/intermediates` directories; the snapshot sources and APKs in
`gradle/app/build/outputs` remain available. Gradle recreates intermediates if
the snapshot is rebuilt. Do not remove the current checkout's shared Cargo
target or offline Gradle cache during a build.

Use `rust-mobile/scripts/verify-android-apk.sh PATH_TO_APK` to check packaged
ONNX Runtime, eSpeak and data against the provisioned SHA-256 manifest. A
large reported difference between APK size and live compressed entries can
include obsolete data left by incremental packaging. From the `gradle`
directory, remove the generated `app/build/outputs/apk/debug/app-debug.apk`
before running `./gradlew assembleDebug`, then re-run verification. ZIP
metadata, alignment and signing also contribute to the difference.
A benchmark-enabled Rust binary can be built with `--profile benchmark --features
benchmark`; it must only be packaged in the debug variant. The Android debug
receiver and protocol are described in `../../benchmarks/README.md`.

The default-off Cargo feature `experimental-phonon-chapter-headings` tests a
narrow Phonon narration rewrite. For a complete heading or matching synthetic
title exactly of the form `Chapter 1` through `Chapter 99`, optionally ending
in `.`, `!`, or `?`, it spells the number out before synthesis and aligns that
same rewritten text while mapping the number's words to the original text span.
This is a build-time experiment, not an in-app setting; add
`--features experimental-phonon-chapter-headings` to an Android build to try it.
Other headings and ordinary prose keep the existing behavior. Pronunciation,
prosody, and word boundaries require paired listening and independent labels;
the rewrite changes the spoken input and its model timings are estimates.

The default reader prepares chapter sentences while stopped and uses bounded
lookahead during playback. Stopped preparation has a temporary,
unlinked PCM spool capped at 32 MiB and half the available spool allowance,
plus an 8 MiB accounted sentence cache for metadata and memory fallback. The
playback queue accounts for PCM and metadata against an 8 MiB memory budget
and can spill additional sentences to a separate temporary spool capped at
128 MiB. Playback uses the bounded memory queue if the spool cannot be created.
These budgets exclude model memory, in-flight inference, page cache and Android
audio buffers. The timeline reports when the temporary cache is full.
Advancing can release space for more preparation. Some
experimental audio transports conflict with this default; build those
experiments with `--no-default-features` and explicitly select any other
desired reader features. See `rust-mobile/docs/reader-parity.md` for current
device evidence and remaining audio validation.

When Leokani is selected at 1.5× or faster, stopped preparation begins at the
selected sentence. After reaching the chapter end, it tries to prepare up to three
sentences from the next narrated chapter using spare cache space. It then fills
in earlier sentences from the current chapter. The chapter track reports
progress for the open chapter.

A fresh Play with Leokani at 2× aims to collect six seconds of listening audio
before output starts. The wait ends after at most twelve seconds from the first
queued audio, when the book ends, or when the reader lowers the speed or arms
chapter sleep. Longer waits show **Waiting for audio** alongside the live
queue and TTS counts. Seeking and opening a search result use their normal
startup path.

Completed sentences can also survive an app restart in the app-private
cache. The saved tier keeps up to 256 MiB (about an hour and a half of
speech as 16-bit PCM), less when storage is low, with at most 4,096 entries and
2 MiB per entry. Its keys include the library book, installed voice and alignment files,
generation speed, text and timing inputs. A reopened chapter can restore PCM
and word intervals into the working cache after resolving the installed voice.
When the working cache fills, preparation can keep going for upcoming sentences
whose completed audio fits the saved cache. The track counts that audio as
prepared earlier until it enters the working cache.
Successful book removal clears its saved speech. Missing or damaged records
fall back to synthesis.

## Releases and updates

`rust-mobile/VERSION` holds major.minor. Every push to `main` or
`rust-mobile-port` that changes the app runs
[the release workflow](../../../.github/workflows/android-release.yml): it runs
the workspace tests, builds and signs the APK, and publishes
`v<major>.<minor>.<run number>` with `narrator-<version>.apk`. The version code
is `major * 10,000,000 + minor * 100,000 + build`. A local build has no build
number, is named `<version>.0-dev`, and counts as older than any release.

Android accepts an update only with the installed app's signature, so the
workflow signs with the key of the existing installs, kept in the repository
secrets `NARRATOR_KEYSTORE_BASE64`, `NARRATOR_KEYSTORE_PASSWORD` and
`NARRATOR_KEY_ALIAS`. Losing that key means reinstalling the app and its library.

The app looks for a newer release at launch and about every six hours on any
connection. An interrupted download continues later, and is checked against the
SHA-256 digest from GitHub. It installs a minute after the reader leaves the
app, and only while nothing is playing. Android 12 and later replace the app
without asking once Narrator may install apps, which Android asks for on the
first update or from **Allow** in the settings. Until then, and on older
versions, the library shows **A new version is ready**.
Settings, **About** has the version, **Check now** and **Update automatically**.
A `-dev` build never updates itself.

Each run keeps the library with its symbols as the artifact `symbols-<version>`,
to read native crash reports. After changing Rust dependencies, run
`scripts/list-crate-licenses.py` to update the list under **Open source licenses**.

The process ends with its activity, because a native activity can start only once
in a process. Removing the app from the recent apps therefore stops playback and
keeps the place.

## Packaging

Native libraries use Android's legacy extracted packaging because the eSpeak
frontend loads its library from `nativeLibraryDir`. This increases installed
storage compared with loading uncompressed libraries directly from the APK.
The Android crate's build script requests 16 KiB ELF alignment for its cdylib;
the eSpeak build script requests the same alignment. Previously staged native
assets are not automatically rebuilt by a Cargo build: re-provision eSpeak
before packaging, then check the resulting APK with:

```sh
TMPDIR=/path/with/space python3 rust-mobile/scripts/check-android-page-size.py PATH_TO_APK \
  --readelf "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf" \
  --zipalign "$ANDROID_HOME/build-tools/36.0.0/zipalign"
```

This checks ELF load segments and checks ZIP alignment if native libraries are
uncompressed. It does not replace playback and installer tests on 16 KiB devices.

The mobile backend pins `gpui-pre` 0.3.6 and a compatible GPUI Kit snapshot.
Newer GPUI Kit releases exist, but upgrading this Android backend and toolkit
requires matching revisions and fresh device compatibility tests. The copied
GPUI mobile Java helpers are used under its Apache-2.0 option; see
`GPUI-MOBILE-LICENSE-APACHE`. eSpeak NG has separate GPL-3.0 obligations.
