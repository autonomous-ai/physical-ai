# Calibrating the arm from the app

For the team that builds the app and lampOS: what a "Calibrate the arm" entry
under Maintenance has to do, for a lamp whose arm program will not start.

Everything here already works from a terminal. `tools/arm-zero.sh` is the
reference: it does both ways below on a real lamp, and it prints and says every
text. A program runs it with `--json` ("Run it from lampOS", below).
`tools/arm-zero-test.py` runs it against five simulated servos and a
simulated hand on a Mac or a Linux computer, so nobody needs a lamp to try it
(`-v` prints what the user sees). The hardware team has the six moves as
animations, and a real video of them.

## What it repairs

A servo keeps a zero. When that no longer fits the arm, the folded arm reads a
wrong number and `pai-body` does not start. This is a stored number, not a
broken part. It happens, for example, when an arm was taken off and screwed on
again one hole further: then the shoulder reads a quarter turn off.

## When to offer it

- `lamp.health` has the item `body` with a message like "the shoulder at 1057 is
  round past the end of its range (1010 under folded 2067): a hand brings it
  back", and the arm already lies folded. A hand can't help there.
- The lamp keeps asking for its arm to be folded, and it is folded.
- Always under Maintenance, for support to point to.

## Two ways, the short one first

| | Quick repair | Calibration by hand |
|---|---|---|
| The user | folds the arm, takes the hands off, taps once | moves every joint to both ends, then folds the arm again |
| Corrects | the shoulder or the elbow, when one of them reads a quarter turn off | any joint, by any angle |
| Time | 20 seconds | about 2 minutes |
| In the script | `arm-zero.sh` | `arm-zero.sh calibrate` |

When the quick repair says "Nothing was changed", offer the calibration.

## The screens

| Screen | It shows | It goes on when |
|---|---|---|
| 1. Fold the arm | A picture of the folded lamp. "Lay the arm all the way down, and take your hands off." | the user taps Start |
| 2. Move every joint | The six moves, animated: lift the arm, turn the base, lay the lower arm over to the front, turn the head round, nod the head, lay the arm down. A tick for each joint that is done. | all five joints are done |
| 3. Fold it again | "Base and head straight, arm all the way down, hands off." | the user taps Finish, or the arm lies folded and still for 5 seconds |
| 4. Hands away | "The lamp starts its arm." Up to 2 minutes. | `pai-body` runs, or says why not |
| 5. The end | "Done", or the reason and what to do. A button that sends the numbers to support. | |

The quick repair is screens 1, 4 and 5.

**Both hands are on the lamp in screen 2, so the lamp has to speak.** It says
which joint is done and which are left, and repeats what is left when 25 seconds
pass without a "done". The app shows the same, but the user can't hold the phone.

## What the lamp tells the app

One line for each step, in the manner of `wifi.set`: the app starts it with a
`request_id`, and each line comes back with it. These are the lines that
`arm-zero.sh --json` prints, one JSON object each, without the `request_id`.

| `event` | Fields | For a person it says |
|---|---|---|
| `loose` | | "The arm is loose now. …" |
| `done` | `joint`, `left` | "base: done" |
| `waiting` | `left` | "still to move, to both ends: …" |
| `all_done` | said again while nothing happens, like `waiting`: at most 200 s apart | "Every joint is done. …" |
| `again` | `why`: `not_done` (with `left`), `moving`, `not_folded` and `not_straight` (both with `joint`, a list) | the owner corrects it and finishes again. Said again, too, while nobody is at the lamp |
| `set` | `joint`, `was`, `now` | "The shoulder read 1057. It reads 2067 again, …" |
| `numbers` | `text`: "For support: …" | the same line. Once: after `set`, else just before the last line. Not when it is refused before it has read the arm |
| `starting` | | "Now the lamp starts its arm." |
| `nothing_to_do` | | the last line: "All five joints already read right, …" |
| `up` | | the last line: "DONE." |
| `refused` | `why`, `loose` | the last line: "Nothing was changed: …" |

`joint` and `left` name the joints `base`, `shoulder`, `elbow`, `wrist`, `head`.

