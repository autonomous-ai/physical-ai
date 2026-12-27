# The test lamp's kit

How the weekend of 25 to 27 December put builds on the test lamp, recorded it and counted. Kept as it was used, not as a product: the scripts know one lamp, a trial switch and this folder layout.

**Paths:** `KIT` (default `~/lamp-kit`) holds `x/` with these scripts and `builds/`; `REPO` is a checkout. The Python ones use `~/lamp-kit`. They were made neutral for this branch and only their syntax was checked afterwards. They reach the lamp by `~/lamp-tools/dbda-ssh.sh` and take its turn by `~/lamp-tools/lamp-turn`; neither is here.

| folder | first look at | what it does |
|---|---|---|
| `switch/` | `stage6.sh`, `on7z2.sh`, `skills2.sh` | a green ARM64 artifact onto the lamp's disk; there, back and there again with the body masked and watched; all skills before the programs, in `/run` alone |
| | `unitdiff.py` | compares each unit's settings with the build's own |
| `record/` | `rec-trial7.sh`, `rec-mon.sh` | the bus in pieces of 45 minutes; the second without microphones |
| | `rz` | runs a count so that packed recordings read like plain ones |
| `sound/` | `over23.sh` | "Hey Lamp" over the lamp's own voice, by the mixer's own level |
| `count/` | `standing2.py`, `whyno.py`, `ends3.py` | lines that stand long, voices without a number, what ended a story. Numbers alone |

**What cost us most, so that you needn't find it again**
- `speaker/volume` is a share of the ceiling. Read the mixer before you write down a loudness.
- An empty `BindPaths=` in a drop-in clears `BindReadOnlyPaths=` too. Carry every mount over.
- `at_us` is the time since the lamp's start. To compare with a Mac's clock take `at_unix_ms`; that Mac was 0.4 to 0.5 s behind.
- With `pai-hear` stopped a sound like "stop" is a stop at once: nobody can read the words around it.
- A count that places nothing prints zeros. Look first at how much it read.
