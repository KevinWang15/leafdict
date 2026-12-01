# Offline spelling in Leafdict

For a dictionary lookup, a useful correction must lead to an installed headword. One word also gives little context for deciding between valid alternatives. This is why a correction previews results rather than replacing the text being edited.

## Why this implementation

- [Spellbook](https://docs.rs/spellbook/0.4.2/spellbook/) reads embedded US English Hunspell data. For an unfamiliar spelling it supplies candidates using English spelling rules, including sound-alike substitutions. The English dictionary is initialized once and shared; its optional full-word-list n-gram scan is disabled for interactive lookup.
- The independent installed-word ranker uses edit distance first, then the frequency ranks published in [ECDICT](https://github.com/skywind3000/ECDICT). Spellbook candidates must be installed headwords too. Both lists contribute to the choices. Only agreement on the first eligible candidate allows an automatic preview, and a word recognized by Spellbook is never automatically replaced. Imported terms remain available through the installed-word index even if Spellbook doesn't recognize them.
- [SymSpell](https://github.com/wolfgarbe/SymSpell) cuts candidate-search work by indexing deleted prefixes. Leafdict instead keeps one sorted index of installed English headwords, sharing distance calculations across common prefixes. This avoids storing deletion variants of every imported headword. No relative speed claim is implied.
- A contextual model could help with phrase errors such as choosing between two correctly spelled words. That is not the task here. Shipping a model and inference runtime would be worth reconsidering if a candidate outperforms this baseline on single-word accuracy, latency, and package size.

## Evaluation

Using the same bundled entry dictionaries and the same [400 isolated misspellings](https://norvig.com/spell-testset2.txt):

| Lookup policy | Expected spelling visible | Auto previews | Correct previews | Wrong previews |
| --- | ---: | ---: | ---: | ---: |
| 0.3.14 installed words only | 262/400 | 186 | 154 (82.8%) | 32 |
| 0.3.15 with Spellbook | 263/400 | 136 | 126 (92.6%) | 10 |

These are the shipped policies, **not** a comparison at equal coverage. The gain is mostly fewer unwanted redirects, not higher overall recall: 28 fewer correct automatic previews as well as 22 fewer incorrect ones. A user can still pick suggestions manually. Exact lookups remain authoritative. Warm release-build end-to-end lookup p95 was about 15.5 ms on the Linux test machine; that's not a Windows or macOS latency claim.

To reproduce, download the test set as a text file and point the opt-in test at it:

```sh
LEAFDICT_SPELL_TESTSET=/path/to/spell-testset2.txt cargo test --release --locked evaluate_lookup_policy -- --ignored --nocapture
```