`refused` with `loose: true` means that the arm stays loose and `pai-body` off
("What must never happen", below). After a `set`, `why` says what was changed:
"The number is set, but the arm did not start (failed)."

## Run it from lampOS

```
bash arm-zero.sh --json              the quick repair
bash arm-zero.sh calibrate --json    the calibration by hand
```

- **As root, from a file.** It needs `bash`, `python3`, `systemctl` and `fuser`.
- **It asks nothing.** The owner's tap on Start is the "yes, it lies folded, and my
  hands are off".
- **Its standard output is the lines above.** Hand each on with the `request_id`:
  `success` for `up` and `nothing_to_do`, `failure` for `refused`, `starting` for
  all others. Anything else goes to the standard error.
- **Its standard input takes `finish` and `cancel`,** a line each.
- **It has to outlive the app and `pai-cloud`.** When its input or output is closed
  it goes on. That is no cancel: the arm may be in somebody's hands. So start it as
  a unit of its own, not as a child of the program that talks to the app.
- **One at a time.** A second one answers `refused`, "A calibration is already under
  way.", and touches nothing.
- **`/run/arm-zero.loose` is there while the arm may be in somebody's hands**, with
  where it lay before. While it is there, nothing else may start `pai-body` either.
- **Up to 29751 it speaks by itself,** through `pai-voice`'s say service, and says
  "tap Done in the app" where the terminal says "press Enter".
- **On Brain V3 it does not speak.** That service went with `pai-voice`, and `pai-act`
  takes a line only from the units on its list (`ActAskReply::PARTS`,
  `os/crates/msgs/src/brain_act.rs`). There the unit that runs the script says each
  step itself, from the lines above, with `pai_ipc::speak::Line`, as `pai-setup wifi`
  does (`os/crates/setup/src/wifi_change.rs`), and is added to that list. By reading
  the code on 31 Dec, not tried on a lamp with Brain V3.
- **It ends** within 15 minutes of `loose`, and 2.5 minutes for the arm's start.
  Exit code 0: set, and the arm runs. 10: nothing to do. Anything else: refused.

A calibration by hand, as a program reads it:

```
{"event": "loose"}
{"event": "done", "joint": "elbow", "left": ["base", "shoulder", "wrist", "head"]}
{"event": "done", "joint": "shoulder", "left": ["base", "wrist", "head"]}
{"event": "done", "joint": "base", "left": ["wrist", "head"]}
{"event": "done", "joint": "wrist", "left": ["head"]}
{"event": "done", "joint": "head", "left": []}
{"event": "all_done"}
{"event": "set", "joint": "shoulder", "was": 1057, "now": 2067}
{"event": "numbers", "text": "For support: build 28786, 1 starts in 48 hours, base 2025 (zero -661), shoulder 1057 for 2067 (zero -1740), …"}
{"event": "starting"}
{"event": "up"}
```

## What the lamp does

1. Refuses while an update is under way.
2. Stops `pai-body` and waits until nothing holds the servo port.
3. Reads all five servos. Where the shoulder or the elbow still holds and either
   reads more than 80 counts over its folded number, the arm stands: `refused`,
   "the arm is standing. Restart the lamp, so that it folds, and run it again.",
   and nothing is switched off, as the arm would fall. Otherwise it switches the
   torque of all five off and reads that back. Two readings 2 seconds apart must
   be within 6 counts.

   An arm that lies folded and reads that far over its number, held there by
   `pai-body`, looks the same by its numbers. From the app it is refused as well.
   At the keyboard `calibrate` asks whoever stands there whether it lies down.
4. Reads all five positions all the time. The way counts on past 4,095. A
   number that jumps by more than a hand can turn (400 counts, and 4,000 more a
   second) ends it: that servo has to be changed.
