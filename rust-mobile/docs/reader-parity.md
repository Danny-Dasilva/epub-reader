Android daily-use pass (2026-12-23): the app has an icon and splash screen, an About page with the version, updates, licenses, diagnostics and a backup of the whole library, a theme that follows the system, and pictures that open full screen. Following paces the page by the paragraph's text. On an API 34 emulator the text moved at 45–108 px/s over 75 seconds, apart from two pictures it scrolled past in under a second. Also checked there: backup and restore into an empty app, a damaged file, removal from the recent apps while playing, opening from the media notification, and both landscape directions with navigation buttons. Not yet checked on a phone, with a real DRM-protected book, or with TalkBack speaking.

Android reader polish (2026-12-21): the portrait footer now follows the web timeline's solid track and colors, with time and percentage left for the chapter and book and a preloaded count. The spoken sentence has a soft band with a stronger word mark, a deliberate change from the web's underline. Search shows page and percentage per result, and silent scrolling saves the reading position. Checked on an API 34 emulator with *Listening Well*: resuming after a forced stop during playback and after silent scrolling, all three themes, 360 dp width and 130% text. An earlier build of the footer ran on a Pixel 9 Pro XL.

Android and shared navigation (2026-12-21): contents, links and chapter names now come from the EPUB's navigation document through `reader_epub::navigation`. Unlike the web reader, a title that repeats just below a chapter number, or is only a numbered filename, is not spoken. Desktop shares the names, but not the contents sheet or the way back after a jump. Checked on a Pixel 10 Pro XL with *Listening Well*.

Android chapter cache guidance: when stopped preparation hits the temporary audio cache limit, the timeline now explains that playback or moving forward can prepare more. A [small-cache emulator test](../benchmarks/results/emulator-cache-limit-guidance/README.md) observed the guidance, then confirmed a blocked sentence was retained after moving forward. A separate normal-build queue and seek smoke test passed. Android release/no-default checks, staged assets and v2 signature passed; APK SHA-256 `b9d135f6a276959cacff12244b0d47397f0a36726a44d04e1ebaa39f2be7ca6a`. Actual device-storage pressure, audio quality, spoken TalkBack and Moto behavior remain unverified.

Current Android reading review: a silent emulator captured the normal APK reading a five-sentence synthetic passage with local Leokani, showing a word mark, chapter progress and eventual completion. The [screen and digital audio files](../benchmarks/results/emulator-current-audio-review/README.md) are available for review; their clocks are not synchronized, and no listening verdict, acoustic accuracy, smoothness or Moto result is established.

Build storage: removed 563 MiB of generated Gradle transforms and generated Gradle JARs from an inactive archived package, retaining its source, dependency cache and APK. The archived and current APK hashes were unchanged and both ZIP checks passed. Rebuilding that archive will regenerate its cache; an offline rebuild was not repeated. The separate untracked audio benchmark worktree and its models/environment were preserved.

Android word-timing status: disabling precise timing now names the selected Sky or Phonon voice, explains both in Auto, and retains Leokani’s model-timing message. Reader status text is now present as an accessibility label. A [silent emulator test](../benchmarks/results/emulator-timing-setting-status/README.md) checked all four messages, and an offline recovery test confirmed the timing-download action still works. Android release/no-default checks, APK assets and v2 signature pass; APK SHA-256 `945db11d14b6a32ceb266263321c9430f485040f1889a93d3d22cf77bb12d4a5`. Spoken TalkBack, successful download, live timing and Moto behavior remain unverified.

Android chapter completion: the current normal APK played a synthetic 24-sentence chapter to 100%, persisted its completed final sentence, restored 100% after force-stop and restart, then cleared completion when moving back to sentence 23 while stopped. The [emulator test and captures](../benchmarks/results/emulator-current-completion-reopen/README.md) used local Leokani with audio disabled; audible quality, physical touch, multi-chapter completion and Moto behavior remain unverified.

Android live queue accounting: the current normal APK showed 24 prepared sentences and 15 queued, then advanced after a chapter seek on a silent emulator. A separate [diagnostic audit](../benchmarks/results/emulator-queue-accounting/README.md) reconstructed registrations and deliveries across two playback jobs and matched all 119 sampled queue states and 16 accepted UI updates. This checks application handoff bookkeeping for one fixture, not actual AudioTrack buffering, audible continuity, word accuracy or Moto behavior.

Android search pagination focus: when Next or Previous becomes disabled at a result-page boundary, accessibility focus now moves to the first result. A successor-only adapter identity prevents that result from donating focus to a later unrelated query. A [silent emulator test](../benchmarks/results/emulator-search-boundary-focus/README.md) checked both boundaries, disabled controls and query isolation; the earlier stale-action regression and AccessKit Android tests also passed. The release build, no-default-feature check, staged assets and v2 signature passed; APK SHA-256 `2b7b82de0dd4c14cc50c2ca6c1e8d25d69301938cee5e174135f88dd0e95cdb7`. Spoken TalkBack, audio and Moto behavior remain unverified.

Android search action identity: stale accessibility results could open a different sentence after a query change, and stale Next-page actions could skip a page. Search results and pager actions now use request-specific identities and callback guards; the previous pager remains disabled during loading so accessibility focus can transfer to an enabled successor. A [silent emulator regression](../benchmarks/results/emulator-search-stale-result/README.md) reproduced both old failures and passed stale-action, focus and fresh-result checks on the final APK. The normal Android build, staged assets and v2 signature pass; APK SHA-256 `7b433c445228c8350be0cc5a7a93c538a4f1a8b76aa75187ad7123c1f821f30a`. Spoken TalkBack, final-page focus, device audio and Moto behavior remain unverified.

Android ordinary-preparation interruption: the same ONNX termination mechanism now covers single-inference Leokani sentences as well as long sentences. A 350-token translated-emulator comparison measured seek-to-output at 12.617 s before and 1.448 s after; interrupted output was discarded. The real-model suite matched uninterrupted PCM and word ranges and verified session reuse. Normal Android release, no-default-feature, emulator preparation/seek smoke test and APK asset/signature checks pass; [evidence and limits](../benchmarks/results/emulator-short-preload-cancel-updated/README.md). The normal APK SHA-256 is `6185b1b15938173e4228bd27be315a1c55608a6ef95ea0bd2d2e21dfe4a18460`. Moto and acoustic behavior remain unverified.

Android long-preparation interruption: cancellation now requests termination of the active ONNX inference without changing the sentence chunk plan. In a single translated-emulator comparison, seek-to-output fell from 14.765 s to 1.892 s while the interrupted result was discarded. Real-model tests checked session reuse and exact PCM/token-timing equality for an uninterrupted long run. The normal APK passed a long-preparation emulator smoke test, packaged-asset and v2-signature checks (SHA-256 `bd89de0d2ad8b09179c10b8277e94e45373e3ae6f98d0c3e184690b4caeae2ca`); physical Moto performance and acoustic quality remain unverified. See [evidence](../benchmarks/results/emulator-long-preload-onnx-cancel/README.md).

> The standard Android build enables the accessibility bridge. Reader and settings scrolling and timeline slider actions have passed limited emulator checks; spoken TalkBack, lifecycle safety, performance and physical-device behavior remain unverified. See [reader and settings checks](../benchmarks/results/emulator-default-a11y-reader-settings/README.md) and [timeline checks](../benchmarks/results/emulator-default-accessibility/README.md). Older entries below describe the configuration at the time of each experiment.

Search and chapter controls: opening search now cancels any pending timeline drag, and timeline seek and details actions are disabled while search or another reader panel is open. The Android release cross-check passes; touch, accessibility and panel transitions have not been verified on a device. Desktop Phonon also skips transcript alignment work when its new precise-timing option is off; the desktop host suite passes, but model and audible behavior remain unverified.

The updated Android native release and debug-signed APK also built; staged asset and v2 signature checks passed. APK SHA-256 `45243841f3836c52a5c71cdbac10bc61a0085b454dca0e8a293faa2c5dd3b1ef`. No device was connected, so this build has not been installed or exercised.

# Reader parity worklist

Recent long-sentence startup candidate: an opt-in policy interrupts only newly started chunked Leokani work for the selected sentence, preserving short or older handoffs. A translated-emulator comparison found the candidate followed the faster of waiting and cancellation for one early and one late synthetic long-sentence run; a short-sentence run retained the cache handoff. See [measurements and limits](../benchmarks/results/emulator-long-handoff-repeated/README.md). The feature is disabled by default pending broader input, race, listening and physical-device validation; the prior normal APK was restored.

Android live rate and seek: a [silent emulator check](../benchmarks/results/emulator-live-rate-seek/README.md) changed playback from 1× to 2×, observed a stable paused position, resumed, selected sentence 7 via the chapter track and observed advancement to sentence 8 with 2× still selected. The normal APK SHA-256 was `2e9e7258518b86bdb5abf13e5321774f09a5bae142c91446ef80ff0148c37ac6`. Audio quality, acoustic highlighting accuracy, physical touch and Moto behavior remain unverified.

Leokani prompt callback guards now include the open prompt for chapter-track, transport and related reader actions. Both the [previous APK](../benchmarks/results/emulator-leokani-consent/covered-baseline/test-result.txt) and the updated APK passed the retained-node emulator check, so this is defensive hardening rather than a reproduced failure. On the updated APK Android rejected the sampled retained Play, Next and seek actions; release/no-default checks and APK verification passed (SHA-256 `2e9e7258518b86bdb5abf13e5321774f09a5bae142c91446ef80ff0148c37ac6`). Other input races and physical-device behavior remain unverified.

Leokani consent: the installer requires acceptance of its noncommercial license. The Android reader and Settings now show a prompt before starting that installation; Cancel and stale confirmations cannot start it. An [offline emulator test](../benchmarks/results/emulator-leokani-consent/README.md) exercised both entry points, cancellation and the accepted installer path. Android release/no-default checks and APK verification passed (SHA-256 `c3481f5e71024a97f0e86421dff21d62ce74432f0223213d8434f183515998f1`). A successful online download, playback, spoken accessibility and Moto behavior remain unverified.

Missing-voice recovery: Auto now offers Leokani as well as Sky directly from the Android reader, with book, chapter, overlay and installation-revision guards. Eighteen host status tests, Android release/no-default checks and APK verification passed (SHA-256 `02817454da575d3df98e5a228c80093904140816bfbfc25303371ad3723e0a97`). An [offline emulator check](../benchmarks/results/emulator-missing-voice-actions/README.md) exposed both 44 dp actions and observed no active download control after covered actions; Android accepted those accessibility events, so event rejection itself is not established. Actual downloads, playback and Moto behavior remain unverified.

Compact Android reading space: a [same-EPUB comparison](../benchmarks/results/reader-same-fixture-visual/README.md) at 320 × 640 found the missing-voice message and preparation summary each wrapping, leaving one visible prose line. Shorter visual wording now leaves two lines while keeping the track, count, estimate and install action visible; the full preparation wording remains in the slider accessibility description. The 63-test timeline suite and Android release/APK checks passed (SHA-256 `2ceb6e87a8a92f6a34864d875a48308450c385e27b0e18aa119935aabf26add3`). The comparison also exposed differing original-web and Rust chapter title/narration behavior; physical devices, playback, spoken accessibility and broader parity remain unverified.

The sample's complete parsed sequences confirm the original has one additional synthetic chapter title per chapter and changes several punctuation marks to commas; Rust preserves the source punctuation. After removing the leading original title, sentence boundaries match for this fixture. A separate [silent Android live-queue check](../benchmarks/results/reader-sample-live-queue/README.md) passed on the same EPUB. These observations do not assess audible prosody or other books.

Stopped chapter preparation now separates failures at or after the selected sentence from failures earlier in the chapter. This makes the status match the scope of the existing forward-only retry action while preserving earlier failure history. The 62-test scheduler and timeline harness passed, including forward selection with failures on both sides. The Android ARM64 release build, no-default-feature check, APK assets, packaged library, v2 signature and archive checks passed (SHA-256 `2b1cc739adada15fe79b97328abc009c77dba216a0a482eecc7f24b8b84ee674`). At that point the failure interleaving had not been checked in an emulator or on the disconnected Moto; audio and full parity remain unverified.

A subsequent [diagnostic emulator test](../benchmarks/results/emulator-failure-summary/README.md) injected a failure and verified the status and Retry control before and after moving the stopped selection forward. This does not establish real-failure recovery, spoken accessibility, audio or physical-device behavior.

Android chapter-track accessibility: while a drag preview is active, the slider's numeric value now follows the previewed sentence, matching the marker and seek description. Canceling the preview returns the value to the current sentence. The nine chapter-seek host tests passed, including hidden-title mapping and cancellation; the ARM64 release build and debug APK asset, packaged-native-library, v2-signature and archive checks passed (SHA-256 `20fb947d1cebe4870bc8d55b375fcb8a80a9017212e2054caef4986ce51675b9`). The Moto was disconnected. This does not establish touch behavior, spoken TalkBack announcements, full functionality parity or a 9/10 UX.

The same APK's Android accessibility node was subsequently checked during an injected held drag on a silent disposable emulator: after moving, both the numeric value and the description identified sentence 19 of 24. See [the test and limits](../benchmarks/results/emulator-slider-drag-value/README.md). Physical touch, spoken TalkBack and drag cancellation remain unverified.

Android long Leokani preparation: the stopped preloader now uses the playback chunk planner for sentences over 400 tokens, staging at most 8 MiB of PCM and admitting only a complete validated result. The [diagnostic emulator](../benchmarks/results/emulator-long-preload/README.md) retained a 700-token synthetic sentence with 100 mapped words and observed a cache hit after seek; the normal APK also showed all three fixture sentences retained and accepted the seek. A [separate cached-versus-streamed comparison](../benchmarks/results/emulator-long-preload-compare/README.md) matched the PCM and word-timing hashes for that sentence. The host chunk-mapping suite included real-model and cancellation checks, and Android default/no-default-feature checks passed. The normal APK passed assets and v2 signature (SHA-256 `ff5c405967edf5eceb3dece6e06f0a65f6ca757313e80e390af77e985683da38`). A separate [interruption test](../benchmarks/results/emulator-long-preload-cancel/README.md) discarded the interrupted long preparation and submitted the selected sentence, but waited about 14.8 seconds from seek to output on the translated emulator. Peak memory, acoustic accuracy, audible quality and Moto behavior remain unverified.

Android failed preparation retry: stopped chapter preparation now offers an explicit retry for failed sentences at or after the selected position, through the existing bounded scheduler. The 59-test host timeline/preloader suite and ARM64 release build pass. A [silent emulator fixture](../benchmarks/results/emulator-retry-failed-preparation/README.md) showed the action for an oversized sentence and accepted its accessibility activation while retaining the failure indication. A [diagnostic trace](../benchmarks/results/emulator-retry-failed-worker/README.md) observed the second failed attempt; a [separate injected transient failure](../benchmarks/results/emulator-retry-failed-recovery/README.md) was retried successfully with the real voice model. The normal APK passed asset and v2 signature checks (SHA-256 `9615e8ddc9d55f1a66721a72db594170a3497148cb68baf4b27997aba2022df8`); real-error recovery, touch, TalkBack and Moto behavior remain unverified.

Android live timeline follow-up: after the chapter-specific accessibility identity changes, the [current APK](../benchmarks/results/emulator-live-timeline-node-revision/README.md) passed a silent emulator check of live preparation, queued counts, accessible seek and subsequent progress. The sample observed 24/24 prepared and 15 queued before seeking; the crash buffer was empty. This does not independently audit queued PCM or validate sound, word timing or the disconnected Moto.

Android stale timeline actions: a retained slider from chapter one was reproduced seeking chapter two. The slider and Details nodes now change identity with the displayed book/chapter and opt into focus transfer. A [silent emulator regression](../benchmarks/results/emulator-stale-timeline-action/README.md) rejected both old actions, preserved slider accessibility focus and accepted a fresh seek; the pre-fix failure covered the slider alone. The normal APK passed staged asset and v2 signature checks (SHA-256 `c0cbff93156bc66447daa0a6ffa9c8309af876a512c548665fc563032db6811c`). Spoken TalkBack, real audio and Moto behavior remain unverified.

Android stale chapter action correction: a three-chapter emulator test showed that the callback guard below was insufficient because the bridge resolved an old node to the new control. Chapter buttons now have a new identity when their displayed book or chapter changes, with opt-in accessibility focus transfer. The [fixed test](../benchmarks/results/emulator-stale-chapter-action/README.md) rejected a retained old Next action, preserved accessibility focus at the middle chapter, and accepted a fresh action. The normal APK passed asset and v2 signature checks (SHA-256 `ea392b95755f9e7755c66b6e7e85964450f05daf23a3f9c5534b8be6d5162f88`). Spoken TalkBack, other stale scenarios and physical-device behavior remain unverified.

Android footer chapter controls: the touch and accessibility callbacks now check the book and chapter that drew them, the current panel state and chapter bounds before navigating. Eight chapter-seek host tests and the ARM64 release build pass. A [silent two-chapter emulator test](../benchmarks/results/emulator-footer-chapter-current/README.md) exercised the normal accessibility chapter, speed and skip actions; the initial test-runner abort and corrected rerun are recorded. The debug APK passed asset and v2 signature checks (SHA-256 `66bf928170854b6a29c8c2f62a2638977919ec860099cbd5ad6598b97a4bcb7a`). Retained stale callbacks, spoken TalkBack, real audio and the disconnected Moto remain unverified.

Build storage: removed a 1.8 GiB extracted Emscripten SDK after comparing an offline extraction against its verified retained packages. The [restore script](../scripts/restore-espeak-web-sdk.sh), `emcc --version`, and a minimal C-to-Wasm compile passed; the extracted SDK was then removed again. The web probe artifacts and package downloads remain, but a full voice rebuild was not repeated. `rust-mobile` measured about 20 GiB afterward.

Current Android APK live timeline: a [silent emulator run](../benchmarks/results/emulator-timeline-current-apk/README.md) observed 24/24 prepared and 15 queued, then used the accessible slider to seek and observed continued playback with updated counts. Its crash buffer was empty. This samples displayed state, not independent queue accounting, audible behavior, the completed-position marker or the disconnected Moto.

Android completed marker: a [silent emulator fixture](../benchmarks/results/emulator-completed-marker-current/README.md) restored sentence 6/24 as completed and showed the marker at 25%. A [follow-up drag audit](../benchmarks/results/emulator-timeline-drag-audit/README.md) reproduced an unexpected jump on the first immediately injected large move; later moves and a delayed first move were correct. A [diagnostic input trace](../benchmarks/results/emulator-timeline-input-trace/README.md) found the first native callback already contained the overshot coordinate; the timeline mapped it correctly. A [single quick-release run](../benchmarks/results/emulator-timeline-fast-release/README.md) received and mapped the expected release coordinate and then showed later playback progress. The cause of the preview overshoot, repeatability and physical touch remain unverified.

Android chapter marker: a completed position now places the marker at that sentence's trailing boundary instead of always jumping to the end of the chapter. Drag previews remain centered on their target, including while a completed position is selected. Seven chapter-seek and 58 timeline-preparation host tests passed. The Android ARM64 release and debug-signed APK built offline; asset checks, exact native-library comparison and v2 signature verification passed. APK SHA-256 `c653f72dacbdf12e078614f0de6658c4312dfc0556ec88feb6e492efd8697939`. Rebuilding the generated APK removed stale incremental package data. The Moto was absent from ADB, so the marker has not been visually checked there.

Web interrupted playback: an interrupted audio context now retains the short running lookahead and also caps the number of queued Web Audio sources. A fake-context regression exercises 300 fragmented sentences, verifies the producer parks at 256 sources, and resumes it after the context runs again. Playback-control, rate, retiming, prepared-cache and service-worker-cache tests pass; the shell cache advanced to v100. Real browser interruption and device behavior remain unverified.

Web pitch-preserving playback investigation: a [native media-element probe](../benchmarks/results/web-native-pitch/README.md) retained synthetic tone pitch at 0.5×–2× and during a live rate change in headless Chromium. Its observed media position differed from the captured tone marker, so direct use for word highlighting is not established. Production playback still changes pitch; speech quality, queue transitions and Android behavior remain unverified.

Web Sky TTS speed: the reader now offers and persists 0.9×–1.5× generation presets, independently of playback speed. Changing the setting stops playback and clears prepared audio, and speed-qualified cache keys fence reuse. The real browser worker matched original Sky PCM at 1.05× and 1.5×; a CTC run at 1.5× observed four word callbacks. Reader speed-change, cancellation and offline-restoration checks pass. Mixed-version workers cannot silently return 1.05× audio for another speed. See [evidence and limits](../benchmarks/results/web-sky-inference/README.md). Shell v99; acoustic and physical-device behavior remain unverified.

The Rust-backed web reader now offers the original Sky voice, with bounded worker synthesis, chapter preparation, optional CTC alignment, offline asset caching and saved voice choice. Three real-model chunks matched the original worker's float PCM byte for byte; a real Sky + CTC browser run observed four word callbacks. Reader playback/cancellation/offline and timeline/preparation regressions passed. See [validation and limits](../benchmarks/results/web-sky-inference/README.md). Pitch-preserving playback speed and actual mobile/audio quality remain unverified or incomplete. The original fixed 1.05× generation and shell v98 have since been superseded by the TTS-speed control above.

Android transport focus follow-up: the action-specific node fix initially lost accessibility focus at Play → Pause. The bridge now transfers focus to a unique, explicitly identified successor and leaves focus on unrelated controls. A silent-emulator test covered Play → Pause → Resume, stale Pause rejection and a focused chapter slider; a host tree test covered duplicate IDs and non-opted-in nodes. The ARM64 build and APK checks passed (SHA-256 `87f20706038214d8aa6e2d21b557dee768d44565a196bc15d8419833bda84c8e`). See [evidence and limits](../benchmarks/results/emulator-highlight-live-rate/README.md). Spoken TalkBack and physical Moto behavior remain unverified.

Android transport accessibility: a retained Pause node could previously resume a paused reader. The transport now uses distinct node identities and checks the captured action against current state. The reproduced stale-node test failed on the prior APK and passed on the fixed one; a separate live 1× → 2×, pause and resume check passed. Sixteen host status tests and Android APK checks passed; APK SHA-256 `2195dcbee529faaafad2c5f79a9299f403d3bb3b170c0d26fcee66b3a386372b`. See [evidence and limitations](../benchmarks/results/emulator-highlight-live-rate/README.md). TalkBack focus continuity and physical Moto behavior remain unverified.

The current Android APK passed a combined live 1× → 2×, pause and resume check on a silent emulator with a distinct multiword Leokani fixture. Chapter position progressed 3 → 5, stayed at 5 while paused, then reached 8; captures show word marks during 2× playback and pause. This does not establish audible timing or naturalness. See [test and limitations](../benchmarks/results/emulator-highlight-live-rate/README.md); the Moto was absent.

The Android compact chapter status now identifies its estimated remaining time as “Book left” or “Narration left,” matching the traversal-aware expanded details. A silent 320 × 640 emulator checked both labels and their accessibility summaries with an ordinary book and a synthetic supplementary chapter; the status wrapped to two lines and the track and transport remained visible. Seven reading-progress tests, the Android release build and APK verification passed. See [captures and limits](../benchmarks/results/emulator-remaining-scope/README.md). Live playback, spoken TalkBack and the disconnected Moto remain unverified.

Build storage follow-up: removed 633 MiB of regenerable Gradle intermediate files from the live Android project and the older `package81` packaging snapshot. The current APK remains byte-identical (SHA-256 `e1f9e4b0d031da3b947fd8fc5b4661955e23f5316a35dbb377e652d158d2f1ce`) and passes ZIP integrity; archived APK outputs, source and offline Gradle dependencies were retained. A later build will recreate intermediates.

The default-off early cached-start experiment now admits a prefix before the voice lock only when the entire remaining narration is verified within its 8 MiB staged-PCM budget. The reproduced short-short-long fixture fell back to the normal handoff and recorded zero underruns at its third output boundary in a silent emulator run. This trades away partial-prefix startup gains and does not prove acoustic continuity; the complete-prefix branch and Moto remain unverified. See [guarded experiment](../benchmarks/results/emulator-short-long-boundary/README.md).

Established Leokani startup control: on the same short-short-long fixture that underruns under opt-in early start, a separate current-source diagnostic waited for the third synthesis and recorded zero underruns at its output boundary, with 13,949 frames still ahead of the sampled playhead. First audio submission took 5.305 seconds after Play in that run. See [trace and limitations](../benchmarks/results/emulator-short-long-boundary/README.md). These are single translated-emulator runs with audio disabled, different source snapshots and no acoustic or Moto result.

The opt-in early cached-start experiment reproduced an AudioTrack underrun on a short-short-long fixture: two 1.05-second cached sentences drained while the third was still synthesizing. The workspace-backed silent emulator recorded head 50,400 and underrun count 1 at the third output boundary, with an empty crash buffer. See [trace and limits](../benchmarks/results/emulator-short-long-boundary/README.md). Early startup remains off by default; acoustic gap duration and Moto behavior are unmeasured.

Android current word coverage: a silent workspace-backed emulator using the standard APK showed distinct marks for “On” and “the” and a full “3.14159” mark, with live queue status and an empty crash buffer. See [captures and limits](../benchmarks/results/emulator-word-coverage-current/README.md). Sparse screenshots do not establish acoustic accuracy, smoothness, natural sentence transitions or physical Moto behavior.

Android current runtime checks: a workspace-backed disposable emulator passed imported appearance/follow/playback accessibility actions and stale-node checks, then a separate live Leokani fixture showed 24/24 prepared and 11 queued before a successful seek. Both sampled crash buffers were empty. See [settings](../benchmarks/results/emulator-import-settings-a11y/README.md) and [live queue](../benchmarks/results/emulator-workspace-live-queue/README.md). These silent emulator checks do not establish acoustic quality, spoken TalkBack or physical Moto behavior.

Web timeline statistics now include rough chapter elapsed/total time, estimated pace and finish time, with within-sentence presented-clock updates while details are open. Paused/stopped playback hides finish time. Browser timeline, responsive, live-rate, offline-shell and unit tests pass; estimates exclude preparation delays and remain approximate across rate changes. See [validation](../benchmarks/results/web-chapter-time-parity/README.md). Shell cache v97; physical-mobile and audible behavior remain unverified.

Native and web Leokani now retain source ranges for plain decimals with five or six fractional digits only when the full pronunciation matches; decorated numbers retain their stricter bounds. Three real-model examples on both paths gained ranges with identical paired PCM. The native suite, web timing and offline/fallback checks, and Android package verification pass. The rebuilt 30-sentence host corpus reports no omitted model word ranges and unchanged PCM hashes. See [evidence and limits](../benchmarks/results/leokani-long-decimals/README.md); acoustic and physical-device verification remain open.

Web Leokani word coverage: the web eSpeak frontend now maps the same verified fused “on the” forms as native. Four real WASM/model comparisons recovered all expected word ranges with unchanged PCM hashes; frontend, timing, chunking, service-worker, reader, v8 fallback and offline-shell checks pass. See [results and limits](../benchmarks/results/web-leokani-fused-on-the/README.md). The shell cache is v95. Acoustic accuracy, real mobile-browser performance and the Moto remain unverified.

Native Leokani word coverage: eSpeak can join “on the” into one phoneme group, causing a whole clause to lose highlights. The native mapper now splits the observed forms after checking both source words and pronunciations; model token validation still gates the resulting marks. Four real-model examples gained complete source ranges with identical paired PCM, a tampered pronunciation was rejected, and 112 native TTS unit tests passed. The Android release and APK checks passed (SHA-256 `10002d22049fed2c8ae74c86584f12fb7093599f7306cd0c01c81e67d119181f`). See [evidence and limits](../benchmarks/results/leokani-fused-on-the/README.md); this is not acoustic validation, does not update the web frontend, and has not been exercised on the disconnected Moto.

Leokani transition corpus: a [30-sentence host probe](../benchmarks/results/leokani-overlap-corpus/README.md) found that short utterances can have less than 150 ms of low-level edge signal. Its initial seven-incomplete count used a stale probe binary; a current-source rerun found one incomplete utterance and identical PCM hashes and edge measurements. A short-sentence listening pair and overlap measurements are retained. These are model and PCM measurements, not a listening verdict or acoustic labels; production playback remains unchanged.

Sentence-transition comparison: the original web HTML-audio path can overlap near sentence ends; a new host-only [listening pair](../benchmarks/results/leokani-web-overlap-comparison/README.md) compares sequential PCM16 references with a fixed 150 ms overlap. The four fixture joins do not overlap model-mapped words but do overlap model-token intervals; neither timing source is an acoustic label. This does not establish the audible result or justify enabling overlap. The Moto remains disconnected.

Android chapter Details actions now check the captured book and chapter before toggling, as track seeking already did, preventing an old callback from changing a newly opened book or another chapter. The Android ARM64 check and release build, 58-test host timeline suite, and debug APK asset and v2 signature checks pass (SHA-256 `185a0c6a462a09bc2f4b0295d5ce776dc5d8aab719e635d51143bb8485aa6001`). The host timeline suite does not exercise this GPUI callback; stale accessibility and touch nodes still need runtime testing.

Android web-backup speech settings: separate actions now offer supported imported speech-generation rates and the saved ASR preference as Android word timing for Sky and Phonon. Leokani retains its own model timings. Selecting an action uses the normal voice-setting path, which may restart playback or preparation. Five library tests, Android ARM64 release build, APK assets and v2 signature checks pass (SHA-256 `f86a0b00975fccd8f91c0bba462b83a28534d9feff1a1757b68802a76d0880d8`). The expanded accessibility fixture compiled but has not run; the Moto was absent, and the emulator failed at the library screenshot with either NVIDIA or software Vulkan. Live behavior, audio and visual quality remain unverified.

Android web-backup playback settings: the settings panel now offers separate actions to apply imported volume, supported playback speed and background playback. Missing, malformed and unsupported values are left unapplied; volume is rounded to whole percent and unsupported rates are preserved in the backup. Actions use the normal Android controls and guard stale accessibility nodes. Five library parsing/reopen tests, the Android ARM64 release check and build, and APK asset and v2 signature checks pass (SHA-256 `ad04a0f5f77a499edd9dd941ed3966e777c90d4726f5656b6e6db118e54d9bd5`). The updated accessibility fixture compiles but has not run; live playback, touch, TalkBack and the disconnected Moto remain unverified.

Android imported-settings accessibility: the appearance action now exposes a focusable button with a 44 dp minimum target and a descriptive label. Both appearance and follow actions expose explicit accessibility activation and reject stale actions after the settings panel changes or the imported value is replaced. The default Android ARM64 release check and build, debug APK asset checks and v2 signature verification pass (SHA-256 `be020279bf6bc11661ec0b24ff699f880901b527561eb7ac145e06c734f9b0d5`). Android accessibility-node behavior, spoken TalkBack, touch and the disconnected Moto remain unverified.

Android track-state overlap: the host timeline suite now compares 2,048 deterministic combinations of retained, aligned, queued, sent, preparing, waiting and unavailable sentence states with a per-sentence reference, including seek-state lookup. All 58 timeline-preparation tests pass. This covers state prioritization and coalescing, not live audio accounting, rendered colors or physical-device behavior. The Moto was absent from ADB.

Leokani word mapping now handles the observed contextual reductions of “to” and differences consisting only of stress markers in both native and web frontends. Real-model checks preserved speech bytes and gained word ranges for mixed-number sentences; silent Android captures showed separate marks, and the web real-model and fallback checks passed. See [evidence and limits](../benchmarks/results/leokani-clause-mapping-audit/README.md); acoustic boundary accuracy and physical-device behavior remain unverified.

Android sentence navigation now looks up chapter lengths lazily for adjacent controls, media-command bursts and chapter-sleep resume instead of copying the entire chapter list on each action. Host comparison tests pass; silent emulators exercised navigation across a large supplementary chapter and a touch during active playback. See [evidence and limits](../benchmarks/results/emulator-lazy-navigation/README.md). Phone latency has not been measured.

Android retained-inventory scan: an optimized host-only probe of the actual classifier took about 25–26 µs per scan with 512 synthetic entries, the maximum at the cache's minimum per-entry accounting. The result excludes phone, JNI, locking and rendering costs and does not justify a production invalidation cache by itself. See [measurement and limits](../benchmarks/results/android-cache-inventory-cost/README.md).

Build storage: removed 401 MiB of unused `.ignored_*` package-manager backup directories from the archived Android web baseline. Its active Next.js, React, ONNX Runtime and Parakeet package entry points resolved to the same locations before and after removal; the Next.js and TypeScript CLIs still report their expected versions. The source snapshot, active dependencies, models and recorded artifacts were retained. The `rust-mobile` directory measured about 21 GiB afterward, including a 4.4 GiB shared Cargo target; a full archived web build was not rerun.

Android memory-trim recovery: rebuilding evicted chapter audio after an automatic cache trim now preserves failed-sentence state instead of treating the trim as a user retry. A diagnostic emulator received a real trim callback, regenerated two retained entries and did not retry the failed one; selecting the failed sentence then triggered a new attempt. The normal APK also passed live queue and seek checks. See [results and limits](../benchmarks/results/emulator-preload-trim-retry/README.md).

Android preload retry: when cache eviction rewinds the preparation cursor, a previously failed sentence is no longer counted as waiting or retried unless explicitly selected or replanned. The scheduler regression and 55-test timeline suite pass, as does a separate silent-emulator live queue-and-seek smoke test; the exact eviction/failure interleaving remains host-tested only. See [evidence](../benchmarks/results/emulator-preload-retry-final/README.md).

Leokani raw float edges: all five contextual host samples had nonzero first and last float samples despite long low-level PCM16 edges. Protecting model token intervals leaves only 35–48 ms of hypothetical reduction at four joins under one illustrative threshold and gap constraint. No trimming was enabled; see [measurements and limits](../benchmarks/results/leokani-float-edge-audit/README.md).

Word-timing recovery accessibility: offline emulator checks of the unchanged build activated the stopped-reader and playback warning actions, and one covered stale-node attempt did not start installation. An initial hypothesis that accessibility activation was missing was disproved; no speculative app change was kept. See [evidence and limits](../benchmarks/results/emulator-word-timing-recovery/README.md).

Android live timeline pause/resume: a silent emulator kept the accessible chapter position stable during a 3.5-second pause, retained the queue summary, and advanced after resume. See [test and limits](../benchmarks/results/emulator-timeline-pause-resume/README.md). This does not independently verify audio-buffer counts, acoustic timing, or physical-device behavior.

