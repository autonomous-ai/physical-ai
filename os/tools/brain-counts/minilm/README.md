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

## Result, 29 Dec 2026 (Mac Studio, macOS)

Base = `first/brain-v3` `7de9657a9b`; 8-bit = `nine/sentence-made-8bit` `0daaaf52da`. Both built through the cargo
shim on the Mac Studio (`leo@mac-studio-robots.local`), both with MiniLM `minilm-l6-v2-models-2026-12-08` (SHA-256s
checked by memory), each start line `semantic backend=local`; the 8-bit one with ONNX Runtime 1.30.0's dylib from
Microsoft's GitHub release (its pinned SHA-256 matched; kept at `~/models/onnxruntime-osx-arm64-1.30.0/` there).

| Kind | Base: first / top 6 | 8-bit: first / top 6 | Bar |
|---|---|---|---|
| other_words | 18/20 / 20/20 | 18/20 / 20/20 | met |
| names | 8/8 / 8/8 | 8/8 / 8/8 | met |
| old_day | 4/5 / 5/5 | 3/5 / 5/5 | base met; 8-bit misses right first (3 of 5) |
| vi_to_en | 0/8 / 2/8 | 0/8 / 2/8 | missed |
| en_to_vi | 1/5 / 1/5 | 1/5 / 1/5 | missed |
| not_known | 0/8 pass | 0/8 pass | missed |
| 8-bit vs base | | each kind within 1 | met |

- The same kept thing ranks first for 51 of the 54 asks in both builds. The 8-bit's one lost right first: "a while ago
  I got rid of something that floats" puts Bram's move (0.122) over his boat (0.119); the base had it 0.116 over 0.112.
- Other words missed first: "which food gives me a reaction" ranks Orla's coffee over her shellfish allergy (rank 2);
  "what is my trade" ranks Bram's old boat sale over his clock repair (rank 2). Old day: "who did I say I owe money
  to" ranks Quill's ladder first, the debt second (both builds).
- Another language: the model (all-MiniLM-L6-v2) is English. A Vietnamese question ranks the person's Vietnamese kept
  things first (scores 0.40 to 0.64, higher than most right English answers) whatever it asks; an English question
  never finds a kept thing said in Vietnamese but by chance ("did I get a bicycle" at 0.06, rank 8).
- Not known: every one finds something above 0, so under the product's floor each is a hit (top scores 0.06 to 0.17
  in English, 0.47 for the Vietnamese one). Below every right first answer: base 3 of 8, 8-bit 7 of 8; that number
  rides on the run's lowest right first score (0.116 base, 0.197 8-bit, the "floats" ask above), not on the model
  being better at saying no. Right first answers scored as low as 0.12, so no single floor keeps them all and drops
  the not-known ones.
- Ask time (the Studio, one question embedded, 49 kept compared): base p50 3.9 ms, max 14.9; 8-bit p50 1.9 ms, max 8.3.
- Seen while building the count, not a miss of the count: the newest kept thing's vector is found at once but not
  written to `semantic_vectors` until the next keep (`Local::settle` runs on a keep); finds alone never write it, so
  a restart before another keep embeds it again. The count waits for all vectors but that one.