5. Says that a joint is done at the end of its way, never on the way there:

   | Joint, servo | Done at once at | Or, once it has gone no further for 1.5 s, from |
   |---|---|---|
   | Base, 1 | the stored width, at least 2,400, less 25 | the stored width less 60 |
   | Shoulder, 2 | 2,190 | 1,750 (the lower arm laid over to the front) |
   | Elbow, 3 | 2,600 | 1,100 (straight; the lamp never bends it further) |
   | Wrist, 4 | the stored width less 40 | the stored width less 330, 2,250 at most |
   | Head, 5 | the stored width, at least 1,630, less 25 | the stored width less 90 |

   In counts, 4,096 a turn. The stored width is register 11 less register 9,
   less 40, as the factory stores the ends 20 counts wider than it finds them.
6. On `finish`: hands off for 3.5 seconds. Then the arm must lie all the way
   down. That is the lower of its two rests, at the start and now: the shoulder
   and the elbow within 80 counts of it, and within 120 of the lowest they went
   while they were moved. How it lay at the start is no matter otherwise. The
   base and the wrist must point straight ahead within 250. `again` names the
   joint that is not down. After five times it stops: something slips there, and
   a number would not repair that.
7. Works out what is wrong. The shoulder and the elbow by their folded numbers
   (`--folded-arm` in `lamp.env`), when they are more than 80 counts off. The
   base, the wrist and the head by the middle between their two ends, when that
   is more than 120, 300 and 100 counts off. A joint that reads right is left
   alone.
8. Writes the new zero with the torque off: register 55 to 0, register 31 (two
   bytes, 0x800 for a minus), register 55 to 1. A servo that is still locked would
   read the new number right only until the power goes, so none is written to one
   that hasn't taken the 0. Then reads the zero and the position back. If they
   don't fit within 8 counts, it writes the old number again.
9. Starts `pai-body`.

The quick repair leaves out 4 to 6. It goes on only when the head lies within 150
counts of its folded place, one of shoulder and elbow reads a quarter turn under
its fold (1,024 counts, 57 more or less), and the other one is right within 80. No
arm can lie a quarter turn under its fold, so the number is wrong. One that reads
as much over it may just as well stand up: that is for the calibration by hand.

After a calibration by hand that was cut short, the arm may still be held up. The
quick repair then goes on only where the arm lies as it lay before that one, at
most 80 counts higher, whatever it reads. Otherwise it is `refused` with `loose: true`,
and `pai-body` stays off.

`lamp.env` and the servos' limits are never touched. The numbers before are kept.

## What must never happen

- **`pai-body` never runs while the arm is in somebody's hands.** With the
  shoulder a quarter turn off, an arm held upright reads as folded, and the
  program would start from there. So when the user cancels, closes the app,
  loses the connection or takes longer than 15 minutes, the arm stays loose and
  `pai-body` stays off until a calibration, the quick one too, has seen the arm
  lie folded again, or the lamp is switched off and on. That counts from the moment
  the servos let go, some seconds before `loose`: an arm lifted by then is loose,
  too. Cancelled before `loose` with the arm still lying there, `pai-body` starts
  again.
- **An arm that stands is never let go.** `pai-body` folds it as it stops, but it can
  also end with the arm up and the servos holding it.
- Nothing is written before all five joints are done and the arm lies folded and
  still.
- Never two programs on the servo port.
- The app never tells the user to pull the plug of a running lamp. If the arm has to
  be folded with the power off, it shuts the lamp down first.

## What has been tried

On a real lamp with Hardware V2, with the shoulder's zero set wrong on purpose:
the quick repair once and the calibration twice. Each time the shoulder read its
factory number again, and the lamp then raised its arm by itself. Its spoken
sentences came from recordings there. Through lampOS's own voice, one sentence has
been tried as the script sends it (the say service, `/run/lampos-say/say.sock`, build
21233): taken, and spoken in the lamp's voice. A customer has done the quick repair on
their own lamp, on build 28786. The rule that a joint is done only at the end of its
way has run on simulated servos only. On 31 Dec, through lampOS from the app's own
channel on two lamps with Hardware V2: the quick repair on both, and once by hand to
the last joint. That one was refused at the end, most likely because the arm lay a
little higher than at the start; since then the lower of the two counts, and `again`
names the joint. What holds `pai-body` off after a calibration cut short has run on
simulated servos only.