Sky acronym highlighting: a pronunciation-verified `JPEG` → “jay peg” transcript now retains the single displayed source range. Host Sky/CTC alignment produced an interval for that range, and a silent emulator showed JPEG and the following word highlighted separately; see [validation](../benchmarks/results/emulator-sky-jpeg/README.md). This is not an acoustic timing or physical-device check.

Web timeline hover: mouse hover now shows the painted sentence state and position, matching the original reader's hover feedback without changing the slider value or touch behavior. Browser checks covered aligned hover, edge placement at wide and narrow widths, exit, touch-pointer suppression, seek and offline voice migration; see [capture and limits](../benchmarks/results/web-timeline-hover/README.md). The web shell advanced to v91. Physical mobile-browser and spoken screen-reader behavior remain unverified.

Android covered transport controls: chapter navigation, skip, Play/Pause and Settings now report disabled and reject covered actions while a reader panel is open; the speed button remains usable to close its own popup. A silent emulator reproduced the previous enabled metadata, verified disabled controls behind Settings, speed and search, and confirmed normal navigation after closing them. A separate active-playback run rejected a stale Pause action and continued playback. See [validation](../benchmarks/results/emulator-modal-transport/README.md). Spoken TalkBack, sound and physical-device behavior remain unverified.

Android covered controls during playback: a silent emulator test started Leokani, held stale Next and Follow accessibility nodes across opening Settings, and observed both actions rejected while playback continued. After closing Settings, an injected touch on visible Next moved to the next linear chapter. See [the test](../benchmarks/results/emulator-modal-active-playback/README.md); this does not establish spoken TalkBack, acoustic quality or physical-device behavior.

Android covered controls: Previous/Next sentence and Follow now expose disabled accessibility state and reject actions while Settings, search or the speed popup is open. A baseline emulator test reproduced hidden Next sentence changing chapters; the fixed build's accessibility test checked covered actions and normal navigation after closing panels. See [validation](../benchmarks/results/emulator-modal-sentence-controls/README.md). Spoken TalkBack, active playback, touch and the disconnected Moto remain unverified.

Android Play target lookup: the UI now finds the first two chapter sentence indexes for preload handoff without explicitly constructing a prefix-scanning speech cursor. Shared EPUB tests compare the direct lookup with cursor behavior; the Android build and silent live queue-and-seek emulator regression pass. See [validation and performance limits](../benchmarks/results/emulator-play-index/README.md). No phone latency improvement is claimed without measurement, and actual speech still uses the cursor on its worker.

Android sentence-navigation performance: adjacent-sentence and media navigation now check the shared spoken-sentence rule without rescanning the chapter prefix and skip whole non-linear chapters when crossing them. Host tests compared the result with the prior traversal and bounded work over a million-sentence supplementary chapter; all 66 EPUB tests and a WASM check passed. A silent emulator activated Next/Previous across a 5,000-sentence supplementary fixture. See [validation](../benchmarks/results/emulator-fast-sentence-navigation/README.md); active-audio navigation and physical-phone latency remain unverified.

Verified Leokani cached-start cancellation: the opt-in verifier now checks job liveness before loading its independent frontend and before loading G2P sessions. A diagnostic emulator barrier between those loads showed that leaving the reader skips G2P and produces no first output in the observed window. The first test attempt paused rather than cancelled and is retained in the [report](../benchmarks/results/emulator-verified-verifier-cancel/README.md). The normal APK was restored; this does not enable the optimization or establish acoustic, memory or physical-device behavior.

Streaming track overlap: Android and web now paint an actively generating sentence as preparing when some of its PCM is also queued or sent ahead; queue counts still include that audio. The Android host timeline suite passed, and a mocked browser held a partially queued sentence and observed the preparing track state. The final Android APK passed package checks and a silent live queue-and-seek emulator regression, which did not reproduce the overlap itself. See [validation](../benchmarks/results/emulator-track-overlap/README.md). The web shell advanced to v90; real-phone performance and sound remain unverified.

Android pause/resume highlight: a silent emulator using 16 distinct sentences kept the reading-area pixels unchanged across two settled paused captures, then advanced from an underlined fifth sentence to an underlined ninth sentence with a different word mark. Media state changed from paused to playing and the crash buffer was empty. The distinct fixture ruled out an apparent stale underline caused by repeated text and auto-scroll; see [captures and limits](../benchmarks/results/emulator-highlight-resume-unique/README.md). This does not validate timing against sound, animation smoothness or the disconnected Moto.

Web seek preview: the track's preview now announces the same sentence state it paints, including aligned, retained, preparing and waiting. Track colors continue to refresh during a drag, so a preparation completing under the pointer updates both the color and preview. Browser tests covered aligned seek, a preparing-to-retained change during a held pointer, cancellation, responsive layout and offline voice-cache migration; timeline and shell-cache unit tests passed. The shell cache advanced to v89. The browser tests use mocked audio and pointer input, not physical touch or spoken screen-reader output.

Android streamed preparation status: registering a partial chunk no longer clears the active preparation indicator while the handoff is blocked; a terminal error clears preparation before its own potentially blocked delivery. The 53-test host timeline suite covers blocked handoff and retained queued audio after preparation stops. The final normal APK passed build, asset and signature checks and a silent emulator live queue-and-seek regression; it did not reproduce the blocked/error interleavings on device. See [evidence](../benchmarks/results/emulator-stream-queue-final/README.md). The Moto was absent.

Web aligned track: the track now marks currently queued, successfully ASR-aligned sentences in green, matching the original reader's distinction. This state is kept separately from the chapter's historical ASR count and cleared on presentation or session reset; model-timed or failed alignment is not presented as ASR-aligned. The browser timeline test observed the green state and exercised seeking; a separate failed/empty alignment check observed no green. Timeline, alignment, preloader and service-worker unit checks passed. The shell cache advanced to v88. Alignment is mocked in these browser tests, and acoustic timing and physical-mobile behavior remain unverified.

Web preparation track: stopped chapter preparation now paints scheduled sentence ranges as waiting, with separate preparing and retained colors and a text key in Chapter details. Sorted intervals avoid adding a gradient stop per sentence in a long uninterrupted range. The browser preparation test held consecutive sentences and checked track colors, queue text, slider value text and the key; the browser timeline and mobile-layout regressions and timeline/preloader/service-worker unit tests passed. The shell cache advanced to v87. These tests use synthetic audio and a headless browser; real mobile rendering and spoken accessibility remain unverified.

Timeline preparation regression: the standalone host integration test was updated for the current unavailable-state input and now checks the failed → retrying → retained track transition and waiting counts. Run `scripts/test-android-timeline.sh` from `rust-mobile` (or invoke it by path from the repository root); all 51 included tests passed. This is state-model coverage, not an independent audit of live audio queue counts or a device UI test. Approximately 503 MiB of regenerable compiler intermediates from five older prototypes was removed while retaining their top-level build outputs, source and existing APKs.

Android settings accessibility actions: voice, follow, background, word timing, volume, speed, text-size, theme and sleep controls now expose explicit guarded click actions. A disposable emulator changed and restored these settings and repeated upper controls after scrolling them off-screen; the initial run had exposed a generation-speed action that returned success without changing the value. Spoken TalkBack, active playback and physical-device behavior remain unverified; see [validation](../benchmarks/results/emulator-settings-actions-a11y/README.md).

Android large chapter lists: settings now renders at most 50 chapter rows at once, opens on the current chapter’s page, and provides Previous/Next controls. A 123-chapter emulator test exercised accessibility and touch page navigation, selected chapter 101, and reopened its page. The test also uncovered and verified a fix for chapter-row accessibility activation. Frame time and physical-device performance remain unmeasured; see [validation](../benchmarks/results/emulator-settings-chapter-pages/README.md).

Web search parity: Rust-backed results now show match counts, highlighted context, chapter/page labels, and Previous/Next pages for results beyond 50. A real WASM browser test navigated both pages of an 80-match fixture and selected a second-page result; saved-book offline search, timeline and Unicode-range checks passed. The shell advanced to v86. Large-book latency, physical-device input, screen-reader announcements and full visual parity remain open; see [validation](../benchmarks/results/web-search-parity/README.md).

Web follow parity: the Rust-backed web reader now offers persisted Top/Center follow placement and temporarily respects wheel, touch-move and page-key reading gestures. A sentence-level follow bug that affected playback without word highlights is fixed. Simulated wheel/touch, sentence-only, pause/resume, responsive-layout, timeline and offline checks passed; scrollbar, assistive-technology and physical-device behavior remain open. Shell cache v85. See [validation](../benchmarks/results/web-follow-position/README.md).

Indefinite-article highlighting: the native and web eSpeak fallback mappers now recognize narrowly observed reduced “a” and “an” pronunciations without changing generated speech. Real-model checks retained complete source ranges and identical PCM for two phrases; a silent emulator showed “a” and “dog” highlighted. The web shell advanced to v84 with older-frontend fallbacks. Acoustic accuracy, visual smoothness and Moto behavior remain unverified; see [validation](../benchmarks/results/emulator-contextual-article/README.md).

Android Leokani sentence boundaries: contextual host references now strongly match the final four sentences in a current silent-emulator digital capture. The three inferred joins had no extra captured samples, while exact-zero samples within the host reference edges and attenuated capture span several hundred milliseconds. This narrows the next investigation to synthesized edges and listening, but does not establish audible naturalness or acoustic timing; the first boundary did not meet the matching threshold. See [analysis](../benchmarks/results/leokani-seam-reference/README.md) and [capture](../benchmarks/results/emulator-current-seam-capture/README.md).

Current Android queue regression: the APK with progress-save feedback ran the existing live chapter test on a silent emulator. It exposed 24/24 prepared and 15 queued at sentence 9, then advanced past an accessibility seek with updated counts. This samples displayed state rather than independently auditing the audio queue; physical-device and acoustic validation remain open. See [the run](../benchmarks/results/emulator-progress-live-queue/README.md). A regenerable 235 MiB webpack cache from the old web baseline was removed; its results and built application remain.

Android progress-save feedback: a failed library write now leaves a visible per-book warning and a retry action, while revision checks reject stale save outcomes. An injected filesystem failure on a disposable emulator showed the warning; after restoring the index, retry saved the paused position and cleared it. The library suite and Android package checks passed. Concurrent failures, process death and physical-device behavior remain unverified; see [the test](../benchmarks/results/emulator-progress-save-failure/README.md).

Contextual “has” highlighting: native and web eSpeak mappers now accept the narrowly observed reduced pronunciation without changing speech, while retaining exact matching for other words. Real pinned-model PCM and source-range checks passed; a silent emulator showed the word and adjacent highlights with queue status visible. The web shell advanced to v83 and retained an older-frontend fallback. Acoustic timing and Moto behavior remain unverified; see [validation](../benchmarks/results/emulator-contextual-has/README.md).

Reduced “has” highlighting investigation: a pinned web-eSpeak probe found that the standalone form differs from the reduced form in common phrases. A diagnostic candidate mapped 10 previously incomplete examples in an 18-phrase probe but also rejected a valid stressed form, so that diagnostic substitution was not enabled. The later per-word implementation is described above; acoustic and broader contextual validation remain necessary; see [the probe](../benchmarks/results/leokani-reduced-has-probe/README.md).

Web untimed Leokani replay: complete audio generated while word highlighting is off can now be retained under a separate untimed key. Replaying it reuses the exact PCM; later enabling highlighting triggers fresh timed synthesis unless a timed entry exists. A real WASM/model test, reader and offline checks, and cache/playback regressions passed. The shell cache advanced to v82. Audible behavior and mobile-browser performance remain unverified; see [test evidence](../benchmarks/results/web-leokani-untimed-replay/README.md).

Leokani incomplete-timing preparation: the standard preloader now retains valid speech even when complete word timing is unavailable, preserving the warning and only validated partial marks. Playback requires the exact phoneme/provenance cache key. Silent emulator runs reused an untimed sentence and a partially mapped sentence; the latter showed its warning and a verified word mark. Real-model host checks found identical PCM for the same phonemes. The opt-in early path can also reuse these entries, but still lacks fresh frontend verification and remains disabled. Audible continuity, independent acoustic timing and physical-device behavior remain unverified; see [test evidence](../benchmarks/results/emulator-leokani-untimed-preload/README.md).

Opt-in Leokani early cached output: an experimental path can submit a unique, revalidated retained prefix before the busy voice lock becomes available. One translated-emulator run submitted first audio 203 ms after Play while sentence 3 remained in synthesis; separate exit and replacement-seek runs passed. A gap fixture showed both an incomplete-highlighting warning and a preparation stall. This path does not recompute the current frontend before reuse and remains disabled by default; acoustic quality, frontend equivalence and physical-device performance remain open. See [evidence](../benchmarks/results/emulator-leokani-early-prefix/README.md).

Pending-play seek validation: a translated-emulator track tap during a Leokani retained-prefix wait replaced the pending selection and started a job at sentence 95. The cache-gap fallback also showed the warning and advanced to the next sentence. These are silent synthetic checks; see [seek evidence](../benchmarks/results/emulator-leokani-prefix-handoff/README.md) and [gap evidence](../benchmarks/results/emulator-leokani-prefix-gap/README.md). Moto behavior and audible interruption remain unverified.

Leokani prefix-gap validation: with an unmappable middle sentence, a translated-emulator run bypassed the retained-prefix handoff, displayed the incomplete-highlighting warning for that sentence, and advanced to the following sentence. See [the trace and screenshots](../benchmarks/results/emulator-leokani-prefix-gap/README.md). This checks a single fallback, not audible continuity or acoustic alignment.

Leokani retained-prefix handoff: Play can preserve an in-flight later sentence when every earlier sentence in a bounded prefix is retained. On a translated emulator the new path hit three cached sentences while the prior path missed the third; a cancellation run produced no output in the observed window. The release build, focused tests and APK checks pass. The results do not establish audible continuity, physical-device performance or all cache races; see [the test](../benchmarks/results/emulator-leokani-prefix-handoff/README.md).

Leokani next-sentence handoff: when the selected sentence is retained and the following sentence is already being prepared, Play now preserves that work instead of discarding it while waiting for the same voice lock. A diagnostic emulator run hit both cached sentences; the old-behavior comparison missed the second. Another silent run showed playback advancing through the next sentences, and cancellation was checked. Single-run startup timings, audible continuity and physical-device behavior remain uncertain. See [evidence](../benchmarks/results/emulator-leokani-next-handoff/README.md).

Leokani preparation handoff: Play can now wait for the exact sentence being prepared and reuse its validated cached audio instead of cancelling and repeating its synthesis. One translated-emulator run submitted its first audio 5.506 seconds after Play versus 10.487 seconds in a separate old-behavior run; cancellation and leaving the reader were checked separately. The normal Android build and package checks pass. This is not a phone latency distribution, audible-quality test or independent word-timing validation. See [the handoff evidence](../benchmarks/results/emulator-leokani-handoff/README.md).

Android preparation label and long chapter: the stopped reader now says “preparing sentence N” to distinguish the sentence index from the number waiting. A disposable emulator with a 120-sentence passage showed 24 retained, 95 waiting and sentence 25 preparing, then advanced to sentence 3 with a visible 24-sentence queue after Play. The test did not reach the cache limit or independently audit counts; see [the captures and limitations](../benchmarks/results/emulator-long-chapter-cache/README.md). The Moto was disconnected.

Active sentence styling: desktop playback now uses the original reader’s sentence underline instead of a full purple sentence fill, preserving word marks and authored formatting. Android and desktop now use the original bright dark-theme accent for the underline. The desktop suite passed 149 tests (11 ignored); isolated [desktop](../benchmarks/results/desktop-sentence-underline/README.md) and [Android emulator](../benchmarks/results/emulator-sentence-underline/README.md) captures showed playback styling. The Moto was not connected, and audio timing and broader visual parity remain unverified.

Web Leokani contextual “it”: the web frontend now recognizes the same verified vowel-context pronunciation as Android. Real WASM inference mapped all four displayed words in “It is 2.5 meters.”; source-mapping, timing, chunk, offline-shell and voice-cache tests passed. A simulated previous-version fallback kept playback available with the older highlighting limitation. The shell cache advanced to v81. Acoustic accuracy and physical-device behavior remain unverified. See [validation](../benchmarks/results/web-leokani-contextual-it/README.md).

Android highlight polling: three fixed and three adaptive translated-emulator runs used the same Leokani fixture. Adaptive polling reduced mean sampled model-word-start delay from 17.58–21.90 ms to 10.47–13.58 ms with approximately 5–9% more polls per second. One adaptive run reported two underruns; the remaining runs reported none. All observed the 16 expected word ranges. These are pre-paint samples against model timing, not acoustic or physical-device accuracy; CPU, energy and cause of the underruns remain unknown. Normal cadence stays unchanged. See [results and reproduction](../benchmarks/results/emulator-highlight-poll-comparison/README.md). The normal APK was restored, and temporary benchmark compiler outputs were removed.

Desktop chapter track: mouse dragging now previews a sentence and seeks on release, including clamped releases outside the track; search, chapter changes and stale book/chapter handlers are fenced. A synthetic Linux/Xvfb check verified drag preview and release, search cancellation, outside release and click; the desktop suite passed 147 tests with 11 ignored. See [the capture and limitations](../benchmarks/results/desktop-timeline-drag/README.md). The Linux binary was retained and debug intermediates cleaned; audio and other platforms remain unverified.

Current Android multiword playback: the standard APK ran a five-sentence passage on a silent emulator, showing distinct word marks, live queue counts and book completion. Separate screen and digital-audio captures are available for review; their clocks are not synchronized and the video is variable-rate. See [the capture and limits](../benchmarks/results/emulator-current-multiword-av/README.md). This does not establish natural pauses, smooth visual motion or acoustic alignment, and the Moto was disconnected.

Current Android chapter queue: the standard APK on a silent emulator prepared and retained all 24 short fixture sentences while stopped, then showed 11 fully generated sentences queued during playback. Accessibility seek and subsequent progress passed. See [the test and limits](../benchmarks/results/emulator-latest-live-queue/README.md); this does not independently measure queue accounting, audio continuity or word timing, and the Moto was disconnected. Two inactive Gradle 9.4.1 generated caches in the old `android-queue62` prototype were removed, reclaiming approximately 777 MiB while preserving its source, dependency cache and result records.

Web live playback speed: changing speed while playing or paused now retimes queued Web Audio and the word, played-time and chapter-sleep clocks without restarting the sentence. A real Chromium capture of synthetic continuous audio showed no internal zero samples in one run; a staged Phonon run retained its context and finished both sentences after a speed change. Deterministic tests cover pauses, repeated changes, highlight ranges, chapter cutoffs and failure. Browser reader, chapter sleep, highlighting, offline shell and voice regressions passed. See [validation and limits](../benchmarks/results/web-live-rate/README.md). Pitch still changes with playback rate; audible quality and mobile behavior remain unverified. Shell cache advanced to v80. This supersedes the older v79 groundwork note below.

Web live-speed groundwork: a pure retiming planner preserves source offsets and already-queued gaps across rate changes, and a chapter-gate method can move future cutoff automation while honoring an already-reached cutoff. Deterministic tests cover active and queued audio, repeated changes, invalid schedules and chapter boundaries. This is not yet wired to Web Audio sources, highlighting, completion accounting or the settings control: changing speed still restarts the sentence. A related synthesize-only prepared-model cleanup bug was fixed; delayed-highlight, prepared-model, alignment, playback-clock, chapter-gate and service-worker cache tests pass. Shell cache advanced to v79. Existing Chromium chapter-sleep integration and local Phonon online/offline synthesis and scheduling checks also passed; these do not validate live retiming, acoustic quality or mobile timing.

Android speed controls: compact screens and enlarged system fonts now show generation and playback speeds in three-column rows, retaining the existing presets and dark-theme colors. On a 320 dp emulator the selected 1.25× generation and 1.5× playback controls measured 90 × 44 dp and saved the expected preferences; [captures and limitations](../benchmarks/results/emulator-speed-grid/README.md) include a 1.5× system-font check. The release build and APK asset and v2 signature checks passed; the Moto was not connected.

Android search interaction: sentence taps now check that search is closed before seeking, matching the timeline guard. In a silent emulator a tap on visible text and a tap on the chapter track while search was open left position at sentence 1; after closing search, a track tap moved to sentence 99. The normal Android build, staged assets and APK v2 signature passed. See [the smoke test and limitations](../benchmarks/results/emulator-search-timeline-guard/README.md). The Moto was not connected.

Sky model-timing Android diagnostic: a benchmark-only path used staged model token durations for two simple sentences and fell back to CTC for an expanded number. Preflight now rejects that number before inference, avoiding the first diagnostic's redundant synthesis. Ten expected source ranges appeared in sampled UI state. Separate translated-emulator runs showed roughly 20–21% less synthesis-plus-timing time for the supported sentences, but both reported two underruns and model word starts differed from CTC by up to 123 ms. Neither result establishes Moto performance, audible continuity or acoustic accuracy; the normal build continues using CTC. See [the diagnostic](../benchmarks/results/emulator-sky-model-timing-final/README.md).

Sky streaming timing groundwork: an experimental shared Rust stream now propagates verified original source ranges and shifts model-derived word sample offsets by each chunk's leading pause. It emits audio without word timing when source normalization or metadata cannot be verified. A host real-model probe produced bit-identical PCM for a two-chunk example and mapped the second chunk after its 220 ms pause; Sky tests and the Android release check passed. The reader still uses CTC, and broad coverage, acoustic accuracy and mobile performance remain unverified. See [the probe](../benchmarks/results/sky-model-duration-probe/README.md).

Sky source-word timing groundwork: the shared Rust engine can now conservatively map complete one-to-one eSpeak groups and validated model-token ranges back to source words. A real-model host probe mapped all 27 words across five simple phrases while original and instrumented graphs produced identical PCM; four focused mapping tests and the Android release check passed. The mapper declines ambiguous expansions so a future caller can fall back to CTC. The reader still always uses CTC; chunk handling, broader text, independently annotated accuracy and mobile performance remain open. See [the experiment](../benchmarks/results/sky-model-duration-probe/README.md).

Sky model timing groundwork: the shared Rust engine can now validate optional model-token frame durations and convert them into UTF-8 phoneme ranges on the PCM timeline; absent or invalid metadata leaves synthesis running without those ranges. Focused tests and an Android release check passed. A host real-model probe verified no timings from the original graph, 18 ranges from an instrumented graph, and identical PCM for one phrase. The reader still uses CTC; source-word mapping, acoustic validation and mobile performance remain unfinished. See [the probe](../benchmarks/results/sky-model-duration-probe/README.md).

Sky timing performance investigation: the pinned duration graph contains per-token frame durations that can be exposed in a temporary copy. For one phrase, original graph outputs and decoded PCM were byte-identical, and token frame totals matched PCM length. In a five-phrase host probe, manually grouped token estimates differed from forced CTC starts by 9–111 ms early and ends by −92 to +15 ms. This is a potential route to avoid CTC latency, not verified acoustic accuracy or an app implementation; robust source provenance and physical-device measurements remain necessary. See [the experiment](../benchmarks/results/sky-model-duration-probe/README.md).

Sky word coverage: the conservative transcript mapper now accepts a verified linking `ɹ` after `hour` before a vowel-initial following word, while retaining full-utterance checks and original ranges. Twenty focused transcript tests passed, a host Sky/CTC probe returned four intervals for `The hour is late.`, and a [silent Android emulator](../benchmarks/results/emulator-sky-hour/README.md) showed separate word marks. This does not independently validate acoustic timing or physical-device behavior.

Build storage cleanup: removed about 3.1 GiB of inactive Cargo and Gradle intermediates from an older isolated GPU experiment, preserving its four diagnostic APKs, source snapshots and evidence. Its final APK hash still matches the recorded value. The current shared compiler target remains 3.6 GiB; a subsequent `du -sh` of `rust-mobile` reported 18 GiB. Rebuilding the old experiment will regenerate its intermediates.

Android follow after pause: when playback resumes after a manual scroll, the two-second web grace period now makes the next sentence eligible for follow without scrolling immediately; another scroll or pause cancels the old deadline. The 22-test reading-layout suite passed. A [silent long-sentence emulator test](../benchmarks/results/emulator-follow-pause-parity/README.md) waited through the grace period on sentence 1 and observed follow at sentence 2. The normal Android build and APK asset and v2 signature checks passed. External media controls, touch, lifecycle, audible playback and Moto behavior remain unverified.

Android timeline appearance: the track's outside ends and marker now use the original web reader's rounded shape; internal state runs stay contiguous and the 44 dp slider target is unchanged. A 320 dp silent emulator showed the rounded track during live playback, and the live preparation, queue and accessibility seek test passed. See [capture and scope](../benchmarks/results/emulator-rounded-track-live/README.md). Other viewports, themes, touch dragging and physical devices remain unverified.

Android manual-scroll follow parity: while playback and follow are enabled, a manual or accessibility scroll now skips one sentence advance and resumes following at the next, like the original web reader. Another manual scroll restarts the grace period, and turning follow off cancels it. The 21-test Android reading-layout host suite passed; [a silent Leokani emulator test](../benchmarks/results/emulator-follow-resume-parity-retry/README.md) observed follow suspended at sentence 2 and resumed at sentence 3. The Android release build and APK asset and v2-signature checks passed. Touch gestures, pause, chapter transitions, spoken TalkBack and physical-device behavior remain unverified; the Moto was absent from ADB.

Centered chapter-heading interaction: with the duplicate-heading fixture and local Leokani, a disposable emulator tap selected the body and then the centered real heading; the playback capture shows a highlighted word in that heading. See [test and limitations](../benchmarks/results/emulator-heading-tap-live-retry/README.md). Different layouts, spoken accuracy and physical-device interaction remain unverified.

Android timeline accessibility description: the current APK's slider node updated from sentence 1 to 2 after an accessibility seek, and a separate live Leokani run exposed a nonzero queued count and sent-ahead count in its description. See [test results and limits](../benchmarks/results/emulator-timeline-description-live/README.md). Spoken TalkBack, independent queue accounting, audible playback and the Moto remain unverified.

Android sentence-edge comparison: a host run using the staged Leokani model and 1.05 generation speed produced the same sentence frame counts as the emulator trace and correlated 0.856 with its mix after fitting. The host PCM16 had 219–349 ms exact-zero runs at the four joins; the timing-protecting seam policy trimmed none. This supports investigating generated edges, but does not establish a safe cut or acoustic quality. See [methods and limitations](../benchmarks/results/emulator-highlight-audio-diagnostic/README.md). The shared release target measured 3.6 GiB after the host build.

Android sentence-transition investigation: in the existing instrumented emulator capture, all four fitted segment boundaries fell inside exact-zero PCM16 runs of 358–407 ms, and AudioTrack reported zero underruns at submission and before drain. The fitted clock offset and low-volume digital mix limit what can be inferred; this does not prove the cause, audible quality, or suitability of trimming. See [reproducible analysis](../benchmarks/results/emulator-highlight-audio-diagnostic/README.md).

Android duplicate chapter heading: the selectable EPUB heading now serves as the centered chapter title when it is an unambiguous first row; leading images and ambiguous headings retain their order. Twenty row-layout tests passed, and [an emulator capture](../benchmarks/results/emulator-heading-parity/README.md) shows one heading. Physical tap and audio behavior remain unverified.

Android same-run highlight/audio diagnostic: an opt-in benchmark APK recorded output-frame-based accepted UI state and QEMU digital audio for the same three-chapter fixture. The validator observed all 16 expected word ranges. After fitting a constant offset, the local transcript-conditioned CTC and Leokani model starts differed by at most 20 ms in this run, while sentence-final ends differed by 250–410 ms. UI observations are pre-paint samples and the offset is not a calibrated device latency; this is model disagreement, not an accuracy result. See [the diagnostic and limits](../benchmarks/results/emulator-highlight-audio-diagnostic/README.md). The capture also exposed a duplicate first-page chapter heading. The production APK was restored, and the target cache returned to 3.1 GiB.

Android capture CTC estimates: the local Wav2Vec2 forced aligner processed the actual five-sentence emulator recording with its known transcript. It produced 37 word intervals and estimated 0.84–1.02 seconds between the last and first words at the four sentence boundaries; raw and 16× amplified inputs differed by at most 20 ms at starts and 40 ms at ends. See [methods and estimates](../benchmarks/results/emulator-leokani-audio-current/README.md). These are transcript-conditioned model outputs, not human labels, silence measurements or proof of natural pauses or highlight accuracy. The shared build target measured 3.1 GiB after building the host aligner.

Android Leokani digital output: a silent disposable emulator captured the current APK speaking five prose sentences and the reader reached completion. The raw capture is nonzero; a fixed-gain [listening copy](../benchmarks/results/emulator-leokani-audio-current/listening-normalized.wav) and [measurement notes](../benchmarks/results/emulator-leokani-audio-current/README.md) are retained. Earlier host reference waveforms did not match strongly enough for a reliable gap measurement. The low raw capture level, audible naturalness, acoustic word timing and physical-device behavior remain unverified.

Android multiword highlight smoke test: the current APK ran with staged Leokani on a silent disposable emulator and a repeated four-word sentence. Consecutive screenshot requests showed the purple mark on “ocean” and later “gently” in the same sentence, alongside live queue counts; the media session was playing and the crash buffer was empty. See [captures and limits](../benchmarks/results/emulator-multiword-current/README.md). Sparse screenshots do not prove smooth motion, acoustic word-boundary accuracy, audible continuity or physical-device behavior.

Android live queue regression: the current debug APK, SHA-256 `d50480c82c13bf875c5b70bf66c90eba2b184d6d49e72c225c01e920dfd78903`, ran with local Leokani and eSpeak assets on a silent disposable emulator. UI Automator observed prepared and queued counts, sought using the accessible slider, and saw playback advance afterward; the crash buffer was empty. See [test and capture](../benchmarks/results/emulator-current-live-queue/README.md). Its single-word sentences cannot validate word-level highlighting, and queue accounting, audible transitions, spoken TalkBack and physical-device performance remain unverified.

Android large-font cold start: a 320 × 568 emulator opened a synthetic book with system font scale already set to 1.5×, then changed to 2×. The initial 2× capture clipped the first line, so very large text now uses tighter line spacing and a shorter scrollable status area on compact screens. The updated capture shows a full first line and transport; the chapter slider's accessibility actions passed afterward. See [captures and scope](../benchmarks/results/emulator-font-cold/README.md). The status area clips additional text until scrolled, and interface text remains capped at 1.25×. The Android release build, staged assets and APK v2 signature passed; SHA-256 `d50480c82c13bf875c5b70bf66c90eba2b184d6d49e72c225c01e920dfd78903`. Full system scaling for controls, other screen sizes, real playback, spoken TalkBack and physical-device behavior remain unverified.

Android system font scale: Android's configuration is now read at window initialization and on changes, and the reader remeasures its virtual lists when it changes. Book text follows the full scale; interface text and rem-based spacing are limited to 1.25× while their dimensions remain coupled. The compact status area is bounded and scrollable at larger scales, and compact chapter headings use less vertical space. A 320 × 568 emulator at 1.5× showed a larger first line and visible transport after closing Details; the chapter slider's forward/back accessibility actions passed. See [captures and limitations](../benchmarks/results/emulator-timeline-grid/README.md). Android release build, APK assets and v2 signature passed; SHA-256 `e9695911089d6ea6400ccd9e068fa99b472e0879406075cb8b37b264ff680478`. Full system scaling for interface controls, other font scales, cold start, playback, TalkBack and physical-device behavior remain unverified.

Android compact progress and font configuration: at 320 × 568 the visible timeline summary now shows an untruncated percentage and sentence count, while its full status remains in the accessibility label. Changing Android system font scale previously returned the reader to the launcher with an empty crash buffer. The activity now handles that configuration change, and the emulator stayed in the reader; the chapter slider's accessibility forward and backward actions still passed afterward. The app did not visibly honor the 1.5 system font scale, so system text scaling remains a gap. The missing-voice notice initially fills the compact scroll area above the statistics. See [emulator evidence](../benchmarks/results/emulator-timeline-grid/README.md). The Android release build, asset and v2 signature checks passed; APK SHA-256 `ab8468e623f051a7dc5cd108eae5df5bfd85267f910419788887cff296040717`. Real playback, spoken TalkBack and physical-device behavior remain unverified.

Android chapter statistics layout: the primary progress, time and position values now wrap into two columns where space permits; the detailed preparation and queue information remains below in the scrollable panel. A 360 × 640 disposable emulator capture shows the stopped state with controls visible, and led to shortening the time label to avoid wrapping. See [the capture and limits](../benchmarks/results/emulator-timeline-grid/README.md). The Android release build, asset and APK v2 signature checks passed; APK SHA-256 `668b08c52c2d20be4af606d4da1f4f5eff5df047b59a74476538117a21723f59`. Playback, accessibility, large text, other screen sizes and the disconnected Moto remain unverified.

Android eSpeak contextual mapping: the native fallback now recognizes the same restricted “the” pronunciation variant before a vowel as the web frontend, while requiring exact matches for the rest of the sentence. A small host harness compiled the real Rust eSpeak frontend against the system eSpeak library and mapped all four words of “The ocean rolls gently.” without changing its phoneme string; a standalone rule test covered rejected contexts. The default Android release cross-check and native build passed, as did APK asset and v2 signature checks. Debug APK SHA-256 `bc97314d38939976e91f04425e1e132e9812e46f28c32f7499dac59ebbe4dde5`. The Moto was disconnected, and the harness did not run the Android app, synthesize Leokani audio or establish acoustic timing accuracy. The shared build target remained 3.0 GiB.

Web contextual pronunciation mapping: eSpeak renders the article “the” as `ðə` in isolation and `ðɪ` before “ocean”, causing the prior exact standalone check to omit the first two words of the test phrase. The frontend now recognizes this narrow one-group variant when the following phoneme group starts with a vowel and all other words still match exactly. Real Leokani inference now returns the four expected source ranges for “The ocean rolls gently.”; unit checks reject unrelated mismatches and consonant contexts. Long-sentence, timing, provenance and cached-asset checks passed. The worker requests a versioned frontend so existing voice caches can receive the change, with an unversioned fallback if the newer module cannot be fetched; a simulated missing-new-module browser run passed. An older cached fallback retains its previous mapping behavior until updated. Cache advanced to v78. These are model-duration estimates, not independently measured acoustic boundaries; general contextual variants and Android remain unchanged.

