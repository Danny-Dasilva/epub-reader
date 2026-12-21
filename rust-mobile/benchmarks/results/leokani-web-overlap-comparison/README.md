# Sequential and fixed-overlap Leokani reference

The original web HTML-audio path attempts to start its next element near the previous element's end (its threshold depends on playback rate and frame scheduling). The current native audio path writes sentence buffers sequentially. This host-only comparison uses the existing five exact 1.05 generation-speed PCM16 references from `../leokani-seam-reference/`. `compare.py` concatenates them once and creates a second file by adding exactly 150 ms of the next reference over the preceding reference at each join. It does not reproduce browser scheduling, decoding, output latency, streaming mode or an Android device.

- [Sequential reference](sequential.wav)
- [Fixed 150 ms overlap reference](fixed-overlap-150ms.wav)
- [Measurements](report.json)

The four 150 ms overlaps contain no mapped word interval in this fixture, but each intersects the final nonempty model-token interval for 125 ms. No PCM16 sample clipped when added. The model word and token timestamps are estimates, not independently labeled acoustic boundaries, and the reference is already quantized to PCM16. A fixed overlap can still cover speech or create artifacts with other voices, rates and sentences. These files have not received a listening verdict; no production PCM, word timing or playback behavior was changed.

Run `python3 rust-mobile/benchmarks/results/leokani-web-overlap-comparison/compare.py` to reconstruct the files from the saved inputs. Before considering any production overlap, compare actual web and Android output against human-labeled word boundaries and listen across a broader corpus and target devices, including slow synthesis and pause/seek transitions.
