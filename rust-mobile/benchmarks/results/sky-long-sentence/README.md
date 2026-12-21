# Sky long-sentence streaming

Sky playback previously stopped when a whole sentence exceeded 2,000,000 PCM frames. The player now buffers up to 480,000 frames for its existing whole-sentence alignment and streams longer sentences through the existing bounded queue. A streamed sentence has no asserted word timings; when precise timing is requested the appropriate timing warning is shown. Streamed audio is not inserted into the sentence cache. The chapter preloader still declines sentences above its alignment limit, which allows normal playback to synthesize them.

Host validation: 59 bounded-stream, transport and cancellation tests passed, including 2,200,000 ordered simulated frames; 24 Sky tests and 29 timeline tests passed. The production Android release native library and debug APK were built. These tests do not establish real-device sound quality, absence of audible gaps, or accurate word highlights on streamed sentences. No ADB device was present during this validation.
