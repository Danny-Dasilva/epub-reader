# Sky title boundaries and source ranges

The stream previously split after the period in titles, inserting a sentence
break between the title and the name. The reader now keeps `Dr.`, `Mr.`,
`Mrs.` and `Ms.` with a following word. Other sentence punctuation continues
to split as before. Transcript candidates for `Mrs.` and `Ms.` are accepted
only when the original and proposed expansion match the eSpeak pronunciation
both in isolation and in the full utterance. `Ms.` maps two spoken words to
the same source range, which is merged for display.

These host examples were synthesized at 1× with local Sky and eSpeak assets.
The real CTC model produced these title-to-name intervals:

| Phrase | Before | After |
| --- | --- | --- |
| Mrs. Smith waited. | 0.62–1.72 s | 0.64–0.96 s |
| Ms. Jones left. | 0.62–1.64 s | 0.60–0.92 s |

The raw aligner outputs are in the adjacent text files. Audio for direct
comparison is available for [Mrs. before](mrs-before.wav) and
[after](mrs-after.wav), and [Ms. before](ms-before.wav) and
[after](ms-after.wav). PCM envelope inspection also showed a long quiet
region in the before samples. The host ONNX runtime emitted duplicate-schema
registration warnings but both inference processes exited successfully.

Twenty-two Sky probe tests passed, including title source ranges, pronunciation
rejection, chunk boundaries and cancellation. These are synthetic examples;
the CTC intervals are not human annotations and the shorter gap is not a
perceptual quality rating. Other abbreviations, sentence contexts and Android
acoustic timing require further validation.