Web Leokani chapter preparation: a normally exhausted sentence stream no longer terminates the shared worker, so preparation can continue to later sentences. Early exits still cancel the stream and the job closes the worker at completion. A real staged Leokani WASM test reproduced the previous one-of-three retention failure and then retained all three sentences after the fix; a mocked reader test observed multiple ready entries and a voice change. Preloader, cache, loading and timeline tests passed. One of the real test phrases produced only two word ranges for four words; model timing remains incomplete and is not independently verified. Cache advanced to v77. This is a web change; audible playback and physical-device behavior remain unverified.

Android media-session speed: successful reader speed changes now invalidate the Media3 state on its application thread, and the state reports the saved playback speed. Remote speed-setting commands are not exposed; changing speed while paused is applied to AudioTrack on resume. The Android Java compilation and debug APK packaging passed using the existing release native library. Asset and v2 signature checks passed; APK SHA-256 `0eee9737425409db220c4d619450911137858cbc337d05aa5f30eafa1d22f7cf`. Media3 controller observation, audio routes and physical-device behavior have not been tested, and no Moto was connected.

Web speed correction: the v76 web source uses AudioBufferSourceNode playbackRate, which changes pitch as well as speed; the original HTML audio path preserves pitch. Pitch-preserving playback and seamless rate changes remain functional parity gaps, in addition to the device and acoustic checks below.

Web playback speed: the settings menu and bracket shortcuts now offer the original 0.5×–2× playback rates, persist the selection, and scale rough remaining-time estimates. Audio source scheduling and word-frame lookup use the selected rate; the paused PCM horizon scales to preserve its byte accounting. Changing speed while playing currently restarts the selected sentence; changing it while paused stops playback and leaves Play ready at that sentence. Focused fake-clock checks cover 2× scheduling, aligned frame selection and the paused horizon; browser checks cover shortcuts, restart, persistence, timeline, layout, sleep and highlighting. Shell cache advanced to v76. The original's seamless mid-sentence rate changes, audible quality and actual mobile behavior remain unverified or incomplete.

Web Leokani loading: stopped chapter preparation now shows an indeterminate voice-loading state while the worker initializes its assets, then returns to the preparation count when synthesis begins. The worker does not expose download percentages. Progress messages do not settle audio requests, and closing the worker discards late messages. A focused client test, a browser test of the visible state and voice switch, and real Leokani WASM preparation and playback checks passed. Shell cache advanced to v75. Mobile network behavior, actual device performance, audible continuity, independent timing accuracy and full original-app parity remain unverified.

Web shared model loading: preparation and playback now subscribe to the same Phonon download progress. Pressing Play while preparation has already started the load displays the latest progress and subsequent updates; stopping detaches the playback listener without cancelling the shared download, while the stopped preparation summary continues reporting it. A controlled browser test covered 25%, 70%, stop, 80%, restart and successful playback. Listener cancellation, cache, timeline, responsive layout and real local Phonon checks passed. Cache advanced to v74. Slow mobile networks, actual browser lifecycle and progress from other voices remain unverified.

Web paused preparation: paused playback now continues generating and scheduling ahead while there are fewer than 256 live sources and the resulting scheduled PCM horizon is within 8 MiB. Audio already scheduled before pausing may exceed those thresholds. This is separate from the 8 MiB retained cache and is not a bound on total browser heap, worker memory or audio-device buffers. The audio clock stays paused, and the existing running-session five-second horizon resumes after playback resumes. Focused aligned and unaligned tests checked clock stability, continued preparation, the source limit and cancellation; browser timeline and sleep checks passed. A real local Phonon browser run prepared additional sentences while its AudioContext was suspended. Cache advanced to v73. Long chapters can still exceed the bounds; actual mobile CPU, battery, memory, audible continuity and timing accuracy remain unverified. This supersedes the older notes that paused playback never continues preparation.

Web retained-audio details: chapter statistics now distinguish retained sentence audio from generated session history and the live output queue. Retained locations are tracked per chapter, including cache hits during playback, and cleared with the cache on book, voice or cache re-centering. Browser tests covered stopped preparation, voice reset, timeline counts, chapter sleep and small-screen layout; focused cache and playback tests passed. Cache advanced to v72. Counts can overlap the live queue and do not guarantee that an entire chapter fits the cache; physical mobile behavior remains unverified.

Web playback cache: complete Phonon sentences and Leokani sentences generated with word timing can now enter the same bounded cache during playback, so a later replay can reuse them. Incomplete or cancelled synthesis is not committed; Leokani audio generated without timing is deliberately not retained in this path, so enabling word highlighting later cannot reuse an untimed entry. Focused tests covered reuse, cancellation, cache bounds and epoch resets; mocked timeline, highlight failure and chapter-sleep tests passed, as did real local Phonon and Leokani playback checks. Cache advanced to v71. This does not yet prepare an entire chapter while paused, and it does not establish mobile memory use, audible transitions or word accuracy.

Web stopped preparation: while the reader is stopped, a sequential worker prepares sentences from the selected position and shows ready, preparing and waiting counts on the chapter track. An 8 MiB accounted cache, with separate entry, key, chunk and timing-metadata bounds, retains only complete finite PCM; Play cancels in-flight preparation and reuses retained audio. Phonon PCM still receives requested CTC alignment at playback; Leokani retains its model-derived timings. Book and voice changes clear the cache, while a seek outside the retained set re-centers preparation. Focused tests cover bounds, invalid PCM, cancellation, replacement and timing reuse. Mocked browser tests cover the visible counts, voice changes, chapter changes and avoiding duplicate synthesis; real local Phonon and Leokani WASM checks exercised preparation, and timeline, highlighting, sleep, responsive and import regressions passed. Cache advanced to v70. Preparation is bounded rather than guaranteed to cover an arbitrary whole chapter; paused playback does not continue stopped preparation. Actual mobile CPU, memory, battery, background behavior, audible continuity and independently measured word accuracy remain unverified.

Android timeline click fencing: the mouse-click seek handler now checks the captured book identity as well as chapter and panel state, matching the existing drag and accessibility handlers. This prevents an old handler from seeking a newly opened book with the same chapter index. The default Android release cross-check and native build passed; the debug APK passed asset, ZIP and v2 signature checks (SHA-256 `e23a4f8ee74c1c7849441ec672f29e4fca3198832347267495be0fa676d79368`). A delayed-event interaction test and physical-device validation remain outstanding.

Experimental Android Phonon pipeline timing: its worker now uses the same nonempty, ordered, in-range and grapheme-safe validator as the normal reader, and clears invalid timings with the sentence-level warning in every pipeline variant. Previously its diagnostic check could accept a split grapheme or backward source ranges, and non-prebuffer variants could forward failed timings. Five shared validator host tests passed, and an assertion-enabled Android cross-check passed for `--no-default-features --features benchmark-phonon-pipeline`. The ordinary default transport is unchanged; no diagnostic APK or runtime/acoustic result was produced. After testing, the generated host debug target cache was removed to reduce storage; the shared target measured 3.0 GiB, and future desktop debug builds will rebuild that cache.

Android spoken-text state: when a valid output-clock sample no longer maps to a sentence, the reader now clears the previous sentence's spoken-text fade. Re-entering a sentence after such a gap starts without the stale fade. Three focused host tests passed, including sentence changes, timing gaps and regressions. The Android release library and debug APK built; staged assets, ZIP and v2 signature checks passed (SHA-256 `69f9a0089053420ecd1fceb1a85dca64df1712e2ca2c9480435fe3c47a9d2b95`). This checks state selection, not painted pixels or acoustic timing; the new APK has not been run on a device.

Web chapter-sleep completion: the scheduled chapter cutoff now settles any fully rendered sentence before stopping the session, so a throttled played-state callback cannot lose the final completed sentence. Focused aligned and unaligned tests checked that the prior sentence is marked while next-chapter audio remains unreported; browser chapter-sleep and cache tests passed. Cache advanced to v69. This uses the Web Audio rendering clock and does not establish physical-output timing or sound quality.

End-of-book wording: the Android and desktop chapter footer now says “End of book,” a location label that does not assert narration has finished when the bottom of the final chapter is visible at an earlier playback position. The separate completion status retains its existing progress checks. Android release cross-check and desktop host check passed. A new Android debug APK was built using the installed API 26 NDK linker, passed staged-asset, ZIP and v2 signature checks, and has SHA-256 `e41f713a0ab2cba069ea4195b971ee61a2704033354f8eae19d2b2e3e7b79947`. It has not been installed or visually verified; the preceding emulator screenshots show the previous wording.

Android APK smoke test: on a disposable Android 15 emulator, the prior APK opened a synthetic book, showed chapter details, sought to 50%, restored that position after restart, prepared local Leokani sentences while stopped, displayed a playback queue and word mark, and reached 100%. See [screenshots and limits](../benchmarks/results/emulator-current-reader-validation/README.md). The emulator was silent and the Moto was disconnected; acoustic quality, independently measured timing accuracy and physical-device behavior remain unverified.

Web background playback: the original reader's opt-in preference is restored, defaulting off. When off, hiding the tab pauses active audio and returning resumes only if no later playback action superseded the automatic pause. When on, Media Session actions and metadata are registered and visibility changes do not request a pause. The preference persists. Mocked browser tests covered visibility pause/resume, manual override, enabled-background behavior, metadata/actions and persistence; responsive settings, speech-control and cache tests passed. Cache advanced to v68. Actual lock-screen operation, background process suspension, audio interruptions, browser autoplay restrictions and Android behavior remain unverified.

Web Media Session: supported browsers receive chapter/book metadata, bounded embedded cover artwork, playback state, play/pause, sentence navigation, and approximate 15-second skip actions. Unsupported action registrations are handled separately so one missing browser action does not disable the rest. A browser test with a mocked Media Session checked metadata on chapter changes, playing/paused state, play/pause, sentence navigation and seek-forward; the reader import/search and cache tests also passed. Cache advanced to v67. Actual notification controls, artwork support, background operation, interruption handling and Android-browser behavior remain unverified. The later background preference above supersedes the initial always-on behavior.

Web long-chapter update cost: timeline gradient construction now uses state boundaries instead of scanning every sentence, and completed-sentence styling updates the affected element instead of revisiting every played sentence on each event. Reopening a chapter reconstructs its session marks; a new session clears them. A deterministic 2,000-case comparison against the previous per-sentence gradient passed, as did a billion-sentence sparse-input check and browser chapter-navigation/session-reset tests. Speech-control and cache tests passed; cache advanced to v66. This does not measure frame time, memory or Android/mobile browser performance, and other timeline and DOM work still scales with chapter size.

Web sentence states: queued future sentences receive the original orange ready tint, preparation receives an orange pulse, the sentence reported by the audio clock gets an underline, and completed sentences dim. Completed means the AudioContext clock reached the end of all generated chunks, not merely that the timeline passed a position; partial generation and cancelled audio are not marked complete. Session marks persist after stopping and clear on a new playback session or book. Selection and word highlighting retain priority; reduced-motion preference disables the pulse and transition. Browser tests checked queued color, clock-driven active and completed states, stop cleanup, word highlighting and responsive layout. Unit tests covered paused and cancelled aligned and unaligned playback; chapter sleep and real online/offline Phonon scheduling tests passed. Cache advanced to v65. Hardware output latency, audible synchronization, actual mobile rendering and animation performance remain unverified.

Web keyboard shortcuts: Space toggles playback, M toggles mute while restoring the previous volume, T cycles themes in the original reader's order, and Up/Down move one sentence, including across chapters. Sentence navigation restarts active speech from the selected sentence; navigating while paused or stopped stays silent, with Play ready to start there. Crossing an armed chapter-sleep boundary stops playback. Shortcuts do not intercept text entry or focused controls, and repeated keydown events do not repeatedly toggle state. The browser timeline test checked these behaviors and chapter-sleep expiry; the service-worker cache test passed. The shell cache advanced to v63. Playback-rate shortcuts are still missing; physical keyboard and audible playback remain unverified.

Web word colors: the web reader now distinguishes CTC alignment (green) from model timing (purple in the dark theme), using the same theme-specific colors as the native reader. A browser test checked computed highlight colors for both timing sources in all three themes; the highlight, chapter timeline, speech-control and service-worker tests passed. The shell cache advanced to v61. The color identifies the timing source, not independently verified accuracy.

Web Phonon scheduling probe: one online and one offline local browser run each synthesized three short phrases across two sentence boundaries, including a chapter change. The scheduled audio had no added gap at either boundary, with at least 1.29 seconds of earlier audio remaining when the next source was scheduled. This measures Web Audio scheduling timestamps only: synthesized silence, audible continuity, other workloads and Android behavior remain unverified.

Web duplicate-title handling: when the speech cursor can prove that a synthetic title duplicates the following real heading, the reader omits the synthetic copy and, when no leading image would be reordered, uses the real selectable sentence as the centered chapter heading. Source indexes stay intact for highlighting, saved progress and search; timeline seeks and chapter/book counts use visible sentence indexes. Browser tests passed for timeline drag and keyboard seeking, restored positions, formatting, highlighting, follow, chapter sleep and supplementary chapters. The 375-pixel capture shows the result. More EPUB layouts, images around headings and physical-device behavior remain unverified. The shell cache advanced to v60.

Short-screen web follow-up: at 320×568 an expanded statistics panel initially pushed Play below the viewport. The timeline area now scrolls independently while the chapter track remains pinned and the transport stays visible. The responsive browser test checks the controls and the final statistic after scrolling at 320×568, 375×667 and 800×800. These are synthetic desktop-browser viewports, not physical-device tests.

Rust web reader layout: the prototype now uses a compact dark header, a collapsible settings panel, centered chapter heading, and a fixed bottom chapter track with grouped playback controls and direct chapter buttons. Theme colors follow the original palette, with higher-contrast muted text. The settings panel closes with Escape or an outside pointer and indicates an armed sleep timer. Follow scrolling accounts for the fixed header and player. Browser tests exercised layout and control bounds at 320, 375 and 800 pixels; import, timeline, chapter navigation, highlighting, follow, sleep, staged Leokani playback, and service-worker cache checks passed. See [the 375-pixel capture](../benchmarks/results/web-timeline/responsive-375.png). Actual mobile browsers, screen-reader speech, audible continuity, long labels and full original-web parity remain unverified.

Web chapter estimates and timing coverage: expanded details now report rough chapter and remaining-narration estimates from complete generated-audio durations (five seconds per sentence before samples) and count sentences that received Phonon CTC timing without a warning. Later non-linear chapters are excluded from the narration estimate. The estimates include the full current sentence and do not predict synthesis stalls or output latency; model alignment is not independently verified accuracy. Unit tests cover duration bounds, supplementary chapters and ASR provenance; mocked browser timeline, reader and auto-scroll tests pass. The shell cache advanced to v58. Mobile-browser performance, audible transitions and visual parity remain open. This supersedes the previous note that details lack estimates and ASR coverage.

Web chapter details: the track now expands to show passed sentences, sentences generated in the current session and book position. Session history is retained after stopping and scoped by chapter; starting another playback session or opening a book clears it. Mocked browser tests covered a partial sentence, completed counts, stop, chapter navigation and progress; the reader regression and speech-control suites pass. These are generated-history counts, not retained audio. The details still lack the original web reader's time estimates and ASR coverage, and this is not complete visual parity.

Web streamed-sentence preparation: queuing the first PCM chunk no longer clears the preparing indicator while later chunks are still being produced. It clears after the sentence finishes or when preparation fails, including while previously scheduled audio drains. A mocked browser test held synthesis after the first chunk, checked the preparing label, released it, and checked that preparation moved on; aligned-stream unit tests cover completion and failure. The browser reader and timeline tests, speech-control and service-worker cache tests pass. The shell cache advanced to v56. Actual synthesis timing, audible output and mobile-browser behavior remain unverified.

Web sentence progress: default Phonon playback now schedules one sentence per request, so the chapter track shows scheduled future sentences and preparation without requiring experimental word alignment. The mocked browser timeline test checked nonzero queued states, sentence advancement and seek; reader, auto-scroll and service-worker cache tests passed. A real local Phonon browser test produced non-silent PCM for adjacent sentences and a chapter transition online and offline. The shell cache was advanced to v55. This does not establish acoustic continuity, model latency, word-boundary accuracy, physical mobile-browser performance or complete web UI parity; sentence-level requests may affect prosody and gaps.

Sky decimal percentages: the transcript mapper now also considers standalone decimal percentages with up to two integer and three fractional digits. All spoken parts share the displayed source range, with both isolated and full-utterance phonetic checks; invalid or ambiguous forms remain unaligned. Nineteen focused transcript tests pass. Host eSpeak accepted `12.5%`, `2.5%`, `0.5%` and `99.99%` in specific sentences, and a Sky/unsigned-CTC run produced one interval for `12.5%`. This is not an independent timing annotation or audible/device validation. This supersedes the earlier note that decimal percentages always fall back.

The Android native release and debug-signed APK built after this change; staged assets and v2 signature verification passed. APK SHA-256 `08b43638f602a54de628516d38a2f7c70fe2acdec7c85c03776aecc003512b9a`. The Moto was disconnected, so it was not installed or tested on-device.

Desktop preparation totals: the chapter track now distinguishes the number of sentences generated during the playback session from the number fully queued ahead. Compact per-chapter history retains generated and forced-aligned totals after a successful finish, including sentences that left the output queue; starting a new session or selecting another chapter clears it. These are historical counts, not a claim that audio remains cached. The desktop suite passed 145 tests (11 ignored), and a separate normally ignored two-chapter Leokani pipeline test passed with an ALSA null sink, checking the history after both chapters drained. Actual audio, visual layout, interactive accessibility and other backends remain unverified.

A follow-up [isolated desktop interaction](../benchmarks/results/desktop-preparation-totals/README.md) checked the second chapter's generated total after playback finished and its reset on chapter navigation. This revealed that the reader status was absent from AT-SPI; it now exposes a status role and label. The null-sink test does not establish audible output, spoken announcements or visual layout.

Desktop control layout: playback and skip controls now wrap together and appear before secondary controls. At 1024×768, the controls occupy two rows instead of splitting playback across a third; sentence and chapter buttons have distinct spacing, and unavailable chapter navigation is muted. The isolated interaction still passed with the new layout; [the capture](../benchmarks/results/desktop-preparation-totals/layout-1024.png) shows this one viewport. Other window sizes, themes, long labels and keyboard interaction remain unverified. The desktop GPUI API currently used here does not expose the Android disabled-state helper; the unavailable chapter button is labelled and omitted from keyboard focus but its accessibility disabled property has not been verified.

At widths below 800 pixels, secondary desktop playback controls collapse under Reader options, preserving primary playback and sentence controls. An armed timer remains indicated on the options button. A 600×700 isolated interaction opened and closed the options, armed and cancelled a timer, and confirmed the chapter totals after playback; [the capture](../benchmarks/results/desktop-preparation-totals/layout-600.png) shows the collapsed layout. Other sizes, timers during active playback, keyboard navigation and themes remain unverified.

Sky percentages: integer percentages through 999 can now receive word timing when the eSpeak pronunciation of the complete percentage matches a candidate and the full utterance also matches. All spoken parts map to the original displayed percentage. Eighteen focused transcript tests pass, including pronunciation and context rejection; the host frontend accepted examples with 5%, 25%, 50% and 100%. A host Sky/unsigned-CTC run on `About 25% grew.` produced one interval for the `25%` source range. These are model-generated intervals, not independent acoustic annotations. Decimal percentages, long sentences and ambiguous contexts remain conservative fallbacks; audible and device behavior remain unverified.

The native Android release and debug-signed APK built after the percentage change, and staged assets and v2 signature checks passed. APK SHA-256 `b1292ae63df551e6d39d4b6e5bdeab11c7f93589bca01b434fe4362aa7334ecb`. No device was connected for installation or playback validation.

Reader notice accessibility: dismissible sleep and completed-download notices now expose button labels and actions with 44 dp minimum targets. The bounded notice area also exposes forward and backward accessibility scrolling, so a second notice is not limited to touch scrolling. Android release metadata checks pass. Action delivery, traversal, scrolling, simultaneous notices and physical layout still require device and TalkBack validation.

The native release and debug APK built with this change; staged assets and v2 signature checks pass. APK SHA-256 `ffeca3f7784c1fcbe1e10a980bf7d48cd1dbbbc34b36ef8f52b32e0d7bc8dc70`. It has not been installed or exercised because no device was connected.

Grapheme Android attempt: the current APK built, passed asset/archive/signature
checks and opened a synthetic combining-accent book in a disposable emulator.
The emulator suffered repeated system timeouts and its playback service did not
start, so no word-highlight result was obtained. See
[the attempt](../benchmarks/results/emulator-grapheme-highlight/README.md).
The Moto was not connected.

Grapheme timing validation: Android's fresh and cached word timings now require
complete grapheme boundaries, including combining marks, emoji sequences and
CRLF. Invalid marks use the existing warning and unhighlighted-audio fallback.
Desktop host tests and both Android feature cross-checks pass; see
[the validation](../benchmarks/results/shared-grapheme-timing/README.md).
Actual Android rendering and independently annotated timing remain unverified.

Chapter preparation recovery: if the idle preparation worker exits
unexpectedly, the reader now offers a retry action without reopening the book.
The handler rechecks book identity, chapter, playback and installation state
before replacing the worker. Fifteen playback-status host tests and Android
release cross-checks with default and no-default features pass. The actual
failure, retry, accessibility activation and physical-device behavior remain
unverified; this supersedes the older reopen-to-retry instruction below.

Queue wording: Android's expanded statistics now say that complete and
word-timed sentences may still be entering the playback queue. Registration
precedes the potentially blocking handoff, so these counts do not prove that
their audio has already been accepted by the player. The Android release
cross-check passes; live rendering and physical-device behavior are unverified.
Desktop chapter position now uses the same rounded, completion-aware percentage
as Android; its 110-test suite passes.

Sky long-chunk boundary: the splitter no longer selects punctuation that starts
at the 280 UTF-16-unit limit and would push a chunk over that limit. Host tests
cover punctuation at and just before the boundary, supplementary characters,
normalization, text preservation and the streaming order; 31 Sky-focused tests
pass, as does the Android release cross-check. This does not establish audible continuity, independent word-timing
accuracy or physical Android behavior.

Preparation failures on the track: stopped preloading now reports individual
failed locations, not just a count, with a distinct red track state and a
subtle text tint. A synthetic emulator check covered an unsupported sentence,
selection and the expanded key; scheduler, timeline and contrast tests passed.
The state describes an unsuccessful preparation attempt, not guaranteed
playback failure. See [the test](../benchmarks/results/emulator-preload-unavailable-final/README.md).

Sky grouped numbers: complete standalone English integers with one to three
comma groups are normalized for speech, avoiding the prior separate-group
pronunciation. The original text is retained; a one-comma number through
999,999 can receive a verified merged word interval. Host model checks and a
silent emulator `1,234` highlight passed. Ambiguous formats, larger timing
mappings, audible accuracy and physical-device behavior remain open. See
[the host probe](../benchmarks/results/sky-grouped-numbers/README.md) and
[the emulator test](../benchmarks/results/emulator-sky-grouped-number-final/README.md).

Web backup follow settings: the reader now offers an explicit action to apply
recognized imported auto-scroll and top/center preferences, preserving missing
fields. Synthetic emulator fixtures checked full and partial values and restart
persistence for the partial case; the Android picker path, live follow behavior
and physical device remain unverified. See [the test](../benchmarks/results/emulator-import-follow/README.md).

Audio startup investigation: an isolated two-boot emulator probe compared
starting AudioTrack before writes with a 100 ms prefill. The first track on
each boot showed startup mismatch in the digital capture in either mode;
later tracks matched in both. This does not establish a physical-device or
audible defect and does not support enabling prefill as a fix. See
[the comparison](../benchmarks/results/emulator-audiotrack-start/README.md).

Off-screen library removal: the experimental accessibility action now invokes
the book-identity-fenced removal handler directly and reveals its row. A
compact emulator checked an overscan card's confirmation in the viewport,
cancellation, scrolling and a visible-card open. Other off-screen actions,
TalkBack, tall rows and physical devices remain unverified; the bridge stays
off by default. See [the test](../benchmarks/results/emulator-library-a11y-offscreen/README.md).

Library accessibility: the opt-in Android bridge now exposes labelled library
actions and forward/backward virtual-list scrolling. A synthetic 12-book
emulator test checked both directions, removal cancellation and opening a
visible book. Off-screen overscan selection, spoken TalkBack, import, actual
removal, lifecycle and physical-device behavior remain open. The bridge stays
disabled in normal builds. See [the test](../benchmarks/results/emulator-library-a11y/README.md).

Sky three-digit numbers: standalone 100–999 readings are candidates for word
timing only when isolated and full-utterance pronunciation checks agree. Nine
of ten host samples were accepted; `111` was rejected. Real model probes
produced merged intervals for three examples, and a silent emulator showed
`125` highlighted through three sampled frames before playback completion. See
[the host probe](../benchmarks/results/sky-hundreds-alignment/README.md) and
[the emulator test](../benchmarks/results/emulator-sky-hundreds/README.md).
This does not establish audible alignment accuracy or physical-device behavior.

Nonzero pinned queue validation: a compact silent emulator prepared three Sky
sentences with word timing, paused with two queued, and resumed with one sent
ahead. Both pinned values matched the corresponding expanded details in the
captured states. See [the test](../benchmarks/results/emulator-pinned-queue-nonzero/README.md).
This does not establish acoustic behavior or physical-device correctness.

Compact notice cue: multiple reader notices now display a swipe hint, and the
Sky success message is shortened only when the word-timing warning is already
visible. A compact emulator checked the resulting layout and started the
word-timing download. Overflow scrolling, dismissal, cancellation and the
physical phone remain unverified; see
[the test](../benchmarks/results/emulator-notices-scroll-cue/README.md).

Pinned queue follow-up: playback now keeps the handoff queue count and the
submitted-ahead count visible together as separate values. A compact emulator
showed both zero values during preparation; nonzero live counts and physical
device behavior remain unverified. The same capture showed that multiple
notices can still crowd the text and lack a clear scrolling cue. See
[the test](../benchmarks/results/emulator-pinned-sent-ahead/README.md).

Compact notice follow-up: the reader status, sleep warning and installation
notice now share one bounded scrolling area instead of each reserving up to a
quarter of the window. A 320 dp emulator checked the missing-voice action and
the resulting installation notice; multiple long notices, scrolling, dismissal
and the physical phone remain unverified. See
[the test](../benchmarks/results/emulator-shared-notices/README.md).

A 16-sentence offline Sky seam and transcript probe exposed a highlighting
coverage gap: synthesis succeeded for all fixtures, but the conservative
transcript path rejected five, including a title, number, acronym, clock time
and accented word. Eleven aligned; two included a 20 ms CTC word interval,
whose accuracy is unknown. The probe also creates same-gain original and
bounded-tail listening samples. See [the corpus record](../benchmarks/results/sky-seam-corpus-2026-11-12/README.md).
This targeted English corpus is not representative and the CTC intervals are
not independent speech annotations. No app playback or default trim changed.

An offline Sky seam experiment now provides an A/B listening candidate from
the captured synthetic chapter. It removes at most 250 ms of low-level tail
at each of two boundaries, with a guard after the CTC-reported final word,
and records the corresponding timestamp shifts. See
[the experiment](../benchmarks/results/sky-seam-listening-experiment/README.md).
This is not enabled in playback: the CTC intervals are not independent ground
truth, low-level material can include speech, and listening, broad fixtures,
highlight synchronization and physical-device testing remain necessary.

A private QEMU audio capture now provides a first digital sentence-boundary
check for Sky. On one fully preloaded synthetic chapter with word timing absent,
three independently generated prose references matched consecutive captured
PCM ranges with zero additional frames between them. Their model-generated
low-energy margins still totaled roughly 0.66–0.86 seconds at the two prose
boundaries across the tested RMS thresholds. See [the capture and method](../benchmarks/results/emulator-sky-audio-capture/README.md).
This is not a listening verdict: actual speech boundaries, under-load gaps,
accurate word highlighting, physical output routes and the Moto remain open.

Sky playback now retains freshly synthesized, explicitly unaligned audio when
the word-timing model is known to be missing. It skips transcript preparation
when no aligner is available and keeps the timing-model recovery warning.
An installed but failed aligner and sentence-specific alignment failures do
not enter this fallback cache. A silent emulator sought to a waiting sentence
and later showed it retained; see [the test](../benchmarks/results/emulator-sky-fresh-cache/README.md).
A separate metadata-only diagnostic run observed a miss, insertion with zero
word timings, and a hit on replay of the same sentence; see
[the cache-hit test](../benchmarks/results/emulator-sky-playback-cache-hit/README.md).
These runs do not measure a speedup, audio quality, alignment accuracy or
physical-device behavior.

While compact timeline details are open during playback, the pinned sentence
row now also shows the current playback handoff queue count. A silent emulator
kept that count visible with statistics scrolled and advanced from sentence 1
to 2; see [the initial test](../benchmarks/results/emulator-pinned-queue/README.md).
A later silent emulator preloaded four sentences, paused after seeking and
showed three queued sentences in both the pinned row and expanded details;
playback then completed after resume. See [the backlog test](../benchmarks/results/emulator-queue-backlog/README.md).
Intermediate count changes, long labels, accessibility, audible playback and
device behavior remain unverified. The handoff count does not include all
retained or already submitted audio.

The timeline no longer calls the whole book complete solely because automatic
narration has ended: later non-linear chapters can still exist in the visible
book position. It now reports narration completion in that case and reserves
“Book complete” for a confirmed end at the exact final book position. Host
tests cover a supplementary appendix and percentage rounding. A silent
emulator reopened a synthetic completed position in an EPUB with a non-linear
appendix, displayed 50% book progress and allowed opening the appendix. It
also exposed a misleading “Book left” label; the updated build calls the
estimate “Narration left” whenever later chapters are excluded from the
speech cursor. See [the test](../benchmarks/results/emulator-supplementary-completion/README.md).
This did not test an audible completion or physical device.

Compact timeline follow-up: the track and Details control now remain visible
while the bounded status/statistics region below them scrolls. A silent 320 dp
emulator scrolled the statistics, sought to sentence 4 without returning to the
top, and collapsed the panel; see [the test](../benchmarks/results/emulator-pinned-timeline/README.md).
It had no voice installed, so this does not verify live playback, touch-drag,
audio, accessibility or physical-device behavior. Long separate notices can
still crowd the reader.

On compact screens the chapter timeline, notices and expanded statistics now
share a height-bounded scroll area, leaving more room for the reader while the
player stays visible. A 320 dp silent emulator checked expansion, scrolling,
returning to the controls, Sky installation, collapse and a seek to sentence 4;
see [the compact test](../benchmarks/results/emulator-compact-timeline-bounds/README.md).
The follow-up above keeps the track visible. Long independent installation
notices can still crowd the reading area. Landscape, large text,
accessibility, audio and physical-device behavior remain unverified.

Correction: the chapter-end fence is enabled in the default Android build,
as documented below. It previously waited indefinitely if Android stopped
reporting pause state after acknowledging the fence pause. It now falls back
with the existing warning after 20 seconds without a confirmed pause; a
continuously confirmed pause remains held indefinitely. Fifteen fence model
tests and an Android release check pass. This failure path has not been
exercised on Android; fallback can admit the next chapter, so it is not an
exact boundary guarantee.

With Auto selected and no complete voice installed, the reader now offers the
bundled Sky installer directly in the missing-voice state. The error clears on
successful installation, and preparation resumes; playback still requires Play.
A silent emulator exercised installation and sentence advancement, and the
final build showed only one copy of the error after Play. See
[the recovery test](../benchmarks/results/emulator-voice-recovery/README.md).
Audible output, cancellation and physical-device behavior remain unverified.

When the optional word-timing model is absent, stopped preparation can now
retain explicitly unaligned Sky or Phonon audio while showing a download
action. Playback can reuse that audio with a timing warning; an available
alignment identity cannot match the unaligned cache key. A silent Sky emulator
test observed stopped preparation and diagnostic cache hits; see
[the test](../benchmarks/results/emulator-preload-no-ctc/README.md). Host cache
tests and the default Android build pass. A further emulator run staged the
timing model after unaligned preparation: aligned-key lookups missed the old
cache and generated word ranges, with a visible word mark; see
[the transition test](../benchmarks/results/emulator-alignment-cache-transition/README.md).
Audible continuity, timing accuracy, Phonon, installer races and physical-device
behavior remain open.

Library display issue observed on the same fixture: after completing a
four-sentence book, the Continue Reading card displayed “saved at sentence 5”.
The saved index included a hidden duplicate heading; it was not a completion
sentinel. The card now follows the web layout and displays the author, chapter
and progress without presenting the internal sentence index. Stored progress
and completion behavior are unchanged. A silent emulator checked an in-progress
and completed card and reopened completion; see
[the test](../benchmarks/results/emulator-library-card-completion/README.md).
The book and chapter percentages on that fixture previously differed because
of the hidden heading. Both now exclude confirmed duplicate titles, and an
emulator upgrade test refreshed the legacy preview from 40% to 25% without
changing the saved bookmark; see
[the test](../benchmarks/results/emulator-progress-migration/README.md).
Large books whose previews exceed the bounded background read may need to be
opened before their display preview is refreshed.

Reopening a confirmed completed chapter no longer launches idle preparation
for its final sentence. The same emulator reopened a completed book without a
preparation indicator and started the final sentence when Play was pressed.
Host tests cover confirmed and unconfirmed positions; CPU, battery, audible
playback and physical-device behavior remain unmeasured.

Auto voice selection now falls back to Sky when the existing Leokani/Phonon
policy has no eligible installed voice and Sky plus its pronunciation assets
are present. An emulator installed only Sky through the app and advanced to
sentence 2 with Auto selected; see [the test](../benchmarks/results/emulator-auto-sky/README.md).
Missing-file checks and the installer notice have host tests. Audible output,
word timing, model-selection combinations and physical-device behavior remain
unverified. The normal Auto preference for Leokani/Phonon is unchanged.

The opt-in Android accessibility bridge now exposes an explicit state
description, or an expanded/collapsed fallback, on Android 11 and later. A
silent emulator checked the chapter-details node and activation in both
directions; see [the test record](../benchmarks/results/emulator-a11y-expanded/README.md).
The bridge remains off by default. Spoken TalkBack, older Android versions,
other controls, lifecycle safety and physical-device use remain unverified.

The standalone Sky probe now supports configurable thread counts and repeated
fixed-input inferences. A small host run found lower warm latency at four
threads than two, with small PCM differences. It does not establish Moto
behavior or justify changing the app's two-thread setting; see
[the host results](../benchmarks/results/sky-v3-thread-host/README.md).

A small alternating host A/B of the Sky tensor handoff produced identical PCM
in all 42 inferences. Warm timing and peak-RSS ranges varied enough that the
run does not establish a reliable performance improvement; it says nothing
about Android throughput. See [the measurements](../benchmarks/results/sky-v3-tensor-handoff-ab/README.md).

