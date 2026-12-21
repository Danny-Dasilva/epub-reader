# Sky clock-time transcript and chunking

The mapper now considers 12-hour clock forms with two minute digits, mapping
all spoken parts back to the same source range. It accepts them only when
the frontend's isolated candidate pronunciation matches the original and the
whole-utterance check also passes. Longer-than-280-UTF-16-unit sentences and
malformed or embedded clock forms remain unsupported. The stream splitter
also keeps a colon between digits inside the same ordinary chunk, avoiding an
artificial pause and extra inference at the clock time.

For `At 3:30 we left.`, the host Sky/eSpeak probe produced a merged
[CTC interval](corpus-alignment.txt) for bytes 3..7. With the same local
runtime and assets, [before](synthesis.txt) and [after](after-synthesis.txt)
the chunk change it generated 65,072 and 53,760 samples respectively; these
are different audio because chunking and inference changed. The earlier
[alignment](before-chunk-fix-alignment.txt) describes audio generated with
the undesirable split, and is retained only for comparison. The older corpus
fixture had no transcript alignment for this sentence. The tested frontend
accepted `3:30` but rejected `3:05` and `12:00` because the candidate did not
match its pronunciation.

The host used the unsigned CTC model SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
Nineteen focused Sky unit tests passed. These model intervals are not
independent word-boundary annotations, and sample counts do not establish
how the change sounds. Broader clock forms, listening, timing accuracy and
physical-device behavior need further validation.
