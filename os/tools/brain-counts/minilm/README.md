# It finds what you meant (MiniLM)

The MEMORY row "MiniLM" (#13101), counted. A 10 is: finds what you meant, also when you say it in other words.
`pai-memory` (the built binary, `--memory-days` and the product unit's switches) is given 49 invented kept things of
two invented people (Orla `p-a1…`, Bram `p-b2…`), waits until each has its vector, then asks 54 questions with
`{"op":"semantic","limit":20}`: the model's own ranking of the person's kept things, with no words or names list
beside it (that is the fused recall, counted in ../memory-same/).

```sh
# from os/ of this branch; the cargo shim and rrun pick the build Mac (the Mac Studio first while it has room):
cargo build --locked --release -p pai-memory --bin pai-memory
~/lamp-rows/v2/rrun 'python3 -I tools/brain-counts/minilm/meaning.py --binary target/release/pai-memory
  --model ~/models/minilm-l6-v2-models-2026-12-08 --out /tmp/minilm-base.json'
python3 -I tools/brain-counts/minilm/meaning.py --self-test     # the scorer and the data's own checks, no binary
```

The 8-bit build (`nine/sentence-made-8bit`) makes its model from the same `model.onnx` as it starts and runs it with
ONNX Runtime, so it needs `--runtime LIB`: `libonnxruntime.1.30.0.dylib` from Microsoft's
`onnxruntime-osx-arm64-1.30.0.tgz` (GitHub release v1.30.0), the SHA-256 that branch pins in
`crates/turn-end/src/fast.rs` (`bcc9110f…`; it refuses any other).

The run is void unless the start line says `semantic backend=local`, every request is answered `ok`, and every kept
thing has its vector (`semantic_vectors`, read from the store) within 300 s. It writes only `--out` and one temp
folder under `/tmp`, which it removes.

## The kinds

| Kind | n | What is asked |
|---|---|---|
| other_words | 20 | the kept thing in other words, no content word shared ("what am I afraid of" for "Orla is scared of heights") |
| names | 8 | by a name in it ("who is Tamsin"); two of Orla's kept things name Tamsin, one ask means each |
| old_day | 5 | a kept thing from 27 days back (the product keeps 30), asked with "a few weeks ago", "last month", "back then" |
| vi_to_en | 8 | a Vietnamese question for an English kept thing |
| en_to_vi | 5 | an English question for a kept thing said in Vietnamese |
| not_known | 8 | something never kept for that person (some kept for the other one: Orla's birthday, asked by Bram) |

Each known ask is marked right first (the meant kept thing ranks 1) and in the top 6 (a recall tells 6 entries).
A not_known ask passes only if nothing is found with a score above 0, the floor the product's fused meaning list uses
(`days.rs`); it is also marked below every right first answer's score (a floor could tell it apart in this run).

## Bars (written before any number)

| Kind | Bar (right first / top 6) |
|---|---|
| other_words | 16 of 20 / 19 of 20 |
| names | 7 of 8 / 8 of 8 |
| old_day | 4 of 5 / 5 of 5 |
| vi_to_en | 7 of 8 / 8 of 8 |
| en_to_vi | 4 of 5 / 5 of 5 |
| not_known | 8 of 8 pass (nothing above the product's floor) |
| 8-bit vs base | each kind's right first and top 6 within 1 of the base |

## What this does not cover

- The fused recall (words, names and meaning together) and what the voice tells: ../memory-same/ and the corpus kits.
- Exchanges (said lines): with exchange indexing on, the fused search ranks them too; `semantic` answers kept things
  only, and only kept things are planted.
- Scale: 49 kept things, 35 and 14 a person; the product compares with up to 200 a person.
- Spoken words: every question is typed, no hearing errors.
- Speed on a lamp: the ask times here are the Studio's (macOS, arm64), not a lamp's Linux on ARM.
