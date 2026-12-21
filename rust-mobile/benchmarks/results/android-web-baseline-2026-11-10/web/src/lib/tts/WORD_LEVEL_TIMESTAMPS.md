# Word-Level Timestamp Generation

This document describes the word-level timestamp system used for accurate word highlighting during TTS playback.

## Overview

The epub-reader uses a **character-proportional heuristic** to generate word-level timestamps from TTS synthesis. This approach achieves ~25ms mean drift and <50ms max drift compared to actual speech timing.

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        TTS Worker                                │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────────┐  │
│  │   Duration   │───▶│  Heuristic   │───▶│  WordTimestamp[] │  │
│  │  Predictor   │    │   Timing     │    │                  │  │
│  └──────────────┘    └──────────────┘    └──────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                    AudioSyncService                              │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────────┐  │
│  │   Playback   │───▶│    Word      │───▶│   UI Highlight   │  │
│  │   Position   │    │   Lookup     │    │                  │  │
│  └──────────────┘    └──────────────┘    └──────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

## Algorithm: `heuristicWordTiming()`

Located in `tts.worker.ts`, this function generates word timestamps based on:

### Input
- `text`: The sentence text to synthesize
- `totalDuration`: Duration predicted by the TTS model's duration predictor
- `pauseAfterPunctuation`: Extra pause after sentence-ending punctuation (default: 0.2s)

### Logic

1. **Split text into words** (whitespace-separated)
2. **Calculate character rate** = total characters / total duration
3. **For each word:**
   - Base duration = word length / character rate
   - Add pause after `.!?` (full pause)
   - Add half pause after `,;:` (clause pause)
4. **Scale all timestamps** to fit exact total duration

### Output
```typescript
interface WordTimestamp {
  text: string;    // The word
  start: number;   // Start time in seconds
  end: number;     // End time in seconds
}
```

## Timestamp Sources

The system tracks where timestamps came from via `timestampSource`:

| Source | Accuracy | Description |
|--------|----------|-------------|
| `estimated` | ~100ms | Simple character-weighted, no punctuation awareness |
| `tts` | ~25ms | Model duration + heuristic (this implementation) |
| `asr` | ~10ms | ASR transcription verification (future enhancement) |

## Integration Points

### Regular Synthesis Path
```
synthesize() → heuristicWordTiming() → { wav, duration, wordTimestamps }
```

### Streaming Path
```
predictDuration() → wordTimestamps → startStreamingPlayback()
                                            │
synthesizeStreaming() ─────────────────────▶│ (audio chunks)
```

The streaming path calls `predictDuration()` first to get accurate timestamps before audio starts playing.

## Files

| File | Role |
|------|------|
| `tts.worker.ts` | `heuristicWordTiming()`, synthesis with timestamps |
| `TTSWorkerManager.ts` | `synthesize()`, `predictDuration()` API |
| `PreloadQueueManager.ts` | Uses TTS timestamps in `createSentenceAudio()` |
| `AudioSyncService.ts` | Duration prediction for streaming |
| `types.ts` | `SentenceAudio.timestampSource` type |

## Why Not Attention-Based Alignment?

The Supertonic TTS model's cross-attention layers attend to **style embeddings** (50 vectors), not text. The text-to-audio alignment is implicit in the flow-matching process. Direct attention extraction for text alignment was attempted but didn't work because:

1. Attention targets style vectors, not text positions
2. The model uses 24 transformer blocks with alternating self-attention and cross-attention
3. Cross-attention blocks (5, 11, 17, 23) all attend to `style_ttl`

The character-proportional heuristic proved more accurate for this architecture.

## Performance

Validated on 10 test sentences:
- **Mean drift**: 24-27ms
- **Max drift**: <50ms
- **Word Error Rate**: 0%
- **Quality rating**: EXCELLENT

## Future Improvements

1. **Forced alignment**: Use Montreal Forced Aligner (MFA) or NeMo Forced Aligner (NFA) for even higher accuracy
2. **ASR verification**: Run Parakeet ASR on generated audio to verify/correct timestamps
3. **Phoneme-level**: Extend to phoneme boundaries for character-by-character highlighting
