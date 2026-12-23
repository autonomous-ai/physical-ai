# brain-dash: watch Brain v3 think on your lamp

A live dashboard for one lamp, served on your own computer at `http://127.0.0.1:8770/` (loopback only), read
from the lamp over one SSH session. Any team can run it against its own lamp from a checkout of this branch:

```sh
python3 os/tools/brain-dash/serve.py --lamp lamp-XXXX
```

It reaches the lamp as [lamp-lock.sh](../lamp-lock.sh) does: `PAI_SSH` (the ssh command; default ssh with
BatchMode, a 15 s connect timeout and a keepalive), `PAI_SSH_OPTS` (extra options, such as `-J <host>` for a jump
host), `PAI_USER` (default `orangepi`) and the host `<lamp>.local`. Or give the whole command with
`--ssh "ssh ... user@host"`. The login user needs `sudo -n` on the lamp, as the [bench](../brain-v3-bench/)'s does.
Python 3 only, nothing to install, here or on the lamp. Stop it with Ctrl-C.

Its kept files (the design as data, the last picture, and which program was seen sending which topic) go in
`--state`, by default `~/.cache/brain-dash/<lamp>`, with its log, `serve.log`: a folder only you can read
(`0700`, its files `0600`). The Turns rows are never saved there: they say when a person talked to the lamp, so
they stay in the server's memory, and after a restart the Turns view starts empty. `--port` changes the port.
The server answers only to `127.0.0.1:<port>` and `localhost:<port>`.

**A shared lamp is taken in turns** (`os/docs/joining.md`, "Sharing a lamp"). Before each session the server asks
`lamp-lock.sh <lamp> status`, and while another holds the lamp it does not connect: a test may be measuring,
and this view is a listener on the lamp's bus, not a pure reader (see [What leaves the lamp](#what-leaves-the-lamp)).
The page says the lamp is in use, and the server asks again every minute. `--beside-the-lock` watches anyway:
only where the PM said a lamp may be watched during its tests.

**It reads the lamp only while watched**: the SSH session runs while a page is open and visible, and ends 60 s
after the last one closes or hides. With nobody watching, nothing runs on the lamp.

## The views