Sky's duration-graph outputs now pass directly to the decoder after the same
validation, avoiding three copied tensor buffers. Two fixed host PCM fixtures
remain byte-identical and the Android release cross-check passes. The change
has not been timed on Android and does not establish improved continuity; see
[the validation record](../benchmarks/results/sky-v3-tensor-handoff/README.md).

A debug Sky stage trace on a translated software emulator measured the first
prose sentence at 52.72 s synthesis and 10.66 s alignment for 5.67 s of
generated audio; transcript checking took about 10 ms. This suggests
synthesis dominated in that one run, so overlapping alignment alone would
not sustain playback there. These instrumented emulator measurements are not
Moto performance or acoustic evidence. See [the trace and limitations](../benchmarks/results/emulator-sky-stage-trace/README.md).

Sky's opt-in sentence trace now records cache hits and separate synthesis,
transcript and alignment start/end events without including sentence text. It
also identifies Sky correctly in the model-ready event. The normal release
and diagnostic Android cross-checks pass. No device trace has been collected
yet, and these diagnostics do not change synthesis ordering or remove gaps.

The playback summary now reports “Waiting for audio while preparing…” when
the presented frame clock has remained unchanged for at least two seconds
while a preparation job is active. Pause, clock movement and the end of
preparation clear the indicator. This is a conservative clock observation,
not a proven underrun or a fix for slow inference. Thirteen playback-status
host tests and the default Android release cross-check pass. A later silent
emulator run displayed the waiting state; physical-device behavior and compact
layout remain unverified.

A silent emulator retry downloaded the timing model during Sky playback,
showed the corrected restart notice, restarted and advanced to sentence 3.
The same emulator reconnected after an ADB interruption. No word mark was
captured and preparation took a long time; acoustic accuracy, continuity and
physical-device performance remain unverified. See [the retry record](../benchmarks/results/emulator-active-timing-retry/README.md).

The timing-model success notice now drops its restart instruction when the
playback session that needed it ends or is replaced, including after using the
restart action. Three installer-status host tests and the default Android
release cross-check pass. The full restart and alignment flow still needs
runtime validation.

A silent emulator installed the timing model during active Sky playback and
showed the restart action. Restart reached “Loading voice…” before the emulator
shut down for an undetermined reason; see [the incomplete run](../benchmarks/results/emulator-active-timing-restart/README.md). The run also
showed a stale install warning alongside the success notice. Source now
replaces that warning with a restart instruction and suppresses the redundant
success notice while the matching session is active. The Android release
cross-check passes; the correction and resulting word alignment remain untested
at runtime.

A silent emulator with local Leokani and pronunciation assets displayed word
marks in consecutive sentences 2, 3 and 4 with the new sentence-range guard.
See [the recording and captures](../benchmarks/results/emulator-word-sentence-guard/README.md).
This does not establish acoustic synchronization or physical-device behavior.

Word paint now requires the sampled word's chapter and source range to fit
the currently presented sentence; a missing segment or mismatched range cannot
paint a stale word. Three timeline-sampling host tests and the default Android
release cross-check pass. This is a defensive metadata check, not proof of
acoustic alignment or end-to-end rendering; actual playback across sentence
boundaries still needs validation.

On a silent emulator, the stopped reader's direct timing-model action
downloaded the model and resumed chapter preparation; later playback reached
sentence 2 of 4. See [the test record](../benchmarks/results/emulator-timing-recovery/README.md).
The download completed too quickly to test cancellation, and this run did not
prove word alignment, audio quality or the in-playback restart path.

When the timing model finishes installing during a playback session, the
reader warning now offers to restart that same session instead of offering the
download again. The restart prompt is fenced to the session in which the
installation completed, so later sessions do not inherit it. Twelve
playback-status host tests and the default Android release cross-check pass.
The install-and-restart interaction and resulting word alignment still need
end-to-end validation.

Missing word-timing model warnings now offer a direct download action in the
reader, both during playback and when stopped chapter preparation needs the
model. The reader install notice also offers cancellation. Installing during
a playback session reports that playback must be restarted to use the model.
Eleven playback-status host tests and the default Android release cross-check
pass. The new actions, cancellation, behavior after installation and compact
layout require runtime validation; other word-mapping warnings do not offer
this download.

A silent emulator showed the Sky installing and completion messages inside
settings. The timing-model action was visible after scrolling; cancellation,
per-file progress and smaller screens remain untested. See [the captures](../benchmarks/results/emulator-install-feedback/README.md).

The settings sheet now displays model-install progress and the current-file
progress bar alongside its installation actions. Sky installation success
explains that word highlighting requires the separate timing model; a timing
model installation has its own success message. Two installer-status host
tests and the default Android release cross-check pass. The settings layout,
progress visibility and cancellation still need a device or emulator check.

The default Sky build installed its bundled voice through the app in a silent
emulator, verified the two installed graph hashes, and advanced from sentence
1 to 2 without the word-timing model while displaying the expected warning.
See [the smoke test](../benchmarks/results/emulator-default-sky-install/README.md).
Audio, alignment, full playback and physical-device performance remain unverified.

The normal pre-alpha Android build now exposes Sky, the web reader's voice,
as an explicit selection; Auto prefers its existing Leokani/Phonon policy and
now falls back to Sky if neither is available.
The default-feature Android release check and library build pass. A debug APK
packaged from the same source and web model directory passed ZIP and v2
signature verification, and all seven Sky assets matched the installer's
pinned hashes (APK SHA-256
`41558f5e9b84b23896e97550660bf2d433e01887a7795a2a425fd7a4d504c32d`).
The previous [silent emulator run](../benchmarks/results/emulator-sky-live/README.md)
used the Sky feature explicitly; it is not a test of this new default APK.
Audible sentence transitions, word timing, installation and device performance
still require validation. Sky is pre-alpha and falls back to sentence
highlighting when precise alignment is unavailable.

A silent emulator used accessibility actions to expand and collapse chapter
statistics and seek to sentence 7 of 9; the display showed 67% progress. See
[the test record](../benchmarks/results/emulator-timeline-rounded-a11y/README.md).
No voice was installed, so audio, queue states and physical-device behavior
remain unverified. The accessibility bridge is still off by default.

The timeline statistics toggle supplies a button role, a changing
expand/collapse action label and expanded state to GPUI, matching the web
toggle's semantics. The experimental Android bridge now maps this state on
Android 11 and later; see the newer test record above. The bridge remains off
by default and has not been tested with spoken TalkBack or on a phone.

Chapter progress now rounds to the nearest whole percentage like the web
reader, and the detailed prepared and aligned chapter counts include their
percentages. These remain historical preparation and alignment counts, not a
claim that every sentence is still cached. Five host progress tests and the
default-feature Android release cross-check pass; the updated display has not
been validated on a device.

Search now maps non-ASCII match offsets with two forward-only cursors instead
of rescanning each sentence for every hit. This retains overlapping matches
and avoids quadratic mapping work in a long sentence without adding a
per-character index. Seven reader-search host tests pass, including 20,000
overlapping matches after a lowercase-expanding character; Android runtime and
large-book responsiveness have not been measured for this change.

Remaining-time estimates now rescale the current sentence's presented frames
at the selected playback speed before subtracting them from an estimate at that
speed. The chapter clock still integrates elapsed time at each observed rate.
The collapsed estimate and expanded clock can request redraws independently.
Ten host clock and estimate tests and an Android release cross-check pass.
A silent emulator changed 1× to 2× within one visible sentence and showed
the rough remaining estimate change from approximately 50s to 24s; another
check confirmed the position remained fixed while paused. See [test evidence](../benchmarks/results/emulator-live-rate-estimate/README.md). The estimate
still uses average sentence duration and the exact speed-change instant between
samples is approximate. Accurate timing, audible output and physical-device
behavior remain unverified.

Follow-up on visible-sentence skipping: a silent emulator with local Leokani
assets selected sentence 2 → 6 while playing, then 6 → 2 while paused and
resumed playback. See [test evidence](../benchmarks/results/emulator-live-visible-skip/README.md).
This does not verify audible continuity, highlight accuracy or physical-device
behavior.

The Follow, Background playback and Precise word timing settings now expose
switch roles and checked state. A silent emulator toggled and restored all
three through accessibility actions and confirmed the saved values; see
[test evidence](../benchmarks/results/emulator-a11y-switches/README.md). The
bridge remains disabled by default; spoken TalkBack, playback and device
lifecycle remain unverified.

The previous and next chapter buttons now expose disabled state at their
boundaries, and the experimental Android adapter rejects activation or scroll
actions for disabled nodes. A silent emulator checked first → last → first
chapter, including enabled/clickable transitions and rejected disabled clicks;
see [test evidence](../benchmarks/results/emulator-a11y-disabled/README.md).
The bridge remains disabled by default, and TalkBack, other controls and
physical-device behavior still need validation.

The experimental Android accessibility bridge now sets Android's clickable
flag for enabled nodes with an actual click action. A silent emulator exposed
the forward-skip button as clickable and its accessibility click moved the
chapter slider from 1 to 5. The unavailable Previous chapter button still
reported enabled; TalkBack, lifecycle and other controls remain unverified.
The bridge is still disabled by default. See
[the test](../benchmarks/results/emulator-a11y-clickable/README.md).

The approximate ±15-second buttons now move four visible chapter sentences,
then map back to the stored EPUB index, so a hidden duplicate title cannot
shorten a forward skip or become a backward target. Six host mapping tests and
the Android release cross-check pass. A silent emulator checked 1 → 5 → 1 on a
duplicate-heading fixture and recorded source indexes 5 and 1; see
[evidence and limits](../benchmarks/results/emulator-visible-skip/README.md).
Live playback, rapid actions and physical-device behavior remain unverified.

Changing the precise timing preference with Leokani explicitly selected no
longer cancels playback, stopped preparation or its cache: that voice uses its
own model timing regardless of this setting. The settings sheet now explains
which voices use the optional timing model. The Android release cross-check
passes. A silent emulator retained the same playing media session across a
toggle and later progressed into the next chapter; see
[evidence and limits](../benchmarks/results/emulator-leokani-timing-toggle/README.md).
Audible continuity, stopped preparation, Auto voice and the Moto remain untested.

For chapters where the reader hides a duplicate synthetic title, the chapter
timeline now omits that entry from its marker, counts, progress, seek mapping
and accessible range while keeping the original source indexes for playback.
Five host mapping tests and the Android release cross-check pass. A silent
emulator with the synthetic duplicate-heading EPUB showed 1 of 9 and tested
accessible selections 1 → 2 → 9 → 1; see
[evidence and limits](../benchmarks/results/emulator-visible-timeline/README.md).
Touch dragging, live playback and physical-device behavior still need checks.

The settings volume slider now declares its 0–100 range and five-percent step,
and handles increment, decrement, directional and numeric set-value actions.
Actions use the existing coalesced volume requests and are ignored when the
settings sheet is closed. Percentage mapping tests and an Android release
cross-check with the experimental accessibility bridge pass. The bridge remains
disabled by default; Android action delivery, TalkBack, touch, and audible
volume changes for this control have not been validated on a device.

Follow-up: a silent emulator with the experimental bridge advertised the
volume slider's numeric and directional actions and moved its value 40 → 45 →
40; see [the test and limits](../benchmarks/results/emulator-volume-a11y/README.md).
The default build still does not expose the bridge, and TalkBack and audible
volume remain unverified.

A host integration test now exercises the timeline state flow from stopped
preparation through cancellation and playback handoff. It checks waiting,
preparing, current and queued track states, distinguishes a streamed chunk
from a fully prepared sentence, and verifies that delivery removes the live
queue entry without erasing preparation history. All 42 tests in the standalone
harness pass. It does not exercise the worker, audio device or rendered UI.

The collapsed timeline's remaining-time label now requests a redraw when its
rounded estimate changes, including during a long sentence with no word
highlights. It keeps the existing presented-frame clock and only redraws for
changes visible in the collapsed label. Nine pace and clock host tests and the
Android release cross-check pass. Playback, pause, long sentences and the
displayed countdown still need device validation; this does not establish
full timeline or application parity.

Search styling now follows the web's muted context, uppercase chapter label and
softer purple match on dark backgrounds. Results are also allowed in the short
landscape keyboard layout, and the compact result list has more room. Palette
contrast tests and the Android release cross-check pass. These changes still need visual and touch checks in
portrait and landscape, with the keyboard open, on an Android device; they do
not establish overall web UI or functionality parity.

A new playback service now posts a temporary foreground notification before
claiming a new job, using Media3's notification ID so normal controls can
replace it. A silent emulator reached a foreground service and Media3 controls;
returning to the library and a stale start left no service or notification in
the captured dumps. The voice was still loading when cancelled, so playback and
audio remain unverified. The previous service deadline failure is not proven
resolved; `onCreate`, paused starts and existing-job replacement need further
checks. See `benchmarks/results/emulator-foreground-bootstrap/README.md`. This
candidate was not installed on the Moto.

The collapsed playback queue summary now reports sentences with audio sent
ahead, in addition to preparation and handoff counts. Expanded details explain
that sent audio may be partial and counts can overlap. The Android release
build passes. A silent emulator showed stopped preparation but its playback
service missed Android's foreground-start deadline, and the app also recorded
an input timeout under severe system load. Playback and the new label were not
verified; see `benchmarks/results/emulator-queue-ahead-summary/README.md`. This
candidate remains uninstalled on the Moto.

Fresh Leokani sentence and streamed-chunk timings are now checked before
display, including UTF-8 source bounds, ordered audio intervals and forward
source movement across chunks. An invalid or untimed sentence or chunk falls
back to audio without word highlights and surfaces the existing sentence warning; audio is
not discarded. Timing-validator tests and a real host Leokani multi-chunk
fixture pass, as do the Android release check and build. This is structural validation,
not proof of acoustic alignment, and other phrases, voices, live playback and
device rendering still need validation. The candidate is not installed on the
Moto.

If the stopped-reader preparation worker exits while still requested, the
timeline now reports that preparation stopped and offers a reopen-to-retry
instruction. Intentional cancellation is kept separate; the notice is fenced
to the currently owned worker and is suppressed during playback or installation.
The exit-state unit test and Android release check and build pass. Actual worker failure,
notice rendering, cancellation races and retry remain unverified on device; a
process-wide abort cannot show an in-app notice. The candidate is not installed
on the Moto.

Stopped chapter preparation now computes sentence byte offsets once per
chapter rather than rescanning the chapter prefix for every ticket. The lookup
uses one offset per stored sentence and preserves the speech cursor's duplicate
heading and UTF-8 offsets. Cursor-comparison tests, scheduler tests and the
Android release check and build pass. This improves the bookkeeping complexity but has
not been timed on a phone or validated with real synthesis, cache reuse, or
audible playback. The candidate has not been installed on the Moto.

Live search now cancels obsolete full-book scans when the query changes, search
closes or clears, a book is reindexed, or the reader returns to the library.
Cancellation is checked between sentences and matches and returns no partial
count; a single substring scan is not interruptible. The existing epoch and
book fences still prevent stale results. Six reader-search tests, including an
in-flight cancellation across threads, and the
Android release check and build pass. This avoids unnecessary background work but has not
been profiled or tested on device, and does not establish the cause of either
emulator input timeout. The candidate is not installed on the Moto.

The light and sepia track previously painted queued preparation and output
handoff with identical colors despite listing them separately in the key. The
two states now use distinct orange-brown shades; the dark shades also have a
slightly wider luminance separation. Palette tests check separation and
background contrast, and the Android release check passes. This is a modest
color difference, not a substitute for non-color indicators or an on-device
visual check. The candidate has not been installed on the Moto.

Hardware keyboard shortcuts matching the web reader have been added for
playback, sentence and time navigation, speed, mute and theme. They are
disabled while search or a panel is open and for modified key combinations.
Host tests and an Android release build pass. On a software emulator, Down
advanced a sentence and T changed the theme; repeated system timeouts and a
reader input timeout on a search tap interrupted the search-input test and
limit the evidence. Other shortcuts and
physical-device behavior remain unverified. This candidate also contains the
speech index described below and has not been installed on the Moto. See
`benchmarks/results/emulator-keyboard-shortcuts/README.md`.

A same-emulator baseline/candidate check exercised book opening, chapter
navigation and reopening with no reader ANR in either sequence. Emulator load
was materially different between runs, so the earlier input timeout remains
unexplained and the indexed build remains uninstalled on the Moto. See
`benchmarks/results/emulator-speech-index-ab/README.md`.

An index built on the background book-loading path now avoids rescanning later
chapters for each time-estimate lookup. Cursor-comparison tests and Android
checks pass; a software emulator showed correct estimates but recorded an input
ANR under heavy system load. The candidate was not installed on the Moto; see
`benchmarks/results/emulator-speech-index/README.md`.

Remaining-time and chapter-clock estimates now count narration cursor entries,
excluding duplicate synthetic headings and later non-linear chapters. Cursor
comparison tests and the Android release build pass. A silent emulator checked
initial estimates and chapter navigation; the build was installed on the dozing
Moto. Audible playback and physical interaction remain unverified. See
`benchmarks/results/emulator-spoken-estimates/README.md`.

The playback-speed selector now uses the web's descending vertical popup.
A guard prevents timeline seeking while it is open. A silent emulator checked
selection, dismissal over the timeline, Back and 320 dp layout. The build was
installed on the dozing Moto; physical interaction and playback remain unverified.
See `benchmarks/results/emulator-web-speed-popup/README.md`.

The Android footer now draws the web player’s play, pause, chapter navigation
and settings icon shapes in their existing touch targets. The normal Android
release check and build pass. A silent emulator checked navigation, settings
and 320 dp layout, and the candidate was installed on the dozing Moto. A
system navigation indicator overlapped the lower part of a player hit target
in that emulator; physical interaction, playback and full parity remain open.
See `benchmarks/results/emulator-web-player-icons/README.md`.

Lower-edge follow-up: the current footer includes bottom padding. On a silent
320 dp gesture-navigation emulator, taps near the lower edges of the chapter
buttons moved from chapter 1 to 2 and back; see
`benchmarks/results/emulator-footer-lower-edge/README.md`. This samples only
two points in one configuration; other system insets and physical devices
remain unverified.

Source of comparison: `src/app/reader/[bookId]/page.tsx`, `src/components/Timeline.tsx`, `TimelineStats.tsx`, `PlaybackControls.tsx`, `SettingsSheet.tsx`, and the Rust Android reader in `rust-mobile/apps/android/src/lib.rs` and `audio.rs`. This is an initial inventory, not a completed parity audit. Verify each item on device and expand the inventory to cover the rest of the old app before declaring parity.

Previous/next chapter controls now visibly indicate and ignore their boundary
states, and the player has GPUI control roles and labels. A silent emulator
checked boundary taps and 320 dp layout; the update was installed on the
dozing Moto. Android UIAutomator exposed only the root view, not the player
nodes, so Android screen-reader support remains a major open gap despite the
GPUI labels. See `benchmarks/results/emulator-player-boundaries/README.md`.

A silent emulator checked a timeline drag during live Leokani playback: the
preview displayed a target and state while playback advanced, release selected
the target, and an injected cancellation removed a later preview without
seeking to it. See `benchmarks/results/emulator-live-timeline-drag/README.md`.
Physical input, audible behavior, accessibility and gesture races remain open.

The reading list now includes the web's centered chapter number and title.
The inserted in-flow row shifts sentence and image row indexes; a silent
emulator checked sentence tapping, chapter navigation, a leading image and a
saved-position reopen. The update was installed on the dozing Moto. See
`benchmarks/results/emulator-web-chapter-header/README.md`; physical-device,
large-font and broader chapter-layout behavior remain unverified.

Additional silent emulator checks paused the default chapter timer at the
first boundary at 0.5× and 2×; a final chapter completed at 0.5× and cleared
the timer. See `benchmarks/results/emulator-boundary-rates/README.md` for
screenshots and limits. No audible or physical-device check was made.

The chapter-boundary fence is now included in the default Android build.
On one silent emulator fixture the chapter timer paused at the first chapter
boundary, resumed into the second, and ordinary playback with the timer off
also crossed the boundary. The update was installed on the dozing Moto. Late
arms are rejected once the next chapter is admitted; bounded fallback warns
that an exact stop cannot be guaranteed. Audible and physical-device behavior,
real failure paths and broader timer parity remain unverified. See
`benchmarks/results/emulator-default-boundary-fence/README.md`. Older entries
below describing the fence as default-off are historical.

Unresolved retained-audio inventory now has its own checking track state,
color, seek label and key instead of being represented as unprepared. Host
state and contrast tests passed and a silent emulator showed the checking key
and resolved track. The checking drag preview itself remains unverified on
screen. The update was installed on the dozing Moto; see
`benchmarks/results/emulator-checking-track/README.md`.

An emulator run with Sky and the CTC model showed green retained-alignment
track segments and matching chapter counts. It also exposed a startup interval
where unconfirmed cache inventory appeared as zero retained and inflated the
awaiting count. The reader now says it is checking until the voice and
alignment identities are resolved; one real-alignment and one missing-model
emulator transition reached confirmed states. The build was installed on
the dozing Moto. See `benchmarks/results/emulator-real-alignment-track/README.md`
for limits, including the lack of audible or physical-device validation.

The green timeline state now represents aligned audio rather than all
model-timed audio, matching the web's ASR distinction. A silent emulator
showed model-timed handoff in orange and the revised legend; host tests cover
aligned handoff and delivery. The build was installed on the dozing Moto.
See `benchmarks/results/emulator-alignment-track/README.md`; actual forced
alignment and physical-device rendering remain to be validated.

The seekable track now precedes chapter statistics, as on the web, without
removing preparation and queue counts. A silent emulator checked stopped
preparation, playback, expanded details and a seek; the update was installed
on the dozing Moto. Reinspection of the complete captures confirmed the lower
controls were visible during playback and paused; a previous report of missing
controls resulted from an incomplete image display. See
`benchmarks/results/emulator-timeline-web-order/README.md`. Other viewport
sizes and full timeline and UI parity remain open.

The reader header now follows the web's library / chapter / search layout,
and settings is in the bottom player on compact screens as on the web. The
redundant header chapter list was removed; chapter selection remains in the
settings sheet. A silent emulator checked the player at 320 dp and chapter
selection; the update was installed on the dozing Moto without launching it.
See `benchmarks/results/emulator-web-player-layout/README.md`. The timeline,
extra sentence/follow row and several icons still differ from the web.

The opt-in fence now reports an independent, dismissible warning when it
falls back or cannot confirm a requested pause. A forced-fallback silent
emulator run checked display, dismissal and retention through completion;
see `benchmarks/results/emulator-fence-fallback-warning/README.md`. Real
platform failures and simultaneous word warnings remain unverified.

An opt-in diagnostic forced a timer edit into the fence release/admission
gap; one silent emulator run logged the admission recheck and paused at
the boundary before resuming. Timer selection errors now appear inside
settings and clear on success; the normal update was installed on the
dozing Moto. See `benchmarks/results/emulator-admission-race/README.md`.
The fence remains experimental and the normal timer overshoot remains open.

The opt-in fence now serializes timer edits with next-chapter admission and
rejects chapter timers armed after that boundary was admitted. Host gate
tests and limited silent emulator early-arm, paused-rearm and late-rejection
checks passed; see `benchmarks/results/emulator-boundary-admission/README.md`.
Exact concurrent races, fallback, audio and device behavior remain open.
The change remains experimental and does not fix the default timer yet.

A normal-build chapter-end timer test paused visibly in the next chapter
on a short synthetic fixture. An opt-in fence build paused at the prior
boundary and resumed into the next chapter in the same emulator; see
`benchmarks/results/emulator-default-chapter-timer/README.md`. This confirms
a default parity gap, not acoustic accuracy or race freedom. The fence
remains disabled while its edit and late-arm races are unresolved.

The pace estimator now excludes marked headings from its prose-duration
samples while retaining their audio in the chapter clock. A silent emulator
checked a short heading followed by prose; see
`benchmarks/results/emulator-heading-pace/README.md`. The default remains
until prose is sampled, and unusual markup and broader accuracy need testing.

Chapter and book remaining estimates now subtract presented time in the
current sentence without consuming future-sentence estimates; the displayed
chapter total is bounded by position plus remaining time. A silent emulator
checked playback and pause, and a subsequent candidate addressed a finish
label flicker; see `benchmarks/results/emulator-remaining-clock/README.md`.
Pace still derives from generated audio and may change as samples arrive.

Expanded timeline details now show an estimated local finish time while
playing, using Android’s clock format. A background refresh is fenced by
playback session and estimate; pause changes clear it. A silent emulator
checked 12/24-hour display on an initial build and pause/resume on the
corrected build. See `benchmarks/results/emulator-finish-estimate/README.md`
for the estimate limitations and remaining lifecycle checks.

The playback waiting-count calculation now counts the union of existing
state sets without allocating a temporary tree on each redraw. Its seek
preview says “Handoff or sent,” covering both sources of that track state.
Twenty-two host queue/timeline tests pass, including all combinations of
three overlapping four-sentence sets. The Android build and APK archive and
signature checks passed; APK `ff873baeae98874da2abdb613422a6040b1c1e26531a81360669196595c24dc2`
was installed on the dozing Moto without launching it. This does not measure
frame time or validate the revised preview on screen.

During playback, the remaining cursor count now excludes sampled retained,
handoff and submitted-ahead sentence keys, deduplicating overlapping sets; it
is labeled “awaiting preparation” rather than implying a fully queued audio
buffer. Host tests cover the arithmetic and a silent emulator exercised the
live display; see `benchmarks/results/emulator-waiting-overlap/README.md`.
Snapshots can span transitions, and full timeline parity remains open.

The Android settings sheet now orders auto-scroll, background playback, word
highlighting, volume, TTS speed and playback speed like the web sheet, and
uses explicit section labels and descriptions while retaining Android-only
controls. The dark theme keeps the web palette with brighter secondary text
for readability. A silent emulator checked switch alignment, displayed
states across an app update and the follow-position controls; see
`benchmarks/results/emulator-settings-web-order/README.md`. The build was
installed on the dozing Moto without launching it. Playback effects, other
themes, accessibility and comprehensive web parity remain unverified.

The diagnostic adaptive highlight-poll policy now accounts for sample rate
and accepted playback speed. Host tests, a 2× timing simulation and an Android
diagnostic metadata check passed; see
`benchmarks/results/highlight-poll-speed/README.md`. The production watcher
still uses its 33 ms cadence. Simulated model intervals are not acoustic or
rendered-word measurements, and runtime, power and device validation remain
necessary before considering the diagnostic for production.

The opt-in chapter fence now adopts a newer chapter-timer revision while a
paused edit holds the boundary. A first silent emulator run exposed a resumed
short-tail stall; after an experimental remaining-frame threshold adjustment,
one rearm run paused at the boundary and one disarm run released after Resume.
See `benchmarks/results/emulator-gate-rearm/README.md`. The normal APK was
restored. Late arms, rearm/release races, audible behavior and physical-device
validation remain open, so the experiment remains disabled by default.

An opt-in chapter-fence emulator run paused manually during boundary drain,
turned the timer off, and logged release of the next chapter only after Resume.
See `benchmarks/results/emulator-gate-manual-pause/README.md`. The feature is
still disabled by default; late arms, pause/edit races, rearming, audible output
and device behavior remain unverified. The normal APK was restored.

An audio-disabled emulator with the workspace Leokani model exercised live
preparation and queue states, then opened settings during playback and selected
another chapter; the reader stopped at the selected chapter. A subsequent
experimental build selected a cross-chapter search result during playback and
reached completion. See `benchmarks/results/emulator-live-settings-chapter/README.md`
for the distinct builds and limits. This does not validate audible output,
word accuracy, sleep timers or physical-phone behavior.

Search now has a Clear control that cancels the current search epoch, removes
the displayed query and results, and focuses the field for a replacement. An
audio-disabled emulator checked it with the keyboard visible and hidden and
typed a replacement query; see
`benchmarks/results/emulator-search-clear-button/README.md`. The Android build
and APK checks passed and the update was installed on the dozing Moto without
clearing data. Slow in-flight searches, narrow layouts, accessibility and
physical-device keyboard behavior remain unverified.

Opening book search now focuses its input and opens the keyboard; Escape /
Android Back closes search and clears its query. A silent emulator checked live
results, reopening, Back with the keyboard shown or hidden, and result
selection; see `benchmarks/results/emulator-search-focus/README.md`. The first
Back closes the search panel rather than just hiding the keyboard. The build
and APK checks passed and the update was installed on the dozing Moto without
clearing data. Playback from a selected result, accessibility, predictive Back,
landscape and physical-device keyboard behavior remain unverified.

Precise timing, background playback and auto-scroll now have visible switches
with On/Off labels. A silent emulator checked toggling and persisted displayed
values after restart in library settings; see
`benchmarks/results/emulator-settings-switches/README.md`. Host theme contrast
tests and the Android build and APK checks passed. The update was installed on
the dozing Moto without clearing data. Playback effects, accessibility, light
theme rendering and physical-device gestures remain unverified.

Background playback follow-up: on a default-feature silent emulator, Home
eventually paused an active media session with the setting off and return
resumed it; with the setting on, the hidden media position advanced between
samples. The immediate off-setting sample still showed playback, and an
attempted manual-pause check was inconclusive. See
`benchmarks/results/emulator-background-setting/README.md` for the samples and
scope; acoustic behavior, interruption races and physical devices remain open.

Manual-pause follow-up: a separate controlled silent emulator run confirmed
the reader task was hidden, then returned with the manually paused media
session at the same reported position and a visible Play button. An explicit
Play resumed it. See `benchmarks/results/emulator-manual-pause/README.md`.
This does not establish audible behavior or general lifecycle race freedom.

Handoff and submitted-ahead timeline counts now use the same speakable chapter
range as prepared totals, so a skipped duplicate heading cannot inflate these
counts if present in a snapshot. The handoff map still counts sentences rather
than individual chunks. Eight timeline-run host tests cover clipping, chapter
isolation and chunk multiplicity; the Android build, APK archive and v2
signature checks passed. APK SHA-256
`2019d5c4c85ce5e9702011efb18e18110e64647e421d6ff6432e6afe57616a71`
was installed on the dozing Moto without clearing data or launching the app.
This is a range invariant tested on the host, not a reproduction of an actual
bad live queue snapshot; live behavior still needs device validation.

Settings now includes chapter navigation and marks the current chapter, as in
the web sheet. It uses the existing stop-and-navigate path, closes after a
successful selection, and scrolls with the rest of the sheet. A silent emulator
selected the first and last chapters of a twelve-chapter fixture; see
`benchmarks/results/emulator-settings-chapters/README.md`. The Android build
and APK checks passed and the update was installed on the dozing Moto without
clearing data. Large tables of contents, playback interruptions, timers,
accessibility and physical-device behavior remain unverified.

The settings sheet now keeps its Close button visible while its contents scroll
and handles Escape / Android Back while open. A silent emulator checked
scrolling, Close and Back in the library; see
`benchmarks/results/emulator-settings-header/README.md`. Back on the empty
library still leaves the app there. Reader, keyboard, other overlays, predictive
Back, accessibility and Moto interactions remain unverified. The verified
APK was installed on the dozing Moto without clearing data or launching it.

Settings now open in a bottom sheet with a dimmed dismissible backdrop and
Voice first, closer to the web layout. A silent emulator check covered
scrolling, auto-scroll selection, backdrop dismissal, and taps and a drag over
the covered timeline. The latter exposed and then verified a fix for a
window-level timeline handler that could seek through the overlay. See
`benchmarks/results/emulator-settings-sheet/README.md`. The Android build and
APK checks passed; the updated APK was installed on the dozing Moto without
launching it. Back navigation, screen readers, phone gestures and playback
while the sheet is open remain unverified. Controls and other screens still
need parity work and a device UX assessment.

The settings panel now uses the web's elevated dark surface and handle, and
offers an explicit saved auto-scroll setting with position choices when enabled.
The reader's separate follow control still resumes temporarily suspended
following. Four theme/contrast tests and the Android build passed; APK
`0967cd237210c8e0e4ad6bf6b9c5a589eb2d2e7ef96d0209d2a8581e1fa2ceaa`
passed archive and signature checks and was installed on the dozing Moto without
clearing data. The new settings have not been visually or interactively tested
on the device. The web's bottom-sheet layout and several player controls still
differ, so visual and functional parity is not established.

The opt-in checkpoint retains confirmed current-sentence completion for a
periodic save after resume and skips saves when its timeline lock is unavailable.
An audio-disabled forced-stop emulator run traced the restart from chapter one's
completed sentence to chapter two's first spoken sentence; see
`benchmarks/results/emulator-gate-resume-trace/README.md`. Twenty checkpoint
tests and the experimental Android build pass. The periodic-save race itself,
audible output and physical-device behavior remain unverified. The normal app
and default timer are unchanged.

The opt-in chapter-fence experiment now checkpoints a paused sentence as
finished only when the session completion tracker confirms it. A newly confirmed
boundary triggers a checkpoint even if confirmation follows the pause sample.
When starting a new session from a saved completed chapter end, it selects the
next spoken sentence if one exists. An audio-disabled emulator preserved the
50% book checkpoint through a forced app stop and displayed resumed playback in
chapter two; see `benchmarks/results/emulator-gate-persist/README.md`. Twenty
checkpoint tests, six navigation tests and the experimental Android build pass.
The default timer remains unchanged and the experiment remains disabled; audible
repeat/skip behavior, crash-during-write, timer races and device validation are
still open.

The opt-in chapter fence now displays a completed chapter when its paused last
sentence is confirmed by the current session's output completion tracker. An
audio-disabled emulator showed 100% at the boundary, resumed into chapter two,
and showed an unfinished percentage for a separate manual pause. Five progress
tests and the experimental Android build passed; see
`benchmarks/results/emulator-gate-progress/README.md`. The normal timer remains
unchanged and the experiment remains disabled by default. Acoustic accuracy,
process-death behavior, timing races and physical-device validation remain open.

In the opt-in chapter-boundary fence, changing the sleep timer while paused
could release the next chapter's metadata before playback resumed. The hold now
waits for resume when the paused state is observable. An audio-disabled emulator
reproduced the jump and, with the revised build, remained in the first chapter
until resume; see `benchmarks/results/emulator-chapter-fence-races/README.md`.
An earlier disarm-during-drain attempt was inconclusive; a subsequent
audio-disabled emulator run observed the hold, switched the timer off, and
continued to completion without a logged boundary pause. See
`benchmarks/results/emulator-gate-disarm/README.md`. The fence is still disabled
by default; late arms, audible output, lifecycle, race and device validation
remain outstanding.

