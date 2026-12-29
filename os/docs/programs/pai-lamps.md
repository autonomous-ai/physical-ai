# `pai-lamps`: the lamps on one network, talking

## What it owns

The lamp's word to other lamps on the same network, and theirs to it: UDP on `LAMPS_PORT` (7756), the physical LAN only. Open to every lamp on it: no keys, no pairing, nothing signed.

- **Who is here.** It says its boot and its name at its start and every 30 s, answers a lamp it meets for the first time, and says goodbye when it stops. A lamp not heard from for 90 s is forgotten. The names are on `lamps/near`.
- **A line.** What a mind asks it to say goes out five times, 0.25 s apart; a lamp it is meant for answers with a receipt. One that comes in is told once, on `lamps/heard`. While the program that is to read it (`pai-thought`, from the next step) is not reading, a text is neither taken nor receipted, so its sender is not told that this lamp got it.
- **"I'm speaking now".** From `voice/saying` and `speaker/played` it tells the others that this lamp speaks, again every 5 s while the speaker plays, and once it stops, for how long. Each frame has a number, so one that comes late is left alone, and each "speaking" holds 15 s unless said again (no lamp believes one longer, whatever it says), so a lost end, a killed program or a dead voice end by themselves. A flood of frames on its port is not stopped by the program: its unit gives it a low weight, so that it comes last when the processor is short. That leaves two things: the network's own cost in the kernel, which no unit's weight reaches, and that a flooded `pai-lamps` loses true frames as well, so the lamp then hears another lamp as it does today. A lamp takes at most 90 such frames a minute from all lamps together, and one talking sends about 12: about eight talking at once fill it. No words go out, private or not. What another lamp tells is on `lamps/speaking`, each "speaking" as often as it is said, and `pai-mind` ends one not said again for 15 s, so a `pai-lamps` killed, begun again or hung leaves nobody speaking; words sent beside are not read. It stops saying so when the speaker says the ask ended, on a person's stop, or when something of the voice or the speaker was lost; after such a loss, an answer that goes on sounding is told again.
- **When its name sounds.** While "Hey Lamp" (or another call of the name, as `pai-name` knows them) sounds in what it says, the frame says `name`: a yes or no and nothing of the words, reckoned from the sound played so far as `pai-name` reckons its own voice. Never for a private read. In that time another lamp takes neither the word nor its sound as a call by itself: its mind asks whom the line was for, and wakes if nobody can say.
- **With words, for one comparison only** (the feature `compare-words`, which takes the virtual lamp's naming with it, so no lamp's build can have it): each piece's words go too, never a private read's, and the other lamp hands them on `lamps/speaking` and holds them nowhere.
- **A person's stop** ends what was asked before they said it, and nothing begun after: that is not said to the other lamps again, and once nothing else is being said they are told this lamp stopped speaking.

## What it never does

- It decides nothing: not what to say, nor to whom.
- It does not hear a person's words. It learns from `hearing/turn` only that someone spoke.
- It does not move the lamp or light it.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-lamps
```

Two of them talking on one computer: `os/tools/brain-v3-acceptance/run-lamps-wire.py`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `hearing/turn` | kept | `pai-hear` |
| `speaker/played` | – | `pai-sound` |
| `voice/saying` | event | `pai-speak` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `lamps/heard` | – | – |
| `lamps/near` | – | – |
| `lamps/sent` | – | – |
| `lamps/speaking` | – | `pai-mind` |

## Services and actions

| It answers | Asked by |
|---|---|
| `lamps/ask` | – |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/lamps/src/main.rs`](../../../os/crates/lamps/src/main.rs).
- **On a lamp:** no unit of its own
- **Tests:** beside the code
- From `os/` run `cargo test --locked -p pai-lamps`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Start reading here

- `os/crates/lamps/src/link.rs`: the frames, receipts and limits, with no socket. Begin with `receive` and `know`.
- `os/crates/lamps/src/speaking.rs`: what this lamp says of its own voice, and what it takes of the others'.
- `os/crates/lamps/src/program.rs`: the bus side and the loop; `net.rs` whom it listens to.

On a lamp: not yet. It has no unit among the product's and is in no update.
