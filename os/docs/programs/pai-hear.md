# `pai-hear`: hears: when somebody speaks, and the words

## What it owns

It turns the microphone's sound into lines of words: that somebody began to speak, what they have said so far, and when they ended.

- **The beginning.** 60 ms of speech begin a line, and it takes up to 300 ms from before that along. Sound that `pai-sound` marks as the lamp's own begins none, nor does sound of which nobody knows whose it is.
- **The end.** At each pause of 200 ms it asks `pai-mind` whether the person has finished, and waits for the answer. When nobody can say, the sound decides: an end-of-turn model and the quiet, or 600 ms of quiet alone.
- **The words.** It sends the sound to speech to text while the person speaks. A room's line goes to the faster reader (Parakeet), a line in a talk with the lamp to the better one (Nova). A room's line that turns out to be for the lamp is read again whole by the better one. If a live reading breaks, the line is read whole.
- **What goes with a line:** how loud it was over the room, how sure `pai-ears` is that a person speaks (`ears/somebody`), whose voice it is by a passing number (`voices/whose`, from `pai-same-voice`), and a mark on words of self-harm.

Every line is told, also one with no words. When `gate/senses` is shut, or silent for 1.5 s, it ends the open line without words and forgets its sound.

`hear2/line` and `hear2/turn` are said in place of `hearing/line` and `hearing/turn` only with the flag `--beside`, which compares it with the old voice; no unit gives that flag.

## What it never does

- It does not say whether a line was for the lamp. `pai-mind` does, on `call/verdict`.
- It does not hold, drop or change a line for what is in it.
- It does not open the microphone, or take the lamp's voice out of the sound. `pai-sound` does.
- It does not listen for the name or for "stop" in the sound. `pai-name` and `pai-stop` do. It only has the sound around a stop word read (`hearing/word`).
- It does not silence the lamp. `pai-speak` does that itself, by `hearing/turn`.
- It does not say who was in view. `pai-world` joins that to the line.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `call/pause` | event | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `ears/level` | – | `pai-ears` |
| `gate/senses` | kept | `pai-gate` |
| `mic2/audio` | – | `pai-sound`, `pai-voice` |
| `mic2/over_voice` | – | `pai-sound`, `pai-voice` |
| `name/heard` | – | `pai-name` |
| `relay/near` | kept | `pai-cloud` |
| `setup/language` | – | `pai-setup` |
| `speaker/played` | – | `pai-sound` |
| `stop/heard` | event | `pai-stop` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `hear2/line` | – | no program |
| `hear2/turn` | – | no program |
| `hearing/heard` | kept | `pai-mind`, `pai-world` |
| `hearing/line` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-memory`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `hearing/turn` | kept | `pai-light`, `pai-mind`, `pai-speak`, `pai-voice`, `pai-world` |
| `hearing/word` | event | `pai-mind` |

## Asks

| It answers | Asked by |
|---|---|
| `hearing/open` | `pai-control` |

## Its code and tests

- **Code:** `os/crates/hear`
- **On a lamp:** `os/deploy/product/pai-hear.service`
- **Tests:** beside the code
- **Run them,** from `os/`: `cargo test --locked -p pai-hear`
- **Scenes that check a topic it writes:** `answer-noise`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `first-unnamed`, `living-heard`, `reminder-asked`, `seam-tap-stop`, `task-long-talk`, `thought-busy`, `thought-hey`, `thought-lets-go`, `thought-reply`, `thought-welcome`, `words-of-harm`

<!-- /facts -->

## Rules to go

None listed. The register (`os/tools/rules-check/register/hear.tsv`) calls its fixed numbers plumbing, signal processing or a reflex. The audit of 24 Dec 2026 was made before this program.

## Run it alone

`alone.sh` doesn't know it: it needs sound and speech to text.

**With nothing but Rust,** from `os/`. The tests in `ear/tests.rs` run its whole loop on a real bus, with made sound and a stand-in for speech to text:

```sh
cargo test --locked -p pai-hear
```

**With a recording** (16 kHz, one channel, 16 bits, no header), to see which lines it opens and when each ends. No words and no service:

```sh
cargo run --release --locked -p pai-hear --example lines_of -- ROOM.raw
```

**With the other programs of a talk,** and no key, speaker or network: a developer's example has its questions asked aloud by the computer's own voices, and counts the answers that were lost. It starts the real `pai-sound`, `pai-hear`, `pai-speak`, `pai-mind`, `pai-act`, `pai-gate` and `pai-controls`, with a stand-in for speech to text, the voice and both models. From `os/`, with `/tmp/clips` and `/tmp/al` as folders of your choice (keep the second path short):

```sh
export F=pai-bus/sim-paths,pai-sim/sim-paths
export P="-p pai-mind -p pai-act -p pai-gate -p pai-controls -p pai-bus -p pai-sim -p pai-sound -p pai-hear -p pai-speak"
sh -c 'cargo build --release --locked --features $F $P --bins && cargo build --release --locked --features $F $P --example answers_aloud'
python3 tools/answers-aloud/clips.py /tmp/clips
target/release/examples/answers_aloud /tmp/al target/release /tmp/clips 1 --part 1/4
```

No scene runs the real `pai-hear`: in a scene `pai-sim` says its lines. `python3 os/tools/brain-v3-acceptance/run-scene.py cut-then-go-on` shows what the others do with them.

## Start reading here

- `os/crates/hear/src/ear.rs`: the loop. `serve` reads the bus, and `Ear` holds the open line. Its tests are in `os/crates/hear/src/ear/tests.rs`.
- `os/crates/hear/src/turn.rs`: when a line begins, pauses and ends. All its numbers are at the top.
- `os/crates/hear/src/reading.rs`: one line's way from sound to words, live and whole.
- `os/crates/hear/src/line.rs`: what is told of a line, on `hearing/turn` and `hearing/line`.
- `os/crates/hear/src/again.rs`: the second reading of a line that was called.
- `os/crates/hear/src/ear/called_beside.rs`: somebody calls the lamp while a radio plays or others talk.

The long page is [pai-hear.md](../pai-hear.md).