Selecting a search result now uses the same seek-and-play path as sentence and
timeline selection, including its existing navigation and timer handling. An
audio-disabled emulator started playback from results in the current and a
different chapter; see `benchmarks/results/emulator-search-play/README.md`.
The Android build and APK archive and signature checks passed. APK SHA-256
`863942c1c6fbc3c03c96ac2507d2250a89db045a21e9544423e5c497bcbbf59b`
was installed on the locked Moto without clearing data. A later audio-disabled
emulator run selected a cross-chapter result during active and paused playback;
both new sessions reached completion. See
`benchmarks/results/emulator-search-interrupt/README.md`. Audible behavior,
interruption races, timer expiry and phone interactions remain unverified.

Closing search or selecting a result now clears the query and results, cancels
the search epoch, and dismisses the keyboard. An audio-disabled emulator
exercised close/reopen and result selection/reopen; see
`benchmarks/results/emulator-search-clear/README.md`. The Android build, APK
archive and signature checks passed. APK SHA-256
`0443cfe01509e6d893a62bd4f90fcaa6b6077380c5a7e235c0665ecde452e356`
was installed on the locked Moto without clearing data. The later update above
changes search navigation to seek and play. In-flight completion, accessibility
and physical-device behavior need validation.

The Android progress row now displays the current estimated page and book page
count once the search index is ready. It uses the same 250-word page mapping as
the web reader; web's separate marginal page indicator is hidden on mobile.
The lookup is logarithmic and does not rescan the book during rendering. Search
tests cover page lookup and chapter boundaries, and the Android build and APK
archive and signature checks passed. APK SHA-256
`cbaeb6ec7e452e86b91410f2cca2165eaf054d45f9480545d31184d482cbfe03`
was installed on the locked Moto without clearing data. An audio-disabled
emulator showed Page 1/2, a search result on Page 2, and Page 2/2 after
selecting it; see `benchmarks/results/emulator-search-pages/README.md`. The
longer progress row, larger text and accessibility remain untested on the Moto.

Android book-search results now show chapter and estimated page, matching the
web search panel's 250-words-per-page convention. Page numbers are computed
once while indexing, in reading order, and use JavaScript whitespace semantics.
Four search tests cover page boundaries, chapters, overlap and Unicode; the
Android build, APK archive and signature checks passed. APK SHA-256
`9c57d9b4db4905a592d6efcfb462cad8a881b4e57c9d4cdb78ccb3439512ef93`
was installed on the locked Moto without clearing data. The search result
layout and page labels have not yet been tested in the app on that device.

The library no longer offers book-text search with no book open, where it had
no search index. Search remains in the reader header, as in the web reader.
The Android build and APK archive and signature checks passed. APK SHA-256
`eff7eb85a2fe87be998fb2ce6af37642347cdfe965948e90cf9f58121df85fb5`
was installed on the locked Moto without clearing data; the library layout and
reader search have not been interactively checked on that device.

The live queued count now clips both playback's planned range and stopped
preload's scheduled ranges to the speakable chapter range, excluding the
duplicate heading already omitted from prepared totals. Seven timeline-run
host tests and the Android build passed. APK SHA-256
`f924192221d03a8a79916558b543b0f54e7d5ec81e1f09924a532bd587e99ae7`
passed archive and signature checks and was installed on the locked Moto
without clearing data. An audio-disabled emulator subsequently showed live
preload and playback queue changes for a chapter with a duplicated heading;
see `benchmarks/results/emulator-queue-heading/README.md`. The snapshots do
not capture the brief pre-skip heading state, and live queue transitions have
not been tested on the phone for this change.

Timeline drag follow-up: an audio-disabled emulator showed a sentence preview
while dragging, retained the original progress until release, selected the
last sentence on release near the right edge, and returned to the first on a
left-edge tap. See `benchmarks/results/emulator-timeline-drag/README.md`.
Playback, live queue changes, cancellation and physical-device gesture behavior
remain unverified.

The Android reading list now ends with the web reader's chapter-ending message
and a next-chapter action, or the end-of-book message on the last chapter. The
action uses the existing chapter-navigation path and checks that its book and
chapter are still current. The Android build, APK archive and signature checks
passed; APK SHA-256 `c196c29336b729b16bc6df925ba723ab18c68c3cc922eb78a2af7c841517f1ac`
was installed on the locked Moto without clearing data. An audio-disabled
emulator displayed both chapter endings, navigated from the first to the second,
and reached the action after scrolling a longer chapter; the timeline and player
remained visible. See `benchmarks/results/emulator-chapter-footer/README.md`.
Playback interruption, accessibility and physical-device behavior remain
unverified. The reader still differs from the web in layout and controls; this
is not full visual or functional parity.

Chapter-end sleep follow-up: a feature-gated experiment now holds an
early-armed next-chapter handoff until the preceding frame boundary and a
revision-qualified pause, then waits for resume. Twelve state-machine tests,
sixteen active-timer tests and an experimental Android build pass. Silent
emulator checks paused in the intended chapter, resumed in an earlier build,
cancelled while held and crossed normally with no timer; see
`benchmarks/results/emulator-chapter-fence/README.md`. Late arms still use the
old best-effort timer. The later progress update above corrects the early-held
paused chapter display. The experiment is disabled by default and was not
installed on the Moto; platform, audible-output, race and lifecycle validation
are still required. See `benchmarks/android-chapter-sleep-boundary.md`.

The UI's final completion position now requires the same confirmed sentence
boundary as the audio-service checkpoint, in addition to successful playback
and full, nonempty submission. Host progress and checkpoint tests pass. An
audio-disabled emulator paused at a chapter-end sleep timer, then resumed to
100%; its paused record was unfinished and final record finished. In that run
the pause was observed in chapter two after the timer was armed in chapter
one, exposing a timer boundary precision gap that still needs investigation.
See `benchmarks/results/emulator-boundary-ui/README.md`. The experimental Sky
APK `9e2e5a76ea7f218fb12d53404ce7bcff2dfb41d52dc8c98f8e80f0865fbfd011`
built, passed archive and v2 signature checks and was installed on the locked
Moto without clearing data. Audible timing and physical-phone behavior were
not tested.

The audio service's final checkpoint now records a completed sentence only
when its existing boundary tracker confirms that sentence was presented.
Periodic checkpoints remain unfinished, and cancellation still fences stale
writes. Nineteen checkpoint/boundary tests, four write-order tests and the
library suite pass. An audio-disabled emulator ran a synthetic two-chapter
book while Home was foregrounded and saved 100%; a separate short interruption
saved an unfinished position, unchanged at a later observation. The activity
may have remained alive, so service-only persistence after activity destruction
is not proven. See `benchmarks/results/emulator-background-completion/README.md`.
The Android APK `93d4899a684c2ed849ede044ae839adb7648956568a9764c685b168a669841a1`
passed archive and v2 signature checks and was installed on the locked Moto
without clearing data. The desktop client was not rebuilt in this check.

Completed-sentence progress is now persisted separately from the sentence
index, with old library records defaulting to an unfinished sentence. A
natural finish saves immediately; returning to the library preserves the
completion flag, while navigating to a different sentence clears it.
Restoration verifies chapter, index and exact sentence text before applying
completion. Library tests cover legacy data, preview matching, text changes
and restart. An audio-disabled emulator smoke test finished a five-sentence
book, retained 100% through a restart and reopening, then moved back to 60%;
see `benchmarks/results/emulator-completion-persist/README.md`. The Android
build and APK archive and v2 signature checks passed. APK SHA-256
`ef61cebf225646cfde1b04cd4961ddecf3a6fa4fb98dce41d534eb45c2803a56` was
installed on the locked Moto without clearing data; phone, audio, sleep-timer,
multi-chapter and interruption cases remain unverified.

The footer speed control now opens six direct presets rather than cycling; the
settings panel also includes 0.5×. On compact screens, Settings moves to the
reader-control row, and the settings panel has a definite scroll viewport so
it does not push the player off-screen. An audio-disabled emulator exercised
direct selection, persistence, compact layout and scrolling; see
`benchmarks/results/emulator-speed-selector/README.md`. The final experimental
Sky APK `12232c0e06f883754d0e35383dadd1b19c318f6f32a7eb518a0370858f09e284`
built, passed archive and v2 signature checks and was installed on the locked
Moto without clearing data. Physical-device interaction, accessibility and
sustained audible playback-rate changes remain unverified. The same emulator
also exposed a completion persistence gap: a five-sentence book showed 80%
after reopening despite having reached 100% before restart.

Partial Leokani installations now show a reinstall hint when contextual
pronunciation files are missing and at least one sentence could not be prepared.
The check does not diagnose corrupt files or assert that missing files caused
every failure. The normal installer already stages these assets. A host
file-presence test, Android experimental Sky build, and no-default-features
Android metadata check pass. An audio-disabled emulator showed the hint with
manually staged partial assets and prepared the fixture after the missing
files were added and the app restarted; see
`benchmarks/results/emulator-g2p-recovery/README.md`. APK SHA-256
`02e3650fe3749b39a049cdb82f454909bbc96cf795fb32f4130f5d1eb9d6a1df` passed
archive and v2 signature checks and was installed on the locked Moto without
clearing data. Network installation and Moto interaction remain untested.

Timeline colors now distinguish orange queued work from gray unprepared work,
closer to the web state cues. The primary count says “Prepared so far” and,
while a cache inventory is being sampled, separately displays retained audio;
historical preparation does not guarantee that audio remains cached. The key
includes unprepared work. Four palette and six timeline-run host tests pass,
including theme contrast and exact state coverage. An audio-disabled emulator
smoke test showed live preparation, queue and retained counts and the expanded
panel; see `benchmarks/results/emulator-timeline-color/README.md`. APK
`dd9ab7f13e47803c5be76f279e9c77b9eeb8b872fc52e7b802771868ed512c3e` passed
archive and v2 signature checks and was installed on the locked Moto without
clearing data. It has not been visually or interactively tested there.

Search appearance: Android now uses the selected reader theme for the input
and shows each result's chapter title and highlighted matched text, following
the web search panel. Match ranges are checked against the original UTF-8
sentence before painting. The Android benchmark build with experimental Sky,
APK archive and v2 signature checks, and three reader-search tests passed.
APK SHA-256 `98d5c4ce99e975004a54fe6506096ba6c4395bff07dffd4dc1c250fcace0bff5`
was installed on the Moto without clearing data. The phone was locked, so the
screen, keyboard and result interaction have not been validated there. Android
still uses an explicit Find action and paged results capped at 100; its panel
layout, match context and live-search behavior do not yet match the web.

Search controls follow-up: the Android panel now has an always-visible Close
action and a Clear action, like the web panel; live search no longer requires
a Find button. A Done action is shown while the Android keyboard is visible:
on one emulator the keyboard's Enter key did not dismiss it. The placeholder
matches the web, results can use up to 60% of the
visible height outside the tight keyboard layout, and page labels are omitted
when no page number is available. The release Android cargo check passes.
Search is now positioned as an overlay at the top of the reader, following the
web panel instead of pushing the book down. On compact layouts the timeline is
hidden while the keyboard is visible, and returns when it is dismissed even if
search stays open. A silent 320 dp emulator checked Done with an empty and a
nonempty query; see `benchmarks/results/emulator-compact-search-timeline/README.md`.
The default Android release Rust build and Gradle APK packaging passed, as did
the staged native-library and voice-data verification after correcting a stale
eSpeak staging copy. A silent accelerated emulator checked live results, Clear,
Close and selection moving the chapter timeline; see
`benchmarks/results/emulator-search-overlay/README.md`. Landscape, result
scrolling, accessibility, audio and physical-phone behavior remain unverified.

Search follow-up: Android now debounces changes for 300 ms, displays the first
50 matches with UTF-8-safe context, and counts all source matches without
retaining them all. A request epoch and book identity fence reject stale
results. The explicit Find action remains available. Host search and excerpt
tests and the experimental Sky Android build pass. An audio-disabled emulator
smoke test exercised a live query and selecting its result; see
`benchmarks/results/emulator-search-live/README.md`. The verified APK
`ce4f49f373e53f496e84066dd3dd20e9362dd79a98711fde658773f0bf15e8e6` was
installed on the locked Moto without clearing data and has not been exercised
there. The Android layout and interactions still differ from the web, and
large-book performance, fast edits, accessibility and physical-device
behavior remain unverified.

EPUB grid covers now stream into an app-private temporary file and Android
downsamples from that file, removing the former 5 MiB thumbnail limit. The
existing 64 MiB EPUB entry limit still applies; staging requires 576 MiB free,
normal exits remove the temporary file and files left over a day are cleaned
on subsequent thumbnail work. A synthetic PNG padded beyond 5 MiB produced a
4×4 JPEG in a silent Moto `app_process` test. Sixty-two EPUB tests cover the
streaming path and write failure. Android build, APK signature and archive
checks passed. APK SHA-256
`dd72b9b5e3d056fb92865125e99a50807696cd22dc2446d4b5b9cca093a2d7af`
was not installed while the reader process and another app were active. Real
large-image decoding, the full grid, cleanup after process death and memory
usage remain unverified. Imported JSON covers retain their previous limits.

The library cover worker now follows the visible rows with a bounded 64-book
window, rather than permanently restricting covers to the first 64 entries.
EPUB cover extraction reads through a seekable file handle and does not load
the complete book. The newer streaming update above replaces its former 5 MiB
individual cover limit. Imported JSON books still have a 32 MiB background-read
limit. Sixty-two EPUB unit tests, the window-policy test on host and as a
standalone Moto executable, the bounded-read
test, and the Android build passed. APK SHA-256
`418624ab565c927cc19f8a1832347020b691fab72c4b2aa735ba77267d725b0f`
passed signature and archive checks but was not installed while the reader
process and another foreground app were active. The scrolling window and
rendered covers still require device validation. The grid itself is not yet
virtualized; very large libraries may still create many UI elements.

The Android library source now renders two-column cover cards with title,
author, open and removal controls, sorted by saved reading time. A serial
background worker reads cached JPEGs or extracts covers without parsing EPUB
chapters, and fences results against navigation and removal. This was the
initial fixed 64-book window; the update above replaces that limitation.
Sixty EPUB unit tests and the bounded-read test passed, as did
the experimental Android build and APK signature and archive checks. APK
SHA-256 `5a09ee674e7a848e2939dced05182097a72a6993b6b88f740f72f86e2f0865aa`
was not installed: the reader process was running while another app was
foregrounded. Card layout, cover decoding, scrolling, open/remove behavior,
memory and accessibility still need device validation.

Sky transcript candidates now preserve UTF-8 source ranges through curly
apostrophes, curly double quotes, guillemets, em dashes and ellipses. Three
fixed real-eSpeak examples passed, while a contextual homograph mismatch was
still rejected. A local Sky/CTC run produced ordered intervals for a fixed
curly-apostrophe sentence. Eighteen probe tests and the Android build, APK
signature and archive checks passed. APK SHA-256
`19aab70e9de44ad721359892f98d1be4e44c5ae382688f37ec8467a2bfbeb729`
was not installed: the reader process was still running while another app was
foregrounded. The fixed-sentence tests do not establish acoustic accuracy or
general Unicode coverage; unsupported text continues to fall back.

Moto timeline check: the expanded details panel initially pushed the track and
player off-screen. It now has a fixed scroll viewport; the track and player
remained visible, later statistics scrolled into view, and a track tap selected
sentence 3 of 3 on a synthetic book. See
`benchmarks/results/moto-timeline-layout-validation/README.md` for screenshots,
scope and the pending cleanup of that test entry. Sky playback, audio quality,
word-boundary accuracy and accessibility remain unverified.

The chapter timeline now shows its prepared total without opening details and
shows queued work during stopped preloading or playback even with settings
open. Playback handoff is labeled separately; word-timed handoff remains in
details. The Android build, signature and archive checks passed, together with
eleven queue and fifteen preload scheduler unit tests. APK SHA-256
`65c4b7cf4e0dbeb318bfdfa6e901297b177a00780e2906e6281e4b7f72e3d1aa`
was installed without clearing data. The reader was not launched over the
Moto's foreground app, so layout, available reading space and live behavior
still require on-device validation.

An audio-disabled emulator smoke test with the real Leokani model exercised
stopped preparation, live queue counts, a visible word highlight, pause and a
track seek on synthetic books. See `benchmarks/results/emulator-live-preload/README.md`
for screenshots, hashes and limits. The emulator observations do not establish
acoustic timing, audible continuity, cache hits or physical-device performance.

Stopped chapter preparation now displays a startup message while the worker
is being created, and reports startup failure instead of only logging it. A
missing alignment model gets a word-timing download prompt; other failures
show a general voice-download hint while retaining the detailed log. Stale
startup results are still fenced by the existing request identity. The
experimental Sky APK built, passed ZIP and v2 signature checks, and was
installed without clearing data (SHA-256
`1d42934136abb60bf9db4484716cd1c4757f3e48bd8a436372c4b0d0ed279928`).
Another app remained foregrounded; the new messages and error cases have not
been exercised in the reader on the Moto.

Stopped preparation now retries transient aligner contention instead of
marking the sentence unavailable. It probes availability before synthesis,
releases the voice lock between attempts, and backs off for 200 ms on retry;
a race after the probe can still require synthesis again. Fifteen scheduler
tests pass, including retry accounting, but the worker's real contention path
has not been exercised on-device. Experimental Sky APK SHA-256
`407176b0d9acd0dbdb4ec64ce62a981682c625c0711b223ddf137d7165981118`
built, passed ZIP and v2 signature checks, and was installed on the Moto
without clearing data while another app remained foregrounded.

The stopped queue now distinguishes aligner contention from other retries and
shows “waiting for word timing” until the active retry can acquire the aligner.
Sixteen scheduler tests passed on the host and as a standalone Moto shell
executable, including stale-ticket and replan handling. Experimental Sky APK
SHA-256 `c8eb714f3939e2664b5d7f0a7cf458cf6d8885f3bc4809d4cfef9ab69c663356`
built, passed ZIP and v2 signature checks, and was installed without clearing
data. These tests do not exercise the live worker, UI layout or audible audio.

Retry backoff now waits on the existing worker wake channel, so cancellation
and replanning can interrupt its 200 ms delay. Two host tests cover wake,
cancellation, timeout and disconnect, and sixteen scheduler tests pass. The
experimental Sky APK built, passed ZIP and v2 signature checks, and was
installed without clearing data (SHA-256
`d1e81ebef4e329c87322cdc93ec9dafe261af1753069e00dfc5f352d7e79feb6`).
Actual cancellation latency and audio behavior in the app remain unmeasured.

Timeline count correction: when the reader skips a duplicated chapter heading,
the prepared, aligned, word-timed and retained numerators now exclude that
heading just as their denominator does. Twelve queue-state host tests pass,
including range boundaries and another chapter's data. The experimental Sky
APK built and passed ZIP and v2 signature checks (SHA-256
`8becf723c81d1c13f00150d252e23ee71a494a1d99d54311e1893cb3f5175161`).
The Moto was in use, so the correction has not been validated in the app.

Stopped-preload completion reporting now keeps a worker-owned set of accepted
cache admissions independently of cache eviction and UI polling. After
cancellation, the worker's final set is merged only into the same book,
chapter and history revision. This covers accepted admissions, not failed or
discarded synthesis, and the live worker/UI integration still needs device
testing. Eleven queue tests and fifteen scheduler tests passed; the Android
build, APK signature and archive checks passed. APK SHA-256
`cbdf587f0344a0c22a00925639909875e518e7194a5caf90a0a86aeec6357bb6`
was installed without clearing data while another app was foregrounded.

The chapter's prepared count now accumulates observed completed synthesis,
retained audio and completed playback across session changes and cache
eviction, deduplicated by sentence. Late worker results use the same book,
chapter and reset fence as alignment history. This is chapter-scoped in-memory
history, not a promise that audio remains cached. Eleven queue tests and the Android build,
APK signature and archive checks passed. APK SHA-256
`a6e6ee74ca04d163bb96ed13a05c2edcdf912e7e4b6b19163b6c5848d28bd3cd`
was installed without clearing data. The phone was in another foreground app;
the timeline and live preload/seek transitions remain to be exercised there.

Settings parity update: voice, generation speed, playback speed and sleep
presets use the web's purple selected-state treatment and dark inactive pill
backgrounds. Selected foreground colors preserve 4.5:1 contrast in each
theme, so the dark-theme text intentionally differs from the web's white.
Auto-scroll position now offers direct Top and Center choices, matching the
web, and retains the existing saved preference and reveal behavior. Three
palette tests and four follow-geometry tests pass; the default Android build,
APK archive and signature checks pass. APK SHA-256
`05a66eab3b2be65e7ce88725d1853b3e2f38ed7d4514f3458c75758d3f31c2d9`
was installed without clearing data. The Moto was displaying another app, so
the updated controls have not been opened or visually compared on-device.

Voice parity gap: the current web reader exposes Inflect Sky v3, while Android
currently exposes Auto, Leokani and Phonon; these are different engines and do
not reproduce the web voice. The web Sky v3 assets are present locally under
`public/models/inflect/sky-v3`: its worker uses separate duration and decoder
ONNX graphs, eSpeak IPA with its symbol inventory, seeded noise, chunk boundary
pauses and fades. The web's initial word boundaries are estimated, with ASR
refinement separately available. A Rust port needs an equivalent frontend and
graph inputs, deterministic PCM comparison against web fixtures, a real
Android throughput and memory measurement, and acoustic word-boundary and
sentence-transition validation before voice parity can be claimed.
Latest experimental Sky update: playback and stopped-chapter preparation now
share the bounded sentence cache, keyed by generation speed and alignment
model identity. Sky also uses the bounded preloader-to-playback alignment
handoff. The preloader skips sentences it cannot safely align or fit within
its 20-second budget; live playback can fall back to sentence highlighting.
One cache-policy test passed on host and as a standalone Moto executable;
eleven generic cache and three handoff tests passed on host. The Sky-enabled
Android build and APK signature and archive checks passed. APK SHA-256
`9f18383582873a19e5ae8e01d4fae08e6952a470181cb38637d09afd0e34ce26`
was installed without clearing data. The Moto was displaying another app;
actual Sky preload, cache hits, cancellation, playback, visual and audible
behavior remain untested. Older entries below describe earlier snapshots.
Follow-up: an audio-disabled emulator run with the actual Sky and CTC models
prepared and retained four synthetic sentences, displayed a word highlight,
and reached playback completion. A separate missing-CTC attempt advanced with
an explicit warning. One app relaunch crashed in the emulator's Vulkan debug
path; a later relaunch succeeded, and the emulator itself crashed during a
six-attempt follow-up. See `benchmarks/results/emulator-sky-live/README.md`.
These observations do not establish acoustic timing, audible quality, cache
hits, real-phone performance or the cause of the emulator failures.
Update: the `experimental-sky` Android build now exposes a Sky selection,
bundled-model installation and a separate word-timing model download. It sends
Sky PCM through the normal sentence queue, and uses the existing CTC aligner
only when a conservative candidate transcript is available; unsupported text,
missing alignment and audio beyond the 20-second alignment limit fall back to
sentence highlighting. Sky has no stopped-chapter preload or sentence cache.
Whole-sentence buffering has a two-million-sample limit, and inference cannot
be interrupted while a graph call is running. APK SHA-256
`41287046ec940088c60b9dca351c46c013126d67c317904cfa362c22a9040746`
built, passed archive and signature checks and was installed on the Moto without
clearing data. The phone was in another app; Sky installation, actual playback,
queue behavior, highlighting, speed changes, memory, latency and audible
sentence boundaries have not been exercised on-device. The default build does
not expose Sky. Earlier statements below describe earlier snapshots.
An Android installer now stages and verifies the exact web Sky graphs,
configuration, frontend and license files, then atomically replaces the model
directory. The build reads the existing web assets directly, without a second
source-tree copy; the debug APK is 84,176,243 bytes. Host tests exercised the
real 37 MiB model, checksum failure, cancellation, path rejection and
replacement, and all seven packaged assets matched the source hashes. This
installer is not exposed in the app and has not been run on-device; Sky is
still not connected to playback or alignment. The larger APK was not installed
while that work is incomplete.
The shared Sky backend now has a bounded streaming text path with web chunk
seeds and punctuation pauses, cancellation checks around inference and no
invented word timings. Fourteen probe tests passed. Streaming output for the
two fixed host texts matched the previously web-compared native PCM fixtures
byte-for-byte, as did fixed 0.9× and 1.5× fixtures. The default Android native
build passed; the host ORT still emits duplicate-schema warnings. This is not
an Android playback, alignment, acoustic or performance validation.
An isolated host Sky-to-CTC probe now produced four ordered source intervals
for “The bright lighthouse shines.” using the existing aligner. A conservative
candidate-transcript check compares whole and per-word eSpeak pronunciation and
rejects numbers, common abbreviations and mismatches. In real frontend checks,
two simple phrases and one contraction were accepted; a different ordinary
phrase was rejected because contextual pronunciation differed. Matching
phonemes does not prove literal spelling or timing accuracy; this prototype is
not yet used by the app and requires broader linguistic and acoustic validation.
Sixteen probe unit tests pass. Host ORT continues to emit duplicate-schema
warnings during the isolated inference.
One fixed pre-phonemized host graph smoke check is recorded in
`benchmarks/results/sky-v3-graph-smoke-2026-11-11/README.md`; it validates only
the local ONNX graph interface and finite output, not the frontend or voice.
An isolated Rust Android graph probe now matches one seeded web-runtime PCM
fixture closely on the Moto; see `benchmarks/results/moto-sky-v3-probe-2026-11-11/README.md`.
It is not wired into the reader and does not cover text, highlighting or
sentence continuity.
The isolated probe now also performs eSpeak IPA and web-style normalization
and punctuation handling. Three fixed-text comparisons are documented in
`benchmarks/results/moto-sky-v3-text-2026-11-11/README.md`. The probe remains
single-threaded and disconnected from the reader, and the numeric fixture is a
single-graph comparison rather than the web worker's split-and-pause behavior.
The probe now also supports the web's multi-chunk seeds and pauses; two fixed
host PCM comparisons and eight splitter comparisons are recorded in
`benchmarks/results/sky-v3-chunks-host-2026-11-11/README.md`. They do not
validate Android playback, highlighting, cancellation or audible transitions.
The text normalization and splitting code has now moved into the shared Rust
speech crate. `Espeak::phonemize_sky` uses the existing process-wide eSpeak
lock; a standalone app-UID Moto check matched three fixed web phoneme fixtures
(`benchmarks/results/moto-sky-shared-frontend-2026-11-11/README.md`). Sky model
inference and playback are not yet connected to this shared path.
The Sky duration/decoder graph code has also moved into the shared speech
crate, with explicit token, shape and finite-PCM validation. A fixed host
fixture at 0.9× and 1.5× closely matched the web runtime; see
`benchmarks/results/sky-v3-speed-host-2026-11-11/README.md`. The shared model
is still not connected to the Android reader, model installer, cache, word
alignment or cancellation path.
The final shared frontend and Sky graph code passed the default Android native
build. The current Moto foreground belonged to another app, so this build was
not installed or exercised there. Seven shared frontend/model-helper tests
passed on the host; the app integration and acoustic checks remain outstanding.
Android now provides direct Auto, Leokani and Phonon selection instead of
cycling through engines. Selecting the current engine leaves its preparation
intact; a preference-save error is shown before changing engines. APK SHA-256
`357d073336a420f07c7c32058ac6c2f5b6ed67f6417116f9bbaef678d286625a`
built, passed signature and archive checks and was installed without clearing
data. The Moto was locked, so the new controls, preference failures, active
and paused playback transitions, and layout have not been validated.

Book progress in the Android timeline now rounds to one decimal place, matching
the web timeline's displayed precision. Host tests cover rounding and bounds;
the APK built and installed on the locked Moto without clearing data (SHA-256
`b3b30cca3e0d390976c012daea5fd74b58b5bfbe9206444d8ef734eae146a7ea`),
but its visual presentation still needs comparison on the device. The web mobile
statistics panel and Android's expandable details remain different layouts,
and their TTS/STT and retained-audio counts have different underlying scopes.
The details panel now reports distinct chapter sentences prepared or aligned
in the current session or currently retained, deduplicating overlapping work.
This improves visibility of preloaded audio after playback begins; cache eviction,
the reset of session counts on a new playback session, and a brief refresh at
the preload-to-playback handoff mean it is not the web's chapter-wide history.
Eight host queue tests pass, including union and chapter-boundary cases. APK
SHA-256 `3721f5a48a3f78cf7fdac474e5dd9dc803e1a69a2a3518c4b49f3f8893373ddf`
built, passed archive and signature checks, and was installed without clearing
data; the locked Moto prevented interaction and visual validation.
The coverage count additionally includes completed playback, deduplicated with
session and retained audio, closer to the web's ready/playing/played count.
The played tracker is bounded and does not establish chapter-wide history;
alignment history is still separate. Eight host queue tests pass. APK SHA-256
`3db4cb8bedb494fb0b3a7736e8cf0eb649aa89cd2a5da7509ea7c76bba23ca25` built,
passed archive and signature checks and was installed without clearing data.
The Moto remained locked, so the changed count has not been exercised there.
The model installer now exposes one atomic text/percentage snapshot and shows
a per-file progress bar when the server supplies a content length. Unknown
lengths and non-download stages remain text-only; the bar never represents
overall model progress. Host Java and Rust snapshot tests pass, and the APK
`e1fc807b7ae15aabcb705038fcddd540bbf3ec86a190c1eead46baa8a614f586`
built, passed signature and archive checks, and was installed without clearing
data. An actual model download, the JNI path, cancel/retry and on-device layout
remain unvalidated because the Moto was locked.
The settings panel now exposes a persisted precise-word-timing switch, enabled
by default. Turning it off prevents normal Phonon playback from loading its
aligner; Phonon then has sentence-only highlighting and does not prepare the
chapter while stopped. Leokani keeps its model-provided word timings. Changes
invalidate the sentence cache and restart an active selection; experimental
Phonon alignment pipelines reject the off setting. The default Android build,
archive and signature checks passed, as did existing timing-validation and
queue tests; those tests do not exercise this switch. APK SHA-256
`e0131a344f7edcde3bbc0deb0079156ca807b5f446a655819d626956cf5a0996`
was installed without clearing data. The Moto was locked: preference
persistence, both voices, toggling while playing or paused, and audio and
highlight behavior remain unvalidated on-device.
Update: sentence-only Phonon can now prepare and retain audio while stopped.
Its cache key explicitly differs from an aligned entry, and an unknown active
alignment mode cannot match either; empty timings are accepted only for the
explicitly unaligned key. The earlier description of disabled stopped-reader
preparation is historical. Fourteen host cache and timing tests pass; APK
`084e66893f42b68b20113c4af3cb54ce8cc3f595f9c1e0c23160d35e17fd7b90`
built, passed archive and signature checks, and was installed without clearing
data. The locked Moto prevented a real synthesis/cache-hit, timing-toggle,
seek or audio validation; no continuity or performance claim is established.
The same 14 cache and timing unit tests subsequently passed as standalone
Android executables on the locked Moto; see
`benchmarks/results/moto-2026-11-11-cache-mode/README.md` for scope.
An in-memory, chapter-scoped alignment history now accumulates observed
forced-alignment completions from the live session and retained preload
inventory, surviving seeks and eviction. It clears on book, chapter, voice or
generation-speed changes. The count is sampled, so an alignment completed
between the last poll and cancellation can be missed; it does not guarantee
audio remains cached or establish timing accuracy. Nine host queue tests pass,
including reset and eviction cases. APK SHA-256
`d20ff8ed90f143575c0c4d325a585aaac866b0443589102d26d5847a46011e75`
built, passed archive and signature checks and was installed without clearing
data. Moto UI, lifecycle and actual playback validation remain outstanding.
The queue snapshot returned when a playback session ends can now merge into
alignment history after a seek, fenced by book allocation, chapter and history
revision. This catches some work missed between UI polls; cancellation can
return before the audio worker fully exits, so it is not a guaranteed final
snapshot. Ten queue-state tests passed on host and as a standalone Moto shell
executable. APK `1d4b0cd52e7a198b474780db850a13ad122faaea0b35c5fe86e10f4050b965d5`
built, passed archive and signature checks and was installed without clearing
data; app-level seeks and cancellation remain untested on the locked device.
The audio service now also publishes a queue snapshot after `play_inner` and
its scoped workers exit, through a nonblocking channel independent of the
cancellation-responsive caller. The UI merges it only when the original book,
chapter and history revision still match. A disconnected or failed worker
does not produce a snapshot. Twelve standalone Android tests on the Moto
passed, including cross-thread late completion, reset fencing and a dropped
receiver; these do not exercise the service or UI. APK SHA-256
`7695158ddf529b6750eae99a73eb7e49553cb0d85cd03191e30a8ec7a1f13579`
built, passed archive and signature checks and was installed without clearing
data. App-level cancellation and seek races still need device validation.
The settings panel now offers direct web-style playback and Leokani generation
speed presets; the footer retains its existing cycle, including 0.5×. Selecting
the current generation rate leaves the cache untouched. Voice and generation
rate changes clear the ephemeral played-state indicators along with the prior
preparation state, as the web reader does. Existing generation-speed and sleep
policy host tests pass; they do not exercise the new buttons. APK SHA-256
`9c3d0187f7c5ac993e371c013034d9c9cb7de7783745343da1ed869c1ec82e68`
built, passed signature and archive checks, and was installed without clearing
data. The locked Moto prevented layout, selection, persistence, playback and
accessibility checks for these controls.
The settings volume control now includes a five-percent slider alongside mute
and step buttons. A coalescing request state keeps the latest drag value while
the previous AudioTrack update is in flight. Three mapping and coalescing host
tests also passed as standalone Moto shell tests; they do not exercise GPUI
touch handling, JNI, AudioTrack or audible volume. APK SHA-256
`f90eabc59d3a8f92ff1598a698ef5c252f0a84b03c22581f9356fa58e0d5de9e`
built, passed signature and archive checks and was installed without clearing
data. The locked device prevented visual, drag, cancellation, persistence and
audio validation.
The whole sentence/details row now toggles the Android details panel, and the
panel lists chapter and book time remaining plus played and book percentages.
The guarded Android build and APK signature and archive checks passed, and
APK SHA-256 `9b4a3e4b130b41e246490d00f8572bf81a26ec859b202b4b51181ca97640cf98`
was installed without clearing data. The Moto was locked; this has not been
visually or interactively validated, including scrolling and accessibility.

