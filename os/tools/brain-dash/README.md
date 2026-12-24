# brain-dash: see inside your lamp

```sh
python3 os/tools/brain-dash/serve.py --lamp lamp-XXXX --debug
```

Run that one command from a checkout of this branch, then open the one address, **`http://127.0.0.1:8770/`**. It is
one page with two tabs:

- **Stream** (key 1): the camera and the microphone, each step of its thought (what went in, what it thought, what it
  chose and how that went), and the conversation, with a box to type to the lamp.
- **Debug** (key 2): every stage in the lamp's own order, from its senses to its motors, and any raw message.

It is live, for one lamp, and served on your own computer alone (loopback only). `#stream` or `#debug` after the
address opens that tab.

**`--debug` is the switch that reads the lamp** (the PM's 11:52 on #12464, the owner's visual debugger): with it,
every message is read whole, the topics that stay on the lamp too, and the camera and microphone. Without it the
page says so and no session reaches the lamp. Run it with `--debug` only on a lamp you may watch that closely.

It reaches the lamp as [lamp-lock.sh](../lamp-lock.sh) does: `PAI_SSH` (the ssh command; default ssh with
BatchMode, a 15 s connect timeout and a keepalive), `PAI_SSH_OPTS` (extra options, such as `-J <host>` for a jump
host), `PAI_USER` (default `orangepi`) and the host `<lamp>.local`. Or give the whole command with
`--ssh "ssh ... user@host"`. The login user needs `sudo -n` on the lamp, as the [bench](../brain-v3-bench/)'s does.
Python 3 only, nothing to install, here or on the lamp. Stop it with Ctrl-C.

Its log, `serve.log`, goes in `--state`, by default `~/.cache/brain-dash/<lamp>`: a folder only you can read
(`0700`, its files `0600`). Nothing the lamp sends is written there or anywhere. `--port` changes the port.
The server answers only to `127.0.0.1:<port>` and `localhost:<port>`.

**A shared lamp is taken in turns** (`os/docs/joining.md`, "Sharing a lamp"). Before each session the server asks
`lamp-lock.sh <lamp> status`, and while another holds the lamp it does not connect: a test may be measuring,
and this view is a listener on the lamp's bus, not a pure reader (see [What leaves the lamp](#what-leaves-the-lamp)).
The page says the lamp is in use, and the server asks again every minute. `--beside-the-lock` watches anyway:
only where the PM said a lamp may be watched during its tests.

**It reads the lamp only while watched**: the SSH session runs while a page is open and visible, and ends 60 s
after the last one closes or hides. With nobody watching, nothing runs on the lamp.

## Inside the lamp: the one page

The owner's ask (the PM's 14:09 on #12464): one page that shows the lamp's inner working, from what it sees and
hears to what it does, at one address, when the server runs with `--debug`. It replaces the earlier pages (the views, the Stream screen and the visual
debugger), which are gone. Open `http://127.0.0.1:<port>/`.

**The two tabs are one page with one set of data**, so both stay live, and Pause and the scrub bar hold for both. The
Debug tab shows every stage below. The Stream tab shows stages 1 and 4 (the camera and the microphone beside the last
20 steps) and leaves the raw ones out.

