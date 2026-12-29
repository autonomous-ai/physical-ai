# It still knows after an update or a restart

The MEMORY row "It still knows after an update or a restart", counted: `pai-memory` (the built binary,
`--memory-days` as `os/deploy/product/pai-memory.service` runs it) is given an invented month, a fixed list
of reads is taken word for word, and the same reads are taken again after each way the program can stop.

```sh
# from os/ of this branch; the cargo shim and rrun pick the build Mac (the Mac Studio first while it has room):
cargo build --locked --release -p pai-memory --bin pai-memory
~/lamp-rows/v2/rrun 'python3 -I tools/brain-counts/memory-same/same.py --new target/release/pai-memory --old OLD_BINARY
  --model ~/models/minilm-l6-v2-models-2026-12-08 --out /tmp/memory-same.json'
python3 -I tools/brain-counts/memory-same/same.py --self-test     # the compare and the lost-write check, no binary
```

`OLD_BINARY` is `pai-memory` built the same way from `first/brain-v3-lamp` `8a9fa58543` (a second worktree at that
commit, `cargo build` from its `os/`; on the same Mac it lands in `~/rbuild/<that worktree's path>/os/target/release/`).
`rrun --dry` in each worktree says which Mac it picks; both binaries and the model must be on that one.

`--model DIR` is the product's MiniLM (`model.onnx`, `tokenizer.json`); same.py gives both binaries
`PAI_MEMORY_SEMANTIC_MODEL` and the two SHA-256s of `os/deploy/product/pai-memory.service` (A at `8a9fa58543` reads the
same switches), and the run is void unless each binary's start line says `semantic backend=local`. Without `--model`
memory says it has no model and serves by words. `vector_wait_us` (how long a read waited for the model) is dropped
from the compare; the reads that carried it are counted as `model_served_reads`. It writes only `--out` and its own
temp folders under `/tmp`, which it removes.

## Bars (written before any number)

| Case | What happens, ten times | Bar |
|---|---|---|
| a | a clean stop (SIGTERM) and a start | 10 of 10 snapshots identical to the first |
| b | `kill -9` while idle | 10 of 10 identical |
| c | `kill -9` with a write in flight in a burst of writes (the power goes) | 10 of 10: the store opens, the snapshot is identical, every acknowledged write is there word for word, nothing else of the burst is there but the one write in flight |
| d | a new version and the way back: the store planted by the old build (A), opened by head (B), which also writes a row only it knows (`left_there`), then by A again | 10 of 10: B reads what A read, and A reads it again after B |

A miss is the first differing field (its JSON path, the two values). The run is void, not a pass or a miss, if the
UTC day changes during it (day reads would move) or two snapshots of one running process differ (a read that is not
stable on its own can't be counted).

## What is planted

Three invented people (`p-a1…` Orla, `p-b2…` Bram, `p-c3…` Cyrus) and the room (`everyone`), over the 24 days before
today: exchanges each day, kept things, a wish asked of the lamp from then on (`asked`, in the person's rules scope), a
correction (`remember` with `replaces`), one kept thing forgotten (`forget` by id), and room lines. Case c writes its
burst to a fourth person (`p-d4…`), whose scope no snapshot read touches, so a burst never changes the snapshot.

## The snapshot

For each person and the room: `status`; `kept`, and `kept` of their rules scope (the wishes); `recall` whole, by
words, by one day, by a span (`day_from`/`day_to`); `search` by words; `recall` `with_room`, and `with_room` +
`fused` (meaning); `session_open`; `about_me`. Answers are kept as JSON, compared field by field.

## What this does not cover

- `memory/page`, `memory/today`, `memory/week` and the plain pages: they live only on the bus, and every memory
  service names its callers (`pai-thought`, `pai-mind`, …), which the kernel says off a lamp's systemd unit; a shell or
  a Mac is refused. The bus test seam (`test-seam`, `bind_for_test`) is in-process only, not in a built binary. The
  count uses the store's own socket (`--socket`, one JSON line per request), as `tests/release_pair.rs` does.
- Meaning search runs on the product's MiniLM since 29 Dec (`--model`). The 28 Dec result below ran without it: the
  `fused` reads were words and names only.
- `kill -9` is a crash of the process, not of the machine: what SQLite handed to the OS survives it. A real power cut
  drops the OS's unwritten pages too; that needs a lamp or a VM pulled mid-write.
- Built and run on macOS (the Studio), not a lamp's Linux on ARM with its eMMC.
- The day boundary is `--utc-offset-minutes 0`, not `--zone system`, so a day read can't move with the Studio's zone.

## Result, 28 Dec 2026 (Mac Studio, macOS)

B = `first/brain-v3` `9c660b5e32`, A = `first/brain-v3-lamp` `8a9fa58543` (the lamp branch's head: what a lamp runs
now, so the build an update from head rolls back to; its store lacks head's `left_there` table, so the way back meets
a file the older build never made). 108 reads, 75 KB of answers per snapshot.

| Case | Same |
|---|---|
| a clean stop | 10/10 |
| b `kill -9` idle | 10/10 |
| c `kill -9` mid-write | 10/10, integrity `ok`; 5 to 28 writes acknowledged before each cut, none lost; the write in flight was kept in 1 of 10 cuts (round 5) and gone in 9 |
| d head reads the lamp build's store | 10/10 |
| d the lamp build reads it again after head (and head's `left_there` row) | 10/10, integrity `ok` |

## Result, 29 Dec 2026 (Mac Studio, macOS, with the meaning model)

B = `first/brain-v3` `9c660b5e32` (this branch's same.py), A = `first/brain-v3-lamp` `8a9fa58543`, both built through
the cargo shim on the Mac Studio (`leo@mac-studio-robots.local`), both with MiniLM `minilm-l6-v2-models-2026-12-08`
(SHA-256s checked). Each start line said `semantic backend=local`; 16 reads per snapshot (the `fused` ones) carried
`vector_wait_us`. All 16 `fused` reads and the 4 `session_open` reads differ from a run without the model (one more
run, 1 round each, 5 of 5 same). 108 reads, 152 KB of answers per snapshot.

| Case | Same |
|---|---|
| a clean stop | 0/10: `fused` "lantern" for Orla, `entries[32]` |
| b `kill -9` idle | 0/10: the same read |
| c `kill -9` mid-write | 10/10, integrity `ok`; 5 to 28 writes acknowledged before each cut, none lost; the write in flight was gone in 10 of 10 cuts |
| d head reads the lamp build's store | 0/10: the same read |
| d the lamp build reads it again after head | 0/10: the same read, integrity `ok` |

The one miss: the planted process answers Orla's `fused` "lantern" read with her correction ("Orla's bike is red now",
kept, id 105) at `entries[32]`; after a restart in a, b and d that kept thing is not in the answer, and every later
restart answers like the first (no other read moves). In c, where the burst writes come before each cut, it stays.
A restarted on its own store does the same, so it is not head's change. Within one process the read is stable (taken
again 8 s later, same). Why a restart drops it is not found here.
