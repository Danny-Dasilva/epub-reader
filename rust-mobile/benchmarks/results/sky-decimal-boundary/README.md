# Sky decimal boundary

The Sky frontend previously split `12.50` at the decimal point and inserted a sentence-boundary pause before the `50`. Periods between ASCII digits now remain inside the same synthesis chunk, as colons between digits already did. Ordinary sentence punctuation still creates a boundary. The displayed source remains unchanged; decimal word-level timing is still subject to the conservative transcript mapper and is not claimed here.

Twenty-five Sky frontend, streaming, transcript and model-tokenization unit tests passed. A streaming test verifies the inference requests and the exact boundary-pause lengths using simulated PCM. The host eSpeak frontend also returned the expected phonemes for `Dr. Smith paid $12.50, then left!`. These tests do not establish real Sky audio naturalness or phone playback, and they do not test every punctuation or number format.