**The done bar** runs across the top (plan #12464 c7976733406), each check over the last 10 minutes from the real
messages, green when it passes and red when it fails:
- **"Hey Lamp" answered within 3 s:** from each `name/heard` (pieces within 4 s are one call) to the lamp's first
  answer: `pai-talk`'s turn given (`act/turns`), the voice's `robot/outcome` less its time, or the voice journal's
  first answer audio, whichever comes first. With none in 10 s it counts as unanswered.
- **Stop within 1 s:** from each `stop/heard` to the gate's hold (`gate/hold` with a scope) or a cut outcome.
- **Rest at 90% or more:** the steps (`thought/step`) that ended with no action.
- **Steps cut under 10%:** the journal's step ends that say cut, out of all step ends.
- **Awake or asleep**, as `mood/state` says.
- **Restarts:** each service's restart count (systemd's `NRestarts`, from the session's snapshots) against the first
  this server saw, and in the last 10 minutes any count that went up or main process that changed (a manual
  restart or a switch counts too), plus any failed service.

Top to bottom, in the lamp's own order:

1. **What it sees and hears, raw:** the camera picture and the microphone, with the exact words heard
   (`media.py`'s two panes, drawn by `media.js`).
2. **What the senses make of it:** first, **what it follows**: the eyes' newest picture with each face
   (`humans/faces/tracked`), the person's points and box (`humans/bodies/tracked`), the face `pai-attention` attends
   to (`attention/focus`) and where the head is told to look (`body/gaze_command`), and in words why it follows or
   doesn't (no face in the picture, a face too small, nobody). The picture is always the newest; stepping back moves
   the marks. Then each sense topic's newest message (faces, sounds, heard lines, the name and stop
   scores, touch, air, posture, `eyes/saw`).
3. **The shared world, now:** `world/state`'s people and the rest, and the last minute's `world/events`.
4. **How it thinks:**
   - **The stream, as cards:** each step's "In" (its cause, the people in view, the events, what the eyes saw and
     the heard lines since the step before), its answers (what it thought), and each action it chose, or a rest.
     Each action shows `pai-act`'s turn and rank (`act/turns`), `pai-choice`'s fate while it runs, what happened
     (`robot/outcome`) and what the person did next (`learn/notes`), plus the step's time from the journal.
   - **The rest share** above the cards: over 10 minutes, the steps, the share that ended in rest (green from 90%),
     the median step's time, how many were cut, failed or refused, and how many acted with nobody in view (`world/state`'s `people_in_view` 0), by kind.
   - **The conversation**, beside them: the words heard and said (`voice/heard`, `voice/said`, as the media
     session keeps them, `/media/state.json`), each line's call (`hearing/line`: for the lamp or not, typed, and with the speech split which model heard it, `heard_by`, and any re-read of the kept sound, `reread`), the
     call's verdict, and each act that answers (everything but the reflexes) with `pai-act`'s turn and the part's
     outcome ("curious: did", "peek: passed busy"). **A text box types to the lamp:** the line goes over the page's
     own lamp session to `pai-voice` on the lamp (`SAY_COMMAND` in `serve.py`: `pai-voice type`, #12673), which puts it on
     `hearing/line` called at once with `why: typed` and its words on `voice/heard`, and it is answered out loud; muted
     or busy, it says so and the box shows why. Only with `--debug`, only from this page
     (its Origin and a header no other site can send), one line at a time, never while a test holds the lamp; the
     words stay out of the log.
   - **Also beside them:** the reflexes (`act/request` from `attention` and `expression`, and the gate's hold), the
     conversation (`call/verdict`; the words both ways are in the audio pane), and **Curious** (what it noticed,
     asked and learned).
5. **What it does:**
   - **Each act:** its `act/request`, from whom and at what rank, `pai-act`'s turn (given, waiting or passed, with
     why), and what the part did (`robot/outcome`).
   - **By rank, the last 10 minutes:** asked, given, waiting and passed, with the why codes.
   - **Body and voice**, plain facts over the last minute and the last 10, never a rule: moves by kind, the longest
     run of the same body action in a row, each joint's range used (`body/joint_states`), the warmest servo (the
     newest `diagnostics` with `warmest_joint`), and the lamp's own lines with any repeated one marked.

**Every arrow between the stages is a set of real bus topics.** A topic's pill flashes as a message crosses it,
and a stage lights while one comes in. Click a pill for its raw message, whole, in the panel on the right, which
also lists every other topic seen with its count. **Time:** Live, Pause, one step back or on (← →, space), and a
scrub bar over the last 10 minutes. The gate's hold shows in the header while it holds.
`/?once=1` draws what is kept once, with no stream (a screenshot); `/debug/kept.json` is the same as JSON.