- **Brain** (the first view): Brain v3's own diagram, live: which part of the brain is busy, and what flows
  between the parts. See [The Brain view](#the-brain-view).
- **Programs**: every program in the design's table, in columns the contract's own links give, each with what it
  sends, what it reads, at what rate and when it last spoke. See [The Programs view](#the-programs-view).
- **Brain v3 links**: the design's programs in their lanes, every link the design draws, coloured by what the lamp does
  with it. See [The Brain v3 links view](#the-brain-v3-links-view).
- **Stream**: the stream of thought (the Dec 22 design), live: its boxes lit as their topics carry messages, its
  state, and each step with how it ended and how each action went. See [Stream](#stream).
- **Turns**: one row per line the lamp heard, and one per start of its own. See [Turns](#turns).
- **Machine**: every unit as a part in its lane, every topic as a pin on its publisher, a link to each part that
  reads it; a unit that runs the trial build carries the A/B badge.
- **The loop**: senses → world → policy → actors → feedback, the real messages between them.
- **Who talks to whom**: each row a part, each column a topic by family; ▲ sends it, ● listens to it.
- **Table**: every topic with family, publisher, readers, real rate and last message; sortable.

**1 dot = 1 real message**, shown about 2 s after the lamp's kernel stamped it. Faint dots are steady streams the
lamp sends ten or more times a second (audio, animation, sensors), bright dots everything else.

## Stream

The stream of thought as it runs (the product owner's ask: "monitor and understand the streaming of thoughts").

- **The boxes**, laid out as the design's layout (`brain-v3.md`, rows 14 to 19): the senses, `pai-world` (the shared world),
  `pai-thought` (which thinks, sleeps and feels: its own topics and, while it runs, `pai-mood`'s), and `pai-act` (the shared action),
  the one action layer, which `pai-call` and the reflexes (`pai-attention`, `pai-expression`) ask too; then the
  body, the light, the talker and the voice, skills, tasks, and memory with its timers. `pai-act`'s box lights for
  `act/request`, and for `pai-choice`'s `policy/decisions` while that still runs. A box lights
  for 1.5 s when one of its topics carries a message (the listener's own times, as every view's dots), and
  `pai-thought` lights at each step it ends. An arrow lights with the box it goes to; the dashed one is each
  act's outcome going back to the world.
- **Its state:** awake or asleep (`thought/state`, the stream's own sleep, or `mood/state` while `pai-mood` runs) and the needs (`mood/state`, or `world/state`'s `self.needs` until that comes), the
  feeling (not read today: the step's and `thought/mood`'s feeling stays on the lamp), and the last 30 minutes' steps: done, cut,
  failed or refused, and their median time. A state not said for 10 s shows as not known, so a stopped lamp never
  reads as awake; a feeling goes after 90 s, as `pai-mood` holds one, or when the lamp sleeps. Steps are kept for
  30 minutes (at most 2,500), and the page draws the newest 80.
- **Curious**, for The Curious Lamp: the lamp's own words, live, in three columns. **Noticed** is the step's
  `seeing` answer, told again only when it changes. **Asked** is each of its own talks (a `talk` answering no line):
  a question when it has a question mark or begins with "ask", "find out" or "wonder", otherwise shown as "said".
  **Learned** is each `note` action. The panel also counts each column over the last 30 minutes. It keeps the newest
  60 in memory only, never in `last.json`, and a forget (`memory/forgot`, of one person or everyone) clears it
  whole: the loop passes only that a forget came, never whose.
- **The timeline**, the newest step at the top: when it ended, its cause (an event or the clock), how long it took,
  how it ended (done; cut by a new moment; failed, with the relay's status; refused, by a fixed code), its
  actions' count, and each action: what `pai-choice` did with it (passed over or refused, by code) and its
  `robot/outcome` (did, dropped, failed or cut, why, by whom, how long), joined by the action's id (the step's id,
  "-", its place in the step). A step with no action is a rest.
- **Where it comes from:** `pai-thought`'s and `pai-choice`'s journals, cut to codes on the lamp by
  `journal_filter.py` (they write "never the words"; a refused step's reason, which can quote the model, becomes a
  fixed code or "other"), and `robot/outcome`. `thought/step` itself stays on the lamp
  (`pai_msgs::STAYS_ON_THE_LAMP`), so each action's kind and name show only from its outcome, and the nine
  answers are not shown. Nothing is saved: like the Turns rows, the steps live in the server's memory
  (`stream.py`).

## Turns

**One row per line the lamp heard** (`hearing/line`), the newest at the top, live:

| Column | What it is | From |
|---|---|---|
| When | the line's first message | `hearing/line` |
| Wake score | the highest name score from 2 s before the line to its end | `name/heard`, else pai-name's journal |
| Called by | its name, the open window, touch, computer, the words (the voice's verdict: the text shows it was called), or not to the lamp | `hearing/line`'s `called.why`, else the voice's verdict |
| The mind | said, or quiet and why; "held back by the voice" when the mind never had it | `mind/decision`, else pai-mind's journal |
| First word | the first answer audio, ms after the words were heard; marked *mind* when only the mind's first words are known (ms after the line came to it) | pai-voice's journal, pai-mind's journal |
| Acts | each act of the decision, its actor and act, and how it went: **done**, **failed**, **refused** or **cut** (`robot/outcome`'s did, failed, dropped and cut), with why, who outranked it, and how long it took; and how many the decision named that have no outcome yet | `robot/outcome` by `cause` |
| Cut | whether the answer was cut, and by whom (or superseded by a newer line) | pai-mind's journal (`cut`, `superseded`), the voice's own `cut` outcome |

**The mind by time.** Today the voice hands a line to the mind by its chat door, so the mind names the line by
its own id (`h-…`), not by `hearing/line`'s. Such a row is joined by time (the mind took it between the line's start
and 5 s after its end) and says **by time**. When the voice calls `mind/hear` with `hearing/line`'s id, the rows
join by id with no change here.

**The lamp's own starts**: one row per impulse the choice judged (`policy/decisions`), the newest at the top: the
impulse (its skill and kind, from `skills/impulses` or `mood/impulses`), the choice's latest verdict (go, wait or
dropped, why, and to the skill or the mind) and when it went if it went, how many verdicts it had, the mind's
decision when it was a moment the mind worded (`mind/decision` with `cause: moment`), and each act with its
outcome (`robot/outcome` whose `cause` is the impulse or that decision).

Rows are kept for the last 60 lines and 40 starts that came while the server ran; at a session's start, pai-mind's,
pai-voice's and pai-name's journals give the last 15 minutes again (nothing is counted twice). **No words**: the
rows are made of ids, codes, numbers and times, because nothing else reaches this computer (see
[What leaves the lamp](#what-leaves-the-lamp)).

## The Brain view

The boxes and arrows are the diagram in [brain-v3.md](../../docs/brain-v3.md) ("How the parts work together"),
read from the doc each time the server starts (`boxes.py`), so the view follows the design as it changes. Solid
arrows are topics, dashed arrows asks, as the diagram draws them. Each arrow carries the contract's topics and
asks whose sender and reader sit in the two boxes it joins.

- **A box** holds the programs its words name. For the boxes whose words name none, `boxes.py`'s `PLACED` says
  which of the design's programs are drawn there: the detectors, and what runs on the lamp at once. `SPLIT` puts
  part of a program in another box: the voice's microphone and the body's joint readings are the devices' raw data,
  the voice's hearing is a detector's, and the skills' impulses come from the lamp at once. A program drawn as
  only a part of itself is in italics. The test fails when the design gains a program no box holds.
- **It lights** when one of its programs published, within the last 2 s, a topic that belongs to the box. Each
  program is a chip that lights the same way. A stopped program is struck through in red, and one not on this lamp
  is faint.
- **An arrow** is **green** when every topic and ask on it flows, **amber** when some do and **red** when none
  does. A topic flows when its sender sends within its window, or keeps a live value for a kept topic, as the
  Brain v3 links view judges it. An ask flows when its server is there to answer. "Not yet" topics and asks, links the design marks as today's way (which it replaces), and
  those the listener never listens to (the topics that stay on the lamp, the mind's thread, the sound and the
  voice's families), are shown and never judged: an arrow with nothing to judge is grey. The width and the moving
  dot are the rate in messages a second.
- **Click a box** for what goes in and out: each topic or ask, who sends it or reads it, in which box, its rate,
  when it was last seen and its state. **Click an arrow** for its topics and asks. Names, senders, rates and
  times only: this view reads no message, so no payload and no words can show.
- A link whose two programs sit in boxes the diagram draws no arrow between (the world view to the mind, for
  example) is in both boxes' lists, and the count is under the drawing.

It needs nothing new on the lamp: it is made from the same SSH session and the same snapshot as the other views.
Its rates are the listener's, which takes each message's length, time and sender from the kernel and never copies
the message in.

## The Programs view

Every program in the design's table of programs, one card each, live on the lamp. Nobody draws it: the columns come
from the contract's links (`programs.py`, run when `serve.py` reads the design). A program stands one column right of
every program it reads a topic from, so senders sit on the left and the programs that take their decisions from
others on the right. When the design gains, drops or renames a program, or a link moves, the view follows on the next
start of `serve.py`.

- The contract's links have loops (each act's outcome goes back to the world, for one). The usual greedy rule breaks
  them: programs that only send come first, those that only read last, then the one that sends most more than it
  reads; ties keep the table's order. The links that run back against the columns are counted under the cards.
- Today's way, which the design replaces, places nothing; it is still listed on the program.
- Each card: the program, whether its unit runs (green), restarts (orange), stopped (red) or is not on the lamp
  (grey), its role from the table, when it last put anything on the bus, and up to four topics it sends with their
  rates. Its border lights yellow while it publishes (within 2 s).
- Click a card: the programs it sends to and reads from turn green where the link flows, red where nothing publishes
  or serves it, grey where the link is quiet, not yet built or not listened to. Below, four tables: topics it sends
  (to whom, rate, last seen; a topic it sends that the design names no reader for says so), topics it reads (from
  whom, rate, last seen, state), asks it calls and asks it serves. Esc clears.
- The sound family and the other topics the listener never listens to show as not listened, never as silent, and do
  not count for "last spoke".

Like the Brain view it needs nothing new on the lamp and reads no message: program and topic names, unit states,
rates and times only.

## The Brain v3 links view

The design's programs in its lanes, left to right as in the design's diagrams: **Senses** → **Detectors** →
**World** → **Deciders** → **Actors**. pai-voice and pai-body are drawn twice, as the design draws them: what they
sense, what they do. A link back to an earlier lane runs along the band at the top, as `robot/outcome` does.

- **A box** is a program: its light (running, stopped, not on this lamp), its CPU and restarts, and **TRIAL** when
  its main process runs from `/opt/pai-brain-trial/` (the B arm). **A line in a box** is a topic it puts out, with
  its rate or age; **ASK** lines are the services it calls.
- **A link** is one topic from its writer to one reader, as the design names it; a **dashed** link is an ask. Its
  colour says how the lamp does it: green, flowing as designed; grey, declared but silent; red, expected with no
  publisher (or, for an ask, refused or not served); orange, expected with no reader (dotted when the topic is a
  kept value its reader may read from its `latest` file when it needs it); faint dotted, not yet, where the design
  says so; purple (switch "Not in the design"), on the lamp but not in the design.
- **Click** a box, a topic or an ask for its contract row and everything the lamp shows of it. Hover follows a
  box's links. `/` searches, Esc clears.
- **Design vs lamp** (right): the counts, then every link and ask that is not as designed, with why.
- **The last line, step by step** (right): the newest heard line's chain with the time between steps, from
  `hearing/line` to the choice, the mind, each ask's receipt, `robot/outcome`, `learn/notes` and the first answer
  audio; **ID** marks a step joined by an id it carries, **TIME** one joined by time.

**The design, as data.** At its start the server runs [brain_design.py](../brain-v3-design/brain_design.py) on
the checkout it runs from: the topics and services tables of [the contract](../../docs/brain-v3-contract.md) and
the table of programs in [the design](../../docs/brain-v3.md), with every link flagged design, awaited or today.
The page shows the contract version and the commit (top of "Design vs lamp"). After the docs change, pull and
start the server again.

## The visual debugger (`--debug`)

The owner's ask (the PM's 11:52 on #12464): every piece of data and the flow, live. Run `serve.py` with `--debug`
and open `http://127.0.0.1:<port>/debug`; without the flag, `/debug` doesn't exist and nothing below changes.

- **What it reads:** the lamp's listener sends every message of every topic whole (up to 16 KB, the batch's `w`),
  **the topics that stay on the lamp too, in this mode only**. It still skips the sound streams and private
  services' asks. The journal's step events come as always.
- **What it reads that the plain views don't:** the topics that stay on the lamp, whole (`thought/step`, the
  feeling fields, and the rest of `pai_msgs::STAYS_ON_THE_LAMP`), every topic's other fields, and `hearing/line`
  whole. **Never, in any mode:** `mind/thread` (private to `pai-memory` and `pai-learn` by name), the sound streams,
  `voice/` and `mic2/`, and private services' asks and answers.
- **Where it is kept:** `debug.py` holds the last 10 minutes (at most 96 MB) in the server's memory. The page holds
  the same in its own. Nothing is written down, and a restart starts empty. Loopback only, as every page.
- **A forget reaches it:** on `memory/forgot` the server lets go of everything it kept before, and an open page
  clears its copy on the same message. Until a forget or 10 minutes, it holds what the lamp said and heard.
- **The page:**
  - **The flow:** picture 09's layers (the lamp, senses, the shared world, reflexes, conversation, the stream,
    the shared action, actions, outcomes). A layer lights for 1.5 s when one of its topics carries a message, and
    each topic pill flashes. Click a pill for that topic's newest message, whole. Topics outside the picture are
    listed under "Every other topic seen", with their counts.
  - **The shared action:** `pai-act`'s turns over the last 10 minutes by rank (the SDK, turning to you, speaking,
    the brain's moves, breathing): asked (`act/request`), given, waiting (`follows`, `waits`) and passed, with the
    why codes. Each step card's action shows its turn and rank, and what the person did next (`learn/notes`).
  - **The gate's hold** in the header while `gate/hold` holds a scope, and **what the eyes saw** (`eyes/saw`) in
    each step card's "In".
  - **The rest share:** over the last 10 minutes, how many steps there were, the share that ended in rest (no
    action; green from 90%), and how many acted with nobody in view (`world/state`'s `people_in_view` 0), by kind.
  - **Each step as a card:** what went in (its cause, the people in view, the events and heard lines since the step
    before), what came out (its answers), and each action with `pai-act`'s turn (`act/turns`: given, cut, busy),
    `pai-choice`'s fate while it runs, and what happened (`robot/outcome`), plus the step's time from the journal.
  - **Body and voice**, plain facts over the last minute and the last 10, never a rule:
    - moves by kind (`robot/outcome` from the body), each kind's count, how many it did and its median time;
    - the longest run of the same body action asked again in a row (the step's `body` actions, with their settings);
    - each joint's lowest, highest and range used (`body/joint_states`);
    - the warmest servo (the newest `diagnostics` with `warmest_joint`);
    - the lamp's own lines (the step's talks answering no line), the same words again marked with how often.
  - **The shared world** (`world/state`'s people and the rest, the last minute's `world/events`) and **Curious**.
  - **Camera and audio:** Bench M2's `/media` page (`?pane=camera`, `?pane=audio`), when the server has it.
  - **Time:** Live, Pause, one step back or on (← →, space), and a scrub bar over the 10 minutes.
- `/debug?once=1` draws what is kept once, with no stream (a screenshot); `/debug/kept.json` is the same as JSON.

## What leaves the lamp

One SSH session; nothing is installed on the lamp, and nothing is written but the listener's sockets. It is a
**listener, not a pure reader**: it puts one subscriber socket on each topic some program already listens to, as
`pai-bus tap` does, so a latency measured beside it is measured with it there. It publishes nothing and changes
no unit.

- **`lamp_loop.py`**, sent on standard input, as the `pai` user (`sudo -n -u pai`):
  - every 2 s, the bus's structure (topic folders, publisher entries and their drop counts, subscriber sockets,
    declarations, the header line of kept values), the units through systemd's D-Bus API and their cgroup files,
    each service's main program path, and the processes behind the bus;
  - every 10 s, the runtime drop-ins and runtime units under `/run/systemd/system` (the trial's B arm): the program
    each runs and its `PAI_*` switches (or their spelling before the rename) whose value is a short plain word, nothing else;
  - **the listener**: one subscriber socket named `dash` on each topic some program already listens to (so no
    program sends a message only for this view), made and removed the way the bus library does it. Every 1 s it
    sends each message's send time (the kernel's stamp), size and sender pid (the kernel's credentials).
    Messages are taken with a 1-byte buffer, so no payload is copied, except the closed fields below. Without
    `--debug` (the visual debugger, above) it never listens to the topics that stay on the lamp (`pai_msgs::STAYS_ON_THE_LAMP`), `mind/thread`, audio streams, a
    private service's asks and replies, or `voice/` and `mic2/` (with it on them, the first answer audio was
    181 ms slower over 30 turns each way; those links are judged by their publisher entries). For a private
    service it listens to `<name>/done`, the bus's content-free receipt of each call (the caller's unit, a status,
    sizes, a time).
  - **read whole, on the lamp, for a fixed list of fields** (`FIELDS` and `RECEIPT` in the loop; anything else in
    the message is dropped there): `world/state` (numbers and states, never `felt`), `policy/decisions`,
    `name/heard` (score), `voice/state`, `voice/timing`, `voice/turn`, `hearing/line` (its id, final, called and
    why, start; never `who`; from a recording only since contract 0.42, when it joined what stays on the lamp),
    `mind/decision` (ids, cause, acts as actor, verb and setting codes, said, quiet),
    `robot/outcome`, `world/events`, `learn/notes`, `mood/state` (`asleep` and the needs, never `felt`),
    `thought/state` (`asleep` and `since_us`; `thought/mood` isn't read, so its feeling stays on the lamp), and every
    `<name>/done` receipt. **`thought/step` is the one topic of `STAYS_ON_THE_LAMP` the loop reads** (`CURIOUS`), for
    the Curious panel, and only the lamp's own words leave: the `seeing` answer, each `note`'s text and each talk
    answering no line, as one line of at most 480 bytes. Never `listening`, `people`, `habits` or `thought` (what it
    heard, whom it saw and what it thinks of them), a talk answering a person's line, a task, or any other field; and the kept values of the
    voice's state, mute and privacy, the build, the room, the light, the speaker, the voice link, `gate/hold`,
    `gate/senses`, `body/posture`, `hearing/turn`, `memory/ahead`, `skills/impulses` and `mood/impulses` (ids, skill
    names, codes, numbers, times). Each id, code and name must match `pai_msgs`'s own alphabets (no space, so a
    sentence cannot pass for one).
- **`journal_filter.py`**, given to `python3 -c` as its own source text, as the login user: follows pai-voice's,
  pai-name's, pai-policy's, pai-mind's, pai-thought's and pai-choice's journal and keeps, for known lines only, a time, numbers, ids and a fixed
  code (the name's score, words heard as a count, the first answer audio in ms, the answered or held-back reason,
  the policy's decisions, and pai-mind's lines, which it writes "never the words": a line's id, how it ended, its
  times and its model's rounds, its acts' count, a decision's ids; pai-thought's steps: an id, a cause, a count, a
  time, and how a step ended as a fixed code; pai-choice's per action: an id, a kind and a code). A line no rule knows is dropped on the lamp.

**Cost** (a lamp with about 300 topics, the loop listening on about 130 of them, about 200 messages a second): the
loop about 1.7% of one core, the journal follower 0.02%, about 18 MB.

## Privacy

- Without `--debug`: names, states, counts, rates, ids and times only. Never read: a person's words or names, audio, `mind/thread`,
  the words of `voice/heard`, `voice/said` or `voice/line`, memory's contents, a private service's asks or answers,
  and the topics and fields `pai_msgs` keeps on the lamp. Journals only through `journal_filter.py`'s fixed rules.
- **But for the camera and audio panes (with `--debug`):** the camera pane shows the lamp's own camera frames and the
  faces' boxes on them, and the audio pane the words heard (`voice/heard`) and the lamp's own words said
  (`voice/said`), as the product owner asked ("what it sees and hears exactly", the PM's 14:09 on #12464). They stay
  in the server's memory on this computer, served on `127.0.0.1` alone, never written to a file or a log, the words
  for at most 10 minutes and gone at once on a forget; a screenshot is posted only with no person and no words in it. Never sound (see [Camera and audio](#camera-and-audio)).
- Nothing under `/etc`, and no key, token or credential file, is read.
- The lamp's host, as ssh is given it, is never written to a page or a log.
- The page makes no request except to the server it came from, and uses no CDN or external file.

## Camera and audio

Two panes for "Inside the lamp" (the PM's 11:52 and 14:09 on #12464): what the lamp sees and hears, raw, and what
its senses make of it. `media.js` draws them into a page's own elements (`Media.mount({camera, audio})`,
`Media.unmount()`); `/media` (`media.html`) is the two alone, `?pane=camera` or `?pane=audio` one, for a page to
place in a frame of its own. **Only with `--debug`** (the
debugger's switch) or `--media-replay`: without either, every `/media` path answers 404 and no session reaches the
lamp, so the plain dashboard never shows the camera. **Local only:** they are served
on `127.0.0.1` alone, kept in the server's memory (the newest frame and the last 15 s), never written to a file or
a log, and never posted. That holds for the words heard and said too, by one rule: **running `serve.py` is the
choice. While a page is open, people's words show on this computer alone, for at most 10 minutes, and go at once on
a forget** (`memory/forgot`, whoever it was for). While the lamp's loop can't hear forgets, no words are kept and
the pane says so.

- **Camera:** the eyes' newest frame, as the camera made it (`camera/image`'s file, `/run/pai-eyes-image/camera.jpg`),
  at most 4 a second, with `humans/faces/tracked` drawn on it: each face's box and id, green when it looks at the
  lamp, amber when it faces it, grey when turned away, and thick while it speaks. While the camera is shut (a mute,
  privacy, or the eyes off) the eyes keep no file, so nothing is sent and the pane says the camera is shut.
- **Audio:** `ears/level` (the room's loudness in dBFS, with its floor, and the lamp's own voice in purple) over
  the last 15 s, with the scores of `name/heard`, `name/rising` and `stop/heard` as bars on the same time line, and
  a table of the last events: each score; each `hearing/line` with its id, final or not, how it was called and
  its `who` slot; **the words heard** (`voice/heard`) and **the lamp's own words said** (`voice/said`), each line's
  pieces joined, at its first piece's time, a heard line with the nearest `hearing/line`'s who and call, so the
  conversation reads both sides; and each touch (`controls/touch`: where, which gesture, which pads, released or
  held). Under the meter, the air sensor's newest reading (`air/state`: how it feels, CO₂, PM2.5, humidity and the
  base's temperature). **Never sound:** no audio stream is touched.
- **How:** `media_loop.py`, sent on standard input as Brain's loop is, in an SSH session of its own
  (`sudo -n /usr/bin/python3 -u -`: root, since the frame file is the `lampos` user's alone and the bus the `pai`
  group's). It runs only while a pane asks (`/media/state.json` four times a second) and ends 20 s after the last
  ask; while another holds the lamp under `lamp-lock.sh` it doesn't connect. It writes nothing on the lamp but one
  subscriber socket, `dash-media`, on each of its event topics that some program already listens to, given the
  topic folder's group, and removed as it ends. `media.py` is the server's side.
- **Without a lamp:** `serve.py --replay FILE --media-replay MEDIA.jsonl` plays `media_loop.py`'s lines again.

## Test

```sh
python3 -B -I os/tools/brain-dash/dash-test.py
python3 -B -I os/tools/brain-dash/media-test.py
```

Without a lamp: `serve.py --replay FILE.jsonl --port 8779` plays recorded lamp lines again (one line each, as the
loop prints them; `{"k": "J", "t": ms, "e": {...}}` is a journal event).
