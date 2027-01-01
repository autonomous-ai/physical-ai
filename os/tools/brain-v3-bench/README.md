# The A/B bench

Part of [Brain v3](../../docs/brain-v3.md)'s proof: the third proof, "the A/B bench on the main test lamp". It sets today's build (A) against Brain v3 (B) on a real lamp, with the real voice and lines played aloud. For each line it records:

- the turn's end;
- the first sound;
- whether the answer was played, held or cut;
- whether what was said holds what the line asks for;
- the act the line asks for: a light change, a look, or a reminder that is set, comes due and is said once.

The output is one table, A against B.

    os/tools/lamp-lock.sh lamp-XXXX run <you> <session> "A/B bench" -- \
      python3 -I os/tools/brain-v3-bench/bench.py run --lamp lamp-XXXX --trial /opt/pai-brain-trial \
        --order A,B,A,B --out bench-out
    python3 -I os/tools/brain-v3-bench/bench.py table bench-out
    python3 -I os/tools/brain-v3-bench/bench-test.py

`round --arm A|B --pai-bus PATH` plays one round on whichever arm the lamp is on now, with no switch.

## The 20-minute live test

`live` is Brain v3's continuous real-use test on the main test lamp. Every 20 minutes (`--every`) it plays one pass of `lines.json`'s `live` lines, on whichever arm the lamp runs, without switching:

- the time;
- the light, warmer and cooler in turn;
- a reminder in two minutes, waited for and said once;
- a look;
- a Hermes task, with the person's "Yes, go ahead." played once the lamp has read it back and gone quiet. It is followed for 180 s: the offer, `tasks/run` and its outcome, or today's hand-over and news.

    python3 -I os/tools/brain-v3-bench/bench.py live --lamp lamp-XXXX --out live-out

Each pass is read by the same lamp-side reader as the bench, from `pai-bus record-all` on the lamp (by default the copy in `/opt/pai-brain-trial`). So Brain v3's acts count from the contract's `robot/outcome`, and today's from the voice's lines:

