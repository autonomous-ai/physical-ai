# Bus count

Whether every message on the bus reached every reader, in order and on time, and whether every question to a service got its answer: the 24
topics and services of the page's drawing, in the situations a lamp is in. The programs are the lamp's own and are not changed: the kernel is
asked what each of them sent and took (`strace`, so Linux alone).

| File | What it does |
| --- | --- |
| `play.py BIN FOLDER` | Starts the virtual lamp and plays a quiet lamp, one that talks, one that dances, and then ends each of 16 programs and starts it again |
| `count.py FOLDER` | Follows each message to each reader and prints a `ROW` line for each topic. It reads the workflow's `plays.tgz` too, without unpacking it |
| `lamp.sh END` | On a lamp: how many messages came on each topic and how many were missed, until END, and what each publisher lost for each reader. It counts; it keeps nothing of what a message says, and a topic or a look that got no answer is said as that. `count.py --lamp FILE` adds it to the rows |
| `test_count.py` | The counter on a record of its own: one taken, one never taken, one with no room, one late, one out of order, one unanswered; and `lamp.sh` with a `pai-bus` that refuses everything |
| `plan.json` | Which build, how many machines and plays, for the workflow |

In CI: push a branch named `bus/count-WHAT` with `plan.json` filled in (`.github/workflows/lampos-bus-count.yml`).

**Right** is: every reader that listened as the message was sent was seen to take it whole, once, in order, within 200 ms (the bus page asks a reader to
look at least that often) or the message's own lifespan when that is shorter; for a service, the asker took its answer inside the limit it gave.
Said apart, and no loss of the bus's: what a program had not taken yet as it was ended.

**What it can't tell.** The virtual lamp has stand-ins for the eyes, the ears, the voice, the name, the stop and the air, so what those programs
lose shows on a lamp alone: `pai-bus drops` there reads each publisher's losses for each reader since it started. `strace` is one process that
every program waits for, so an age here is never better than a lamp's own. It asks about sends, receives, binds and starts alone, and writes to
memory: with every file opened and closed asked about too, 42,000 calls a second, all programs stood still together for up to 120 ms, and that
read as `pai-world` being late (25 Dec). Which connection is whose isn't asked: a reader that took a message was sent it, and what the other
sends returned is said of the readers that didn't. With two such readers at once it can name the one for the other.

The virtual plays behind the MEMORY rows `memory/recall`, `/people`, `/week` and `/today` (25 Dec, head `578b828612`) are kept in `plays-51860549590/`: the artifacts counts-0 to counts-7 of CI run 51860549590 (lampOS bus count, `bus/count-19`), as `gh run download` gave them on 29 Dec; ages and counts only, no words.
