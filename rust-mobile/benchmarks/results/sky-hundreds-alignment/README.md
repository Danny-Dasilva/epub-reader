# Sky three-digit number alignment probe

The Sky transcript mapper now considers standalone integers from 100 through 999. It compares candidate cardinal readings, with and without “and”, against the frontend's isolated pronunciation and then checks the complete utterance. Every spoken component maps to the same original digit range. Leading zeros, larger numbers, embedded numeric forms and long sentences that might be split through a number still fail closed.

Host eSpeak accepted nine of ten sampled numbers (`100`, `101`, `110`, `120`, `125`, `199`, `200`, `240` and `999`) in synthetic sentences. `111` was rejected because its frontend pronunciation did not exactly match either candidate. Real Sky and unsigned CTC model runs produced one merged display interval for each tested source number: [101](101.txt), [125](125.txt), and [240](240.txt). Twelve transcript tests passed, including candidate mismatch, changed context and unsupported numeric forms.

These intervals are model estimates, not human annotations or proof of audible synchronization. They do not establish pronunciation or alignment accuracy across numbers, devices or voices.