| act | today's voice (A) | Brain v3 (B) |
|---|---|---|
| light | `light/state` changed | `light/state` changed |
| reminder | `pai-actions`' "set_timer/set_reminder: done" | a `robot/outcome` with `did` for `set_reminder`/`set_timer` |
| look | the voice called `take_a_look` | a `robot/outcome` from `body` with `did` for `move.look_left`, `look_right`, `look_up`, `look_down` or `look_at_face` (the mind's moves, named `move.<move>` by the contract). Its cause is this line's `hearing/line` id, or its ask is an act (`<decision>-a<n>`) of the mind's decision on this line. The voice's chat door gives the mind a line id that is not on `hearing/line`, so there the decision is this line's when it was published in the line's window; a decision of the line before that comes late would be taken for this line's. An idle look of the body's own stays in the counts but is not the line's look |
| task | "asked for start_agent_task", "task N handed over", "task news told" | done on a `robot/outcome` from `tasks` with `did` for its `tasks/run` goal (`what: run`). It is this line's when its ask is an act (`<decision>-a<n>`) of one of the mind's decisions on the line or on the person's yes, or its cause is one of those two lines. The chat door's decisions are tied by time, as for a look. A `cancel`, or another task's outcome, isn't counted |

One row a pass goes to `live-out/live.tsv`, with:

- the start;
- the pass;
- the arm, from `state` on the lamp: B when `pai-mind` is active;
- PASS, CHECK or VOID;
- a short cell for each line, ending `(robot/outcome)` when B's actor did it;
- the parts' restarts, health, and hearing: `open`, `muted` or `private`, from `voice/mute` and `voice/privacy`;
- why a pass is void;
- the design against the lamp, as five counts: `flowing`, `silent`, `no_publisher`, `no_reader` and `not_yet` (below).

Each pass's verdicts are also kept as `live-N.json`. A live test started again in the same folder adds to it: the pass numbers go on, and an older `live.tsv` keeps its rows under the new header.

**PASS** means every line was taken and answered aloud, said right where words are expected, and its act done, with the reminder said once. A held answer passes, as the voice may hold one. A turn heard and left silent (`no answer`) fails, and so does an answer with nothing on `voice/said` where words are expected.

**`robot/outcome`'s writers move over one by one.** Each act is read from both columns whatever the arm, so until an actor writes its own outcomes, B's acts count from the same lines as A's: `pai-actions`' "done" lines and `light/state`.

**A reminder comes due where `schedule/due`'s `pending` rises.** The topic is the schedule's state, said every second (kind latest), so a message on it alone is not a reminder come due.

**A task under B says how far it went**, from the mind's `tasks` acts on `mind/decision` and from `pai-tasks`' outcome:

| cell | what happened |
|---|---|
| `task none` | the mind asked nothing of `pai-tasks` for this line |
| `task prepare refused: CODE` | `pai-tasks` refused the offer, such as a `pai-tasks` that doesn't take `pai-mind` yet |
| `task offered, not run` | it was read back, and no yes started it |
| `task run refused: CODE` | the yes was taken, and `tasks/run` refused |
| `task run, no outcome yet` | it was started, and its outcome didn't come within the 180 s |
| `task did`, `task failed CODE`, `task dropped CODE`, `task cut` | its `robot/outcome` |

Only `did` is done. `live-N.json` keeps the steps as `task_asks` and `task_ended`.

**The design against the lamp.** Each pass compares every topic link the design expects (who writes, who reads) with the lamp. The design is read from this checkout's docs by [brain-v3-design](../brain-v3-design/README.md), so run the live test from the branch's tip. The lamp's side reads who sent on each topic from the pass's recording, and who listens and which programs run from `pai-bus info` and systemd when the pass ends.

| count | a link where |
|---|---|
| `flowing` | the writer sent in this pass, and the reader listens |
| `silent` | both are there, and the writer sent nothing in this pass |
| `no_publisher` | the writer isn't running, a program the design doesn't name as a writer sends in its place, or the topic isn't on the bus |
| `no_reader` | the reader has no listening socket on it. On a kept topic it may read the value when it needs it, which the bus doesn't show: `no_reader_maybe` in `live-N.json` says how many of these there are. A kept topic that the running reader's code names (the design's `named`) is read when needed: it counts as `flowing` or `silent`, marked `when_needed`, and `read_when_needed` in `live-N.json` says how many |
| `not_yet` | the design itself says "not yet" or "later", and it isn't there |

`live-N.json` has every link's state, the contract's version and the commit the design was read at, so a change in the counts can be traced to its links. If the docs' tables can't be read, the live test says so when it starts and its passes run without the counts. Links that only say how today's code does it aren't counted, nor are the asks. A count can move because the design did: compare `contract` and `commit` first.

**The recording must outlast the pass.** `record-all` stops for good at its size limit, 64 MiB unless told otherwise. lamp-dbda writes about 0.3 MB a second, so a pass reached that limit after 212 s, before its look and its task, and the task read `none` with nothing recorded. The limit now follows the round's length (1 MB a second, at most 2 GB, and leaving 2 GB of the lamp's disk). A line whose window the recording didn't reach reads `not recorded`, its act isn't judged, and the pass is VOID with the lines named.

**`NOT CALLED` is a missed call, not a quiet answer.** The voice heard the line's words and held its answer because it found no call word in them and no conversation going on (`PAI_SIMPLE_CALL`). The line never reached the mind, so its act says nothing about Brain v3: it is counted apart, in `live.tsv`'s last column `missed_wake` and named in `why`, and the pass's result is the called lines' alone. So is a task's yes held the same way (`yes NOT CALLED`, named as `task (its yes)`): the line is judged up to the yes, and its act isn't. A pass whose every line was missed, or that has no lines, is `NO CALL`, since there's nothing of the build's to judge. `yes NOT CALLED` is the same for the task's yes. `held` alone is any other reason, such as the lamp's own echo.

**The room each pass played in is marked beside its result.** `live.tsv`'s last two columns, `room_db` and `frames_lost`, and the round's JSON `room`, come from `pai-name`'s own minute lines over the pass. They give the median of each minute's median loudness in dB full scale, the loudest minute's 99th percentile, and the frames `pai-name` lost. Under the owner's rule (15 Dec), the quiet-room number decides and a noisy one is reported beside it. So a pass in a loud room is never read as a quiet-room result. On the main test lamp on 21 Dec, the room was about −64 dB in the morning and −12 to −26 dB from 11:00, with the 99th percentile at full scale.

**Some lines in each pass are played as a case** (#11876, the PM's c7907629237), by `room_sound.py` beside the bench (hear-m2's) when it's there:
- `far`: one line in every pass, played quieter, as a call from across the room.
- `busy`: two lines over a bed of talk, once an hour by `room_sound.busy_due`, since the office is one room for sound.
- `heldout`: a call in one of the kept Hey Lamp set's voices that training never saw, in place of the bench's own voice. No person's own voice is played in the office (the PM's 17:12 on #12233). It stays off until its clips are on the Mac that plays the passes.

Each case turns with the pass number, so every line meets each in time, and no line carries two. `played` keeps each case's line with its own start and end, not the bed's, so the wake counts and the exclusion list read it like any played line. `live.tsv`'s last column, `cases`, gives each case's line: how the voice took it (`NOT CALLED`, `played`, `held`, `cut`), the cut, and the seconds from the line's end to the lamp's first sound. It holds no words. Without `room_sound.py`, every line plays plain and `cases` is empty.

**Restarts** are the change in the parts' `NRestarts` since the pass before (`total N` on the first pass), so a restart shows in the pass it happened in.

**A pass takes the lamp's own lock** (`lamp-lock.sh try`), renews it every 4 minutes while it plays, and releases it. A live test stopped with `kill` removes the pass's recording and releases the lock first, as Ctrl-C does; `kill -9` leaves both. A pass whose lock was taken by someone else while it played is VOID, and so is one that failed in any way; the next pass runs as usual. When someone else holds the lock, such as the A/B bench, the pass is VOID: "the lamp's lock is held". The nap hour and a lamp that can't hear also void a pass. `lamp-lock.sh` reaches `<lamp>.local` with `PAI_SSH`. If the lamp's host key is kept under its address, add `-o HostKeyAlias=<address>` there.

### A line played as a case (`room_sound.py`)

The PM's c7907629237 (#11876, 21 Dec): the live test plays some lines as the hard cases a person's day holds, since the product owner no longer runs test sessions. `room_sound.Player(voice, rate).play(case, text, clip=None)` plays one line on the iMac and gives its start and end:
- `plain`: the `say` voice, as always.
- `busy`: four other `say` voices talking about everyday things underneath, never the lamp's name. They start 1 s before the line and stop 1 s after it, each 16 dB under the line, so about 10 dB under it together: a conversation one desk away. The office is one room for sound, so `busy_due` lets a pass play it at most once an hour.
- `far`: the line played 11 dB lower, a call from 2.5 m against the desk's 0.7 m. On 1 Dec the product owner put calls from across the room out of the wake model's scope ([name.md](../../docs/name.md)), so these rows are measured, not held to the 95%.
- `heldout`: a "Hey Lamp" clip in one of the kept set's voices that training never saw, then the rest of the line in the `say` voice. The clips are taken in turn from `~/heldout-calls` on the iMac (or `PAI_HELDOUT_CALLS`). No person's own voice is played in the office (the PM's 17:12 on #12233), so its rows say "held-out voice", never "real".

The levels come from `say`'s own output, not from a measurement at the lamp: the pass's `room_db` says what the lamp heard. To hear a case on the iMac:

    python3 -I os/tools/brain-v3-bench/room_sound.py try busy "Hey Lamp, what time is it?"

Its test, `room-sound-test.py`, checks each case's commands in order, without playing anything. It checks that the room stops even when the line fails, the held-out clips taken in turn, that the room's talk never holds the name, the levels, and the hour between busy rooms.

## How a run goes

The bench runs on the Mac beside the lamp, and the lines are played from that Mac's speakers with `say`. Each round goes like this:

0. **Before anything changes**, the bench checks that `barm-steps.sh` is in the trial folder (`--trial`, such as `/opt/pai-brain-trial`, holding the build's ten binaries and its script) and that `pai-bus` there can run. An artifact's copy may need `chmod 0755`. The trial folder stays between rounds, since `back` removes only `bin` under it, so remove it by hand after the bench.
1. **The guards.** In the lamp's nap hour no line is played. Before each round the bench reads `voice/mute` and `voice/privacy` on the lamp. A lamp that is muted, or not permitted to listen, voids the round, and the table says why.
2. **The switch.** To go to B, the bench runs the trial's own script, `barm-steps.sh on DIR`, then `barm-steps.sh check`. If the check fails, it runs `back`. To go back to A, it runs `barm-steps.sh back`, and a run that stops partway always ends on A. After a switch the bench waits 90 s before the first line: in the first rounds, the first line after a switch was not taken (#11876).
3. **The recorder.** `pai-bus record-all` runs on the lamp for the round. By default it is the copy in the trial's folder, since the B build carries `pai-bus` as a tool. Its file is under `/var/lib/pai-bench`, which only root can read (0700).
4. **The lines.** Each line in `lines.json` is played. The bench waits until the lamp has spoken and been quiet for 1.5 s. After the reminder line it waits until the reminder is due.
5. **The reading.** `lamp_side.py` runs on the lamp as root and reads the round there:
   - the recording;
   - the voice's and `pai-actions`' journal lines for the round.

   It prints only verdicts, times and counts. When the run ends, the round's recordings are removed from the lamp, unless `--keep` is given.

**Nothing people said leaves the lamp.** What was heard is compared on the lamp with what was played, and only a share comes back (`heard_pct`). What was said is checked on the lamp against the line's `expect`, and only a verdict comes back (`said_ok`) with a count (`said_n`). The test checks that no words are in the output.

## What each line reads, and where

| field | read from |
|---|---|
| `request`, `turn_end_ms` | the voice's "request N heard W words, the last T ms after the line ended": the first such line within 1.5 s before to 8 s after the played line's end |
| `first_sound_ms` | the turn's end plus "first answer audio N ms after the words were heard" |
| `outcome` | "its answer is played", "its answer is held back", "K of its answer's W words were played, … before it was cut", `no answer` when the turn was heard and nothing was sounded, or `not taken` when no turn was heard |
| `said_ok` | `voice/said`, each answer whole: the voice says an answer a piece at a time, each piece only its own words and the last marked finished, so the pieces are joined up to the finished one. The request's own words, or, when they carry no request (the mind's words), every finished thing said before the next played line. The time must name the hour, by digits or by word; other lines must hold one of `said_any` |
| light | `light/state` changed after the line |
| look | A: the voice called `take_a_look`. B: the body's `did` for one of the mind's looks, tied to this line as above. `act_by` says which |
| reminder | set: `pai-actions`' "set_timer/set_reminder: done", or a `robot/outcome` with `did` for one. Due: `schedule/due` within `due_within_s`. Said once: within 30 s of it coming due, every saying the lamp sounded is one event. The events are each "(local reminder)" audio line of the voice's fixed line, any "delivery N: said" beyond those, and `voice/said` words holding the reminder's words from any other request. A `did` say on `robot/outcome` caused by a reminders impulse, or the `did` of an ask whose id begins `due-` (the mind's, since 24 Dec), is the same saying as an event within its act's time (from `at − took_ms` to `at`, give or take 2 s). With no such event, it's a saying of its own. So a double say by two routes counts 2, with or without outcomes. `said_by` gives each route's count, with the skill's "Done: say: spoken" alongside |
| what was named | Beside `said_ok`, numbers and names only, so a failing check can be told from a wrong answer without words: `said_from` (the bus names that said it, such as `voice` or `mind`); for the time, `lamp_hour` (0 to 23 on the lamp's clock at the line's end, from its `date +%z`), `tz_min`, and `hours_named` (per answer: 1 to 12 from a clock time or an hour's word, 0 to 23 from "HH:MM"); for `said_any` lines, `named_expected` (how many answers held one); for posture, `stands_named` (per answer, `standing` or `folded`, as `says_posture` reads them) |
| posture | `said_ok` is checked against `body/posture`'s `stand` when the line ended, if it was said in the 3 s it lasts: standing or rising wants "stand"/"upright", folded or folding wants "fold"/"tucked"/"lying"/"down", and the other stand's words must not be said. A word with "not" up to two words before it, and no stop between, doesn't count. B's `pai-posture` writes it and A has none, so under A `posture` is null and either word passes. The cell shows `body/posture: standing` or `none` |
| `outcomes` | each `robot/outcome` in the line's window, counted by actor, act and how it went (the contract's topic: B's actors write it) |

The voice is the same program in A and B, so its lines read the same way in both. B's acts are read from the contract's `robot/outcome` (`docs/brain-v3-contract.md`).

## The due reminder said once, across the switch

`lines.json`'s `carry` is a reminder set as the last line of each A round that a B round follows. It falls due five minutes later, during the B round. The B round's recorder is running by then, because the switch and its wait take about two and a half minutes. The B round waits for the reminder first: until 45 s after it is due, before its own lines. Its row, `carry-due`, gives:

- `result`: said once, not said, said N times, or not due. Counted from the finished things said on `voice/said` that hold the reminder's words.
- `impulses`: the `reminders` skill's impulses on `skills/impulses` (a build before 24 Dec).
- `outcomes`: the `robot/outcome`s whose `cause` is one of those impulses, or whose ask begins `due-`, by actor, act and how it went.
- `consumer_said`: the times the voice's own due-reminder route said it ("reminder id N delivery N: said"). With both routes on, a reminder said twice shows which said it.

If the reminder would fall due less than 20 s after the B round's recorder started, the row is void.

The summary line counts the carried reminders that were said once. A carried reminder that B never says stays on the lamp's list and may be said after the run, under A.

## What the first rounds taught (#11876)

- **Other lamps in the room answer "Hey Lamp" and cut the test lamp's answers.** A cut shows as `cut K/W` in the table. Play the lines out of the other lamps' hearing, and leave a person's mute alone: `--call` can't single one lamp out, since the voice takes only "Hey Lamp" or "Lamp ơi" as a call (`PAI_SIMPLE_CALL`, [name.md](../../docs/name.md)), and a line with any other name is held. Each round keeps the call it played, as `call`.
- **The first line after a switch was not taken.** The bench waits after a switch, and a line nobody took shows as `not taken`, not as slow.
- **The lamp keeps no copy of its words.** `voice/said` is an event, so it is read from the round's recording.
- **Times run from the end of the played line** to the lamp's first sound.

## The wake trial (`wake_day.py`)

The PM's (c) on #11876 (21 Dec): a retrained name model goes in place of the installed one on the main test lamp, with `pai-name --name-model` and no new option. The live test keeps playing its calls. The go or no-go is two numbers against the targets: **at least 95% of calls heard, at most 1 false wake a day**.

    while :; do wake_day.py --lamp lamp-XXXX --live OUT --from 2026-12-21T15:00+07:00 --tally candidate.jsonl; sleep 300; done

- **The journal holds well under an hour of these programs.** On the main test lamp, `pai-name`'s and `pai-voice`'s rows began at 09:46 when read at 10:17, because the journal is rotated by size (tests-9674 on #12142). So reading and judging are apart.
  - **Every 5 minutes, a run reads.** `wake_side.py rows FROM` returns what the two programs logged since the last read: each hearing's start and score, each shadow line's time, score and class, and `pai-name`'s starts. It also returns when both programs' rows begin in the journal (the later of their first rows; the system and user files rotate apart), the time read, and the running model's SHA-256. The read is added to the tally file.
  - **Then it judges.** The judged spans are those the reads cover with no gap. Each ends a minute before its last read, so a wake's shadow line has been written. It also ends at the newest saved live pass, because a pass still running hasn't saved its calls; they're judged on a later run.
  - **Gaps are said:** if a read's programs begin after the last read, the journal rotated past those hours. They're said, never counted as misses.
  - **Voided passes are left out.** A pass that voids after it began playing keeps no `played`, so its calls can't be told from other wakes. Its time is left out, from its start in `live.tsv` to when its `live-N.json` was written, and the hours left out are said.
  - **Other bench runs:** calls played by any other run on the lamp during the trial (an A/B in its own folder, a scene) wake it outside the `--live` folders, so their wakes count as false. Pass each such folder with `--live`, or run nothing else on that lamp during the trial.
  - **One tally per model.** If a span holds two models, the reader says so. `--no-read` judges a tally without the lamp.

- **Calls played:** each live pass keeps the lines it played in `live-N.json` (`played`: ids and times on the lamp's clock, no words). A call is heard when `pai-name` said "heard its name" with its hearing beginning from 0.5 s before the line to 1.5 s after its end. A missed call is counted by its best near hearing (0.8–0.9, 0.65–0.8, 0.5–0.65, none).
- **Wakes outside a played call:** each is matched by its score to the voice's name-words shadow line, which says only how the line's words began.
  - `greeting_lamp`, or a greeting then "Lam" or "Lamb", is a person's call (#9697).
  - `ok_lamp` ("OK Lamp") is counted apart: the rule refuses it, but the model heard the name where a person said it.
  - Anything else is a false wake, and so is a wake with no shadow line (`no_line`: no line was judged with it at its start).
  - One known overcount: the voice's rule takes a filler before the greeting ("uh, hey Lamp") as a call, but the shadow has no class for it (`other`), so it counts as false. Such lines were rare in the 7 Dec probe.
  - This needed `PAI_NAME_WORDS_SHADOW=on` for `pai-voice`, which build 3 no longer has. So from build 3 on every such wake counts as false, and the reader says so, until it reads `call/verdict` instead.
- **The verdict, over the hours seen:** heard under 95% is a no-go. Within a day, a second false wake is a no-go. Over more than a day, the rate decides. Short of a day seen with neither, it's "not yet". The 95% bounds are printed beside each number (Wilson's for the share heard, Poisson's for false wakes a day).
- **The comparison:** run one loop with the installed model's tally until the swap, then one with the candidate's, `--from` the swap. If `pai-name` restarted inside a span, the reader says so.
- **On the lamp:** `wake_side.py` runs as `lamp_side.py` does (`sudo -n python3 -I -`). It reads only the journal of `pai-name` and `pai-voice`, keeps nothing, and returns times, scores, classes and the running model's SHA-256.

### The negatives' exclusion list (`wake_exclude.py`)

The PM's (a) on #11876 (21 Dec 11:06): the retrain's negatives are hours of `mic2/audio` recorded on the main test lamp, replayed offline through `pai-name check`. A stretch that may hold a call can't be a negative. The same 5-minute `wake_day.py --tally` loop keeps what's needed: the lamp side also keeps when each of the voice's lines had its words back, and when one was let out as a call (request numbers and times). Then:

    wake_exclude.py --tally negatives.jsonl --live OUT --from 2026-12-21T11:05+07:00 --to 2026-12-21T14:05+07:00

This prints, in Unix ms on the lamp's clock (the recording's own), the merged stretches to leave out, and what each holds:
- the installed `pai-name`'s hearings, at its bar or near it, 10 s each side;
- each line the voice knew as a call:
  - let out as a call, or the name alone: from 40 s before its words came back to 10 s after;
  - a call found partway into a line: from 10 s before the line began to 10 s after its words came back.
- each line the live test played, 10 s each side;
- a live pass whose calls aren't known, whole: one voided after it began playing, or one from a `bench.py` before #12142, which kept no play times (pass 29's reminder call scored 0.24, so no hearing covered it);
- any hour no read covered, whole.

It also prints the counts of each kind, and the minutes left out and kept. `--near-pad-s 3` pads near hearings 3 s each side instead of 10 s (Hear 2's rule for the midday negatives, #11876 c7901889856: they are the room's hardest sounds, and 3 s still covers a call's own "Lamp"). `--bar-only` leaves them in.

Two limits:
- **Cut the recording by each frame's wall-clock time, never `at_us`.** The stretches are Unix ms. Programs' `at_us` bases differ on these lamps (`name_*` against `voice_*` were 21603.9 s apart on 10 Dec), so cut by the frame's `at_unix_ms`, or by the recorder's receive time.
- **A call missed by both the name model and the words stays in.** If `pai-name` scored it under 0.5 and the words didn't open with the call, no record marks it. Pass 29's reminder call (#11876 c7901282475) scored 0.24 and began on room sound; it was left out only because the bench played it. A person's call like that would be taught as "not a call". Most such calls would hide among the lines with no words (218 of 366 lines, 09:50 to 10:40). Only the words check, after the trial, catches them.

Its test, `wake-test.py`, uses made-up journal rows. It checks:
- calls heard and missed by near band;
- a person's call against each kind of false wake;
- a shadow line matched by its score and used once;
- a read's rows: times, scores and classes, from its FROM;
- reads every 5 minutes judged up to the saved pass, a rotated journal leaving a gap rather than misses, nothing judged before a pass is saved, and two models said;
- a voided pass's time left out, and its span read from `live.tsv` and its file;
- windows summed, with gaps said;
- a run reading on from the last read, and `--no-read`;
- the verdict at each boundary and its bounds;
- the real calls: a line's start kept, each call's class at the bar, near or missed, a call well into a line at its own hearing and listed once, a request number used again after a restart, and a played call and a pass's call;
- the recording day's windows: a recording's blocks cut at their own times with a gap as silence, overlapping segments' blocks taken once, each hearing's window and its label (`called`, `not_called`, `no_words`, `no_line`), a window written with its row and not written twice, and a run stopped part way stopping its recorders and leaving no segments; the room's sound kept as unbroken parts listed as the gate reads them, a gap ending a part, and a low disk beginning no part and ending the run early;
- candidate 3's inputs: bench windows told apart by request and by play time, a request used again after a restart, a second try, the lists written only to a private folder, a dry run writing nothing, and only the recorder's files (windows and parts) taken from the lamp's tar;
- the wake gate: two models through a stand-in `pai-name` on all three sets, the same file name in two sets, a call heard by its highest score, the verdict's three states, a bar not measured, and a table from output already run;
- that no words come back.

### The real calls, as positives (`wake_positives.py`)

The PM's 16:12 backlog (#11258, 21 Dec): the next wake candidate needs real calls as positives. On the main test lamp, 2 of 11 real calls that afternoon scored 0.53 and 0.57 against 0.95 to 0.99 for the rest, and played sets don't show that miss. The same tally keeps where each line's speech began: the voice tells a line's speech at its confirming moment (`its line's speech at the confirming moment: spans_ms_before=…`, `line_speech.rs`, always on), and the line began its oldest span's start before that. Then:

    wake_positives.py --tally negatives.jsonl --live OUT --from 2026-12-21T11:05+07:00 --to 2026-12-21T14:05+07:00

This prints each real call, in Unix ms on the lamp's clock, with its source and how the installed `pai-name` heard it:
- `person`: a line the voice let out as a call or took as the name alone, from where its speech began, for 2.5 s;
- `partway`: a call found partway into a line. It begins at the best hearing in the line up to when the voice knew it, or 2.5 s before then if there was none. Its line isn't listed again (by request number and time, since numbers start again when the voice restarts);
- `played`: a call the live test played;
- `pass`: a call inside a live pass that kept no play times, which is the bench's, not a person's.

Each call is `bar`, `near` or `missed`, from its best hearing between 0.5 s before it and its end. A line whose start wasn't logged, as in reads from before this, or one whose older spans were dropped, is `no_start` and can't be cut. `--json` adds the counts. A call that both the model and the words missed isn't listed: nothing on the lamp knew it was one.

### The recording day's windows (`wake_windows.py`)

The PM's 17:12 on #12233 (21 Dec): real calls become candidate 3's positives through a recording day on the main test lamp, narrowly. Only the few seconds around each name event, heard or near, are kept, on the lamp's own machine in the wake data folder. Nothing is uploaded, posted or played aloud, and each window is labelled from what came of it. On the lamp, as root, with `wake_side.py` beside it:

    python3 -I wake_windows.py --out WAKE_DATA_DIR --hours 8 [--min-free-mb 2048]

- **How it records:** `mic2/audio` in one-minute segments (`pai-bus record`), each running 30 s into the next, so no sound falls between them. A segment is cut once the next one has ended and the journal has logged its lines' verdicts.
- **What it keeps:** for each `pai-name` hearing at the bar or near it, the sound from 1.5 s before it began to 3 s after, as `w-<began_ms>.wav` (16 kHz mono). Each window also gets a row in `windows.tsv`: its span, label, the hearing's kind and score, the voice's request, every hearing inside it, and the milliseconds the bus lost in it.
- **The room's sound, kept whole** (the PM's 09:06 on #12238, 22 Dec: the product owner's rule is to keep all the data, with privacy in a later pass):
  - each segment's span goes into `part-<first_ms>.wav`, up to 20 minutes of unbroken sound;
  - each closed part is a row of `starts.tsv`: the file, its first and last frame (the lamp's clock) and the milliseconds the bus lost in it;
  - a part also ends where the recording broke;
  - these are the office hours `wake_gate.py --office` measures false wakes on. 16 kHz mono is about 115 MB an hour.
- **The disk:** its free space is read before each part. Under `--min-free-mb` (2048), no part is begun and no segment recorded, and the run ends as at its hours.
- **What it deletes:** each segment as soon as it's cut, keeping its last 1.5 s in memory for the next one's first window. The sound stays in the parts.
- **On any stop** (the hours done, the disk low, an error, Ctrl-C or `SIGTERM`), it stops its recorders, closes and lists the part in hand, and removes `.segments`. A `.segments` left by a run killed outright is removed when the next run starts, and it says so. A part open when a run was killed outright isn't listed, so the gate never reads it.

The label comes from the voice's lines up to 20 s after the hearing began:
- `called`: a line let out as a call, or a call found partway into a line;
- `not_called`: a line held because it had no call word and no conversation was going on;
- `no_words`: a line held because no words were heard in it;
- `no_line`: none of these.

The windows overlap the live test's calls. To tell a played call from a person's, join `windows.tsv` with `live-N.json`'s `played` times; both are on the lamp's clock. About 70 name events an hour came in the midday hours of 21 Dec, so about 10 MB an hour.

### Candidate 3's inputs (`wake_inputs.py`)

The PM's 19:04 on #12233 (21 Dec): this step brings the recording day's windows from the lamp into the wake data folder on the office machine. It tells the bench's calls apart from people's and writes the lists Hear 2 trains from. It's root-only on both ends, and nothing goes to any shared place. On the office machine, as root:

    wake_inputs.py --lamp-ssh SSH --remote-dir /var/lib/pai-wake-windows --live LIVE_OUT --live-tz +07:00 --dest WAKE_DATA_DIR

- **The copy:** the lamp's folder comes over as a tar read with `sudo -n`. Only the recorder's own files are unpacked, at 0600: `windows.tsv` and `w-*.wav`, and the room's parts, `starts.tsv` and `part-*.wav`. So `--dest` is also the folder `wake_gate.py --office` reads. `--dest` is made 0700 and is refused when it's another user's or writable by others.
- **`--dry-run`:** reads `windows.tsv` alone and prints the counts. It copies and writes nothing.
- **`--windows DIR`:** reads a folder already on this machine instead.

Each window is joined to the live test's passes (`live.tsv`, `live-N.json`):
- **`bench`:** it began within a line the bench played (with play times, #12142), or its request is one of a pass's lines. Every bench line opens with "Hey Lamp", so all of these are **positives**, the ones the voice didn't call included.
- **`in_pass`:** in a pass with no play times, a line numbered between the pass's own lines, or a hearing no line followed. These go to **unsure**.
- **`person`:**
  - a `called` window is a **positive**;
  - `not_called`, `no_words` and `no_line` are **negatives**;
  - a `not_called` or `no_line` window followed within 30 s by a person's `called` one is **unsure**, a likely missed call and its second try.

The lists are `positives.tsv`, `negatives.tsv` and `unsure.tsv`. Each row gives the file, when it began, the hearing's kind and score, the label, the source and why. The voice also calls on a tap or a computer's turn, so a person's `called` window can rarely be one of those.

### The wake candidate's go or no-go (`wake_gate.py`)

The PM's 20:04 on #12233 (21 Dec): one run scores each model on three sets at once and gives the verdict. It runs where the models and the sound are, with Hear 2's candidate and the installed model side by side:

    wake_gate.py --pai-name BIN --models DIR --candidate installed=/abs/name.onnx --candidate c3=/abs/c3.onnx \
        --heldout HELDOUT_DIR --people WAKE_DATA_DIR --office OFFICE_DIR --exclusions EX.json --busy FILE,FILE

- **The sets:**
  - `--heldout`: the held-out synthetic voices, one call a WAV.
  - `--people`: the recording day's windows, as `wake_inputs.py` left them. People's calls, the bench's played calls and people's near-misses come from its lists.
  - `--office`: the office's sound with no call in it. Its `starts.tsv` gives each file's first and last frame, less `wake_exclude.py`'s stretches. `--busy` names the busy room's files.
- **Scoring:** each model runs as `pai-name check` set by set, at `--step-ms 10`, the product's. A call is heard when the model says the name was heard in it, or its highest score is at the bar. A hearing still going when its file ends is never said, so the office's files should be long.
- **The verdict:**
  - **no-go:** held-out voices or people's calls under 95%, or false wakes over 1 a day even at their 95% low;
  - **not shown:** no held-out voices, no people's calls, no office sound, or too little office time. With no false wake, showing 1 a day at the 95% high takes 72 h of kept time;
  - **go:** neither.
- **A model already scored:** `--scored NAME:SET=FILE` reads its `pai-name check` output, and `--given NAME:SET=HEARD/OF` takes calls as numbers. Candidate 2's NO-GO (#11876 c7905422140) comes back this way.

## The morning check (`morning.py`)

Item 22 on #11876: after each switch, twelve played scenes on the main test lamp, PASS or FAIL each, with an owner for each fail. Pipeline plays it from the iMac under the lamp's lock:

    os/tools/lamp-lock.sh lamp-XXXX run <you> <session> "morning check" -- \
      python3 -I os/tools/brain-v3-bench/morning.py run --lamp lamp-XXXX --volume 0.35 --out morning-out
    python3 -I os/tools/brain-v3-bench/morning.py table morning-out/morning-<stamp>.json

- **Played:** `say` renders each line to a file, and `afplay -v` plays it at `--volume`, the lamp's quiet volume. The iMac's own volume is never changed. `--voice`, `--rate` and `--call` are the bench's.
- **The scenes** (`morning.json`, in order):
  - a "Hey Lamp" question (the time);
  - a fact;
  - a follow-up with no name, played at once after that answer, inside the 20 s window;
  - a line with no name, played 5 s after that window closes: heard, not answered;
  - a look: it passes on the look itself, or, with nobody in view, on the call's glance toward the voice (`move.called` `did`) with `look_at_face` dropped `no_face` (Builder 4, #12464), the living answer when there's no face to look at;
  - a light change that can happen: the check reads `light/state` first, and when the light is already orange (the warmest) it asks "a little cooler" instead of "warmer" (Mood (Dec 22), #12464). After every scene it asks the light back as it was, outside any scene's window and not judged;
  - the posture;
  - a sum;
  - "stop": a long story, then "Stop." 3 s into its speech, timed from this Mac by `voice/state`. The story stops within 2 s. After a quiet, one short line of up to 2.5 s may follow, as the lamp does today (the PM's 02:34 on #11876); its length is kept as `reply_ms`. A line run straight on from the cut can't be told from an answer that never stopped by `voice/state` alone, so it counts against the 2 s;
  - a one-minute timer and a one-minute reminder, each set, come due and said once;
  - 2 minutes of silence: it rests, saying nothing. Its small body acts are counted beside.
- **Read:** one `record-all` for the whole check, read by `lamp_side.py analyze` with the lamp's journal, as a bench round is. A line counts as heard when the voice took it as a turn or it is on `hearing/line` (the analyzer's `heard_line`). Beside `said_n`, the analyzer counts every `voice/said` piece in the line's window (`said_pieces_n`) and the finished answers left out because they carry another request id (`said_other_request_n`). When nothing is under the turn's own request, the finished answers under another request in the line's window are taken as the line's and judged (`said_under_other_request`): a line heard in two parts, "Hey Lamp," then the question, is answered under the second (Hearing (Dec 22), #11876).
- **The owner of a fail:** a line the lamp didn't hear goes to hearing. A line it heard goes to the scene's owner in `morning.json` (the talker, the skills, the body, or the opening for the rest).
- **Kept:** `morning-out/morning-<stamp>.json` holds the verdicts, the analyzer's counts and times, and this Mac's own times. No words the lamp heard or said are printed or kept.
- **Forgotten:** the lamp's recording holds what anyone in the room said, so it is removed from the lamp once the check is read, even if the reading fails, as `bench.py`'s `forget()` does. `--keep` keeps it (root's, 0700) to read again.
- **A person's mute stands:** if the lamp is muted or private at the start, the check is void and nothing is played or recorded. If it is muted during the check, the result says so.

`morning-test.py` checks each scene's verdict and owner, the table, and a whole run against a stand-in lamp and speaker: the follow-up inside its window, the unnamed line after it, the stop timed, a muted lamp left alone, and the recording forgotten after the check and after a failed reading.

## Desk trial 6: speech to text (`stt_*.py`)

Open speech-to-text models set against Deepgram Nova-3, on word error rate and streaming latency (the
PM's c7959098563 on #11876). Each set is a folder of 16 kHz clips with a `manifest.tsv` (`stt_common.py`);
the clips are recordings and stay on the machine that made them. Only `stt_score.py`'s numbers are posted.

    python3 -I stt_prep.py played RECORD.jsonl PLAYED.tsv SET_DIR    # a played sitting on the lamp's mic
    python3 -I stt_prep.py ami sdm/test-00000-of-00004.parquet EN2002a SET_DIR    # AMI, one distant mic
    python3 -I stt_arm_deepgram.py SET_DIR deepgram.tsv --url WSS_URL --key-file PATH [--key-var NAME]
    python stt_arm_kyutai.py SET_DIR kyutai.tsv                      # moshi_mlx, Apple silicon
    python stt_arm_parakeet.py eou120m|tdt06b SET_DIR parakeet.tsv "" mps    # NeMo, torch 2.7
    python stt_arm_whisper.py SET_DIR whisper.tsv "" cpu             # openai-whisper
    python3 -I stt_score.py SET_DIR LEAD_S deepgram.tsv kyutai.tsv ...

- **The Deepgram arm** uses Python's own library only. It streams each clip in real time, in 20 ms frames,
  with the voice's own query (`second_provider/net/stt.rs`: `nova-3-general`, `smart_format`, interim
  results, endpointing 300 ms, VAD events, and the lamp's name as a key term). It sends `Finalize` after the
  last sample, takes the final words, then `CloseStream`. Through the company's relay the socket is
  `<base>/ws/audio/transcriptions`, as the voice builds it. The key is read from `--key-file` and sent only as
  the `Authorization` header (`Token` by default); it is never printed or written. An env file of
  `NAME=value` lines, such as a relay's key file, needs `--key-var NAME`; a key with a space or a line
  break is refused. When a clip fails, the rows of the clips before it are kept.
- **How a line is ended, `stt_end.py`,** sends each clip of a set five times, one after the other, each ended in its own
  way (as the voice does, with `CloseStream` at once, with `Finalize` twice, with `Finalize` alone, and with a
  `Finalize` in the pause too), and prints for each how soon the last words came. Counts and times only.
  `--burst 2.0` sends the first 2 s at once, as the lamp does with what it kept from before a line opened. It opens
  one stream at a time and stops when one gives no words: lamps share the service.
  `python3 -I stt_end.py SET_DIR --url WSS_URL --key-file PATH [--key-var NAME] [--burst 2.0] [--ways now,again]`.
- **Words to listen for, `stt_terms.py`,** compares two runs of `stt_arm_deepgram.py` over the same set, without and
  with a list of words (`--keyterm`, once a word), such as the lamp's acts: what is won for each, and where one was
  heard that nobody said, so the set needs room talk too. Counts and the terms only.
  `python3 -I stt_terms.py SET_DIR TERMS.txt without.tsv with.tsv`.
- **The open arms** stream on an emulated real-time clock (`stt_common.Clock`): a chunk is available when
  its last sample would have arrived, and its words come out when this machine finished it. The 120M Parakeet
  streams in its own 160 ms chunks; Parakeet TDT 0.6B, which has no streaming mode, is decoded again every
  0.48 s; Kyutai steps in 80 ms; Whisper transcribes each whole clip.
- **The scorer** uses Python's own library: both texts normalized alike (lower case, no punctuation or
  fillers, spelled numbers under a hundred as digits), the corpus's word error rate, "Lamp" and "Hey Lamp"
  heard on the call lines, the error on numbers and times, and the latency to the first and the final words,
  median and p90.
- **Our own GPU's arm, `stt_server.py`** (the PM's 23 Dec 07:40, item 2): Parakeet TDT 0.6B as a service
  with the socket of Deepgram's route, so the voice and the Deepgram arm use it with only the route changed
  (`stt_arm_deepgram.py SET_DIR gpu.tsv --url <its route>`). It decodes the open stretch again every 0.48 s
  as an interim result. A 300 ms pause (the query's `endpointing`) says it as final with `speech_final`, and
  `Finalize` answers at once. It keeps and logs no audio and no words, only counts and times. It listens on
  a private address, and the proxy in front checks the key. Decodes asked for at the same moment go to the model
  in one pass (`--batch`, 32 at most), so one GPU carries many streams. One Python process
  fills one CPU core first, so `--workers N` serves the port from N processes, each with its own copy of the
  model (about 3.3 GB of GPU memory each), counting into one `/metrics`; one that dies stops them all, for the
  service's restart. A name at the very start of a line is often written as a near word ("Lamb"), so
  `--boost "Lamp" --boost "Hey Lamp"` leans the decoding towards key terms (`--boost-weight`, 1.0: at 1.5 and
  over, words that only sound like them start to be written as them). The query's `keyterm` is not read.
  `GET /metrics` answers counts and times
  in Prometheus' text format, never words, names or addresses. Only the model needs NeMo and torch;
  `stt-server-test.py` runs the rest with a stand-in decoder and no GPU. For a try by hand, a whole file
  (16 kHz mono 16-bit WAV, up to 5 minutes) can be posted: `curl --data-binary @clip.wav
  http://127.0.0.1:8765/v1/audio/transcriptions` answers `{"text": ..., "duration": ...}`.

      python stt_server.py --listen 127.0.0.1:8765 --device cuda    # on the GPU host, behind the proxy

## The live watch (`live_watch.py`)

Item 3 of the PM's 03:05 on #11876: the stream on the main test lamp after each switch, every 30 minutes until 09:30, as counts and kinds only, never words.

    python3 -I os/tools/brain-v3-bench/live_watch.py run --lamp lamp-XXXX --until 09:30 --out watch-out
    python3 -I os/tools/brain-v3-bench/live_watch.py post watch-out/watch-<stamp>.json

- **Read:** each window runs `watch_side.py` on the lamp as root, with the code sent on stdin and nothing written on the lamp. It taps `thought/step` and `robot/outcome` with `pai-bus tap` for the window, and follows `pai-thought`'s journal (`journalctl -f`) through the same time as it's written. The lamp's journal is capped and can turn over in under an hour, so reading it only at the window's end could lose the window's start. Each post also counts the body's moves that played, by `pai-world`'s move code (glance, called, lean...), with the most in any one minute, so a lamp fidgeting on its own shows without a journal read; anything that isn't a code is counted as `unnamed`.
- **The lock:** it takes none, and it plays nothing. It only reads, and joining.md says "Reads need no ask", so it never blocks a test that holds the lock.
- **Each window's post:**
  - steps a minute by cause (`change`, `clock`);
  - acts an hour by kind, and the body's and light's words (nod, glance, warm...);
  - talks an hour, answering a line or the lamp's own, and the steps that rest (no action);
  - a step's whole time from `pai-thought`'s journal (median, 90th percentile, longest), with refusals, failures, cuts and steps not published;
  - acts ended on `robot/outcome`, by actor and outcome.
- **Would look robotic:**
  - more than 3 of the lamp's own remarks an hour (answers never count: a window of tests answers many lines);
  - the same body or light word in 2 steps in a row;
  - own remarks in two steps in a row;
  - clock steps or body moves as even as a metronome (6 gaps or more, spread under 5%).

  The numbers are at the top of `watch_side.py`.
- **No words:** the record's answers and every action's `what` stay in memory. Only the body's and the light's closed words are printed.
- **Kept:** `watch-out/watch-<stamp>.json` for each window, and `watch-out/watch.md` with every post.

`live-watch-test.py` checks the counts, each flag and its absence on a lively lamp, that no free words come out, an empty window, and windows run until the end time with a failed window skipped.

## Where an answer's time goes (`reply_hops.py`)

From the moment the voice decides the person's line is over to the lamp's first sound, hop by hop, for every answer the lamp's own journal holds: the words back, the line at `pai-mind`, its reads, its model's first piece, any act before the words, the first piece at the voice, and the first sound. It plays nothing, only reads the journal, and prints counts and times, never words. The journal outlives a switch, so one run gives both sides of it:

```
ssh LAMP 'sudo -n python3 -I - --split 04:30' < os/tools/brain-v3-bench/reply_hops.py
```

The lamp's journal turns over within the hour, so copy it right after a test. `--copy FILE` reads the copy, in `short`, `short-precise`, `short-iso` or `short-unix` form, from the last 24 hours:

```
python3 -I os/tools/brain-v3-bench/reply_hops.py --copy FILE --split 06:37
```

The silence the voice waits out before it decides isn't counted, as the journal doesn't hold it. So this can't show a change in how a turn's end is judged. The bench's times run from the end of the played line and do.

Each side is a table of the median, the 90th percentile and the most, with the slow answers' (past 3 s) medians beside them, so the hop that makes them slow stands out. **It reads what `pai-voice` wrote, which left on 26 December 2026: so kept journals from before, and nothing a lamp of today says.** Its test, `reply-hops-test.py`, also checks that `pai-mind` still writes the line it reads.

## Its test

`bench-test.py` reads a recorded round: `fixtures/round`, a `record-all` file and the journal's JSON rows, in the lamp's own formats. It checks each line's verdict:

- played, and naming the hour;
- words with no request, taken by their window;
- a light change;
- a held answer, with its look done;
- a wrong answer that was cut;
- a reminder set, come due and said once;
- a line nobody took.

It also checks:

- the posture answer against `body/posture`, including a posture too old to count and A with none;
- the carried reminder: said once with its outcome, said twice by two routes, not due, void, the carry line in its own round, and a run that carries from each A into the B after it;
- that the recordings are removed after a failed switch back or round;
- B's acts by `robot/outcome`, and a task from its offer to its outcome, with each place it can stop;
- the design's links judged on a lamp, and an older `live.tsv` carried on;
- a line the recording ended before;
- the table, A against B, with a void round;
- that no words leave the lamp.

## The stop words' played lines (`stop_run.py`)

`pai-stop`'s run on a test lamp ([stop-word.md](../../docs/stop-word.md), "`pai-stop`"): 350 lines played from the Mac beside the lamp, and stories in which the lamp says the words itself with nobody else speaking.

- `list` prints every line. `play PART LOG` plays one part (`over`, `quiet`, `others` or `own`), and `--first` and `--lines` split it between quiet times. Give the lamp's clock as `--offset-ms`. It takes no lamp lock and doesn't know the nap hour: whoever runs it does both.
- `count` reads `pai-stop`'s journal (`journalctl -u pai-stop -o json`), the log, and a `record-all` recording for how many stop words the lamp said and whether it was speaking, had just finished (5 s) or was silent as each line began (`lamp_was`), so a line that fell outside the story isn't taken for a miss. For each word it gives how many were played, how many were heard, how many reached each bar from 0.5, and how many `pai-stop` dropped because nobody was speaking (`no_speech`). Run it on the lamp: the recording holds what was said, and only counts are printed.
- **For the office hour,** give `count` that hour's journal with no log: `outside_any_line` is the answer, and `by_lamp` says what the lamp was doing at each word (`speaking`, `moving`, `skill`, `just_after` for the 5 s after them, or `unknown`).
- **What it can't tell:** whether someone in the room said a stop word.
