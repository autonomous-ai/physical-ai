# Robot Monitor

See how a robot works: each moment of its thought, whole, as it happens.

```sh
pai monitor lamp-XXXX
```

Run it in a checkout of this repository, the whole of it (it reads `os/` beside its own folder), with the name `pai robots` gives your robot. It opens one page,
`http://127.0.0.1:8770/`, on your computer alone. Ctrl-C ends it. Without the `pai` command it is
`python3 monitor/serve.py lamp-XXXX --open`; Python 3 is all it needs, here and on the robot.

![The strip of moments, and one moment open in three columns: In, Thought, Out](picture.png)

(The picture is of made-up data.)

## The page

**The strip** is the last 10 minutes, newest on the right, a cell for each step of the stream. Its colour says what the
step led to: it spoke, moved, changed its light, did something else, asked for something nothing has confirmed, was held or refused, failed, or nothing. Steps in a
row that are the same fold into one cell. Under it, on the same time line: the lines heard, the calls, the reflexes, the
moves and its own voice. A hollow mark is one that was not for the robot, or did not happen.

- **Point** at anything for one line about it, and **click** it to open it.
- **← →** open the moment before or after, **space** holds or goes live, **Esc** goes live. Live follows the newest.
- **"Only moments where it did something"** hides the rest, and the arrow keys then skip them.

**The open moment** is one step, one line someone said, or one reflex. Above it stand a few plain sentences: what they
said, what it thought, what it said and did, and if it didn't, why. An answer that looked something up is one moment, with
what it said seconds later. Below them, three columns:

| In: exactly what the model was sent | Thought: what it made of it | Out: what came of it |
|---|---|---|
| each question of the step, every letter of it, with where each piece comes from and what is new in it | its answers, its feeling, how long the model took, and the whole answer behind one click | each act it asked for, `pai-act`'s word on it (played, queued, passed over, refused, and why), what the part did, and the words it said |

In the middle column what changed since the step before is bright, and what didn't is dim. A name with a number (#321) shows
its whole id when you point at it.

**In: exactly what the model was sent.** Hold a step (space, a click on it, or "Show exactly what was sent") and the page reads
what `pai-thought` sent for it from the day's record, which takes a second or two:

- **A tab for each question** asked in that step's time: the full thought, whether a skill fits, a small look at a picture, whether
  something they wait for has happened. A small question has a number of its own (`…-41-fits` isn't step 41's), so the page goes by the time.
- **Where it comes from.** Green is `world/state`, and which field of it. **Red is NOT `world/state`**, with the topic or the place it
  comes from. Black is our own pages and words. The bar on top adds up their letters.
- **Its parts in the order they were sent.** What hardly changes is one line each, with its size and what is new in it since the last
  question of the same kind; a click opens the exact text. The moment itself is open: why now, what happened, how things are now, the pictures.
- **New** stands in bold with a small mark. That time has passed is nothing new.
- **"As sent"** shows the messages one after the other, nothing changed.

While it follows live, while the record is being read, and where there is none (an older build, a forget, words left out on purpose), one
sentence says so, and below it stands what the step had as this page tells it from `world/state`.

**A wrong or missing source** is mended in one place, the table in `sources.js`: what a line begins with, and where the code of
`pai-thought` takes it from. A line that no row fits says "source not known". Once the record says itself where each piece comes from
(`facts.from`), the page goes by that.

**A link to one moment:** "copy its link" on an open moment gives `http://127.0.0.1:8770/#moment=<its id>@<its time>`, for a
computer where this page runs for the same robot. `#moment=<id>` alone opens it too: a thought's, a line's or an act's, as
the journal and the bus name it. If it is older than the last 10 minutes, it is read from the day's record, whole, in the same
three columns, and held. Without its time the whole day may be looked through, which can take a minute or two. There ← → open
what came before and after in the record. Three things the record doesn't keep, and the page doesn't make up: the picture (only when it was taken), the
feeling, and the exact place it had read up to in the list of what happened. Beside a copy of a record the strip isn't shown.

**Below, closed until you open them:** the live flow with any topic raw; what it sees, hears and follows now; the
conversation, with a box to type a line to it; every step in a table, those cut short too; the last 10 minutes in
numbers; and the day's record.

**The day's record** (contract 0.124) is what the robot keeps of each moment for a day: all the model was given and all it
answered. With the section open, it shows the rows of the moment you hold open, as they are. Give it a time to open an older one. A robot
whose build is from before 0.124 has none, and the page says so.