**What it reads and keeps (only with `--debug`; without it, nothing):**
- The lamp's listener sends every message of every topic whole (up to 16 KB, the batch's `w`), **the topics that
  stay on the lamp too** (`thought/step`, the feeling fields and the rest of `pai_msgs::STAYS_ON_THE_LAMP`). The
  journal's step events come as always.
- **Never read:** `mind/thread` (private to `pai-memory` and `pai-learn` by name), the sound streams, `voice/` and
  `mic2/`, and private services' asks and answers.
- `debug.py` holds the last 10 minutes (at most 96 MB) in the server's memory, and the page the same in its own.
  Nothing is written down, and a restart starts empty. Loopback only.
- **A forget reaches it:** on `memory/forgot` the server lets go of everything it kept before, and an open page
  clears its copy on the same message. Until a forget or 10 minutes, it holds what the lamp said and heard.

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
    With `--debug`, every message is also sent whole for Inside the lamp (above), the topics that stay on the lamp
    (`pai_msgs::STAYS_ON_THE_LAMP`) too, to this computer's loopback page alone. It never listens to `mind/thread`, audio streams, a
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

- Only with `--debug`, Inside the lamp reads every bus message whole, the topics `pai_msgs` keeps on the lamp too, and holds them
  10 minutes in this computer's memory, served on `127.0.0.1` alone, never written down (above). Never read by the
  listener: audio, `mind/thread`, `voice/` and `mic2/`, memory's contents, and a private service's asks or answers.
  Journals only through `journal_filter.py`'s fixed rules.
- **But for the camera and audio panes:** the camera pane shows the lamp's own camera frames and the
  faces' boxes on them, and the audio pane the words heard (`voice/heard`) and the lamp's own words said
  (`voice/said`), as the product owner asked ("what it sees and hears exactly", the PM's 14:09 on #12464). They stay
  in the server's memory on this computer, served on `127.0.0.1` alone, never written to a file or a log, the words
  for at most 10 minutes and gone at once on a forget; a screenshot is posted only with no person and no words in it. Never sound (see [Camera and audio](#camera-and-audio)).
- Nothing under `/etc`, and no key, token or credential file, is read.
- The lamp's host, as ssh is given it, is never written to a page or a log.
- The page makes no request except to the server it came from, and uses no CDN or external file.

## Camera and audio

Section 1 of Inside the lamp, in both tabs: `media.js` draws the two panes into the page
(`Media.mount({camera, audio})` and `Media.unmount()`). **Only with `--debug`** or `--media-replay`: without either, every `/media` path answers
404 and no session reaches the lamp. Their session reaches the lamp only while the page is watched. **Local only:** they are served
on `127.0.0.1` alone, kept in the server's memory (the newest frame and the last 15 s), never written to a file or
a log, and never posted. That holds for the words heard and said too, by one rule: **running `serve.py` is the
choice. While a page is open, people's words show on this computer alone, for at most 10 minutes, and go at once on
a forget** (`memory/forgot`, whoever it was for). While the lamp's loop can't hear forgets, no words are kept and
the pane says so.

- **Camera:** the eyes' newest frame, as the camera made it (`camera/image`'s file, `/run/pai-eyes-image/camera.jpg`),
  at most 4 a second, and the next one only once the last has arrived, so on a slow link frames don't queue and the
  page shows the newest the link can carry. A picture over 5 s old stays, with its age written on it.
  `humans/faces/tracked` is drawn on it: each face's box and id, green when it looks at the lamp, amber when it faces
  it, grey when turned away, and thick while it speaks. While the camera is shut (a mute, privacy, or the eyes off)
  the eyes keep no file, so nothing is sent, the last picture goes, and the pane says the camera is shut.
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