Reading-text parity gap (2026-11-11): the web `SentenceSpan` applies each
sentence's audio state to its text, and `src/app/globals.css` paints queued
and ready sentences orange, animates preparation, grays played sentences,
underlines the active sentence, and uses an emerald word mark for ASR-derived
timestamps. Android now uses the same coalesced states as the timeline to paint
queued, waiting, preparing and retained/word-timed sentences with static web
colors in its reading rows. Host tests cover formatting overlap and foreground
contrast; the installed UI187 build still requires an on-device visual check.
The selected sentence is now underlined while a playback session is active;
authored underlines retain their original appearance where the two overlap.
This GPUI underline is not the web box-shadow and needs visual, wrapping and
performance checks on the Moto. Played-sentence dimming now follows completed
audio boundaries and the sampled output position, rather than the trackbar's
position-based passed state. This and the previous sentence styling still need
Moto validation, including seek, replay, cancellation, failure and streamed
sentences. Word timing now carries model-versus-alignment provenance through
playback and the sentence cache, and uses a contrast-checked emerald mark for
alignment. This describes the method, not verified accuracy; on-device and
cache-hit validation remain outstanding. A visible preparing sentence now has
a web-style 1.8-second pulse capped at 15 fps when Android animations are
enabled; stopped preparation also samples that setting. Color contrast has host
coverage, but motion settings, rendering, lifecycle and frame cost need Moto
validation. The sentence tints use
existing row-local ranges and preserve formatting and active-word priority.
Verify state changes, seeks and cancellation on the Moto
against the web behavior, with contrast and frame performance checks. The
existing timeline and source-offset tests do not establish this visual parity.

Latest queue update: bounded disk-backed lookahead and the sentence cache are enabled in the default build. The Moto UI153 checks and limitations are in `benchmarks/results/moto-ui153-spool/README.md`; earlier entries below describe the status at the time they were written. Independent preloading while stopped is now enabled by default in UI172, and the bounded queue does not guarantee complete preparation of arbitrary chapters. Some alternate audio experiments require `--no-default-features` to avoid conflicting transports.

UI192 shows retained-audio inventory in expanded timeline details while stopped
preparation is active as well as during playback. Session totals now distinguish
forced-alignment timings from model timings, and include successfully synthesized
long streamed sentences without treating partial chunks as complete. Host queue
tests and the default build pass; the Moto has not yet exercised these changes.
Retained inventory can overlap session totals and is not a cache-hit guarantee.
Retained inventory now classifies actual cached word-timing provenance, shows
an aligned-retained count and paints aligned-retained track segments with the
word-timed color. Host tests cover classification and state priority; stopped
preload, eviction, voice changes and the rendered track still need device checks.
Playback inventory now also filters Phonon entries by the loaded aligner's
file identity; unavailable and mismatched aligners cannot appear as eligible
retained audio. Frontend inputs can still prevent a later cache hit.

The chapter clock now accumulates sampled frame deltas at the observed playback
rate, including while timeline details are closed, instead of rescaling an
entire partially played sentence after a speed change. Host tests cover speed
changes and regressing frame samples. It remains an estimate: the prefix uses
average sentence duration and a rate change between samples is approximate.
Device playback, speed changes and panel reopening still need validation.

The played-sentence tracker can now recognize a completed current sentence
before the next sentence is ready, after synthesis is complete, all handoff
chunks are accounted for, the declared end is submitted and the sampled output
position reaches it. Failed or discarded chunks fence this early completion.
Host tests cover the state contract; device and failure-injection checks remain.

The library now has a Continue Reading card selected from the most recent saved
position, with separate resume-playback and open-without-playing actions. It
uses the existing asynchronous book load, saved-position recovery and loading
epoch fence. Native recency is based on the saved progress timestamp. A small
optional index preview now supplies chapter title and percentage after a new
progress save, and the card shows relative time; older entries fall back to
their saved sentence until updated. The most recent book can also show a
bounded cached cover after it has been opened and returned to the library;
other library covers and first-open backfill remain incomplete. The actions,
preview, layout and persistence still need device and accessibility checks.

Phonon continuity investigation: a default-path Moto trace observed the output head at the previous sentence boundary and rising underrun counts. A separately selectable bounded startup prebuffer with the default spool/cache reported zero pre-drain underruns in two synthetic trials but added roughly 2.3 seconds before first output submission relative to one traced baseline. It remains diagnostic-only, with listening, startup, cancellation, playback-rate and wider device validation outstanding. See `benchmarks/results/moto-ui154-phonon-boundaries/README.md`.

Shorter diagnostic deadlines were also tested on the Moto: three 1.5-second runs reported one underrun each, and three 2-second runs reported zero, one and one. Three normal-build runs reported two each. The runs are sequential and uncontrolled and do not measure audible quality; neither deadline is enabled by default. See `benchmarks/results/moto-ui155-short-buffer/README.md` and `benchmarks/results/moto-ui156-medium-buffer/README.md`.

Voice selection now responds while playing or paused: active playback restarts the current sentence using the chosen voice, and a paused selection stays stopped until Play. The Moto UI157 synthetic smoke tested Leokani-to-Phonon while playing and Phonon-to-Auto while paused; broader voice, lifecycle and error-path checks remain. See `benchmarks/results/moto-ui157-live-voice/README.md`.

Timed sleep now uses the rate-aware active clock in the default build, removing the 1× restriction. UI158 on the Moto exercised a five-second diagnostic preset at 1.25×, pause/resume, seek handoff and a live speed change; the installed default build also armed and cancelled its real 15-minute preset at 1.25×. Full-duration, background, service failure and broader lifecycle checks remain. See `benchmarks/results/moto-ui158-active-sleep/README.md`; older frame-timer descriptions below are historical.

UI160 adds direct 5, 10, 15, 30, 45 and 60-minute and chapter-end choices, plus Off, matching the web preset list. Moto selection checks and host duration tests are in `benchmarks/results/moto-ui160-sleep-presets/README.md`. UI161 adds arming before playback, with short-duration Moto tests and job/chapter/cancellation host tests in `benchmarks/results/moto-ui161-stopped-timer/README.md`. UI162 adds a remaining-time display, refreshed while settings are open, with short-duration Moto playback, pause and expiry checks in `benchmarks/results/moto-ui162-sleep-countdown/README.md`. Wider lifecycle and full-duration checks are still missing.

UI176 renders coalesced sentence-level track runs instead of the old 40-bin grouping, and favors earlier same-chapter cached audio after backward navigation. Moto drag, endpoint and cache-hit checks are in `benchmarks/results/moto-ui176-timeline-runs/README.md`. Historical 40-bin descriptions below predate this update.

UI175 adds a default-enabled, bounded handoff when the selected Phonon sentence is already aligning. One unpaired Moto trial reused the result and reached first submission in about 0.41 s; cancellation and navigation smoke tests passed. See `benchmarks/results/moto-ui175-handoff/README.md` for scope and remaining races.

UI174 measured Play during Phonon preload synthesis and alignment on the Moto. Two synthetic trials showed 240–255 ms shared-lock waits and about 2.47 s from request to first output submission, with first-sentence cache misses. These are unpaired observations, not audible-latency or general performance claims; see `benchmarks/results/moto-ui174-preload-contention/README.md`.

UI173 pauses stopped-reader preparation while the reader activity is not visible and reconciles the plan after Android trims its cache. Moto foreground, background playback and trim observations are in `benchmarks/results/moto-ui173-preload-lifecycle/README.md`.

UI172 enables bounded stopped chapter preparation in the default Android build. Both an instrumented and a non-instrumented Moto smoke test used a short synthetic EPUB; cache reuse was instrumented only in the former. See `benchmarks/results/moto-ui172-default-preload/README.md` for results and remaining startup, lifecycle and audio limitations.

UI171 replans experimental preload from a forward selection and frees earlier same-book/voice/chapter entries for the new position. A long synthetic Moto test observed cache hits at the new position; see `benchmarks/results/moto-ui171-preload-forward/README.md`.

UI170 prevents stopped background preparation from evicting earlier retained audio, pauses at cache capacity, and shows the remaining queue. A long synthetic Moto fixture retained and reused its first 12 spoken sentences; limits and tests are in `benchmarks/results/moto-ui170-cache-capacity/README.md`.

UI169 distinguishes failed preload attempts from skipped headings and shows an explicit not-prepared count. Scheduler tests and a synthetic unsupported-text Moto check are in `benchmarks/results/moto-ui169-preload-outcomes/README.md`.

UI168 extends opt-in chapter preparation to Phonon with the same transcript, alignment and cache identities as playback. A short Moto fixture retained and reused three aligned sentences; see `benchmarks/results/moto-ui168-phonon-preload/README.md` for bounds and limitations.

UI167 gates experimental preload inference until the reader accepts the matching background startup; rejected workers release their installation reservation. Host tests and a limited Moto smoke test are in `benchmarks/results/moto-ui167-preload-handoff/README.md`.

UI166 moves experimental preload startup path and model-selection reads to a background executor and fences pending requests against playback and reader changes. A limited Moto check is recorded in `benchmarks/results/moto-ui166-background-preload/README.md`; the worker remains opt-in.

UI165 extends the opt-in stopped chapter preloader to Auto when the shared selection policy resolves to Leokani. A short Moto fixture prepared and reused three sentences; see `benchmarks/results/moto-ui165-auto-preload/README.md`. It remains experimental and does not support Phonon or guarantee chapter-wide retention.

UI164 adds a presented-audio component to the chapter clock while retaining estimated earlier-sentence time, with playback, pause and seek observations in `benchmarks/results/moto-ui164-chapter-clock/README.md`. The estimate and mid-sentence rate changes remain approximate.

UI163 makes timeline Details available while stopped and adds an estimated chapter position / duration, with Moto checks in `benchmarks/results/moto-ui163-timeline-details/README.md`. The time remains a sentence-based estimate rather than the web reader’s live audio clock.

The timeline details now retain distinct prepared and word-timed chapter totals for the current playback session, including after playback finishes. Counts exclude a duplicate heading that the narration cursor skips and distinguish session preparation from currently queued or cached audio. The Moto UI159 synthetic checks are in `benchmarks/results/moto-ui159-prepared-counts/README.md`. The totals reset on a new session and are not the web app's persistent chapter cache or ASR-specific counts.

| Old reader behavior | Rust Android status / evidence | Remaining work |
| --- | --- | --- |
| Chapter sentence timeline and seek | Chapter count, percentage and position-based tap seeking added in `lib.rs`; source now also has a touch-drag preview, release-to-seek and a position marker. Seeking reuses existing sentence navigation. | Left/right taps verified on a four-sentence Moto fixture (`benchmarks/results/moto-ui106`) before the drag change; the new gesture needs device testing for taps, drags, cancellation, track boundaries, chapter changes and seeking while playing. Accessible controls remain to be verified. |
| Timeline states: queued, synthesizing, ready, aligned, played | The normal sentence producer reports the remaining current-chapter cursor as waiting, speech preparation, Phonon word-timing preparation, and sentences waiting at the output handoff; submitted-ahead output is tracked separately. | The new states have host tests and Android metadata checks but need an APK and real-playback validation, including cancellation and seek. Cover experimental pipelines, completed synthesis/cache and alignment states. Waiting is an ungenerated plan, not the old independently running full-chapter preload cache; handoff and submitted-ahead do not guarantee fully buffered audio. |
| Played/TTS/STT counts, chapter/book percentage, estimated time and pace | Chapter and book percentage use sentence counts; source displays chapter and book time remaining from recent complete generated sentence durations or a labeled five-second default, adjusted for playback speed. Queue details show estimated sentences per minute once a duration is observed. | Two positions were verified on the Moto (`benchmarks/results/moto-ui110`), but the new completion, chapter estimate and pace display need a new build and device checks. Add TTS/STT counts and remaining old timing details, including unknown states and reset/seek behavior. The pace estimate is based on audio duration, not wall-clock listening time. |
| Model loading progress | Android source now polls the installer's current-file byte progress and shows a per-file percentage when available, with separate model-preparation and finalization messages. | Build and validate real downloads, cancellation, failure, retries and accessibility on device; model initialization remains indeterminate, and this is not an overall download percentage or progress bar. |
| Play/pause, chapter navigation | Controls exist. | Verify boundary, lifecycle and accessibility behavior against the old app. |
| Skip approximately 15 seconds and playback speed | Android source now has the web reader's four-sentence skip within the chapter, explicitly labeled approximate; six playback-speed presets reach Android AudioTrack. | The skip has host boundary tests but still needs a device build and interaction checks. It is not timestamp-based seeking. Validate speed and word timing across devices and routes, and expose speed through Media3. |
| Settings: voice, follow, background, precise word timing, volume, TTS speed, playback speed, timer, chapter list | Voice, follow and timer controls and a chapter list exist; Android service and alignment exist. Source includes app-only volume, saved follow and separate Leokani generation-speed controls. | Verify follow persistence, manual-scroll/resume behavior and volume during playback, pause, startup, route changes and restart. Verify Leokani generation-rate output and word timing on device; Phonon's wrapper does not expose a generation-speed setting. Audit the other settings and chapter navigation. |
| Search, library, themes and text size | Controls exist in Android reader. | Compare behavior, edge cases and remaining old app screens. |

Follow position: the original reader offers saved top and center positions.
Android source now saves the same choice (center by default) and places the
measured sentence-start line at that position once as playback advances. Word
following still reveals a word if it leaves the viewport. Host tests cover
position arithmetic and invalid geometry; device checks are needed for long
sentences, large text, first and last rows, manual scroll, pause/resume,
navigation, rotation and preference persistence. The Android implementation
positions the start line rather than measuring the full sentence's center.
Follow-up: Center now uses the measured first and last character positions to
center a sentence that fits the viewport, with a line-height fallback when the
end cannot be measured. Oversized sentences remain anchored at their start.
Eight host reveal and geometry tests pass, including UTF-8 end offsets. The
experimental Sky APK built and passed ZIP and v2 signature checks (SHA-256
`826667a1d282d90065ad11ebc8d7b686a22ae4dd8d9065a160c22d10e0408517`).
It has not been installed or tested on the Moto; wrapped text, viewport
boundaries, manual scrolling, and accessibility still need device validation.
Update: APK `826667a1d282d90065ad11ebc8d7b686a22ae4dd8d9065a160c22d10e0408517`
was subsequently installed on the Moto without clearing data, and its installed
APK hash matched. Twelve queue-state, four sentence-reveal and four follow
geometry tests passed as standalone Android shell executables; their temporary
files were removed. These do not launch the app, test GPUI layout or play audio.
Another app remained in the foreground throughout.
UI136 includes the new control and follow behavior in an isolated source
snapshot; the subsequent worktree cleanup only removes an unused helper and
updates comments. Its normal benchmark-feature APK built under the existing
free-space guard, passed ZIP, signature and 16 KiB ELF-alignment checks, and
was installed with `adb install -r` without clearing data. APK SHA-256:
`976616b9db39a4d50da07b4cdca0bb0ff47481c3b758c12679d27bc66b8d84ea`.
The Moto remained locked, so this build has not been launched or validated.

The track renders at most 40 visual segments but maps a position against the measured track width to a sentence across the full chapter. Its latest source claims GPUI touch-drag events only within the track, previews the target, and seeks on release; cancellation does not seek. A marker indicates the selected or previewed position. Normal Android metadata and host position-mapping checks pass. Two endpoint taps were verified on a four-sentence Moto fixture before this change; the new gesture and marker have been built and installed but not tested on device. A meaningful 9/10 rating requires visual and interaction testing on device after functionality parity, including large fonts, narrow screens, playback, and accessibility; it cannot be inferred from source or compilation alone.

Timeline key: the expanded live details now label the track colors for passed,
current, word-timed, queued/submitted, preparing and waiting states, with a
retained entry when that feature is enabled. The details area has a height
limit and scrolls, and explains that long chapters combine sentence states
into visual segments. UI137 built and passed archive, signature and 16 KiB ELF
alignment checks; APK SHA-256
`c9ecb217318dedc520f9a75fea3a78d3165d587cc633320c89a55d5e96a3888d`
was installed on the Moto with `adb install -r` without clearing data. The
phone was locked, so scrolling, layout, TalkBack and playback remain untested.
The key describes live queue states; it does not add chapter-wide preload.

Handoff accounting correction: the producer registers a sentence before a
potentially blocking send so that the consumer cannot remove it before it is
registered. The displayed handoff counts therefore include an item entering
the handoff as well as items already waiting in it. The UI now labels these
counts and colors as handoff, rather than claiming every item is queued. The
separate submitted-ahead count remains an AudioTrack submission snapshot, and
the categories can overlap. This is still not a chapter preload inventory.
The queue-state host tests pass. UI138 includes the correction and passed the
guarded Android build, APK archive, signature and native ELF alignment checks.
APK SHA-256 `9be2a65b5c30638f8da75144e779b22988c45ed8a4d8c786fa5ecf61b047b3c2`
was installed with app data preserved; visual and playback checks remain pending.

Independent chapter preload work: `chapter_preload.rs` now contains a
standalone scheduler for one chapter, with a sequential pass, one in-flight
ticket, urgent sentence priority, explicit cache-admission and eviction
reporting, and epoch/attempt fencing for stale results. Its four host tests
pass. It is not wired into the app, synthesis, or cache and does not preload
audio yet. The playback worker currently holds the voice mutex for the whole
session; safe integration needs sentence-boundary ownership, playback priority,
book/model/settings identity, actual cache admission and eviction callbacks,
and device tests before any user-visible preload claim.

The whole-sentence Leokani generation and provenance mapping code is now a
shared speech-library function, and normal playback calls that function; long
sentences still use the existing streaming path. A host test covers complete,
missing and malformed mappings. A standalone executable linked to the UI139
Android speech rlib ran five fixed phrases against the installed Moto models:
sample counts and mapped-word counts matched the earlier structural checks,
with complete provenance. It did not play audio, launch the app, compare PCM
sample values or establish acoustic accuracy. The temporary app-cache test
executable (SHA-256 `09d7f3464ec73492f2f42935932e09434e1810f5de34d8336770f6045d32a6a9`)
was removed. UI139 passed the guarded Android build, archive, signature and
16 KiB ELF checks and was installed without clearing data; its APK SHA-256 is
`b18591bdb8a064367561b0ce629ed4f20ee4e7d8f5fd16032fd7def5d7d6a85a`.
It has not been tested interactively or audibly. This extraction does not
connect the independent scheduler to synthesis or implement chapter preload.

Experimental worker progress: `reader-chapter-preload` now compiles a
chapter-owned Leokani worker that uses the same voice loader, sentence mapper
and bounded sentence cache as playback. It checks voice-file identity, avoids
blocking on the voice lock, rejects long or incompletely mapped sentences,
and serializes cancellation with cache insertion. The worker is not enabled
by default, handles neither Phonon nor streamed
long sentences, and may delay playback by one inference if cancelled while it
holds the voice lock. Its inventory method now reads the actual cache, and a
priority request checks eviction before retrying; the worker sleeps after its
sequential pass and wakes for later priority requests. Cache cancellation and
concurrent admission have two host tests, and cache inventory has six. The
UI141 `benchmark-chapter-preload` Android native build linked with its source
snapshot verified after an interrupted cache copy. Packaging UI140 stopped at
the workspace free-space guard. Later device observations are recorded below;
playback priority, cancellation races, lifecycle, memory, audio and highlighting
still need broader testing.

Opt-in reader wiring: for the explicitly selected Leokani voice, the reader
now starts the worker for the selected book/chapter while stopped, updates
priority for a selected sentence, and cancels it before playback, book or
voice changes, and generation-speed changes. The feature is off by default.
Starting model installation reserves an exclusive barrier, cancels the active
worker, and waits on a background executor for all previously cancelled
preload threads to exit before replacing model files. The barrier blocks new
preload threads until installation finishes. Host tests cover multiple old
workers, registration exclusion and thread unwinding; Android runtime behavior
has not been tested.
While stopped, its timeline polls actual retained cache entries and the
scheduler's waiting/preparing state in the background, shows those counts and
marks retained segments. These are separate live snapshots, not mutually
exclusive chapter totals. Session identity fences reject stale polls, and an
exited worker clears its displayed count. Seven scheduler tests cover counts,
priority retries and stale work. UI143's `benchmark-chapter-preload` and
normal `benchmark` native builds both linked with the latest timeline and
installation barrier after a guarded resume. The experimental UI143 APK
passed ZIP, signature and 16 KiB ELF-alignment checks (SHA-256
`02406cb33626b6967d782844eba7ce1e9b2fa3d95f4c29ffd238eed9ed32490c`); it was
installed temporarily and tested with a synthetic fixture as described below.
Auto and Phonon, long sentences, startup contention, background lifecycle and
audible playback remain unresolved.

Moto checks on 2026-11-11: normal UI144 completed a synthetic Leokani run,
showed its completion marker at the end of the track, and changed selection
from sentence 1 to sentence 4 with an in-track drag while stopped. The earlier
UI143 preload prototype left missing sentences unscheduled after a backward
selection. UI145 replans from that selection using live cache inventory; on a
fresh synthetic cache it progressed from one retained, one waiting and one
preparing to three retained and zero waiting, then produced cache hits for
all three spoken sentences. See `benchmarks/results/moto-ui144-validation`
and `benchmarks/results/moto-ui145-preload` for evidence and limitations.
UI145 remains experimental. UI144 was restored after testing, without
clearing app data; the test generation speed and dark theme were restored.
In UI145, starting preload while settings were open shifted the panel and made
repeated taps land on another setting. UI146 hides the experimental preload
status while settings are open. A synthetic Moto check showed stable control
positions through generation-speed changes; see
`benchmarks/results/moto-ui146-settings`. UI146 remains experimental and the
normal UI144 build was restored afterward.

Web appearance alignment: UI150 replaces the prior gold-toned Android dark
palette with the web reader's near-black, neutral and purple palette and
uses the web's Crimson Pro and DM Sans fonts. Secondary text and some track
colors are adjusted for contrast; light and sepia palettes also follow web
colors. The default text size is 20, while explicitly saved sizes remain in
effect. The reader header now centers the chapter title and provides library
and search actions. On the Moto, a synthetic playback completed and the
Search, Settings, Chapters and Books controls were exercised; selecting a
search result navigated to sentence 3. See
`benchmarks/results/moto-ui150-web-header`. The web player and settings
still have different layouts and behaviors, and this is not full parity or
an acoustic accuracy assessment.

Device finding: the queue-enabled Moto debug build displayed a 16 KB page-size compatibility warning; see `benchmarks/results/moto-ui108/README.md`. UI131 contained 4 KiB-aligned Rust and eSpeak ELF segments, while both ONNX Runtime libraries were 16 KiB aligned; all four libraries were compressed in the APK. The Android cdylib build and eSpeak build scripts now request 16 KiB alignment. A fresh eSpeak build from the pinned source produced 16 KiB load segments and voice data identical to the existing stage. UI133 used that rebuilt library in an isolated snapshot, without replacing the existing staged artifacts; all four packaged arm64 ELF libraries passed `check-android-page-size.py`, the archive passed ZIP integrity and APK v2 signature checks, and the ONNX and eSpeak data assets matched UI131. APK SHA-256 `0f00991d4f5dff05d231bb7a6f4bda81ccdfa001f7e09d7ef3cf6c360894c6e0` was installed with `adb install -r` and no data clearing. The Moto reports 4096-byte pages and was locked, so app startup, warning disappearance, integrated phonemization and playback have not been checked. A real 16 KiB device or emulator and dependency/runtime audit remain necessary. The APK and build output in `/dev/shm/narrator-ui133` are temporary.

On that locked Moto, the extracted installed eSpeak and Rust library hashes matched UI133's APK. A standalone ARM64 executable built from `benchmarks/android-espeak-dlopen.c` (SHA-256 `d64ba4c8d4a4cfb8e9d7139c8008c96cf1ba2019de81ba2958ebf7abd7906178`) ran under the app UID with installed eSpeak data. Both the installed aligned eSpeak library and a temporary copy of the earlier UI131 library initialized at 22,050 Hz and produced the same phoneme output for the fixed phrase “Hello world.” The uniquely named test files were removed afterward. This does not launch the app, test its Java/Rust bridge, validate other phrases, audio or 16 KiB-page execution.

Chapter picker: selecting the first of two synthetic chapters after playback was verified on the Moto; see `benchmarks/results/moto-ui109/README.md`.

Sentence tapping: `reader-sentence-tap` is now enabled by default, with its old benchmark feature retained as an alias. Like the web reader, tapping a sentence, seeking on the timeline, or using the 15-second skip starts the selected sentence when stopped or paused; a sleep-timer expiry still prevents restart. The updated touch-enabled build was tested on the Moto with stopped and paused taps, a timeline drag, skip, and a long-paragraph swipe. See `benchmarks/results/moto-ui152-seek/README.md` for evidence and limits. Screen-reader operation, complex-script hit testing, multi-touch and broader gesture races remain unverified.

Library removal: Android now offers per-book confirmation and refreshes after removal; cancellation and deletion of a synthetic EPUB were verified on the Moto (`benchmarks/results/moto-ui113`). Failure, interruption, imported JSON and accessibility cases remain to be validated.

Playback speed: initial 1×/2× and paused/live Moto checks are in `benchmarks/results/moto-ui115`. Timed sleep is temporarily restricted to 1× pending rate-aware timing; this remains a parity gap.

Rate-aware timed sleep: the old app counts elapsed time while playing, not source frames. A host-tested elapsed timer and Android active-clock plumbing now exist, but are not wired together; the installed build retains the 1× timed-sleep restriction. See `android-playback-rate.md`.

Diagnostic active-time sleep integration: initial 5-second Moto expiry, pause, seek and live-rate observations are in `benchmarks/results/moto-ui118-sleep`; normal timed sleep remains restricted to 1× pending startup, lifecycle and full-duration verification.

Approximate skip: `chapter_seek.rs` reproduces the web reader's four-sentence rule and tests empty chapters, stale indexes, and both boundaries. The `android-ui120` native build stopped at the existing 11 GiB free-space floor. A later UI122 snapshot containing the controls was built and installed, but the Moto was locked when validation was attempted, so the new controls have not yet been checked on-device.

Preparation stages: `queue_state.rs` tracks speech and word-timing preparation separately, clears stale producer state at exit, and retains the distinct output-handoff count. Streaming Leokani can continue preparing the same sentence after a chunk enters the queue. This does not implement the old full-chapter cache or assert that a complete sentence is buffered; the experimental deferred and pipelined alignment paths do not report a word-timing phase yet. The stage changes are source-only until the next device build.

Output-ahead indicator: `output_ahead.rs` derives distinct sentence keys from the sampled output head and the prefix of PCM successfully submitted to AudioTrack. The active sentence is excluded; partial submission counts, multiple chunks deduplicate, and failed or incomplete writes do not advance the submitted prefix. Handoff and submitted-ahead counts describe separate stages and can overlap for streamed sentences. They are snapshots, not proof of complete buffering, audible output, or the old full-chapter preload cache. Host edge-case tests and Android metadata checks pass; device validation and a fresh build remain outstanding.

Completion progress: after a successful natural finish and output drain, the UI now takes the last nonempty, fully submitted segment from the session timeline, so a final sentence missed between polls can contribute to chapter and book progress. A session identity fence prevents this state carrying into a later selection or book. Cancellation, failure and partial submission do not mark completion. Host edge-case tests and an Android metadata check pass; actual end-of-playback, navigation and restart cases still need device validation. Completion is not persisted as a separate library state across app restarts.

Installer status: the prepared Java installation path exposes immutable current-file snapshots to a 250 ms background UI poll. Unknown content lengths show transferred KiB; percentages are explicitly per file. A UI revision fence rejects old polls and cancellation text is preserved. The installer host suite, new formatting checks, and Android Rust metadata checks pass; an APK and device download test remain outstanding.

Waiting sentences: the standard producer exposes the remaining range of the current chapter's actual speech cursor, including its first item during model loading; it advances the range when synthesis starts a sentence and clears it when the producer exits. This is a count of scheduled, ungenerated sentences, not an independently executing preload worker or a TTS cache. The Leokani primed benchmark is excluded because it groups cursor items. The range logic has host tests and Android metadata checks; device, cancellation, long-chapter and multi-chapter checks remain outstanding.

Experimental sentence reuse: the non-default `reader-sentence-cache` feature retains complete, nonempty Leokani and Phonon PCM with word timings. Keys include weak book identity and installed voice-file identity; Leokani also keys exact phonemes and provenance, and Phonon keys the loaded alignment-model files. Entries with warnings, incomplete mappings or invalid sample/UTF-8 timing ranges are excluded, as are long streamed Leokani sentences. The LRU has an 8 MiB accounted retained-data budget, with an allowance per entry for overhead; transient copies, model memory and platform buffers are outside that budget. Dead-book entries are pruned on cache access, and Android's existing memory-trim callback clears the cache. Host LRU and timing-validation tests, Android metadata checks, and the UI128 full native link pass. Device memory measurement, seek/replay and audible/word-timing validation have not been performed. The feature is not an independent full-chapter preload worker and is disabled by default.

`benchmark-sentence-cache` explicitly enables cache reuse in a diagnostic build and emits bounded `sentence_cache_lookup` hit/miss events containing the job, model, chapter, sentence and optional frame/word counts, without sentence text. It can be combined with `benchmark-prefetch-stage`, and that combined Android metadata check passes. For a future device check, generate sentences, seek within the same loaded book, verify hit events and compare captured PCM/timings, latency, memory and audible transitions. Reopening or reimporting a book changes the weak book identity and is not a cache-hit test. The standard synthesis benchmark assumes fresh `first_pcm` and synthesis events; it must not be used to interpret a cache hit as a fresh synthesis measurement. No such device test has yet run.

Cache lifecycle: memory trim increments the cache generation, so a sentence whose inference began before the trim cannot repopulate it afterward. Host tests exercise that fence and the actual generic key's book allocation, voice, location and input comparisons, as well as eviction and dead-book cleanup. These are not a substitute for Android service, model replacement or audible playback tests.

Cache admission also rejects empty or non-finite PCM before storing it, and rejects timing ranges that go backward or overlap in either source text or sample time. This avoids persisting data that the PCM transport would reject or whose highlight progression is structurally invalid. The checks and combined cache/prefetch Android metadata build pass host validation; structural validity does not establish acoustic word-boundary accuracy.

Remaining-time estimate: the output worker records a sentence's generated duration only after the next sentence begins, combining repeated chunks of the same sentence. A weighted window of up to 50 valid samples estimates future sentences; before samples exist the UI labels the web reader's five-second-per-sentence fallback as rough. Playback speed adjusts the estimate, and the current sentence is counted in full. This is not measured audible time or a completion guarantee. The estimator resets with each playback session, so seeking resets it; tests cover chunking, rates, rounding and invalid durations, and Android metadata checks pass. Device presentation, varied sentence lengths, rates and long-book accuracy remain unverified.

Device build attempt: `android-ui121` snapshots the accumulated source and stages its target and Gradle project under `/tmp/narrator-ui121`. Its offline build was stopped by its workspace 11 GiB free-space guard while compiling dependencies; no APK was packaged or installed. The partial output is retained. A later wording change in the live source shortened the queue summary, so that snapshot does not contain the latest label; take a fresh source snapshot or explicitly account for that difference when resuming validation.

UI122: a fresh normal benchmark-feature snapshot built and linked entirely under `/tmp/narrator-ui122`, with the workspace 11 GiB floor still enforced. Packaging stopped once when the floor was reached and was successfully resumed after space recovered. Asset verification passed and the APK (SHA-256 `91dded95be85d57c1db45e429c76c2f90ec18a454fb8f130e189c87651d15872`) was installed on the Moto without clearing data. This APK does not enable the experimental prefetch or sentence cache. The device was locked, so visual and interactive validation of this build is pending. Its build inputs, logs and APK are temporary files, not durable release artifacts.

Volume: Android source now exposes 0–100% app-only output volume in 10% steps. The AudioTrack update is serialized with playback controls, runs off the UI thread, and is reapplied on start and resume; the default is 100%. A host control-lock test, Android Rust metadata check and Java compile against the Android SDK with a service stub pass. The UI122 APK predates this change. Actual output levels, persistence, Bluetooth and other routes, rapid changes, failure cases and layout still need a new APK and device testing.

UI124 diagnostic: a fresh `/dev/shm/narrator-ui124` snapshot linked with `benchmark-prefetch-stage` and `benchmark-sentence-cache`, including the later volume source changes. Gradle logged `BUILD SUCCESSFUL`; the guarding process stopped when the workspace floor was reached as Gradle was finishing. Subsequent independent checks confirmed the source snapshot and packaged native hash match, APK ZIP integrity, staged assets and APK v2 signature. SHA-256 is `5b0f24e87c081c57bd615b5f8e4c75cda515e8fcfab8dd7f897fa19016e254dc`. It has not been installed or exercised. `/dev/shm` is temporary, so this is not a durable release artifact.

Experimental producer lookahead: `benchmark-prefetch-stage` inserts an ordered multi-sentence stage between synthesis and the PCM transport. It accounts up to 8 MiB of PCM allocation capacity and metadata; the in-progress inference, platform buffers, downstream queue and one oversized sentence are outside that figure. Oversized sentences are forwarded alone and block subsequent inference until forwarded. At the cap the producer waits, so long chapters are not guaranteed to be synthesized in full. Host tests cover queue order, byte-budget backpressure, cancellation, oversized output, and bit-exact delivery through the real PCM transport; invalid PCM stops before later metadata or audio. This is not a persistent full-chapter cache and remains disabled by default pending device memory and underrun measurements, sentence-transition listening, word-timing checks, seeking and lifecycle tests.

The same bounded transport is now independently available to a non-benchmark build as the opt-in `reader-prefetch-stage` feature; `benchmark-prefetch-stage` remains a compatibility alias that enables it alongside benchmark instrumentation. Normal Android metadata checks pass with the regular lookahead and `reader-sentence-cache` enabled together, and separately with the diagnostic combination. The four standalone stage tests pass after this change. The regular opt-in combination has now linked and packaged in UI128, but has not been tested on a device. The feature remains off by default; this does not implement the old chapter-wide preload cache.