**To try a move,** type it as a line ("look left"). `pai-act` takes an ask from the brain's own programs only, so this
page has no button that moves the robot by another way.

**What had happened** in an open moment is `pai-world`'s one list (`happened` in `world/state`), the same that `pai-thought` and
`pai-talk` read: each thing once, in order. "By time" beside it means that this build doesn't say how far a step had
read, so the page goes by when each thing came. The `signals` in `world/state` aren't shown there: each is a topic of
its own, in the live flow. On a build without the list, the page shows what was heard and what
changed in the room.

## What it reads, and where that goes

- **Everything on the bus, whole,** the topics that stay on the robot too (`pai_msgs::STAYS_ON_THE_LAMP`), the camera's
  pictures, and the words heard and said. **Run it only on a robot you may watch that closely.**
- **Never:** sound, `mind/thread`, memory's contents, a private service's asks and answers, or any key or credential.
- **The day's record, one moment at a time,** only when you hold that moment open, with what the thought before it was told and
  answered, and the small questions beside it, to show what is new. A step is asked for once while it is open, and never while the page
  follows live. It is read over your own login and shown on
  your computer alone; the server keeps none of it. The page lets it go on a forget, when you open another moment, and when
  the robot can't be heard. It has what was said near the robot and not to it, too.
- **It stays in memory on your computer** for 10 minutes and is served on `127.0.0.1` alone. Nothing is written down but
  `serve.log` (in `~/.cache/robot-monitor/<robot>`), which has no word of it. A forget on the robot
  (`memory/forgot`, `memory/forgot_one`) clears it here at once, and nothing from before it is taken after it.
- **It goes when the robot can't be heard, too,** since a forget couldn't be: the strip is empty after a dropped link.
- **Post a screenshot only** with no person and no words in it.

It installs nothing on the robot and changes nothing there. It is a listener on its bus, as `pai-bus tap` is, so a
latency measured beside it is measured with it there.

- **Only while you watch:** its two SSH sessions start with an open page and end within a minute of the last one closing.
- **A shared lamp is taken in turns** (`os/docs/joining.md`, "Sharing a lamp"). While another holds it under
  [`lamp-lock.sh`](../os/tools/lamp-lock.sh) the page waits and says so. `--beside-the-lock` watches anyway: only where
  the PM said so.

**If it doesn't connect,** the page says why at the top, and keeps it there while it tries again.

**How it reaches the robot:** as `lamp-lock.sh` does, by `PAI_SSH`, `PAI_SSH_OPTS` (such as `-J <host>`), `PAI_USER`
(default `orangepi`) and `<robot>.local`. Or give the whole command: `--ssh "ssh ... user@host"`. The login needs
`sudo -n` there. `--port` changes the page's port.

## How it is made

| File | What it does |
|---|---|
| `serve.py` | the server on your computer: the SSH session, the page, a typed line |
| `lamp_loop.py`, `journal_filter.py` | run on the robot from standard input: the bus's messages; the journal's step times, by fixed rules, never its words |
| `media.py`, `media_loop.py` | the pictures, the sound's level and the words, in a session of their own. The next picture is sent only once the last has arrived, so on a slow link they never queue |
| `record_loop.py` | run once on the robot for a moment you open: finds its rows in the day's record, by their ids |
| `kept.py` | the 10 minutes in memory |
| `moments.js` | puts the messages together as moments, by their ids. No page and no network |
| `sent.js` | takes one question to the model apart: its parts, its lines, where each comes from, what is new. No page and no network |
| `sources.js` | the one table of where each piece of that text comes from |
| `input.js` | the In column: draws that, or without it our own telling |
| `page.js`, `sections.js`, `record.js`, `media.js`, `page.html`, `page.css` | the page |

**What its agents did, and where the seconds went** (`agent/step`): each job from its hand-over to its end, its tools by
name, and how long each call of a model took. Whose a model's call is isn't told by the robot, so with two jobs at once it
stands beside them.

A part of the world or an answer that is new on the bus shows by itself: the page draws what is there and has no list of
its own to keep.

## Test

```sh
python3 -B -I monitor/monitor-test.py
python3 -B -I monitor/media-test.py
node monitor/moments-test.js
node monitor/sent-test.js
```

`serve.py --replay FILE.jsonl` plays recorded lines of `lamp_loop.py` again, and `--media-replay` those of
`media_loop.py`, with no robot. `serve.py --record FOLDER` opens moments of a copy of a day's record that lies on this
computer, by a link or a time, with no robot either (a time is taken as today's until a moment of another day is open).
