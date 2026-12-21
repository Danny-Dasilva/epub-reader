# Preloader cache focus

Stopped preparation uses an 8 MiB bounded in-memory sentence cache. Previously, cached speech for a different chapter or obsolete voice/input of the same book could leave too little room to prepare the newly selected chapter. When the active preloader replans, it now removes expired book entries and same-book entries outside the selected chapter, voice, input settings and forward reading position. Matching entries for the selected chapter and entries belonging to other live books remain. The cache budget has not increased; returning to a discarded chapter can require regeneration.

A host regression fills a small cache with prior-chapter, prior-position, incompatible voice/input, expired-book and other-live-book entries. It checks the exact surviving entries and that the reclaimed space accepts more current-chapter audio. All 14 sentence-cache and 16 preloader scheduler tests passed. The default ARM64 release and debug APK built and passed staged asset, archive and signature checks.

This does not provide full-chapter retention for chapters exceeding the budget. It has not been validated on a phone, through the rendered timeline, under memory pressure, or while changing chapters during an in-flight inference. No ADB device was connected.