Experimental spooled lookahead: the default-off `reader-spooled-prefetch` feature extends the existing output stage with an app-private, immediately unlinked PCM ring file. It schedules synthesized audio in FIFO order while playback consumes earlier sentences; at most 4,096 entries, 8 MiB of accounted metadata and 128 MiB of live PCM are admitted, and the initial disk budget leaves 512 MiB of reported free space. These limits exclude the active inference, up to 8 MiB of individual readback, kernel page cache, the optional sentence cache, downstream queue and platform buffers. Oversized sentences or spool-write failures fall back to the existing bounded memory handoff; a corrupt or unreadable queued sentence stops with an error before its metadata reaches output. On Android, a missing cache path or insufficient initially reported free space falls back to memory. The unlinked file closes when the session's last owner exits; this is a temporary playback queue, not a persistent audio cache. Full chapters longer than the limits will pause synthesis until output frees space, and this does not preload while playback is stopped, unlike the old web reader.

The spool and real PCM-transport host harness now passes 67 tests, including an 80-sentence queue, bit-exact ordered delivery, ring wrap, out-of-order release, invalid audio, simulated write failure with memory fallback, cancellation before reads and cancellation while output is blocked. Readback checks cancellation between bounded filesystem calls and handles allocation failure before metadata is handed to output; an individual filesystem call can still block. The diagnostic emits spool startup status and a bounded summary of accepted disk/memory handoffs, declines, oversized bypasses and read errors; the worker-exit summary is a concurrent snapshot, not a guarantee that all late producer updates are represented.

UI134 and UI135 are separate `benchmark-spooled-prefetch,benchmark-sentence-cache` snapshots. UI135 contains the cancellation-aware readback and diagnostic counters; its guarded native build, snapshot hash comparison, APK ZIP integrity, v2 signature and all four 16 KiB ELF alignment checks passed. APK SHA-256: `b4c234f17279e8a64c9ee973d3019450259ab6bdb0fdde8f820a85cf47cd0ad9`. Neither diagnostic has been installed or run; UI133 remains on the locked Moto. A standalone ARM64 transport harness passed 67 tests on the phone both as the shell user and as the app UID in its private cache, with a bounded synthetic probe in each location; see `benchmarks/results/moto-spool-transport/README.md` for scope and limitations. Actual app-process I/O and CPU cost, JNI behavior, memory/page-cache use, storage exhaustion, seek, cancellation, underruns, sentence transitions, and acoustic word timing require device validation before default enablement. The shared-memory APKs are temporary.

Retained-audio visibility: when the sentence-cache feature is enabled, the timeline details now count actual retained locations for the active book allocation and voice-file key, and mark eligible future bins separately. The inventory does not change LRU order, deduplicates input variants, and reflects eviction and memory trim on the next poll. It reports retained entries, not a guarantee of a future hit: frontend or aligner inputs may differ. Host tests cover book and voice isolation, deduplication, eviction and trim; normal and cache-enabled Android metadata checks pass. This source change postdates UI128 and requires a new build plus device, contrast, interaction and playback validation. The default build has no sentence cache and does not show this count.

UI128: a guarded `/dev/shm/narrator-ui128` source snapshot built with the `reader-prefetch-stage,reader-sentence-cache` features and without the `benchmark` feature. The optimized Cargo profile is named `benchmark`, but is independent of the `benchmark` feature. Native linking, offline packaging, snapshot hash comparison and APK ZIP integrity passed. SHA-256: `f0ee3ed1d7f436252e64c6307b06e350eb09f36f83aed6fe3a20a3878aedcfac`. It also contains the newer chapter-time and pace displays. It has not been installed or tested. The shared-memory APK is temporary.

UI129: the normal benchmark-feature snapshot includes the chapter and book time estimates, compact queue-details control, and palette changes; experimental lookahead and cache are disabled. The guarded native build, packaging, source hash comparison and APK ZIP integrity passed. SHA-256: `115738db5eb2dbdb47c3f8758a5d3062d210f96dacf407bd6607f7636bebe5ae`. It was installed on the Moto with `adb install -r` without clearing data. The device remained locked, so its layout, controls, audio and highlighting have not been validated. Its shared-memory APK is temporary.

The queue tracks complete generated sentences separately from streamed chunks; a partial chunk alone does not count as a complete sentence. The count is removed as the output worker takes the sentence and does not imply PCM validation, full buffering or audible playback. On experimental prefetch failure, accepted but discarded work is removed from the queue count; a sentence whose Begin already entered the PCM channel is not removed twice. The counter and failure cleanup have host tests and normal, deferred and experimental-prefetch Android metadata checks. Stage failure while earlier audio drains still needs device validation. The latest source shows waiting, queued and word-timed counts and the current preparation phase, with an expandable control for fully generated queue entries and sentences submitted ahead to audio. UI122 and UI124 predate these changes; the control's layout, interaction and accessibility need device testing. These snapshots do not replace the original chapter-wide preload counts.

Word-timing visibility: complete queued sentences with nonempty timing metadata and no warning have a separate count and track color. This is a current queue snapshot, not a chapter-wide STT count or a timing-accuracy assertion; Leokani can provide timing without STT. Counts are removed when output takes the associated sentence. Host queue-state tests and normal and prefetch Android metadata checks pass. Device contrast, accessibility, word-boundary accuracy and error cases remain unverified.

Phonon display safety: after converting alignment results to chapter text offsets and output sample frames, normal playback now rejects malformed or overlapping ranges and continues with a sentence-level warning. The aligner already validates its own intervals; this adds a check on the converted display ranges. Host validation tests and normal and deferred Android metadata checks pass. This does not establish acoustic alignment accuracy, and neither UI122 nor UI124 contains the change.

UI125 build attempt: a fresh normal benchmark-feature snapshot in `/dev/shm/narrator-ui125` includes the condensed status and Phonon display safety changes. Its guarded native build stopped when workspace free space fell below the existing 11 GiB floor; it did not produce or install a new APK. Its temporary snapshot and partial build are retained for inspection.

UI126: a fresh normal benchmark-feature snapshot including volume, Phonon display safety and expandable queue details built successfully under the same disk-space guard. The source snapshot remained unchanged during build and packaging, and the APK passed ZIP integrity verification. SHA-256: `1e4b22a316e4da41a65dac9ef026a15ae875a6aea599a061199d4a7efc1d16d9`. Installed on the Moto with `adb install -r`, preserving app data. The device was locked, so the new build has not been visually, interactively or acoustically validated. The APK in `/dev/shm` is temporary.

UI127: the subsequent normal benchmark-feature snapshot adds the timeline gesture and position marker, built under the same guard with source hashes unchanged and APK ZIP integrity verified. SHA-256: `a0de43e89addd3cab2088031bdbc76faeb53ef21ab6b4b8fe9a270125bb03c30`. It was installed with `adb install -r` without clearing data; the Moto remained locked, so the gesture, playback and visual behavior have not been verified. The APK in `/dev/shm` is temporary.

The new timing-color contrast against the reader background calculates to approximately 10.79:1 in dark, 5.50:1 in sepia and 6.15:1 in light. Color is accompanied by a text count; these calculations do not replace an on-device visibility or accessibility test.

The timeline's latest source places the queue-details control beside the sentence label to save a row, retaining a 44-pixel minimum height. Palette tests now cover all timeline-state colors against the reading background (at least 3:1), as well as muted and accent text on the control bar (at least 4.5:1); the sepia waiting color was darkened to meet the track threshold. These layout and color changes require device and accessibility checks.

Follow preference: Android source now stores explicit follow on/off choices in its existing SharedPreferences. A manual scroll or sentence selection suspends follow without changing the saved preference; the control offers resume in that state. Host state-transition tests, an Android Rust metadata check and Java SDK compilation pass. UI130 included the initial setting but incorrectly re-enabled follow when playback starts; UI131 contains the source correction. Device checks remain necessary across restart, manual scrolling, navigation and TalkBack. On narrow viewports, source now also uses compact labels for the five sentence controls and bottom player without shrinking the book heading; device layout and accessibility remain unverified.

Generation speed: source adds the web reader's 0.9×, 1×, 1.1×, 1.25× and 1.5× presets specifically for Leokani, distinct from AudioTrack playback speed. Changes save the setting, invalidate retained sentence audio and restart an active selection; Leokani cache keys and retained-entry counts are fenced by generation speed. Standard and cached Android metadata checks, host preset/cache tests and Java SDK compilation pass. UI131 includes this setting. Generated audio, word boundaries, long chunks, changes while paused/playing, service lifecycle and actual persisted values have not been tested on device; Phonon is unaffected.

An offline host model check (`benchmarks/check-leokani-speeds.py`) ran a fixed phoneme fixture with ONNX Runtime 1.31.1 and the provisioned model `de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`. At 0.9×, 1×, 1.1×, 1.25× and 1.5× it produced respectively 142, 128, 124, 104 and 86 spectrum frames; each output was finite and its 15 nonnegative token durations summed to the frame count. This checks one model fixture and does not validate decoded PCM, source-word mapping, audio quality or Android playback.

The companion `reader-tts` binary `leokani-speed-check` ran the same rates through the Rust PCM decoder and mapped a manually supplied two-word fixture. It produced respectively 42,600, 38,400, 37,200, 31,200 and 25,800 finite samples, with two nonempty, ordered, in-range word intervals at each rate. This run used the existing host `libreader_tts-85e822834d015668.rlib` (SHA-256 `16b65fc75b02740e32498b881f9c6192a4ea773234799de934e88ef55cb8182e`); it is not an Android build. The fixture checks structural consistency, not whether highlights correspond acoustically to words or whether transitions sound good.

The same fixed fixture also ran under the app UID on the locked Moto with the UI133 Android speech library and the app's installed model and runtime. Its PCM lengths and word intervals matched the host result. Three further fixed phrases were checked through both eSpeak-only and contextual-first frontend paths: the contextual path mapped all words in all three, while the eSpeak fallback supplied no mapping for “A quiet room.” These standalone tests did not launch the app, play audio, or establish acoustic boundary accuracy; see `benchmarks/results/moto-leokani-speed/README.md`.

UI130: a guarded normal benchmark-feature snapshot including follow persistence and compact controls linked and packaged successfully after free space recovered from a preflight stop. Snapshot hash comparison and APK ZIP integrity passed. SHA-256: `7a1a457bf8e96b792609af37252ab8f2fb96a416ced0b5c8fd1f5a91c14df877`. It was installed on the Moto with `adb install -r` and no data clearing. The phone remained locked, so device interaction, persistence, audio and visual validation are still pending. The shared-memory APK is temporary.

UI131: a normal benchmark-feature snapshot containing the follow-startup correction and Leokani generation speed was stopped twice by the existing workspace free-space guard. A later resume verified the snapshot hashes, linked and packaged successfully. The APK passed ZIP integrity verification and has SHA-256 `f052fd5e11e8d0875555b9411624be54e5fe1eb725ffdeeb3b78e597f863932b`. It was installed with `adb install -r` and no data clearing. The Moto remained locked, so the changes have not been exercised on device. `/dev/shm/narrator-ui131` is temporary.

Stalled-output checks exercise the prefetch stage and actual PCM queue with a full downstream channel and budget: both cancellation and output disconnection release the workers. Output failure fences admission before releasing the stage budget, then removes discarded work from timeline counts. Both interleavings passed 30 host repetitions each, and the full 57-test host harness passed. These tests do not measure Android audio behavior.

Library grid follow-up: the Android source now uses two-column cover cards with reading progress, matching the web library's basic presentation. Cover extraction streams EPUB entries to a temporary file before downsampling, and a bounded moving window limits retained thumbnails. The progress strip appears when a matching saved preview is available; older positions without previews still need backfilling. Focused host tests cover preview selection and cover extraction, and an Android decoder test processed a synthetic cover larger than 5 MiB. The complete grid, large libraries, real covers, accessibility and visual parity remain unverified on the phone.

An isolated emulator smoke test exposed a library footer with reader-only playback controls and clipped long placeholder titles. The footer is replaced with an in-page EPUB import action, and placeholders now wrap. The emulator exercised picker cancellation, synthetic EPUB import, cover loading, progress on return, timeline details and a seek at Moto-like dimensions; see `benchmarks/results/emulator-ui-parity-shm/README.md`. The final build was installed on the Moto without clearing data but not launched there. This does not validate audio, word timing, accessibility, large libraries or complete visual parity.

New web-backup and parsed-book imports now create their display previews from the imported position, so library progress is available immediately. Duplicate imports preserve existing progress; failed imports roll back new previews along with book entries. Host library and markup tests pass, including persistence and failure cases. This does not backfill imports that were already on the device. The rebuilt experimental Sky APK passed ZIP and v2 signature checks (SHA-256 `84023188468d625f8d1e1ffe7930643b1c3419433f4e3d494ba29d45fd767a44`); it has not been installed or validated on the Moto.

When an existing book is opened, Android now derives a missing preview from the already-parsed book and writes it only if the saved position has not changed. Tests cover persistence, stale positions, deletion and index-write failure. Books that have not been reopened still need backfilling, and positions that cannot be matched to a valid chapter and sentence remain without a preview. The subsequent experimental Sky APK passed ZIP and v2 signature checks (SHA-256 `43c4ea879f44b71ade3462f720774c2fff9b4b1dff01035f2cf0de2268601ea2`); it has not been installed or validated on the Moto.

Follow-up: the library now backfills missing previews for books in its current cover window, serialized with thumbnail work. Background input is limited to 8 MiB and EPUB expanded size to 16 MiB; larger or unmatched books still rely on opening the book. An emulator recovered previews for a synthetic EPUB and JSON book without opening either; see `benchmarks/results/emulator-progress-backfill/README.md`. Host library and EPUB tests pass. The build was installed on the Moto without clearing data but not launched; large-library performance, in-flight cancellation and device memory remain unmeasured.

Background preview recovery now receives a cancellation signal when a book or picker opens, and EPUB parsing checks it between chapter operations. An emulator test with 30 synthetic books observed recovery stop during both picker and reader use, then finish after return; see `benchmarks/results/emulator-preview-cancel/README.md`. Individual decoding and ZIP operations are not interruptible, and real-device responsiveness and memory remain unmeasured.

The experimental Sky Android build and offline APK packaging passed; the APK passed ZIP integrity and v2 signature verification (SHA-256 `27a1f5f7b8a994ac71c4b1895f0b509e72f64d0d20d47deb212adea415cb4d2c`). It was not installed because the Moto was in use. A temporary isolated emulator failed to boot far enough for ADB to come online; its processes and temporary files were removed. The reader's own synthetic two-chapter test book remains on the Moto pending safe cleanup. Audio transitions and acoustic word timing still need listening and device validation.

Experimental Android looper wake dispatch is opt-in only. In a disposable emulator it removed the callback diagnostics in the captured interaction sample, but an initial keyboard search failed while a later instrumented repeat succeeded. This is not a controlled performance measurement or proof of reliable input. See `benchmarks/results/emulator-wake-dispatch/README.md`; keep the existing dispatcher by default pending repeatable input, lifecycle, audio and physical-device validation.

Compact timeline summary: the default collapsed Android reader now shows chapter progress and estimated book remaining on one row while keeping preparation status visible; page and chapter details remain under Details, closer to the web mobile statistics pattern. The normal Android cross-compilation check and an isolated emulator smoke test passed for the collapsed view. Correction: the initial report that expanded statistics pushed the player off-screen was caused by a truncated image preview. Full-resolution inspection and a follow-up instrumented run at 1080×1920/420 dpi show the player remains visible; the details panel scrolls and collapses. The unsuccessful maximum-height experiment was removed. See `benchmarks/results/emulator-compact-stats/README.md`. Smaller viewports, accessibility, live queue states and full UI parity remain unverified.

At a shorter 720×1120/280 dpi emulator override after restarting the app, the collapsed and expanded timeline retained the player, though expanded details left little reading space. Changing emulator density during runtime initially rendered the app at the prior scale; this needs a separate lifecycle/configuration investigation.

Runtime density follow-up: Android window configuration now takes the activity Resources density when available, updates the primary display and window scale, and notifies GPUI even if physical dimensions are unchanged. On an isolated emulator, 420→280 dpi updated the same running process and a tap opened Settings at its new position; 280→420 resized the open sheet. The NDK configuration was stale in the first direction. Final source passes an Android metadata check; the added headless test has not run on Android. Reader content, surface recreation, accessibility, playback and physical-device behavior remain unverified. See `benchmarks/results/emulator-density-change/README.md`.

Accessible chapter slider: the timeline now declares a focusable horizontal slider with a one-based sentence range and current value. Standard increment/decrement and the experimental Android adapter's directional scroll actions seek by one sentence; numeric value requests use a bounded one-based mapping. Actions are fenced to the displayed book and chapter and ignored while the settings or speed selector is open. The four focused host seek-mapping tests pass, as do normal Android and experimental accessibility-bridge metadata checks. The normal Android build still does not enable the accessibility bridge. At the time of that change the Android adapter did not implement numeric set-progress delivery; the subsequent emulator test below covers Android node actions, but keyboard, lifecycle and physical TalkBack use remain unverified. Do not treat this as completed accessibility support.

Timeline accessibility action smoke test: with the opt-in Android bridge, UI Automator found the track as a seek bar with range metadata, accepted forward/backward accessibility actions, and observed its value move 1→2→1 in a synthetic book. No voice was installed and the seek led to the expected missing-model error. This is not a TalkBack, playback, lifecycle or physical-device test; the bridge stays disabled by default. See `benchmarks/results/emulator-timeline-a11y/README.md`.

The experimental Android adapter now exposes numeric set-progress actions only for enabled range controls and forwards finite float requests to GPUI. A synthetic-book emulator test selected sentence 3, clamped an out-of-range request to sentence 4, and rejected missing, non-finite and wrong-type values; see `benchmarks/results/emulator-timeline-set-progress/README.md`. This is not spoken TalkBack or playback validation, and the bridge remains disabled by default.

Queue wording: the compact playback status now calls out sentences still to prepare and audio queued for playback, with a separate sent-to-player count when nonzero. Stopped preparation uses the same “to prepare” wording. Expanded details identify complete and word-timed queue entries and explain partial audio and overlap. An Android release build and a silent emulator run with a synthetic book and local Leokani assets showed stopped preparation, a live queue count and expanded queue details; a nonzero sent count was not captured. See `benchmarks/results/emulator-queue-wording/README.md`. Audio quality, timing accuracy, TalkBack and physical-device behavior remain unverified.

Collapsed summary follow-up: the fixed sentence/details row now includes the live playback handoff count even when details are closed, and shows the chapter's prepared-so-far count during stopped preparation. Counts can include partial handoff audio or historical preparation, respectively; they do not promise retained audio. The default-feature ARM64 release and debug-signed APK package built, staged asset checks and ZIP integrity passed (APK SHA-256 `dd07dc77eabb15738897dcef6d61721e1701a14b2ea3703a2f4760c411e3dff4`). A silent 320 × 640 emulator run showed both counts without clipping, kept the player visible with details open, and selected a sentence after a track tap; see `benchmarks/results/emulator-collapsed-queue/README.md`. Other sizes, accessibility, count races and physical-device behavior remain unverified.

The details button's accessible label now includes the same sentence and queue/preparation summary as the visible row, followed by the expand/collapse action. In an opt-in accessibility-bridge emulator build, Android's tree exposed prepared and paused queued counts; see `benchmarks/results/emulator-timeline-summary-a11y/README.md`. The normal build still disables the experimental bridge, and spoken TalkBack and live updates remain unverified. The subsequent default-feature native release and debug-signed package passed staged asset and ZIP checks; APK SHA-256 `0dac9bed6ed21a684452ce88e78c674718c1f52c72734fe5a5e941bd30430b6d`.

Output-ahead snapshot correction: AudioTrack's Java writer publishes partial progress during a PCM chunk, while the Rust timeline's submitted prefix advances after the whole chunk write returns. If the sampled playhead is at or beyond that older prefix, there is no known submitted interval ahead; the timeline now reports no sent-ahead sentences for that sample instead of counting a registered segment that spans both positions. Three focused host tests and an Android release metadata check pass. This avoids a false positive but can temporarily undercount until the write returns; real playback, contention, routes and device behavior remain unverified.

Presented-frame boundary: the output clock is treated as a count of frames presented, so the visible word and sentence lookup now tests the last confirmed frame (`frame - 1`) rather than the next frame. At a contiguous sentence boundary this keeps a pre-registered next sentence from becoming active until at least its first frame is reported presented; it matches the existing progress checkpoint's strict boundary. Eight focused host highlight and sampling tests and an Android release metadata check pass. This is a one-frame structural correction, not a measurement of acoustic timing, Bluetooth latency or perceptual highlight accuracy; device playback remains to be tested.

The independent highlight-observation validator now uses the same presented-frame-count convention as the current reader, with boundary tests for both sides of a word transition. Historical captures from older code can be checked only with the explicit `legacy-next-frame` option; the result records the chosen convention. Twelve validator, capture and post-processing tests pass. These tests do not measure painted pixels or acoustic alignment.

Sky transcript mapping now admits canonically decomposable accented words when the ASCII CTC spelling and original word have matching isolated eSpeak pronunciations after existing stress normalization and the utterance passes the existing context check. Original UTF-8 ranges are retained; differing pronunciations remain rejected. Five focused host tests pass. In a real-model host corpus, `Café doors closed.` gained word intervals while all 16 generated PCM hashes stayed unchanged; see `benchmarks/results/sky-seam-corpus-accent-2026-11-12/README.md`. This is not acoustic timing validation or proof of broad accented-word coverage.

The same conservative Sky mapper now accepts `Dr.` and `Mr.` before another word when their original and expanded spellings pass the isolated and full-utterance pronunciation checks. Their source ranges include the original period. Six focused tests pass; a real-model corpus gained the `Dr.` alignment with unchanged audio hashes, and a separate `Mr.` probe returned intervals. See `benchmarks/results/sky-seam-corpus-titles-2026-11-12/README.md`. Other titles and numbers remain unsupported, and acoustic accuracy and Android runtime behavior are unverified. The default Android native release and debug-signed APK package passed staged asset and ZIP checks; APK SHA-256 `a89c963463be2c71befb3daf59a6994e5674170dacd872a4cd1fdb96fec7e5cc`.

Sky now also considers standalone numerals with a single-word English expansion, subject to isolated and full-utterance pronunciation checks; complex numeric contexts still fail closed. Seven focused host tests pass. A real-model corpus gained word intervals for `12` and retained the same 16 PCM hashes; see `benchmarks/results/sky-seam-corpus-numbers-2026-11-12/README.md`. Acoustic accuracy and Android runtime highlighting remain unverified. The default Android native release and debug-signed APK package passed staged asset and ZIP checks; APK SHA-256 `6a0165bf0b726faa7e5ba201837ef106cb34b433b2c252ba167a83da2138cb71`.

The Sky mapper now also supports standalone two-word integers through 99 when
their full pronunciations agree. Both words refer to the same digit range, and
the existing alignment merge produces one display interval through the gap.
Host tests and real-model 21/42 probes pass; see
`benchmarks/results/sky-two-word-numbers-2026-11-12/README.md`. Accuracy and
Android runtime behavior remain unverified. The default Android native release
and debug-signed package passed asset and ZIP checks; APK SHA-256
`a97b487260b2f77c97236abaec56b45c20fa8f101f03db00c8308f507873e2ec`.

Sky now considers short ASCII uppercase words after checking uppercase and
lowercase pronunciations and rejecting tested letter-name and initial-letter
forms. Eight focused tests pass; the real-model host corpus gained intervals
for `NASA` with unchanged audio hashes. See
`benchmarks/results/sky-seam-corpus-acronyms-2026-11-12/README.md`. This is a
heuristic, not proof of accurate acoustic boundaries or broad acronym
coverage. Older emulator tests used `NASA` as an unsupported example; that
describes their builds, not the current mapper. Android runtime highlighting
and physical-device performance remain unverified. The default Android native
release and debug-signed APK package passed asset and ZIP checks; APK SHA-256
`2e0fef436df560c4cb724511bd448ecd13736159bd72a6fff530b65a979296ef`.

A subsequent silent Android emulator run with a mixed `NASA` and `FBI`
parsed-JSON fixture showed a green word mark for `NASA`, an explicit timing
warning for the `FBI` sentence, and one retained sentence without word
timing. See `benchmarks/results/emulator-sky-acronyms/README.md`. The run
does not establish acoustic accuracy or physical-device behavior; its warning
capture also shows a partly clipped reading-content footer on the compact
viewport, which needs UX review.

Footer follow-up: on a narrow silent emulator, a playback timing warning
reduced the reading viewport, but a swipe fully revealed the chapter footer and
its next-chapter button; the button opened the next chapter. A fresh-process
repeat without playback showed the next chapter initially at 0/1 prepared. An
earlier 1/1 prepared, zero-retained snapshot after playback remains unexplained
and may have reflected lookahead. See
`benchmarks/results/emulator-footer-warning/README.md`. This does not establish
large-font, accessibility, audible or physical-device behavior.

Android runtime follow-up: after staging the unsigned Android CTC model in a
disposable emulator, a two-sentence parsed-JSON fixture prepared with Sky and
showed green marks on both `Dr.` and `12` during silent playback. The first
attempt with the signed host model failed on an unsupported convolution. See
`benchmarks/results/emulator-sky-title-number/README.md`; the run does not
establish acoustic timing accuracy, EPUB import behavior or physical-device
performance.

Stopped preparation now exposes a download action when an installed timing
model fails to load, rather than only counting affected sentences as not
prepared. Per-sentence transcript failures do not trigger that model warning.
Fourteen playback-status tests and the default Android build pass. An emulator
with an intentionally incompatible model showed the warning, downloaded the
pinned Android-compatible files, and resumed aligned preparation; a separate
unsupported sentence did not display the model warning. See
`benchmarks/results/emulator-sky-model-load-recovery/README.md`. The fix does
not claim every load failure is repaired by reinstalling or validate acoustic
timing and physical-device behavior.

Sky can now retain complete PCM for a deterministic unsupported transcript
under the exact voice, speed and alignment-model identity, including an
explicit sentence-level timing warning on reuse. Frontend failures and
alignment failures are not admitted by this fallback. In one diagnostic silent
emulator run, stopped preparation retained an unsupported sentence, playback
and replay hit the cached audio with zero timings, and the warning was visible;
see `benchmarks/results/emulator-sky-unsupported-cache/README.md`. This is not
a measured speedup or acoustic validation. The final default-feature Android
APK passed staged asset and ZIP checks; SHA-256
`910a48442c52b203818ed464c6fa3843482a31d70a977fc8ca178c7c4d7d4b8e`.

The timeline now reports how many currently retained sentences have no word
timings, without treating model-timed audio as untimed. Inventory is deduplicated
by sentence and prefers an eligible timed variant when multiple variants exist.
Thirteen cache tests pass. In a silent narrow-screen emulator, a mixed Sky
fixture showed two retained sentences, one without word timing, and the player
remained visible; see `benchmarks/results/emulator-retained-timing-count/README.md`.
The default-feature APK passed staged asset and ZIP checks; SHA-256
`9a5e056724e2e5d9b253ae7598e85a58130b4ab5dc83641c89fa1d9dc8ed8f9a`.
Cache races, acoustic timing, accessibility and physical-device layout remain
unverified.

The default-feature Android native release and debug-signed APK package built after this change; staged asset verification and APK ZIP integrity passed. APK SHA-256: `bdc6704331cad2eb9a3f470b224cd6472bf6b8eb274aaed7377c9dd2128a25e5`. It has not been installed or exercised on a device.
The updated validator also replayed the earlier UI186 Moto capture using its explicitly selected legacy convention and retained all 16 expected word ranges and 26 spoken-range observations; see `benchmarks/results/moto-ui186-highlight/validation-legacy-replay.json`. This is historical source-range evidence, not a new device or acoustic test.

Submitted-audio sampling now reads the current job's Java AudioTrack accepted-frame count at the existing 120 ms queue-poll cadence, so partial writes can contribute before the larger Rust PCM chunk returns. It is job-fenced, monotonic for that timeline, and falls back to complete Rust writes; completion and sleep accounting retain their existing conservative prefix. Java output publication/detachment now shares an identity gate with submitted-frame updates so an old write cannot increment a replacement track's counter. Host race and job-fence tests, four output-ahead tests, Android Rust metadata and Java compilation pass. A silent emulator using a short synthetic chapter showed a nonzero sent count, playback completion and a replay after a timeline tap; see `benchmarks/results/emulator-submitted-prefix/README.md`. This is not an acoustic, exact-buffer, stress or physical-device validation.

A follow-up deterministic host test combines the PCM write loop, output identity gate and job fence: it verifies a partial write is observable before completion, then replaces the output while the next write is blocked and checks both old-job rejection and new-job accounting. Fifty repetitions passed; Android AudioTrack behavior and real-device load remain unverified.

Library progress recovery: preview creation now resolves the saved sentence using the same recovery and completion rules as opening the reader, while retaining the original saved identity for cache validation. This fixes a mismatch where a moved sentence could be counted as finished on the Continue Reading card even though the reader would reopen it unfinished. Preview accounting version 2 causes older previews to be lazily recomputed; until an eligible background backfill or opening the book, an old preview may be absent. A regression test covers moved and unchanged finished sentences, import, backfill and reopening the library. The reader-library suite and Android release metadata check pass. This change has not been packaged or checked on a device, and does not establish complete library or reader parity.

Android synthesis-error progress: after confirmed earlier audio drains, the reader now selects and saves the unpronounceable sentence as unfinished instead of leaving the chapter track on an earlier sentence. Emulator tests cover [in-chapter recovery](../benchmarks/results/emulator-synthesis-error/README.md), [linear chapter boundaries and saved progress](../benchmarks/results/emulator-recovery-boundaries/README.md). The Moto was not connected; audible quality and timing remain unverified on hardware.

Desktop synthesis-error recovery: the reader now offers the same direct skip action for an unpronounceable sentence and saves that sentence unfinished after confirmed prior audio drains. An isolated [real-model, null-audio desktop test](../benchmarks/results/desktop-error-recovery/README.md) exercised the accessible action across a non-linear chapter, the final-sentence error, stale-node behavior and the saved position. Desktop playback speed remains unimplemented, and acoustic quality and other platforms remain unverified.

Web synthesis-error recovery: the Leokani worker now identifies an unpronounceable sentence separately from a missing voice, and the reader can continue at the next linear sentence after earlier audio drains. The failed sentence is saved, chapter sleep is respected, stale controls are fenced, and played text retains full muted-color contrast. [Real-model and simulated browser tests](../benchmarks/results/web-error-recovery/README.md) cover aligned and unaligned playback and a phone-sized viewport. The shell cache is v104; audible quality and physical-device behavior remain unverified.

Pound amounts and joined “for the”: native and web Leokani provenance now handle the observed forms without changing synthesis phonemes. A 30-sentence native comparison retained identical PCM, and a silent emulator changed the `£5` passage from an incomplete-highlight warning to a visible word mark. Four real web worker comparisons also preserved PCM while adding ranges. See [results and limits](../benchmarks/results/leokani-current-coverage/README.md). The web shell is now v105; acoustic accuracy, sound quality and Moto behavior remain unverified.

Numeric page ranges: native and web Leokani provenance now map bounded ranges like `101–103` as one source span when their spoken groups reconcile. The [real-model and emulator checks](../benchmarks/results/leokani-numeric-range/README.md) show improved coverage and unchanged PCM; malformed and mixed forms remain fail-closed. The web shell is now v106. Acoustic timing and physical-device behavior remain unverified.

Desktop playback-speed investigation: a [live-rate speech probe](../benchmarks/results/desktop-sonic-live-speech/README.md) found up to 47.5 ms of estimated model-word offset from a nominal piecewise rate clock in 12 host runs. This is approximate spectral evidence, not an acoustic label. The existing output ring can also hold seconds of audio when full, so a correct implementation must bound the audible rate-change delay and map the post-stretch presentation clock. Playback speed is still unimplemented on desktop.

Signalsmith speed candidate: an isolated [optimized host probe](../benchmarks/results/signalsmith-live-speech/README.md) tested documented pre-roll, flush and live block ratios against the same speech samples. It preserved the synthetic tone but showed up to 67.5 ms of estimated model-word deviation from the nominal clock in this small corpus. Listening samples are retained; no backend was selected and no mobile performance or acoustic accuracy is established.

Native partial word timing: when unsupported source text prevents a complete eSpeak map, the reader can now retain independently reconstructed, non-overlapping words on both sides while continuing to show the incomplete-timing warning. [Real-model, bounded-work and silent-emulator checks](../benchmarks/results/leokani-partial-native/README.md) confirmed unchanged PCM, a 32-word two-sided stress case and visible marks around an unsupported token. Acoustic accuracy and Moto performance remain unverified.

Generation-speed default: the web reader defaults to 1.05×, while Android previously defaulted to 1×. Android now defaults to 1.05× and exposes it alongside the existing web presets; saved valid choices remain accepted. A silent 320 dp emulator showed the new default selected without clipping, and native release, APK signature, staged assets and archive checks passed. See `benchmarks/results/emulator-generation-speed-parity/README.md` for evidence and limits. The package also contains the library preview change above, but that behavior has not been exercised on a device. This does not establish acoustic or highlighting quality at the new rate.

Sky at 1.05×: a silent emulator with local Sky and timing models prepared two synthetic sentences, displayed the expected unsupported-transcript warning for one, and reached playback completion. See `benchmarks/results/emulator-sky-speed-parity-playback/README.md`. This does not measure acoustic timing, word-boundary accuracy or physical-device behavior.

Generation-speed persistence: a separate fresh emulator changed the default 1.05× to 1×, force-stopped the app, and showed 1× selected and stored after reopening. See `benchmarks/results/emulator-generation-speed-persistence/README.md`. Sky cache-policy host tests also passed. Other choices, upgrades, audio and physical-device behavior remain unverified.

Sky title handling: `Dr.`, `Mr.`, `Mrs.` and `Ms.` stay with a following word during stream chunking instead of introducing a sentence break after the title. The mapper can also align `Mrs.` and `Ms.` when their candidate transcript and whole utterance pass the eSpeak checks, with both spoken parts of `Ms.` mapped to its original source range. Host model probes and before/after audio are in `benchmarks/results/sky-titles-mrs-ms-2026-11-12/README.md`; 22 Sky probe tests passed. The Android release build and debug-signed package passed signature, asset and archive checks. A silent emulator showed both title highlights and playback completion at 1.05×; see `benchmarks/results/emulator-sky-titles-105/README.md`. Audible quality and independently annotated timing remain unverified.

Settings semantics: voice, follow position, generation and playback speed, sleep choices, volume buttons, text-size buttons, theme, chapter rows and Close now expose explicit roles and labels; choices also expose their checked state. Text-size controls and the theme row now have at least 44 dp height. An opt-in bridge emulator test exercised generation-speed accessibility actions and checked-state changes and found clickable text-size controls; see `benchmarks/results/emulator-settings-radio-a11y/README.md` for the launcher errors and scope. The normal bridge remains disabled; TalkBack, the other controls, lifecycle and physical-device behavior remain unverified. The normal Android release and debug-signed APK passed staged assets, archive and v2 signature checks; APK SHA-256 `cc289457a840be90fc15b9d463c7383fcd387ffc8186b344e7e43a0dfc115742`.

