# Timing-model cache transition

On 2026-11-12 a disposable silent Android 15 x86-64 emulator with ARM
translation, KVM and a 720×1604 / 280 dpi viewport ran the opt-in
`benchmark-sentence-cache` build, APK SHA-256
`c7397ce2270ed18b223b5faff2418a2c77d8c2357c61b464c0884b644dfc5995`.
Sky was installed through the app and the synthetic
`../emulator-sky-live/fixture.epub` was opened with precise word timing on.

With the timing model absent, stopped preparation retained one sentence
([capture](retained.png)). The existing local timing-model fixture was then
copied directly into the disposable app's private model directory while its
unaligned cache stayed in memory. The copied model and vocabulary matched
SHA-256 `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`
and `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.

On Play, the diagnostic [log](timing-log.txt) showed the first aligned-key
lookup missed the existing unaligned entry, followed by two validated word
ranges. The next sentence also missed and produced two ranges. A captured
frame showed an emerald word highlight on “Hello” ([image](word.png),
[three-second silent clip](highlight-clip.mp4)). Later diagnostic entries
showed seven and three validated ranges for the remaining sentences.

Directly staging the model bypassed the app's installer and restart flow; the
old install notice therefore remained visible. The normal APK was restored
afterward. This test does not establish acoustic alignment accuracy, natural
sentence transitions, installer races, or physical-phone performance. The
translated emulator's timing is not a Moto benchmark.