Accessible settings scrolling: the settings sheet exposes a scroll container with bounded forward and backward accessibility actions. An opt-in bridge emulator test moved from the voice controls to generation speed and back using Android scroll actions; see `benchmarks/results/emulator-settings-scroll-a11y/README.md`. The normal release and debug-signed APK passed staged-asset, ZIP and v2 signature checks (SHA-256 `7dd45b03d97401b9343b892fd4360d09e29d81d17fe2fee8d7595ae3841a22b9`). The normal bridge remains disabled, and spoken TalkBack, traversal, lifecycle and physical-device behavior remain unverified.

Accessible book scrolling: the virtualized reading surface now exposes forward and backward scroll actions; accepted manual accessibility scrolling suspends follow and cancels a pending reveal. The Books and Search header controls and next-chapter footer also have button roles and labels. An idle opt-in bridge emulator test moved from the first paragraph to the third and back and found the header buttons clickable; see `benchmarks/results/emulator-reading-scroll-a11y/README.md`. The normal Android release and debug-signed APK passed staged-asset, ZIP and v2 signature checks (SHA-256 `1060cf3b47bc0b3181a3f6155c66c7b9f64519c5954924b74af7068ec30ecb8b`). The bridge remains disabled by default; spoken TalkBack, playback/follow interactions, lifecycle and physical devices remain unverified.

Accessible follow: the follow and adjacent sentence controls now expose button roles and labels. A silent opt-in bridge emulator test started Sky playback with precise timing off, used an accessibility scroll, confirmed follow remained suspended for three seconds, and resumed follow via accessibility; see `benchmarks/results/emulator-reading-follow-a11y/README.md` for the passing test and earlier incomplete/failed attempts. The normal Android release and debug-signed APK passed staged assets, ZIP and v2 signature checks (SHA-256 `dac758e3a5e584af731f2f5c24ea4e2438cd53260e4898792427fcdc9234dd01`). The bridge remains disabled by default; spoken TalkBack, precise word following and physical-device behavior remain unverified.

Sky preload handoff: when Play targets the exact Sky sentence currently being prepared, the reader can wait for that bounded cache admission rather than cancelling uninterruptible synthesis and immediately regenerating the sentence. The pending action is cancellable and has a 120-second bound; existing cache identity and cancellation fences still apply. In one diagnostic emulator case the old path waited 66.6 seconds for the voice lock and missed cache before the connection ended; in a separate run the candidate retained the sentence, hit cache and submitted audio. A third run cancelled the pending request and showed no output marker for six seconds. See `benchmarks/results/emulator-sky-preload-contention/README.md`, `benchmarks/results/emulator-sky-preload-handoff/README.md` and `benchmarks/results/emulator-sky-preload-cancel/README.md` for evidence and limits. Three handoff tests and Android checks with and without Sky passed. The normal release and debug-signed APK passed staged-asset, ZIP and v2 signature checks (SHA-256 `750b58df3ad732f890d114d34493cbdeed2579d4a1f963bc575ca5521896dd64`). Precise-timing handoff, cancellation races, acoustic quality and physical-device latency remain unverified.

Precise-timing handoff follow-up: a silent diagnostic emulator run with Sky and the timing model reused the in-flight first sentence from cache with three word timings, submitted audio and showed a word highlight. The recording also showed a wait while preparing the next sentence. See `benchmarks/results/emulator-sky-handoff-aligned/README.md`. This does not establish seamless sentence transitions, acoustic timing, broader races or physical-device performance.

Sky next-sentence handoff: if the selected sentence is actually retained and the immediately following sentence in the same chapter is currently being prepared by Sky, Play now preserves that in-flight preparation instead of cancelling it while waiting for the same voice lock. The existing 120-second cancellable bound and cache identity checks apply. In two separate precise-timing emulator runs, the baseline discarded the next sentence and missed its cache; the candidate hit cache for both sentences with three word timings each. First submission was 21.284 seconds in the baseline and 23.095 seconds in the candidate, a startup tradeoff for retaining the next sentence in these unpaired runs. See `benchmarks/results/emulator-sky-next-contention/README.md` and `benchmarks/results/emulator-sky-next-handoff/README.md`. Normal and diagnostic Android builds and a no-Sky feature check passed; the normal APK passed staged-asset, ZIP and v2 signature checks (SHA-256 `f8d016dcfcb111ebbc9e2852df54b9258ed82957610dc2f46a16ddfc78102a6f`). The test did not measure audible continuity, cancellation races or physical-device latency.

Next-sentence follow-up: a silent precise-timing emulator recording showed word highlights in both cached sentences, the queue advancing and playback reaching 100%. A separate request cancelled while the next sentence was being prepared showed no playback output marker during the following six seconds. See `benchmarks/results/emulator-sky-next-transition/README.md`. Audible continuity, independently measured alignment accuracy, cancellation races and physical-device latency remain unverified.

Live preparation label: during playback the timeline now identifies the displayed sentence being prepared and whether the work is speech or word timing. A separate line keeps the phase readable beside queue counts on a compact screen. A silent emulator showed speech preparation for sentences 1 and 2 and reached completion; see `benchmarks/results/emulator-playback-preparing-label/README.md`. The default Android release and debug-signed APK passed staged-asset, archive and v2 signature checks (SHA-256 `eb9fb4efaae4ffa8617203725ee064acb18fedff442bbc55464ddce45eef51ed`). The word-timing phase, accessibility, audible continuity and physical devices remain unverified.

Sky clock times: a numeric colon remains in its ordinary synthesis chunk, and conservative 12-hour candidates map their spoken parts back to the whole clock-time source range only after pronunciation checks. A host probe aligned `3:30`; a silent Android emulator showed that exact text highlighted and reached completion. See `benchmarks/results/sky-clock-transcript-2026-11-12/README.md` and `benchmarks/results/emulator-sky-clock/README.md`. Nineteen focused Sky tests passed, and the default release APK passed staged-asset, archive and v2 signature checks (SHA-256 `7545ec70e91654625e176d37acd17cbcd6cc78e771ef9b326a30ec331e144df6`). The change alters generated audio for numeric colons; audible pronunciation, independent boundary accuracy, broader clock forms and physical-device performance remain unverified.

Clock-zero follow-up: the mapper also considers “zero” readings when they match the actual frontend pronunciation and the complete context. The host frontend and aligner accepted `3:05` and `12:00`; a silent Android emulator showed `3:05` highlighted and completed playback. See `benchmarks/results/sky-clock-zero-transcript/README.md` and `benchmarks/results/emulator-sky-clock-zero/README.md`. Twenty focused Sky tests passed; the default release APK passed staged-asset, archive and v2 signature checks (SHA-256 `afac5d10d0e011df33e606128ad10558e397884cee4ed283017bb6c65169292a`). The mapper does not change synthesized speech; naturalness, timing against audio, `12:00` on Android and physical-device behavior remain unverified.

Library virtualization: the header, two-book rows and status footer now use GPUI's virtual list, while cover prefetch follows its visible row. List remeasurement preserves the absolute scroll anchor when the confirmation or book data changes. A silent emulator with 100 synthetic books checked later covers, opening, return, and removal with row reflow; see `benchmarks/results/emulator-library-virtual-anchor/README.md`. The Android release and debug-signed APK passed staged-asset, archive and v2 signature checks (SHA-256 `4fab1cf26a3a66bf0f7f39ceb26863ceda0cf50a2092d7fd5b645bacc509f070`). Frame time, memory, rotation, accessibility and physical-device behavior remain unmeasured.

Library follow-up: a fresh synthetic emulator check located and activated removal Cancel, retaining all 100 library entries. Resizing the viewport to 640 × 320 and back restored the exact prior screenshot; see `benchmarks/results/emulator-library-layout-cancel-verified/README.md` for the two unsuccessful fixed-coordinate attempts and scope. This was not a physical rotation, activity-recreation, accessibility or performance test.

Checkpoint retry: the playback tracker now retains a pending pause or periodic save until a write succeeds, with a two-second retry delay after failure. A pause sampled before its first presented frame remains pending. Twenty-two focused host tests passed, and a diagnostic emulator recovered a paused synthetic position after temporary write denial without another playback action; see `benchmarks/results/emulator-progress-retry/README.md`. The normal APK passed staged assets, ZIP and v2 signature checks and was installed on the idle Moto with a matching on-device SHA-256 (`6bc27b4afe8f27cdccdb60e183fccba9dbfac9e03acbd7e979352ace6851c642`). It was not launched there; process-death, real disk exhaustion, concurrency and physical playback remain unverified.

Playback ownership: a separate session guard now serializes output while the existing voice-model guard still covers the full playback session. Both waits can stop when a job is cancelled. Host lock and prepare-guard tests passed; diagnostic emulator runs showed a cancelled voice-lock waiter exiting before its in-flight inference, followed by a replacement job submitting audio. A normal-build silent emulator reached completion. See `benchmarks/results/emulator-voice-lock-replace/README.md`. The verified normal APK was installed on the dozing Moto without clearing data (SHA-256 `e74cfe89b4048014c1da62ec224a335e1bc4ce125f0befc44e12ddb490ac84c0`), but was not launched there. This is groundwork for narrower voice ownership; it does not yet improve cached-audio startup while the voice is busy.

Cached PCM now retains its validated sample rate, and cache reuse requires it to match the supported output rate. Leokani preload explicitly validates its reported 24 kHz rate as well. Two host tests passed; a diagnostic emulator reused both aligned Sky sentences and submitted audio. See `benchmarks/results/emulator-cache-rate/README.md`. The normal APK passed staged-asset, archive and v2 signature checks and was installed on the dozing Moto with a matching hash (`b49c6b6c9287ffffd804fea6c876c8f0e17a0a1364216699fa4c0d4502582b67`); it was not launched there. The cache rate fence is groundwork, not a measured startup improvement.

Experimental preloader retirement: an opt-in handoff now stops selecting new preload tickets after allowing the already-selected ticket to finish. A three-sentence emulator trace retained the first two sentences and showed the worker retire after the second; a separate cancellation run restarted preparation without an observed playback output. See `benchmarks/results/emulator-preload-retirement/README.md`. The normal APK was restored and verified (SHA-256 `fbd2afa32252867b89ba05469f388c89209ba5e915865af60714d2410d3ee393`), but was not installed on the Moto. This is a prerequisite for the early-cache path, which is not yet implemented or enabled; audible continuity, races and physical-device performance remain unverified.

Experimental cached start follow-up: the opt-in early-cache path now submits an exact, rate-validated cached Sky sentence while the retired preloader finishes its current ticket. A silent translated emulator submitted the first audio 351 ms after Play and subsequently reused the second sentence; a separate run left the reader and observed incomplete cancellation of the in-flight synthesis. See `benchmarks/results/emulator-early-cache-start/README.md` and `benchmarks/results/emulator-early-cache-cancel/README.md`. This is disabled in normal builds and does not establish seamless transitions, accurate highlighting, replacement-session safety, or real-device performance.
A further emulator replacement-session run cancelled the early-start session, reopened the book and eventually submitted output from a new job. Its first-sentence lookup missed and replacement startup took about 40 seconds on that translated emulator; the cause of the miss and physical-device impact need investigation. See `benchmarks/results/emulator-early-cache-replace/README.md`.

Timeline unknown-inventory label: playback startup now shows “checking audio” in the pinned sentence summary until the saved-audio inventory resolves, instead of presenting the unknown queue as zero. The loading detail also suppresses a queue count while checking. Host state tests pass; a cold-start emulator reached the settled queue but did not capture the transient label. The verified normal APK was installed on the dozing Moto without clearing data, but not launched. See `benchmarks/results/emulator-queue-checking-cold/README.md`.

Search result navigation: Android now exposes 50-result pages with Previous and Next, making matches beyond the original web and Android 50-result limit reachable without rendering every match. Search remains cancellable and counts all matches for each page. A 120-result silent emulator test navigated both directions and selected result 101. That test exposed and then verified a fix for offscreen sentence navigation into unmeasured virtual rows: the reader now jumps to the target row before refining its position. The normal APK passed build and package checks and was installed on the idle Moto without clearing data, but not launched. See `benchmarks/results/emulator-search-result-pages-verified/README.md` for scope and limitations.

Search paging follow-up: subsequent pages now reuse the full count from the same completed query and stop scanning when their bounded page is filled; a changed query resets to the first page. An emulator verified the query reset, and a separate two-chapter fixture selected match 101 in chapter 2 and displayed the correct sentence and timeline. See `benchmarks/results/emulator-search-page-query-reset/README.md` and `benchmarks/results/emulator-search-cross-chapter/README.md`. The verified APK was installed on the dozing Moto without clearing data, but was not launched there. The earlier description of recounting on every page applies to the preceding build.

Sky letter-name follow-up: the transcript mapper now admits uppercase abbreviations spoken as letter names only when a complete expanded pronunciation matches the original frontend output and the existing utterance-context check succeeds. The aligned parts share the displayed abbreviation's source range. A small host probe accepted `FBI`, `BBC`, `US`, `GPU` and `PDF` in specific contexts and continued to reject `JPEG`, `AI`, and a context-mismatched `The FBI` sentence. A silent emulator showed green marks for `FBI` and `BBC`; the verified normal build was installed on the dozing Moto but not launched. These CTC intervals are not independently validated speech boundaries. See `benchmarks/results/sky-lettername-probe/README.md` and `benchmarks/results/emulator-sky-lettername/README.md`.

Contextual article follow-up: Sky transcript matching now permits verified common pronunciations of “the” while still checking the complete utterance. A host probe and silent emulator covered `The FBI arrived.`; the recording showed separate marks on `The` and `FBI`, and captured the previously unobserved checking-audio timeline state. See `benchmarks/results/sky-the-variants/README.md` and `benchmarks/results/emulator-sky-the-variants/README.md`. The normal APK was verified and installed on the dozing Moto but not launched; audible timing and real-device behavior remain unverified.

Experimental cached-start timeline follow-up: an exact cached Sky hit now publishes its cache identity before the voice lock is acquired. While a retired preloader finishes its current sentence, the track marks that work as preparing and the remaining count excludes it when appropriate. Silent emulator runs exercised both a same-book seek replacement and successful completion of the in-flight sentence; see `benchmarks/results/emulator-early-cache-seek-states/README.md` and `benchmarks/results/emulator-early-preparation-completion/README.md`. The feature stays off by default. A short first sentence still ended long before the next sentence was ready on the translated emulator; audible continuity and physical-device behavior remain unverified.

Experimental cached-prefix follow-up: the opt-in early-start producer now queues a bounded contiguous sequence of exact-key cached Sky sentences before waiting for the voice lock, stopping at the first miss. A silent emulator queued two cached sentences while the third was in flight, and output began those two at adjacent frame offsets. A separate run resumed at the first miss. The third sentence still finished long after the two short cached sentences on the translated emulator; no audible continuity or physical-device result is established. The feature remains disabled by default. See `benchmarks/results/emulator-early-cached-prefix/README.md` and `benchmarks/results/emulator-early-prefix-miss/README.md`.

Experimental all-cached completion: when the bounded cached prefix covers all remaining narrated sentences, the producer now closes the queue without acquiring the voice engine. A silent two-chapter emulator showed final cached playback finishing while a cancelled earlier-chapter inference was still running; a separate run with both chapters cached paused at the armed chapter boundary and resumed into the next chapter. See `benchmarks/results/emulator-early-all-cached/README.md` and `benchmarks/results/emulator-early-cached-boundary/README.md`. The feature remains opt-in and neither test measures audible continuity or physical-device behavior.

Further experimental checks exercised a backward seek during a two-sentence cached prefix and captured emulator digital output. The seek replacement queued both cached sentences, but reference matching in the capture was too weak to establish acoustic continuity, and the third sentence remained slow to prepare. See `benchmarks/results/emulator-early-prefix-seek/README.md` and `benchmarks/results/emulator-early-prefix-audio/README.md`.

Desktop sleep timer: the reader offers the web app's 5, 10, 15, 30, 45 and 60 minute choices and chapter-end mode. Timed mode counts while playback is active; chapter mode gates queued PCM at the discovered boundary and waits for the device playback deadline before pausing. An ordered end marker covers the final chapter. Device pause calls run without holding the UI transport lock; after an in-flight call the worker reconciles any newer request. The desktop suite passed 143 tests (11 ignored), and two muted PipeWire boundary tests passed. An isolated AT-SPI test with muted PipeWire and a synthetic two-chapter book selected the chapter timer, observed the pause, resumed into the next chapter, and checked chapter navigation and the final boundary; see `benchmarks/results/desktop-chapter-sleep/README.md`. Timed controls have a separate smoke test in `benchmarks/results/desktop-sleep-controls/README.md`. ALSA null rejects pause; audible output, physical-device timing, timer edits near boundaries, keyboard navigation, and broader platform behavior remain unverified.

Android timeline accessibility: the chapter slider now supplies its visible progress and queue summary as a supplementary description. The AccessKit Android bridge maps descriptions to state descriptions on Android 11+ and appends them to the content description on older versions; it caches the SDK lookup. The 32-test host timeline harness, two bridge text-mapping tests, Android release check and APK asset/signature verification pass. APK SHA-256: `9d9b2be4a527d9a8165549da91d7d64891a49daae8a6f8a3d9be8cbb07122226`. Android node fields and actual TalkBack announcements have not yet been tested; the Moto was absent from ADB.

The [timeline description UI Automator test](../benchmarks/android-timeline-description/README.md) now builds to a verified dex archive. It checks the initial Android accessibility node and its updated description after a seek, with a fallback for older Android releases. It has not yet run on a device or emulator; use a disposable fixture book because seeking changes reading position and starts playback.

Build storage: Android and desktop Cargo invocations from within `rust-mobile` now default to the same target directory and disable incremental compilation, with environment overrides retained. After confirming no compiler was active, the retired 9.9 GiB Android-only target and 494 MiB shared debug incremental cache were removed; `rust-mobile` dropped from about 44 GiB to 34 GiB. Cargo metadata confirmed both defaults and an explicit override. The desktop smoke script used the shared directory and captured finite non-silent PCM; the default desktop suite passed 143 tests (11 ignored) without recreating incremental artifacts. Cargo invoked from outside `rust-mobile` requires an explicit target-dir override, as documented in the Android build instructions.

Android playback-head sampling: `getPlaybackHeadPosition` now runs outside the global audio monitor. A per-track epoch and sample ticket reject old-track and out-of-order results while preserving 32-bit wrap extension. The new host race test passed 30 repetitions; the related playback-control, presented-frame and job-fence host tests passed. The updated debug APK passed asset and v2 signature checks (SHA-256 `1c56339d6699534e1969e88b56d97bdf88d72e750b2519eb6d4f75d1c6d836ff`). This does not establish actual AudioTrack behavior, acoustic timing or device performance; no device was connected.

Desktop word timing: Phonon now has a persisted precise-timing switch. It defaults on to preserve the previous desktop behavior, and changes take effect on the next playback session so that switching it does not interrupt current audio. Off skips loading the aligner; the Leokani voice uses its own model timings and does not show this switch. The desktop host suite passed 144 tests (11 ignored), including preference persistence and invalid-data fallback. The control, actual model behavior and highlighting have not been verified interactively or acoustically.

Leokani contextual “it”: the native eSpeak mapper now recognizes its observed vowel-context flap while still requiring full-sentence reconciliation. The pinned frontend and real model mapped all words in “It is 2.5 meters.” with identical generated PCM, and ambiguous contexts still fail closed. The Rust suite and Android package checks passed; independently measured acoustic alignment and physical-device behavior remain unverified. See `benchmarks/results/leokani-contextual-it/README.md`.

Leokani percentage highlighting: native and web source mapping now retain the entire supported percentage, including its percent sign, when the full spoken expansion matches. Three real-model examples gained full word ranges with byte-identical generated audio; native and web tests and Android package checks passed. See `benchmarks/results/leokani-currency-coverage/README.md`. This does not establish acoustic boundary accuracy, seamless transitions, or physical-device behavior.
A silent Android emulator comparison also showed the percentage highlighted and removed the untimed-word warning for this fixture; see `benchmarks/results/emulator-percent-mapping/README.md`.

Leokani grouped timing investigation: a forced-CTC comparison of the existing four-sentence separate/primed listening pair estimated a shorter middle word-to-word gap for grouping, but also found model-versus-CTC word-end discrepancies of up to 470 ms. These are two model estimates, not human acoustic labels, and grouping remains experimental. See `benchmarks/results/leokani-primed-ctc-comparison/README.md`.

Compact inventory-checking status: the pinned queue line now shows `Checking saved audio…` while retained audio is unknown, then displays the actual queue and submitted-ahead counts. Duplicate checking text was removed from the scrolling status. Thirty-three timeline/queue host tests passed; a diagnostic delayed-inventory emulator capture showed both states, and the normal APK passed asset and signature checks. See `benchmarks/results/emulator-pinned-inventory-checking/README.md` for limits. The Moto was absent.

Playback-start investigation: a prior footer-only interpretation was incorrect. The recorded reading viewports are pixel-identical to a capture with the paragraph visible, and diagnostic paint bounds place the paragraph in view. A speculative follow change was reverted; see `benchmarks/results/emulator-follow-start-jump/README.md`. This does not establish broader startup, physical-device or acoustic behavior.

Leokani currency highlighting: native and web mapping now retain supported `$` and `€` symbols with the complete amount when the entire spoken expansion matches. Three real-model samples gained full word ranges with byte-identical audio, and a silent Android emulator showed `$1,000` highlighted. Native and web tests and Android package checks passed. See `benchmarks/results/leokani-grouped-currency/README.md`; acoustic accuracy, natural transitions and physical-device behavior remain unverified.

Chapter-preparation track performance: waiting-range generation now merges existing sorted sets without allocating a temporary tree. Twenty scheduler tests, including exact waiting membership through 20,000 simulated transitions, passed. Synthetic host scans improved in both all-failed and mixed cases; a silent emulator passed live queue and seek checks, and the normal APK passed asset and signature checks. See `benchmarks/results/preload-waiting-ranges/README.md` for measurements and limits. Phone frame time, audio continuity and physical-device behavior remain unverified.

Verified cached-start follow-up: on the current code, one translated-emulator run submitted the first retained sentence 1.092 s after Play versus 5.406 s in a separate normal-path run while the third sentence was in flight. Sampled exit and replacement-seek checks passed, and diagnostic hashes matched the first two cached PCM buffers and word-interval sets. One separate hash baseline had Google system-app crashes after temporary storage filled; no Narrator crash appeared in that buffer. The feature remains opt-in, and physical-device, audible, memory and broader voice/benchmark behavior need verification. See `benchmarks/results/emulator-verified-current-ab/README.md`.

Web partial word timing now recovers verified source ranges on both sides of a single unsupported token, matching the native fallback while retaining the incomplete warning. Real-model browser comparisons retained identical PCM, and a phone-width reader test showed both sides highlighted. The long-passage incomplete fixture was refreshed and offline migration tests passed. See [web results and limits](../benchmarks/results/leokani-web-partial/README.md); acoustic accuracy and physical-device performance remain unverified. The web shell is v107.

Desktop playback-rate groundwork: separate persisted playback presets now resample PCM and scale word/output frames together. Changing speed restarts the current sentence, and pitch shifts; seamless and pitch-preserving playback remain incomplete. The desktop host suite and a real-model null-output comparison at 1× and 2× passed. See [desktop playback-speed evidence and limits](../benchmarks/results/desktop-playback-speed/README.md). Android was not changed.

Desktop playback-speed selection now displays the six direct presets with a checked state, and supports the original bracket shortcuts; its panel explains the current restart and pitch limitations. An isolated null-output accessibility test selected a rate, changed it while paused, resumed, and verified persistence after restart. See [desktop speed results](../benchmarks/results/desktop-playback-speed/README.md). This does not verify audible quality or seamless changes.

Desktop timeline time estimates now apply the chosen playback rate to the default rough duration, without double-scaling measured output. The slider's accessibility description also includes the displayed position and chapter/remaining times. The 218-test host suite passed, and an isolated desktop test observed the accessible rough chapter estimate change from 2h 47m at 1× to 2h 13m at 1.25× for a 2,000-sentence fixture. See [test details and limits](../benchmarks/results/desktop-playback-speed/README.md). The Moto was disconnected; no Android build changed.

Android slider loading context: its accessible description now includes visible prepared, retained, remaining-time and active preparation information alongside position and known queue counts; seek previews remain concise. Sixty host timeline tests, the ARM64 release and no-default-feature check, APK asset/native-library and signature checks, and separate silent-emulator seek and live-queue checks passed. See [validation and limitations](../benchmarks/results/emulator-slider-loading/README.md). The Moto was not connected and TalkBack speech and audio remain unverified.

Leokani sentence-final timing: a [level-cutoff probe](../benchmarks/results/leokani-terminal-highlight-level/README.md) compared five existing and ten new contextual-G2P utterances with the separate CTC estimate. The tested RMS thresholds were sensitive to source level and produced both earlier and later endpoints relative to CTC on the held-out consonant endings. Neither estimate is acoustic ground truth; no production correction was enabled. Human labels, listening and phone validation remain needed.

Android model downloads: the settings sheet now gives all four download choices accessible, 44 dp-high buttons and disables them during installation. Settings and installation identities fence retained stale actions, and the reader cancellation control exposes an accessibility action. Host guard tests and Android release/no-default checks passed; the packaged APK passed asset, native-library and signature checks. An offline [emulator test](../benchmarks/results/emulator-model-download-controls/README.md) inspected the four controls and rejected a stale node after Settings was closed and reopened. Actual downloads, cancellation during transfer, TalkBack speech, physical touch and Moto behavior remain unverified.

Desktop live-speed groundwork: a default-off source-clocked converter prototype now exercises rate changes, underflow, logical chapter boundaries and fragmented input. A synthetic high-frequency probe exposed strong aliasing, so it is not connected to playback; real gate, device clock, audio quality and pitch preservation remain open. See [tests and limitations](../benchmarks/results/desktop-live-rate-groundwork/README.md). Desktop still restarts the sentence on speed changes.

Desktop live-rate gate groundwork now runs against the shared PCM ring and chapter gate in host tests, including interpolation lookahead, concurrent gate arming and ring wrap. The normal and experimental desktop suites, shared audio tests, Android release metadata check and an ordinary real-model/null-output playback smoke test passed. See [real-gate evidence](../benchmarks/results/desktop-live-rate-real-gate/README.md). The live converter remains disconnected because aliasing, pitch, presentation-clock integration and real-device behavior are unresolved; current speed changes still restart the sentence.

Android playback startup now shows a loading ring on the primary transport while retaining its Pause action; system-disabled animations leave it static. Seventeen status tests and Android release/no-default checks passed. A [diagnostic emulator check](../benchmarks/results/emulator-transport-loading/README.md) captured the ring and paused during a forced three-second hold; normal startup attempts did not capture the transient state. The normal APK was restored and verified (SHA-256 `fcab314fb5fa1dfd276afbd1d46387c222a322f1cad30c196d9d47e97f82c09b`), and regenerated packaging intermediates were removed. Physical touch, TalkBack speech, audio and the Moto remain unverified.

Recent validation: on a silent translated Android emulator, a 100-word synthetic sentence produced identical complete PCM and word-timing hashes through cached playback and the opt-in recent-long interruption path; 396- and 402-token cutoff cases took their expected paths. The 396-token case still took about 33 seconds from Play to first output on that emulator. This is not an audible-quality, human-alignment, or physical-phone validation, and the interruption remains off by default. See [the diagnostic results](../benchmarks/results/emulator-recent-long-digest/README.md).

Android queue visibility: while playing, the pinned chapter timeline now includes the count still to prepare, alongside handoff and submitted-ahead counts. A 320-pixel silent emulator capture showed the three counts without clipping after the line was split; its accessibility node reported the same values. Sixty-three host timeline tests, the ARM64 build and no-default check passed. The bounded cache remains different from the original web preload, and phone, TalkBack, large-font and audible behavior remain unverified. See [queue visibility validation](../benchmarks/results/emulator-pinned-remaining-queue/README.md).

Stopped preparation visibility: the chapter timeline now pins its remaining preparation count and cache-full state while the stopped preloader is active. A 1.75× font-scale, 320-pixel silent emulator run verified the visible waiting count and stopped, playing and paused accessibility descriptions; 64 host timeline tests and the ARM64 default/no-default checks passed. Cache-full rendering was covered only by host tests, and the longer status area still clips at this font size. See [validation and limits](../benchmarks/results/emulator-stopped-large-queue/README.md).

Large-text chapter details: on compact screens at 1.75× font scale and above, a collapsed status summary now ellipsizes to one line and expanding Details provides a larger bounded scroll viewport. A silent 320-pixel emulator run checked the 160-pixel expanded viewport, accessibility scrolling and collapse, plus stopped, live and paused queue states; the transport remained visible. Sixty-four host timeline tests and Android default/no-default checks passed. Actual touch scrolling, TalkBack and phone behavior remain unverified; opening details reduces the reading area. See [validation](../benchmarks/results/emulator-large-status-details/README.md).

Recovery and cache visibility follow-up: with the current normal APK, offline emulator tests exercised word-timing recovery from stopped and active playback and sampled a covered stale accessibility node; both passed without a reader crash. A separate small-cache diagnostic emulator reached capacity at 1.75× font scale and showed the pinned pending count and `Audio cache full`; the slider exposed the longer guidance. See [recovery](../benchmarks/results/emulator-word-recovery-parity/README.md) and [cache-full](../benchmarks/results/emulator-cache-full-visibility/README.md). Successful downloads, actual TalkBack speech, normal-capacity behavior, audible playback and phone behavior remain unverified.

Same-book playback-state comparison: the original web reader with mocked silent TTS and Android with local Leokani were paused on the same sample-EPUB prose sentence at 320 pixels. Android's zero sent-ahead count no longer takes a separate visual line while unprepared work exists; the complete count remains in the slider description. The sample capture gained a line of reading text. The web and Android progress figures differ because of the previously documented synthetic-title difference. Sixty-four host tests, Android default/no-default checks and the seek/pause emulator check passed. See [captures and limits](../benchmarks/results/reader-playback-same-fixture/README.md); this is not an acoustic comparison or a 9/10 usability assessment.

Android compact progress now names the chapter percentage and shows remaining listening time before the prepared count. Default and 1.75× system text checks at 320 × 640 passed on disposable Android emulators, including seek, pause, queue, and details actions. The web still counts a synthetic chapter title skipped by Android. The original web can continue preparing after its cache fills by evicting outside a protected window, while Android pauses stopped preparation at its byte limit. [Screenshots and test evidence](../benchmarks/results/android-chapter-progress-labels/README.md).

Android chapter preparation can now rotate farther-ahead audio once its bounded cache fills, keeping the selected sentence and its next nine protected from those evictions. A 24-sentence diagnostic emulator run finished preparation with 15 retained and logged ten initial playback cache hits with word timings. The standard APK passed stopped, playing, and paused timeline checks. Capacity can still pause preparation when the protected audio leaves insufficient space for another entry. See [capacity validation](../benchmarks/results/android-rolling-preload/README.md).

Android preparation history now gives formerly prepared audio its own track color and seek label. A reduced-cache emulator prepared 24 sentences with 15 retained, then showed and announced “Seek 15 of 24 · Prepared earlier” over the evicted section. The 82 timeline tests, five theme tests and Android build checks passed. About 3 GiB of regenerable host debug libraries and metadata were removed from the shared target to make build space, preserving the APK and desktop executable. [Validation and screenshot](../benchmarks/results/android-prepared-history-track/README.md).

Android remaining time now uses cached sentence durations from the current chapter and estimates the unknown remainder. Eleven pace tests, 82 timeline tests and Android default/no-default ARM64 checks passed. The standard APK was built on a separate temporary filesystem, verified and copied into the normal output location. On a silent emulator with 1.75× text, the stopped 24-sentence fixture reported 27 seconds at 1× and 14 seconds at 2× with all audio retained. The Moto was absent from ADB. [Validation and screenshot](../benchmarks/results/android-cached-duration-estimate/README.md).

Android now carries cached duration estimates through playback start and seek while the new worker checks audio readiness. A diagnostic emulator held that state open and reported 27 seconds on Play and 14 seconds after seeking to sentence 13. The standard APK was built and verified on separate temporary storage. The Moto was absent from ADB. [Validation](../benchmarks/results/android-duration-handoff/README.md).

Chotu and Paradee now take word timings from the durations their own models predict, on Android and desktop, so word highlighting needs no aligner download for them, including Hindi, French and Spanish. Against the CTC aligner on 306 English sentences (4,418 words), the median word-start difference was 16 ms for Chotu and 17 ms for Paradee, and the 99th percentile was 86 and 115 ms. Android and desktop also offer the two UK Chotu voices, Android can open or share an EPUB from another app, and desktop offers the same Chotu and Paradee speakers as Android. Checked on an arm64-translating emulator and a virtual Linux display; physical devices and listening quality were not checked.

mesm-tts replaces Chotu on Android and desktop, with all ten voices and Heart v4 as the default. Saved Chotu voices move to the mesm-tts voice with the same accent and gender. Note markers, tables, listings, contents, indexes and similar text stay on the page but are not read aloud; a note marker opens its note in a card. Checked on an arm64-translating emulator: each voice installed and loaded, and one played with word highlighting. Physical devices and listening quality were not checked.

Reader follow-up on a physical Pixel 10 Pro XL: a paused reader now uses under 3% of a CPU core, down from about 12%, by sampling the audio clock and the queue less often once a pause has settled. Player icons are cached glyphs instead of vector paths, which had added full-screen passes to every redraw; the main thread went from 22% to 19% of a core while words are highlighted. Saved speech holds 256 MiB instead of 32 MiB. A note that only says "See note 6" or "Ibid." also shows the note it points to. Auto lists the ten speakers and no longer offers a word-timing download that its voices do not need. Program listings keep their indentation, and search finds a phrase that a note marker interrupts. Listening quality was not checked.

Auto-scroll on Android and desktop now keeps the spoken line at the chosen position and glides to the next one instead of jumping when a sentence starts. In a 100-second emulator recording at 1×, each new line moved over about 0.8 seconds and at most 12 pixels per frame, and crossing two images took one two-second glide. With system animations off the line is placed at once. The Android app is versioned, published from GitHub on each push, and updates itself. Physical devices were not checked.
