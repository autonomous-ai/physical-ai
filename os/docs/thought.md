# pai-thought: the stream

`pai-thought` is Brain v3's own small loop, piece 2 of the Dec 22 build
([#11876](https://github.com/autonomous-ai/physical-ai/issues/11876)). It holds one conversation
with the model all day, takes a step at a time whenever something is new, and publishes each step's record on `thought/step`.
It moves nothing itself: `pai-act` carries out a step's actions.

## Command line

```
pai-thought --bus-root DIR [--second-config FILE] [--models FILE] [--model NAME] [--model-base URL] [--opening FILE]... [--seen-dir DIR] [--clock-file FILE --boot-id ID] [--pictures N]
```

- `--second-config`: the voice's `second.json`. The stream reads its `llm_credential_file`, and
  its `llm_base_url` for a door line with no base, the way `pai-mind` reads them. The voice's
  `llm_extra` belongs to the voice's model (DeepSeek's `thinking`, say) and is never sent.
  Without the file the stream runs, says once that it never steps, and never asks the model.
- `--models`: the owner's door, `/etc/pai/models` by default ("The door", below).
- `--model`: the stream's model, over its door line. The settings' `llm_model` is the voice's and
  isn't used.
- `--model-base`: the model's OpenAI-compatible base, over its door line (https, or plain http on
  loopback).

**The door** (the PM's 05:05 and 06:36 on #12464): which model each program asks, and where, one
line a program, `PROGRAM MODEL [BASE] [WHAT=HOW …]`. `#` starts a comment. The robot's own lines are
`deploy/robots/lamp/models`, built into the binary; the stream's is `pai-thought
qwen/qwen4-35b-a3b https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1 call:web_search=look_up_web behind=/no_think`, the relay's Qwen route,
where the desk trials asked it. The owner's file (`/etc/pai/models`, or `--models`) goes over the
robot's line by line when it is there, so one line swaps the stream's model. A line with no base
asks the settings' own `llm_base_url`, as it is. No rule about a model's name lives in the
stream: which base a model takes is its line's, and so is what else is different with it (`door::Manner`,
[mind.md](mind.md), "The next model"). A line that isn't `PROGRAM MODEL [BASE] [WHAT=HOW …]`, a
program named twice, or a base that isn't https (or plain http on loopback) stops the start with
the line's number. The start's journal line names where the stream's line came from: `(the
robot's door)`, the owner's file, or `--model`/`--model-base` over it. The key is never in the
door.
- `--opening`: the files of the conversation's opening, read once at start and joined in order.
  With none, the robot's own opening is used: `deploy/robots/lamp/thought/` (`character.md`
  and `steps.md` as one part, `manners.md`, `record.md`, a blank line between the parts), built
  into the binary, so a lamp needs no path for it. `character.md` is who the lamp is, and
  `pai-mind` speaks from the same file ([mind.md](mind.md)). Its README gives the order and where each rule came from. **A robot that isn't the lamp**
  begins with its own `ROBOT.md`, its name and its parts in place of `character.md`, and the small questions that begin "You are a lamp on somebody's desk" name it ([robot-file.md](robot-file.md)).
- `--seen-dir`: where the day's descriptions of what it saw are kept ("What it saw today", below);
  the unit gives `/var/lib/pai-thought`. With none, nothing is described or kept.
- `--clock-file` with `--boot-id`: the virtual lamp's scene clock, as `pai-mind` takes it.

Every request is a streamed OpenAI chat completion at `{base}/chat/completions`, sent by
`pai-mind`'s client at temperature 0.3, with `reasoning_effort: "none"` to turn thinking off, and
no other field; the question whether a skill fits alone thinks a little first (below). **Every thought is asked what it wants to do, so each goes at 0.3.** A thought that only thinks would go at 1.0 (`THOUGHT_TEMPERATURE`,
`Stream::thinking_with`), and since 30 December there is none such: a thought begins only for what was waited for. At 0.3, a reply's, the
same scene gave nearly the same thought, 62 new ones in 100 steps against 98, with every record whole and as much of what is there
(29 December, #13080; `os/tools/brain-counts/qwen/a_new_thought.py`). Asked what it wants
to do, warmer it wished 22 moves an hour in the room, not 16. Every question beside it goes at 0.3 too, whether something has
happened, where a thing is, what was. **At start** the stream asks the route a one-line chat ("Say ok."), so a route
or a field the service refuses shows in the journal before any step: "its model answers (HTTP
200): a chat in N ms", or "its model can't be reached: " and why. After a power cut the lamp is up before its network is: the first step that gets an
answer then says "its model answers by now", which the arm's check reads as the newest word on it. **A refusal says why:** a
status the service gives is journaled with the service's reason, its error's `type`, `code`,
`param` and `message` (printable, 300 bytes at most), never the request's words. (Until 23 Dec the
start asked only `GET .../models`, and every step went to the voice's DeepSeek route with the
voice's `llm_extra`: every step on the main test lamp failed 400, #11876.)
The unit is `deploy/product/pai-thought.service`. It runs as root, because the settings and the key
in `/etc/pai/voice` belong to root, and it reads `/etc/pai/voice` read-only.

## A step

**The day's parts.** At start, after the bus opens, `pai-thought` asks `pai-memory` for four pages
through its private `memory/page` (contract 0.40): the owner's page (`{"page": "person", "who":
"owner"}`), what was asked of the lamp from then on (`{"page": "asked"}`, contract 0.263: "don't talk
to me unless I ask you", each line with whose it is), what each of them asked (`{"page": "asked_by_all"}`, below) and the newest earlier page (`{"page": "yesterday"}`), 500 ms each, taking the reply from
`pai-memory.service` alone. The owner page supplies structured routines only. The opening includes
what was asked and the newest earlier page just before the record. The page names its actual
weekday and date. Its age counts local calendar days, even across days with no pages. If the
clock is unset or the date is no longer earlier, only the date is given. No memory, no
answer or no page leaves a part out, and the stream starts without it. The journal says which
parts it holds, never their words (`src/day.rs`).

**What was asked of it stands in each moment too,** last, one line each and for as long as it is on the list:
"What the person you live with asked of you at 14:10 on Saturday 26 December 2026, and it holds: Speak to them
only when they ask you something." (`day::holds`, contract 0.419). After the last of them: "See whether what you are about to say or
do, and what you noted, is something they asked for since, or goes by this." In the opening alone, thousands of
words above, it was gone by: with "don't talk to me unless I ask you something" on the list, the lamp made ten
remarks in an hour (27 Dec). The skill question has the lines too, without that sentence. It isn't kept with a
moment gone by. One asked for a time ends by the clock, any other when they take it back or let the lamp off, which
is `pai-mind`'s to hear: asked to see it itself, the thinking spoke again in only 4 to 9 of 30 ("the quiet time is over").

Somebody who doesn't live with the lamp has their own told while they are the one there (`Day::asked_beside`),
as the talk has them. What is between the lamp and whoever asked it has its words only in a moment with them alone
in view; else, and in the opening, it is "Keep something they told you to yourself."

**With nobody there, what each of them asked holds.** "Leave your light on when I go" may be a guest's,
and it is meant for just the time when that guest isn't there. So while the world says that nobody is
here, the question whether a skill fits (0.326) has everybody's wishes in place of the opening's, each
with whose it is, by name where the lamp has one (`day::Day::told_alone`). That question alone has
them all, never a step: it is answered with a skill's name or none, so nothing one of them asked is said to
another, whoever comes in meanwhile.

**"Remind me to call the bank when I'm back"** (contract 0.433) is no wish that holds now, so neither the opening nor a
moment has it. It waits (`once.rs`, `deploy/robots/lamp/thought/once.md`). Whether what they named has happened is a
short question of its own beside the steps, to the steps' own model: only while something waits, and only once who is
there, what they do, what was said or how long they have sat has changed. It is told each wait in their words, who asked
and when, and whether it has seen them all the time since, which is a sum of three numbers and so the program's. A step that
judged it beside all else said it too early in 8 to 17 of 80 moments; the question in 1 of 100, and in 46 of 50 at the
right one (Qwen, 27 Dec). Somebody its eyes lost for 10 s was still taken for back in 11 of 42. What has happened goes out as a `talk` on `act/request`, as any other line of the lamp's
own, and names the wish it does (`args.asked`). It isn't asked about again while that is on its way. At its end (`act/progress`),
however late, `pai-thought` has memory take it back if they were told it (`memory/forget`, `asked_back`), and again for as long as
memory still has it. They were told it when it was heard to its end, a person stopped it, or they had heard it from the lamp
already. Cut before that, or left unsaid, it is asked about again. So is a question that got no answer, once a step has one; and what
the last step saw counts as a change too, as it may be what they wait for. So does music that begins or stops (contract 0.471). The day's record has the question with the cause `once`.
**Words that ended with nobody here were told to nobody** (`Told::ToNobody`, 31 December): "tell me when the music stops", they fetch a coffee, and the empty room heard it. It stays on memory's list, isn't asked about while nobody is here, and
once somebody is, it is asked anew, told all that has happened since before it was said. Beside the wish stands when it had told nobody of it (`once::told_nobody`): a bang is over in a moment, and the page of the day takes it out of what is told. The first question answered with somebody here takes that sentence away again, whatever it says. That it moved or lit up with the words makes no difference: what stands on this list is only ever something to say. *What it costs:* somebody who sits there unseen for over a minute hears it twice.

**Asked again when a page changes** (contract 0.115), never on a clock. `pai-memory` says on
`memory/pages` how often each page was written, on a change and each second. `pai-thought` reads
it from `pai-memory.service` alone, and asks for the pages in the background when the count of the
person's page or of the newest earlier page, or memory's run, isn't the one it has (`day::Follow`); so too for what was asked,
and once more when something asked for a time is over (the answer's `each`). So an
opening made before memory was up gets its pages, a changed page reaches it within about a second,
and the previous page is read again with the day's turn. An ask that failed, for any of the three, is made again at the next
second's word. When the pages differ from the opening's, they take the opening's place, and the
conversation, its history and the day so far stay (`Stream::set_opening`). No answer changes
nothing, so a memory down for a moment never takes the pages out (`day::Told`).

**A forget.** Memory alone supplies the [private change](contract/0.493.md).
The stream matches a question and its replies as one exchange. It keeps
independent exchanges, notes, completed finds and descriptions. A remark
waiting for someone to turn also loses its place if it depended on a
forgotten line or lookup. A full or unverified forget clears everything as
in [0.108](contract/0.108.md). In both cases the model starts with a clean
opening. Mixed history, drafts in flight and raw pictures go. Old replies
and rereadings cannot restore words. New lines arriving while the opening
is read again wait for the next step.

**The skills' list** is the world's: what the lamp can do (its part `can`) and how each of it stands now
(`signals.now.skills`, contract 0.609). The ordinary step
lists available agent pages, one line each. It can start one with
`- task: sort my notes {"skill":"sort-notes"}` (0.217). It leaves out pages
that are off or waiting for camera permission, and those that reach the owner's
account (`account`, 0.578): such a page is the talk's, started with the person's
line. Started by the thinking it has no line, so `pai-control` refuses its read
and its agent said it couldn't tell who asked (calendar and mail, 31 Dec, on a
lamp). Talk has the tools for spoken
requests. The separate moment picker uses `when` (0.326), and the schedule
starts work at its set time (0.358). A forget keeps it. Until the world has said both, an opening goes without.
A list that differs takes its
place at the opening's end, the day's parts and the conversation kept. The journal says "the opening takes the skills' newer list: N
skills", never a skill's words. While the world doesn't know one of the two, what was known goes on. `skills/changed` (contract 0.115) is read for
one thing alone, which the world doesn't say: that `pai-skills` began anew, so that what it had under way gets no end.

The conversation is the opening, then an entry for each thing that happened (below, "The history"). Each
step's request appends a new moment, made of:
- the lamp's local time and date, `It is 09:32 on Tuesday 22 December 2026.` (`stream::time_told`, the system's
  zone through `pai-local-time`, followed as setup changes it; the scene's clock on the virtual
  lamp). It is left out before the clock was ever set (before 2025), so a lamp up before the network
  is never told a wrong hour;
- each routine on the person's page due now: `A routine due now, from their page: - 09:30 mon-fri:
  coffee`. The routines are the page's `## Routines` lines in the one fixed form, `- HH:MM DAYS:
  what` (`pai_msgs::routines`, which the night's tidy writes through memory, at most 8), read again
  whenever memory gives the page again (`day::routines`). A line in any other form is not a
  routine, and no code reads a routine's words. One is due within 5 minutes either way of its time,
  on its days, and never across midnight (`day::due`). Qwen with thinking off doesn't match a page's
  times to the hour itself (tests-9674 on #12464), so the code does the sum and the model decides
  what, if anything, to do;
- the picture (the newest `world/state`, cut down to who is in view, `here`, focus, touch, air,
  a laugh or a raised hand in the last minute, mood, doing, the needs, how long since anyone spoke,
  `pai-world`'s one line of what is new, and the country of the time zone a person set, never the
  zone's name);
- the `world/events` since the last whole step. Not all kinds start a step (below); the rest are
  told too and wait for it, so a
  step's own nod doesn't start the next one, and the `conversation` and its end that
  every line in a busy room brings. Each, and each line heard, says how long ago it came:
  `  - 1 s ago: arrived (track-1)`. That somebody talks or has paused is a state, told as "Someone is speaking, for 40 s.", and no event. All
  that wait are told. 96 are kept (`KEPT_UNTOLD`): what is new to it (`weigh::is_new`) before a face that passed or turned, of each the
  newest, and how many had to go is told (`(9 more since the last moment, not kept)`);
- each final `hearing/line` since then, told with all its fields except its times: the line's id,
  who, and the words and how they sounded once piece 4 adds them to the message, with whether it
  called the lamp and why as `pai-mind` last said it (`call/verdict`, contract 0.114). The line goes
  out before anyone has judged it, so a verdict that comes while the line waits is told with it, and
  one that comes after its step began is not.

**What has happened** is told in every step, each thing once, oldest first, with what came of it
(`Stream::happened`; the product owner, 24 December: "we need to feed the history of events"): in the history
once a step was told it, and in the moment, with how long ago, when it came since:

```
What has happened since, oldest first:
  - 12 s ago, sudden_sound
  - 9 s ago, your act: talk ask what the noise was (not said: they are on the phone)
  - 3 s ago, your act: move.look_up (did, your ask, 2 times in a row); they: cut in, 1.4 s after
```

Nothing is hidden for its age (contract 0.116): the oldest goes to the page of the
day, past 24,000 characters with the history's records (`LONG_CHARS`; 300 for each thing). What the moment tells as new,
with all its fields, isn't told twice.

- **What people said** (`stream::Heard`, from `hearing/line`, only lines with words). Who a line was for is
  `pai-mind`'s word, whenever it comes. A settled `said_to` ([0.425](contract/0.425.md)) gives the listener,
  for example `said on the phone`. With an older settled no, the step reads `heard in the room`.
  Until then it reads `they said`. The field can come from the verdict or the world's entry for
  that line. No words are copied from the entry. Sleep and a wake let nothing go.
- **That a person stopped it,** by a word or by hand (the stop on `act/request`), among what has happened, with how long
  ago. The step under way as it came is let go, as it began without knowing it (`stops.rs`). The gate holds the lamp's
  own acts for three seconds after it; from then on it is the stream's to judge when to do
  something again (contract 0.283).
- **That it was told to wait,** as something that happened, and from then on in every moment, with how long ago, until
  somebody speaks to it or touches it (`signals.told_to_wait`, contract 0.346). What it was at is among what happened, as
  cut short. The gate holds nothing after a "wait": whether to ask if it should go on, and when, is the stream's to judge.
- **What the world said** (`world/events`): new in one moment, and in the history after it, so a knock is
  still known ten minutes later. An event that says only that somebody talks (`WorldEventKind::is_of_a_line`:
  `conversation` and its end, `called`, `faced_line`) isn't kept: the line itself is.
- **A full or unverified forget** clears the whole list. Sleep and a wake change nothing of it.

**The lamp's own lines** (`stream::Said`) say whether they were cut short, and then tell what was heard, as the
voice counts it (`heard` on `act/progress`), and apart from it what they did not hear, until the lamp has said that
after all. They come from
`voice/line`, the voice's one message for each line it plays,
the lamp's own words and never a person's, so the stream knows what it already said and doesn't
say it again (the product owner at the desk, the PM's 11:53 on #12464). They start no step. A
forget lets them go, since a reply can hold what was forgotten.
A remark of its own is told as its first sound goes, and so its line can't know that somebody will speak over it. It counts as cut as soon as
`act/progress` says that fewer of its letters were heard than it has.

**The lamp's acts** (`stream::Did`, from the ends on `act/progress`) are in that list with how each went: `did`, `failed`,
`cut` or `dropped`, why, and by whom. `your ask` says that a step of this run asked for it, and the act is
then told in the words that step wrote (`talk ask what the noise was`); any other, a skill's or the talker's,
by its own name. So the stream knows it is already looking at someone (the PM's 12:25 on #12464: 192 looks at
one still face in 7 minutes), and what it was refused. The same act with the same end again, and nothing
between, is counted on the one before. A line that was said is told by its words, not as an act too.
They start no step. `pai-world`'s own `outcome` event, which has only the id, is left out.
An action the record leaves out, a move the body doesn't have or a light's time that is none, reaches
no part, so the stream tells its end itself, the same way: `your act: body somersault (dropped,
unknown move, your ask)`.

**How long things have been so** is told in words under the picture (`pai_mind::now::Now`, the one function that tells the talk too, from the
same `world/state`, on the host's monotonic clock): `Someone has been here with you for 40 min.`
(`here`, which `pai-world` holds 20 s so a turn away is no leaving; with `here.nobody_since_us` it goes on `; before that you saw nobody for 3 min.`, contract 0.271), and with nobody at the desk by the eyes (`signals.desk` is `away`: no near face for 20 s; while the eyes say nothing, with `here.someone` false), `You see no face now. The last one you saw was 12 min ago. Someone last spoke here 2 s ago.`
(`seen.face_ms_ago`, `heard.spoke_ms_ago`, `touch.ms_ago`; the talker's words, `pai_mind::unseen`,
contract 0.123): never that nobody is here, since someone out of its sight looks the same. Beside it, what was said since then and to whom:
`What you took as said to you 2 min ago came from nobody you saw.` where something was (`here.last_heard_us`, contract 0.537, by the settled verdict and not by its name; told only while
`here` has nobody, or a last sign: nobody may still be there out of its view), and once a line since then was judged to be for a person or the phone, `People have talked here since then, to each other or on the phone, not to you.` (`happened`, `now::LastWith`).
Without it, it was told that somebody had spoken 9 s ago and not to whom, and three times in twenty minutes it spoke into an office where nobody was with it (28 December, #13038). While someone is at the desk and only their face is out of view
(they look down, or the head turned), nothing is said of the face: told so, the model took its coming back for theirs and
greeted them, in 7 of 16 made talks against none. While somebody sits there, `Someone has been sitting at the desk for 50 min, for the first time today; before that nobody sat there for 14 h.` (`signals.desk`, contracts 0.170 and 0.314), each as far as it is known, and with the owner's yes to seen activity `You last saw them drink 40 min ago.` and `You have not seen them eat in the last 52 min.`; where `pai-seen` looks for it, also their last yawn, the work they were seen at and how they sat in the last minute (contract 0.317) Then `Someone is speaking, for 2 s.` (`turn`; or
`has paused in the middle of speaking`, or `is speaking again after a pause`: never the state's own name, as "resumed" was taken
for a word they had said, nor "to you", which isn't known until the line is over), and `What you are doing now:
move.look_at_face (body, for 4 s); light.warm (light, for 2 min).` (`self.doing`). **The body's posture** too (`self.posture`, the PM's 18:08 on #12464:
"why is my lamp sitting down? Does it even know it's sitting?"): `Your body: standing, 30% up,
for 3 h 5 min (a person asked you to stand at 30%).`, its `since_us` and `asked` once `pai-body`
says them (#12703). Who had it stand or fold so ends that line (`Now::chosen`, from `signals.now.acts`'
`posture`, contract 0.119): `, because a person asked you to` or `, because you chose to`, only while
that is still why: once the lamp has been the other way since, nobody is named. Where a hand left it (`by_hand`),
the line ends `, because a hand left you there`. A stand from 95% up is told as 100%, as the reading wavers. Settled at rest it is `standing at your full height, settled to 65% up`: it stands as tall as it can, and only leans a little. While it sits at rest, `You have sat the same way for 12 min.` A new lamp is told first what it has not met yet, only what is still open. Until its first talk is over, as what it would love to know: `You are new here: nobody has talked with you yet, and everything is a first time. What you don't know yet and would love to: how it feels when somebody touches your head.` After it, as a fact: `You have not yet had your head touched.` (`self.meeting`, contract 0.212).
(`Now::sits`, from `world/state`'s `signals.sits_since_us`, contract 0.148), so that it can think of sitting another way (`shift`). And `A hand is pushing your body, for 4 s.` while `self.hand` says so, and `Nothing is pushing against your body.` while it says that none does. **How its last move went** stands behind that (`Now::moved`, the newest of `happened`'s ends by the body that began): `Your last move, 3 s ago, was done.`, or `was cut short, as something pushed against it`, so that a note of its own that its head is stuck doesn't stand there alone (#13196).
**What was asked and still waits** is told last (`Now::waits`, from `signals.now.acts`' three `waiting`): `Asked
for and still waiting for its turn: dance (a person asked for it, for 4 s); look_up (your own
idea, for 2 s).`, so it isn't asked again.
**A skill under way** is told after that, for as long as it is (`Stream::under_way`, from
`tasks/progress`, contract 0.217): `Work of yours under way: be a storm (act-it-out, your own idea, for 12 s);
look-for-things (a person asked for it, for 4 s).` Its own is told in its own words, any other by the skill's
name alone: what a person asked for, in their words, stays on the lamp. The clock's next step begins with the answer to an
ask (`Stream::awaits_a_start`), for as long as `tasks/progress` is heard. One that a change starts sooner is told
`(act-it-out, your own idea, asked for 0 s ago, not begun yet)`: told only that, it asked again in 11 of 17 runs, and told that it
began, in 1 of 20 (#12831 c8064839297). That it began is told once,
where the acts' ends are: `your act: task be a storm (began, act-it-out, your ask)`; one that never began, there too,
with why, also when `pai-tasks` lost it in a restart (`since_us` is after the ask). A refusal can leave no row in
`tasks/progress`. While waiting for a start, the stream also reads the matching end from
`act/holds/tasks` (contract 0.336). A late copy on `act/progress` tells it nothing twice.
With none of this said, it asked for the same skill again in the next step in 10 of 17 runs (core-loop-m2,
#12831 c8063165055).
**What it asked its voice to say** is told among what has happened, in its own words, until it is said or let go
(`Stream::not_said_yet`): `3 s ago, your talk: ask what the noise was (asked, not said yet)`. From its first sound on, which
`pai-act` tells on `act/progress` under the talk's own ask, it stands there as `(you are saying it now)`: told as not said yet
until its last word, it asked for the same offer again while they were hearing it. It is said once
`pai-act` names it no more in `signals.now.acts`' `voice`, and let go once its end is told, with why. The clock's next step begins
before the ask is out, so without this it asked the same question in three steps in a row, and two were heard (Pipeline's
record, #12831 c8066171459). Told so, it asked again in 0 of 24 steps, not 8 (core-loop-m2,
c8066931281). While the world has no `signals.now.acts` nothing is told of it. Its own words to say are left out of what waits, above, so they are told once.

**Each thought is asked what it wants to do** (`Stream::is_asked`), as one begins only for something new or something it waited for (below, "It asks its model only to understand something new"; 30 December, #13196).
*What follows is how it was while one thought began as the last one ended, and holds for a stream without `only_for_what_it_waits_for`; what counts as new there still says when somebody's own time has something to weigh.*

**It was asked what it wants to do when something was new** (`src/weigh.rs`, #13038, 28 December). It was asked
with every thought, some 1,430 times an hour, and one time in ten it said yes: of 148 moves an hour in its own time, 146 came with a
thought of the clock's. With the same before it, what it chose last still stands.
- **While nobody waits for it** (`View::waits_for_it`): in a talk with it, with an answer that it owes, a hand on it or somebody in need it is asked every
  time, as before, and to wake somebody who hasn't stirred. **A face that is turned to it isn't that by itself.** With people at the desk before it, it was asked
  462 times an hour, and made 115 moves of 5 cm or more an hour that nobody asked for (29 December, #13122). The page says all the while that somebody is turned to it.
- **What stays is no news:** that somebody is turned to it, is near it or sat back again is a fact on its page, like the light. Such shifts of people at a desk
  had asked 276 times in 39 minutes, 264 times just after the same one had. Nor is it new the first time in their visit: the world had begun 108 visits of three or
  four people in 19 minutes (29 December, #13122), so nothing says which time is the first. The head looks up at them by itself (`pai-attention`), unless the thinking has it look at a thing just then.
- **New is** what somebody or something did: who came, left, touched it or spoke to it, a sudden sound, the air, the
  slide, a mute, a part of it that fails, work that has ended, and of what people say to each other only that the room gets busy or
  quiet. Beside that what its second look finds new where it looked before (a thing that came, is gone or changed, whoever sits down at its own desk, and until the room is `busy` who else came into the picture or went; never how somebody sits now), the room as it first sees it standing after its eyes were shut, what it looked up, a routine as it falls due, and a
  voice where nobody is, once `call/verdict` says that somebody spoke (not `nobody`, not the lamp's `own`), until the room is `busy`: that nobody is there says only that nobody is at the lamp. **Never what it did itself**, nor a face that came or went by its number alone.
- **A line said with a face turned to it is no news by that.** Its verdict says what it was (`call/verdict`): one for the lamp is new by its call, one for
  somebody else is none, and one of which nobody could tell whom it was for is new. Two people at a desk talk past the lamp: of 61 such lines in two
  hours 56 were for somebody else, and all twelve moves that followed came of those (29 December, #13122). What is for somebody else is told with the next thought, and begins one only once their talk is over and it had waited for that.
- **What somebody is seen to do is new too,** once each time: a yawn, a stretch, a cheer, a drink, a bite, a hand that lets go of its head, and
  music that begins or ends. The world tells these as facts that change and with no event (`Deeds`). A fact that is gone for a moment and there
  again is of the same time, and music nobody can make out just now hasn't ended.
- **It stays new until a step that was asked about it has answered.** One that failed has weighed nothing.
- **Asked** in its own time, the moment says `Something is new since you last chose what to do.`, and the cat's lines have it lift its head for that.
- **Not asked,** the moment says `You have weighed all that came, and what you chose stands: …`, and what the step writes to do with its
  body, light or skills isn't taken, nor kept in its history. A note, a look-up and what it feels are. **So is what it has to say:** its
  voice weighs that, and a pan that smokes may be seen by nothing but its own picture. Its eyes stay on what they were on.
- **Its own moves are few, and never the same twice running** (`manners.md`, #13318). Two moments show it: beside somebody
  at work it lifted its head a few minutes before and, with nothing new, takes no action; something new after its own nod is met another
  way. Watched for five minutes, a living thing moves by itself about once (row E7's bar, 12 an hour). With people at the desk the
  thinking had moved the head 66 times an hour by itself (29 December, #13122). How often stays the model's: no code holds a move back.

**What it keeps to say until they turn to it** ([0.288](contract/0.288.md), `Stream::kept_until_turned`):
`- when they turn to me: say hello` is a `talk` with `when: "turned"`. It isn't asked with the step. Each moment tells it
(`You keep this to say when they turn to you: "say hello".`) until the world tells that somebody turned to the lamp: then
its voice is asked, with the time it was chosen. Once the world says that nobody is here (a turned back, with no face to see, is no leaving) it is let go. So it is once a word went between them after the step that chose it began, or a person stopped or muted the lamp (`Fresh::over`). The stream is told why. A
forget lets it go too. The step's moves don't wait with it. One is kept, the newest.

**What it keeps until there is room for it** (`Stream::kept_for_room`, #13038, 28 December). A talk of its own goes to its voice at
once, as ever, and `pai-mind` weighs it: what can't wait, a danger, is said. One that wasn't said as they were talking with each other,
or on the phone, isn't thrown away: nobody noticed anything of it. It was, and so it was wished for again every 12 s: of a day among
people 290 such remarks were 24 different things, 40 of them one thing in seven minutes, and 16 of the 24 were never heard.
- **It is told so:** the end says `not said: they are talking with each other, so you keep it until there is room`, and each moment
  `You keep this until there is room for it, and your voice says it then by itself: "ask whose umbrella that is".`
- **Its voice is asked again** once nobody speaks, a step has ended since, nothing else of its own is under way, and it has been quiet
  for longer than it was whenever there was held to be no room: whoever wasn't through after 14 s of quiet isn't after a shorter one. That is the quiet it was *asked* in, also where somebody speaks as the "no" comes (`Stream::no_room_in`).
  **Where a thought is asked only for what it waits for** (`Stream::only_for_what_it_waits_for`) it waits for no step, and for this instead (`Stream::is_there_room`): nobody has said a word for 10 s (`OTHERS_REST_US`,
  others have stopped talking), and refused in that silence it's asked again after twice as long (10, 22, 46 s): whoever listens on the phone is silent for minutes, and whoever has said their last word is too. Not in a gap between two sentences: there `pai-mind` was asked ten times in a minute. And not for longer than the last silence: behind a call in which they had listened
  for a minute it waited for one as long. What gave way to a question of theirs comes behind the answer, without that wait.
  Only the gist is kept. With the time it was chosen the mind weighs it by what is so then, finds the words then, and leaves it unsaid
  if it no longer fits. The ask has an id of its own, `<step>-<n>-again-<how often>`.
- **It is let go** when a person stopped or muted the lamp or told it to wait, when it made another remark of its own, when they went, or when somebody
  else is there. They can only have gone if somebody has been here since it is kept (`ForRoom::there`): a lamp that hears people and sees no face takes the room for empty, and there
  the same remark was let go at the next look and thought of anew, 19 times in an hour (#13331, 31 December). So at a forget. One is kept, the newest. **A line to the lamp doesn't end it, nor the answer to that** (#13165, 29 December): it waits until they
  are answered and there is room, and the mind then weighs it as a thought from before their last words ([mind.md](mind.md)). Until then any line ended it,
  whatever that was about, also one taken for the lamp's by mistake: 32 of 175 of a day's kept remarks.
- **A skill it picked waits in the same way** (`Stream::skill_for_room`), and longer where the world says whether it is so still: there neither what they say to the lamp nor what the lamp says ends it, a remark of its own either, as the air
  is no better for that. A stop, a mute, a "wait" and a forget do, and that it is no longer so. It doesn't begin before they are answered. Until 31 December any word ended it: 54 of 114
  that were let go in a day, each picked anew (#13392). Whether the lamp has brought the thing up already the mind asks of each sentence that it words for a skill (`asked_before.rs`), the air's too; of a skill's own fixed words nobody asks it.
  - **It stands though they go,** where the world says whether it is so still (`Fit::is_told_by_the_world`): a fact tells of its kind (the air), or its file has numbers, and with somebody gone nobody has sat for an hour. The other 60 of the
    114 were let go as they went. It isn't said into the empty room, and whoever comes next is told of it, once. One told in words alone ("a head that has just come up") is let go as they go, as somebody else is there, and with any word to the lamp or of its own: nothing says when that is over.
  - **Each has a place of its own,** the longest waiting first, and in one pause one of them begins: the next once somebody has spoken since. There was one place, and a second pick pushed the first out.
  - **A skill whose fact isn't so is on no list, and with none on it nothing is asked** (`Skill::as_it_is`, `Stream::fits`): stuffy air by `air`, posture by `signals.desk`, light out and not feeling well by `self`. As such a fact comes to be so the question goes out by itself (`Stream::fact_comes`), and not behind the next thought. A skill that has words alone, without a `[seen]` in its file, is on the list always, and is asked about behind each thought.
  - **A "none" about the lamp itself stands** (`self.condition`, `Skill::is_of_itself`, `Stream::let_be`) until another part has failed, it is well and fails anew, or somebody else is there: `not-feeling-well` was picked at the first asking or never, and during a film with one part failed it was asked about 68 times on end for nothing (1 January). Of air that is stuffy it is asked again behind each thought, as one pick in six came after more than three "none", and of `light-out` too: somebody who has just left may be back. Kept in no state: behind a new start it is asked once more.
  - **One more try that finds no room adds no line** to what it did, nor do the words that were dropped with it: the wish stands as it stood, and each thought is told of it, and how often and for how long there was no room: "… it begins then by itself: skill stuffy-air, dusty. There was none 12 times in 9 min." So with a remark of its own. Told each time it was 67 lines after ten minutes of others' talk.
  - **The world knows of it** (`waits` in `mind/state`, [0.612](contract/0.612.md)): the skill, its kind and since when, and no word. So the talk has it before it, and names it in `mind/decision`'s `tells` once it has told them: then it waits no more (`Stream::has_told_of`). A thinking that begins anew finds its wishes there, as it finds `told`.
  - **Said once, it is said until it clears** (`said` in `mind/state`, `Stream::clears`): a kind that a fact tells of isn't on offer once they have been told of it, by its own sentence or by the talk, until the world says something else, or that it began anew since. The question's page said so in words, and the model was asked each time all the same: in a home with the core skills that kept every one of 3,374 questions of a day going, 28 of 100 without it (#13392, 31 December). Stale air that was said says nothing of the dust. It counts no minutes.
- **So does what gave way to somebody's words** (`Stream::gave_way`, #13080, 29 December): one that wasn't said as they spoke first
  (`superseded`, `user_interrupted`). It had to be wished for anew, and that wish, in the step that was told their question too, was taken
  for a second answer to it: "something is burning" gave way to "what time is it?" and was never told. It is kept if anybody spoke since
  its voice was asked; if nobody did, the mind has weighed it with their words known, and that was the answer.
- **It waits for all of them:** a wish doesn't say for which of those in view it was. While one it knows is out of view, and all who are
  there are known, it isn't said to whoever stayed. Whoever talks with somebody looks at them, so they are often back in a moment. Of
  strangers nobody can tell, as a face's number changes.
- **A skill it picked waits the same way** (`Stream::skill_for_room`, #13080, 29 December). Its run says nothing while others talk, and
  what goes with its line isn't made either, so nobody noticed anything (`dropped`, `others_are_talking` or `on_a_call`; one that was cut had
  been noticed). Until then it was gone: on 28 December the lamp wished 60 times to tell people at their desks of stale or dusty air, and
  was heard 5 times. Its run is asked for again as `<question>-0-again-<how often>` once there is room by the same measure, **and only while
  it is still so:** the skill is on, its kind is what the world says, its maker's numbers are met. Else it is let go, and can be
  picked again. While it waits, the skill question doesn't offer it. Several wait, as above, and one told by a fact of the world lasts through what is
  said. A remark waits only while a skill is out. What a skill of a person's own makes *before* its line would be made twice.
The picture itself keeps `here` without its `since_us` and leaves `turn` and `doing` out: a
monotonic time means nothing to the model. So it doesn't greet someone who has been there all
along, nor ask again for what it is already doing (the PM's 17:34 plan on #12464, B1 and C1; the
product owner heard "you're back" after he had been there a while).

**What the light shows now** is told too, with whose it is and since when: `Your light now: warm at
level 3, the light you asked for, since 40 s ago.` It comes from `world/state`'s `self.light`
(contract 0.115), and the words are `pai_mind::light_now`'s, which the talker is told too: the
person's own light, the light you asked for, your mood's glow, the light of a skill by its name, of a
paired computer, of the app, or of another part. A colour or a level there isn't gives no words. The
since is the picture's: it changes only when the light or whose it is does, so the stream knows it
already has the light it would ask for (the PM's 16:51 on #12464: 686 light asks in 30 minutes, most
of them for the light already showing). It starts no step.

**What people did just after its acts** needs no telling of its own: the act and how it ended, what the lamp
said and whether it was cut short, the line that came over it and who left are in the one list, in order and
with their times. What it means is the stream's to say (the PM's 22:14 on #12831): a line that cuts the lamp
short may be a "stop" or a "yes, thanks!". `manners.md` shows four such moments. Nothing in code holds or
slows the lamp on them.

**When nothing came** since the last whole step (no event, line or frame), the moment says so
plainly: `Nothing new since your last step (4 s ago).`, so a quiet room reads as quiet. **The notes it
asked to be kept** from ten minutes before the last whole thought on are told too, each with its age: `Notes you asked to be kept in the last 10
minutes:`, or `Notes you asked to be kept:` once one of them is older (asked: whether memory took one is not known here), then `  - 2 min ago: "he likes green tea"` (the `note` actions of its own published
steps, `NOTES_KEEPS`, at most `NOTES_MOST` = 12), so it doesn't write the same note again (the
PM's 13:46 on #12464: 98% of steps acted and 97 notes were written in 10 minutes in an empty
room). A forget lets the notes go with its own lines. **A step told a line of
self-harm keeps no note** (`care` on `hearing/line`, contract 0.121; `stream::kept_nowhere`), nor does
any step while the conversation may still hold that line: the note goes to no page of memory's, to no
kept moment and into none of these. Its talk and its other acts go on as ever.

**Pictures stream to the model as images** (the product owner: "stream images directly to Qwen 4
every few seconds... like human vision"; the PM's 15:15 and 15:17 on #12464). A `Frame` is a small
JPEG (`Fresh::frames`; an empty one, or one over `FRAME_MOST_BYTES`, never). **A moment shows only
pictures of now** (the PM's 23:49 on #12464, point 5): the stream asks for one every third of a
second while awake and keeps the newest ten. **While somebody is here (`here`) or in view, by a face or a body, and when something moves in them, someone spoke, or
a change began the step (a touch, someone arriving), the moment shows all ten** (`PICTURES_SHOWN`, by the PM's daytime test of 24 December, or `--pictures N`, 1 to 10), oldest first, so the model
sees the movement; **else the newest alone** (`Stream::to_show`). Something moves
when at least `MOVING_PCT` = 2% of a picture changed since the one before it, as `pai-eyes`
measured it (`changed_pct`). **With nobody here it is the newest alone, whatever began the step:** a picture that differs then shows the lamp's own head or
its breath (140 of 141 such thoughts by the clock in forty minutes alone), and a noise is in none of the ten. Hands on the desk without a face, and who
has just gone out, are somebody here. In two hours alone nearly nine in ten thoughts carried them, at 0.4 s each (29 December, #13080; `os/tools/brain-counts/qwen/its_own_head.py`, `what_it_sees.py`). That number is a first one,
not measured on a lamp yet. **A step that brings words said to the lamp goes without a picture when the step just before looked** (`Stream::goes_by_what_it_saw`; said to it
by the line's verdict, `called`, or, while there is none, turned to it), and only while somebody still waits for it; the thought behind a talk that is over looks. They are waiting, and any new picture has the model's service read the whole opening anew, 1.1 s to the first word where it is 0.34 without (29 December, #12192).
It is told what that step saw and how long ago in its place, and the next step looks again, however much is said: never two in a row that came to their end without looking.
Whoever has come since is looked at, and so is anything that happened beside the words (`Fresh::to_look_at`): something falls, and they ask what that was. What somebody holds up as they speak is seen one step later; the talk has its own eyes for "what's this?".
**So does one that begins because something has just happened** (`HAPPENED`, by name), with what it waits for right behind its actions (`HAPPENED_FIRST`); not one that looks up by itself or for an hour it named.

**Such a step writes its actions first** (`ACTS_FIRST`, a line behind the moment, so the opening stays the one the service knows), and **its moves
and its light go to `pai-act` as soon as they are written** (`Stream::goes_early`, `Out::Early`), with the ids they have in the whole step, which
doesn't ask for them again. Not where words stand before them in the record, as they would have the number of those, not where they asked for one of them in a line that has no verdict yet, nor where somebody may be in need. Only where nothing in it is somebody's or goes with words: what it wants to say, look up or hand on waits for the whole
record, and its moves with it. They were there 0.5 s after the ask where the record took 1.2, and two readers liked them as well as those it writes
last (29 December, `os/tools/brain-counts/qwen/acts_first.py`). Breaks the answer off behind them, the move stays, and the next step looks and is
told what the lamp did. **Nor does it stand behind a step that nobody waits for** (`Stream::theirs_first`): once a line waits that was said to the lamp by its verdict, a step that has no such
words is let go (`theirs_first` in the day's record), and theirs begins at once with all that the other was told, by what the step before it saw; it looks where the one let go was to look at something. That wait was
1.8 s in the middle and 3.4 for one line in ten (57 lines among people, 29 December, `os/tools/brain-counts/slow_answers/first_of_all.py`). It holds too for a step that took their words in before anybody had said whom they are for. **A step with
words said to the lamp is never let go for more of them,** so each of those is thought to its end, and so is one whose move has gone out. Being turned to it isn't enough: people at the desk say a hundred lines an hour to each other with a face
its way. *Its price:* what only the picture of the step let go had shown is seen one step later, and what that one was just wishing for has to be wished again. A line of the eleven behind the actions is read as one in every step since (`record::parse`); before, a stray one there refused the whole record. The moment's words say `Your camera's newest picture is attached (0 s
ago).` or `Your camera's last 10 pictures are attached, oldest first, about a third of a second
apart; the last is the newest (0 s ago).`, and the pictures follow them in the same user message
as `image_url` parts (`data:image/jpeg;base64,…`, `Conversation::ask_seeing`). The history holds no
picture, only `a picture` on the line. None is shown once the newest is older than `PICTURE_KEEPS` = 3 s (a mute
closed the eyes, the camera stopped), nor one more than that before the newest, and a forget starts with none. **Pictures come with what the
stream saw before:** beside them, the moment gives the `seeing` answer of the last whole step
that was shown one (`What you saw before, 3 s ago: "…"`, by when that picture was taken; a step
shown none says the same on `thought/step`, as `last_saw`, contract 0.123), so what is new in front of it is
what differs. **The one it described last goes before them, small** (`Stream::described`): `Two
pictures from your camera are attached: the one of 29 min ago, then the newest (0 s ago).` and `What you saw in the first: "…"`.
While it says the same again, that one stays, so whatever has come since is new in front of it; once it says something else, that
picture takes its place. By its words alone it wrote its last ones again: a red box stood on the desk for 39 minutes, and none of
351 steps named it; with the two pictures 12 of 12 did (27 December, #13006). Also before the ten of a moment in which something moves (`11 pictures from
your camera are attached: the one of 29 min ago, then the last 10, …`): of a hand that puts a thing down they tell the hand. It goes
once somebody in it has left and somebody else is there, or nobody is, also where they were seen by their body alone and no body is in view any more (`Who::has_gone`: a coat on a chair is a body too), and with shut eyes, a forget or a refused picture; it
is in memory alone, one at most. A moment with a new picture never says "Nothing new". If nothing was heard or
happened, it says `Nothing heard or happened since your last step (3 s ago); only the picture is
new.` (the PM's 21:18 on #12464, item 1: "it doesn't start anything"; pictures held up to the
camera went unremarked). It isn't said over an answer, a move that failed, a look-up under way or what one brought (`Happening::is_told`): they stand below it, under `What has happened since`. **A long quiet with someone there** is told too, counted from when the last who spoke has stopped (a line of which `call/verdict` says that nobody spoke, or the lamp itself, is none, `voices.rs`: in an empty office a fan was read as 774 lines in 37 minutes, and by each the quiet began anew, also for what waits for a pause), and never while somebody speaks or has only paused, or the lamp's own voice is out (until 28 December it stood below "Someone is speaking", in 590 of 752 pages among people): `Nothing has been said
for 12 min.`, once no words have been heard or said for `QUIET_TOLD_AFTER` = 10 s and someone is
in view. **Having spoken last** is told too: `You spoke last, 6 s ago, and nobody has answered yet.`
(`You spoke 19 s ago, and nobody has answered yet: what you heard since wasn't said to you.` once `call/verdict` says so of
each line heard since; a "stop" or a "wait" is an answer),
while the lamp's own words are the last said, so it can leave the others their turn. Not while its voice is still speaking: a line is told once it is over, and in the middle of a longer one this counted from the line before. It counts from when its voice was silent again (`Stream::voice_us`): a skill's line and a timer's are told as they begin. Of a line a timer, a skill or a computer had it say, it is told that instead: nobody owes an answer to one. A moment with no picture says so: `No picture from your camera comes with this moment.` A line with no
words in it is no answer. **A picture alone is no news to the history:** it makes no entry of
its own and never stops a moment saying "Nothing new". A picture is never journaled or printed
(`Frame`'s and the picture's `Debug` give its size or place alone). **Where the pictures come
from:** `camera/glimpse`, a private call `pai-eyes` answers and `pai-thought.service` alone may
ask (`pai_msgs::camera_glimpse`, #12667; the JPEG goes to the stream alone as a sealed
attachment, on no topic). `glimpse.rs` asks it for a small picture, 320 pixels on its longest side
(`glimpse::LONGEST`; at 512 a first benchmark read a scene no better). Only the newest picture of a moment goes larger,
800 pixels (`glimpse::NEWEST`), of the same frame, and it is made then alone (contract [0.535](contract/0.535.md)): a moment that is due
asks for it (`Stream::wants_larger`) and waits, at most the `glimpse::WAIT` = 0.5 s of one call, then goes with the small one: the model is asked in it where a
thing is (`find.rs`), and at 320 it missed two times in three. A picture keeps the time it was taken, and every age told is counted from there. It asks on a thread of its own, one
call at a time and a third of a second apart (`AT_MOST_EVERY`), so the step loop never waits on
the camera: while awake the loop asks when `Stream::wants_picture` says so (always, unless
pictures rest) and takes the answer at its next tick. A `no picture` answer (the camera shut,
the lamp muted, its frame stale) lets every picture go at once
(`Stream::no_picture`). An ask that got no answer leaves the pictures there were, and the moment says it beside them, until the
next picture: `You tried to look again 1 s ago, and got no picture.` (`Stream::look_failed`). **The camera's own permission gates every picture:** the stream reads
`gate/senses` from the gate's service alone, as the eyes do (`glimpse::permits`,
`GateSenses::WRITERS`; an open holds for its 1.5 s `LASTS` from when the gate said it, a shut ends it at once, and it
is shut until the first open). While it is shut no glimpse is asked and none given is taken, and
the moment it shuts, also when it is open again by the loop's next look (`Permit::look`), every picture goes and a step whose ask carries one is let go at once
(`Stream::eyes_closed`), its words and events kept for the next step: a mute stops pictures
leaving the lamp at once, not one ask later (blue's privacy read on #12668). A step with a
picture that fails is journaled by its status, `type` and `code` alone (`without_words`). Once a
minute the journal says how many steps began and how many carried a picture
(`Stream::take_seen_counts`), counts only, so a lamp's read can tell that pictures go. The
journal says once a minute how many were asked and given, and how many larger ones a moment had, never a picture. **What it saw to the sides as it looked round**
is kept from the ask of that look until a thought was shown it, one picture a side, by how the lamp stood in each (#13270, 30 December). It goes as every
other does: with the camera shut, a mute, sleep, a forget, and with whoever was seen while it looked, once they have gone; that they are out of view
while the head is turned from them is no going. **If the route
refuses a step that carried a picture** (a 4xx), the step goes again at once without it, its
moment kept, the journal says `images refused (N so far)`, and pictures rest for
`PICTURES_PAUSE` = 10 min before they are tried again (the PM's 15:35 on #12464). A refusal of
the step without its picture is the usual one: its moment goes.

**The history has an entry for each thing that happened, not for each step** (`stream::Entry`; the product
owner, 24 December, #12831 c8029674363). An entry is its input, what had happened by then since the entry
before it with what came of it, and its output, the record. Each step after is sent what happened, oldest
first, and never a record:

```
At 16:55 on Thursday, 14 moments alike: nothing new, and you did nothing.
At 16:57 on Thursday:
  - they said: "Look at this cake."
  - you said: "Do you have a recipe for that?"
At 16:57 on Thursday, 31 moments alike, the last at 16:58 on Thursday:
  - they said to you: "I need to focus."
  - you said: "Okay, I'll let you work."
```

- **None of its own records is sent back** (`Conversation::ask`). The model writes again what it sees it
  wrote: a quiet record for 855 steps with one thought (25 Dec, #12964 c8068256594), and with the quiet ones
  taken out its last act instead, 73 steps of 90 (c8070099843). What it did stands among what happened (`your
  act: shift (did)`), and its last step's `my notes` come after the newest entry. The records are kept for the
  page of the day alone (`summary_ask`). A step is sent the opening, the entries before the newest in one
  message, which stays as it is until something new happens, then the newest entry with the notes, then the
  moment.
- **A step to which nothing new had come, and which does what the entry before did, is that entry going on**
  (`Conversation::keep`): one entry stands for them all, with their count, the first and last time and the
  newest record. Doing the same is the same actions, by kind and words, as the model wrote them; none is the
  same as none. A picture alone and a sound with no words are nothing new. So 300 quiet steps around an
  arrival are three entries.
- **What its own acts came to is the end of those acts, and no news** (`Happening::is_news`): the lamp's own
  words, and how an ask of its own ended. They used to count as news, so a lamp that repeated its question
  made two entries for each repeat, and its history was that question again and again (core-loop-m2's count,
  #12831 c8031143203). The voice tells what a step asks to say as a line of the skill `mind`, and that is the
  lamp's own (`Said::told`); words another skill or a computer had it say are news.
- **An act is told once, with all it came to,** as are words it said again, when nothing else happened between:
  `your act: talk ask about the recipe (did, your ask; dropped, busy, your ask, 3 times in a row)`.
- **Another act, or anything new, begins an entry.** What the lamp did is in the entry it ended in.
- **Why:** kept one a step, the history was forty copies of one moment, and the model copied them: on a lamp
  488 of 624 steps heard, noticed and thought word for word what the step before had, and after "I need to
  focus" it asked the same question for 48 s (#12831 c8028512954).
- **An entry says the time, not how long ago,** so it reads the same at the next step. A verdict on a line
  or what a person did after an act is told in it as it stands now.

**One step at a time, and none without a reason** (below, "It asks its model only to understand something new"): between two, minutes may go by, and each carries everything
new since the last. *From 23 to 30 December the next one started as soon as the last one ended, about one a second (#12464 c7973776660).* A failed step waits 5 s before
the next, doubling while failures run, up to 60 s, so a relay that refuses or is down isn't asked
once a second. The wait ends as a model answers: the talk's a person's line (`Fresh::model_answered`), or its own a look or what a face shows, once the step has failed (`Fresh::look_answered`).
Until 31 December a look's answer didn't end it, and a fire that look had just seen waited with the rest. A summary waiting is swapped in between two steps.

What a step is called, and with that what it looks at, isn't what begins it. It is a **change** when one of six `world/events` kinds came since the last
(`WorldEventKind::starts_a_step`, contract 0.47, and `weigh::always`: `arrived`, `left`,
`known`, the eyes know whose a face is (0.245), `laughed`, `hand_raised`, a hand raised to it (0.101), and `sudden_sound`, a knock or something dropped (0.106)),
and its `cause_id` is the event's ref; otherwise it is the **clock**'s, whatever else began it. `touch`, `called`, `face_came`, `facing` and `faced_line` were five more
until 30 December: a hand begins a thought once it is off and a talk once it is over, by words of their own (`new`), a face that joins those who are there begins one and is
called the clock's all the same, and the rest is told with the next.

**For whom a line was** is `call/verdict`'s word (`Fresh::judged`). One that comes with `again: had` only says that the line's second
reading was had, and is passed over; but where the better words showed that it was for somebody else after all, it is so from then on,
in the moment and in the time so far.

**Whether one of its skills fits is asked behind a thought, and behind what somebody said that wasn't for the lamp** (`Stream::fits`, 30 December, #13196, #13270): once a thought has come whole, at once behind words to themselves, or as they have stopped (10 s, `OTHERS_REST_US`, and no call that the eyes see) behind a talk with somebody else; and only where something it would be told
has changed since it was asked last. So at most once for each of these; a thought that failed or was let go brings none, and a radio's line neither. "I sat over those papers since nine" begins no thought, and is just what a skill is for: asked behind thoughts alone, 1 of 15 came in the scenes. A question that failed is asked again after a pause that grows, as a failed thought is (`failed_wait`). Only words that may be for the lamp end a question
that is out. Whatever else comes, it is answered first, and then asked once more with all of that. A skill that got "none" and is due still is asked about behind the next thought. Until then each change asked by itself, 557 to 761 an hour among people, and the same moment asked five
times named the skill it had picked in 36 of 175 answers.

**It asks its model only to understand something new, or to decide about something it was waiting for** (`Stream::what_it_waited_for`; the product owner on 30 December, #13196; the page and why it is so:
[when it thinks](when-it-thinks.md)). It sees, hears and feels all the time by itself. Until that day one thought began as the last one ended, 650 to 980 an hour, and then, for an evening, with everything that had changed, some 435. One place decides, and a
thought begins by any of these:

| in the record (`new`) and the journal, once a minute | |
|---|---|
| `first` | none since the start, a forget, or one that failed or whose answer can't be used: what that one had is untold still |
| `need`, `unanswered` | somebody is in need, or its wake-up call has no answer: it thinks on, as the silence is the news |
| `an hour` | an hour a thought named has come ("at 17:50 whether they are back"). The only one that holds asleep or shut as well, with what follows here down to `asked for` |
| `event` | `weigh::always`: somebody comes, joins those who are there (more in view than before in this stay), leaves or is known, a laugh, a hand raised to it, a bang, work has ended, and it may see and hear again; or one was lost on the way, or `pai-world` began anew. Which it was stands beside it (`events`). Somebody who comes in the place of one who has just gone, before the world has the place empty, is one as well: by the eyes' word that it's plainly none of all who were here before and whom they have read (`another_has_come`, contracts 0.504 and 0.483), once. Two who sit there both and are seen by turns are none. A face lost and found isn't, nor one of whom they can't say |
| `touch` | a hand was on it and is off again: stroked for half a minute is one touch |
| `ready` | it can hear, understand and speak by now, and couldn't at the last thought: whoever set it up waits for its hello (`is_ready`) |
| `a talk` | a talk with it is over in which its voice answered or something was said to it (`Stream::has_talked`): its name misheard is none |
| `a look` | a look that a thought had asked for in order to see something has ended, with the first picture from after that: at a place, a peek, a look round (`is_a_look`). What such a thought looks at in its turn is told with the next, or it would look round an empty room without an end A thought about their words that goes by what it saw before leaves this and the next to the one after it. **A look round and a peek end with the head where it began:** the thought is shown the picture from as far as the head went to each side, then the newest (`round.rs`) |
| `first sight` | the first picture after its slide was opened, once it stands still |
| `looked` | its small look has twice seen somebody come or go of whom no sense knows, or, with nobody else there, anybody at all (`describe.rs`): of whom the eyes know too, whoever comes to the lamp has an event of their own, and who passes, passes (they know of them only if that was since the last look there, also one that said "no": `New::known`), or noticed that somebody smiles or laughs (`face.rs`): also where no sense has them; with somebody there also a thing that wasn't here before, by the look's own word (`New::first`), and one gone or moved while its head stood in the same place for both pictures (`New::stood`, by the joints), once the room's memory saw something there too, up to 8 s behind the look (`Beside::saw_it_too`) |
| `a glance` | somebody looks at it, and neither smiles nor laughs who didn't before (`face.rs`, `New::glance`). Each one's first is their own, by their visit, and a face lost and found is the same one's (`are_anew`), also amid a talk. The next of theirs begins no second thought until one has begun otherwise, be it by its own wish to look up (`glanced`): till then they are counted, and the next thought is told "somebody looked at you 11 times more in 6 min". In half an hour of four who talk 51 of 66 thoughts were begun so, and were about the face and not what was said (1 January) |
| `looks on` | the same look at it still goes on as it looks at them once more, by the clock some ten seconds later (`face.rs`, `New::waits`), also where nothing else is in the picture and so nobody is asked: whoever does waits for something, and is too polite to cut in. **Only where nobody has talked since they turned (`New::amid_talk`):** whoever rests their eyes on it while another talks listens, and the next thought is told of it; a radio on its own is nobody's talk (`radio_alone`). Somebody else's look in between takes nothing from it. Not where that look of theirs had begun a thought already, and once for each who is there until one has begun otherwise (`waiting_told`); then the next thought is told of it, as one who sits before its eyes all day is turned to it for minutes (1 January, by 45 of 99 looks in half an hour of a film, and 1 of 34 in an hour of an office) |
| `turned` | somebody turned to it, also for a second while a thought ran (`turned_waits`): since somebody arrived at most once for each who is there, and again one whom it knows as somebody else (`turns_anew`): whoever sits at the desk looks up some 360 times an hour, for a second, and a face lost and found is another visit, which counts for the same one (`are_told`). Once fewer have been in view for ten minutes, those who left count no more (`leave_no_place`), and no more stand on the list for longer than that than were seen together |
| `own` | what a step had asked for failed or was cut, but not where another act took its place or it lay down to sleep (`is_outdone`; a hand or a "stop" does begin one), its words broke off, or an answer it had looked up is there. What ended as it was meant to begins none |
| `a feeling`, `music`, `the light` | somebody at the desk yawned, stretched or cheered, it gets dark or light before its eyes (`seen.light`: the picture, by day a lamp switched off over the desk isn't dark enough for it; behind a thought that began so, the next turn begins one only once something that happened has, and not its own wish to look up, as a film in a dark room turns it every few seconds), or music begins, the first time in a stay (`weigh::ANSWERED`), and somebody is there: the answer to these would be odd minutes later. A sip or a bite is told with the next |
| `a part` | a part of its own has failed (`self.failed_since_us`, 0.614) and somebody is there; one that works again, or only warns, is told with the next |
| `a timer`, `a page`, `asked for` | a timer rings; a routine is due, something was asked of it, an account linked; whether what they wait for has happened got no answer |
| **a name of its list** | **what a thought said it waits for** (`waits.rs`), below |
| `gathered` | as much waits as one thought is told whole (`Stream::has_gathered_enough`), below |
| `looks up` | its own time is up |

**A thought begins for a reason that is a fact. All else is gathered, and told whole with the next one** (the product owner on #13331, 31 December: "fewer calls with zero loss", and on 1 January for the whole day: 100 lamps on one card, nothing lost): a thing that was moved, is gone or lit now, a place its head came by (`Fresh::meets`), a sip or a bite, others' talk. **With nobody at the lamp and none in view** (`Stream::gathers`) also a thing that is new, a bang or a laugh somewhere, and the end of a look or an act of its own. What a look saw of a place is told in words (`Fresh::met`), once.
- **These begin one alone as well:** they come, also by a look alone, also by one that no second look has borne out, where some sense knows of somebody about; whatever a look finds while it has somebody at the desk, if only by an arm and on one picture's word; or everybody left, a hand, a timer, an hour, a page, work that ended, somebody in need; what it had looked up of its own accord; **what its last thought said it waits for**, and its own "again in": it is a living thing and no lamp that waits for its name (the product owner there).
- **What it wants to know of these it says itself:** `a thing that moves`, `a stretch`, `food or drink`, `music` are names it may wait for. Until 1 January each moved cup and each new place began a thought while somebody was there. Of 57 of these that two readers found needless 26 did again what one or two thoughts before had done, of 21 that fitted 1: what a friend looks up for is what they wonder about, not each thing that differs. *It can't be shown by a record of before whether its own word brings back the ten of 45 that a friend would have acted on (#13392).*
- **Nothing is let go for it.** As soon as as much waits as one moment tells whole, one takes it in: 12 finds, or 12 events but for faces that pass or turn (`MOST_PER_MOMENT`), 48 events of any kind or lines (`MOST_KEPT`), or a quarter of the room there is (`SAID_ROOM`). It is told every one of them, and twice 48 of each are kept (`KEPT_UNTOLD`), so that nothing is pushed out while a thought is on its way.
- **From then on it stands in the time so far at its own minute** (`Began::minute_of`): "  - 03:12: you looked …", or "  - the day before, 23:00: …", below "At 06:00". It says one only where it isn't the minute of the thought that was told it.
- **What somebody at the desk was seen to do** the world tells by its newest time alone: the yawn before this one, and the last of each as they get up, would be told to nobody (`Deeds::passes`). So each that no thought had as a fact yet is told as something that happened: "  - 03:12: somebody at the desk yawned". None begins a thought.
- **Music that began and ended between two thoughts** is told the same way, once (`Deeds::music_ends`): "  - 14:57: music played here for 50 s, and is over". While it plays it is a fact, and one that a thought has had is not told again at its end. That the room's sound isn't known for a while is no end of it.
- **Its lines are all told whole** (`Stream::lines_whole`): with who said each and how sure its reader was.
- **And it has room to say what it heard:** every line of the record is held to twelve words but `listening`, which has a few words of each new line (`record.md`). Held to twelve it named about one line however many it was told, 76 of 100 where it was one and 30 where it was four and more (tests-9674 and Quiet 2 on #13392, 1 January; `os/tools/brain-counts/qwen/each_line.py`).
- *What it costs:* the thinking takes in what nobody waits for some minutes later, and has more to read then.

**Everything else that happens is told with the next thought and begins none:** a face that comes or goes, what others say to each other, the light, the air, another picture that no look has said anything of, its own acts and words that went as they were meant to. *Words for the lamp begin none either:* its voice answers
them, and the thought comes once that talk is over; one that runs is let go for them as before (`Stream::theirs_first`).

**What it waits for** is a line of its record, `waits for: their call, the air; again in 10; at 17:50 whether they are back; no more music`. The names are eleven and the record gives them (`waits::NAMES`); one that isn't among them is passed over. Each is held against what the last whole thought was told, so what creeps adds up. That nobody can tell just now is no change, and what stood before it stands
(`Waits::sees`): only more food or drink is more, also once they sit down anew and it is counted from nothing, only a later stretch is another, and while the lamp shows a light of its own over theirs nobody can tell how theirs is. An hour is ended by its time, "no more 17:50". Each
stands by itself until it has come and a whole thought was told, or until a thought says "no more" of it: a thought about a hand on its head forgets no hour. "Again in" is when it looks up by itself, and that stands until it has come, too: a laugh a minute later says "again in 10" of its own and puts the two minutes before it off no further. Once it has come, a thought that names no time looks up after as long as the one before it, and where none ever did it is an hour. The words of an hour are told back to it and begin nothing. Our Qwen
wrote the line in 20 of 20 recorded moments, one to six names, 5 minutes in the middle with somebody there and 15 with nobody, and wished for no more and no less than without it (30 December, `os/tools/brain-counts/qwen/waits_for.py`).

`their call` has come once nobody has said a word for a minute (`voices_recent`), as who is on the phone listens too, and once the eyes haven't seen them on the phone for 10 s (`world/doing`, which only makes a call longer, holds what found no room in it, and is told to no model), and `their talk` once the world calls the room quiet: two who go on behind a sip of tea have had one talk, and one sentence in a quiet room is none (`Stream::they_stopped`). With a television or a radio on neither would ever be so: there both have come once only that has been heard for a minute (`RADIO_ALONE_US`).

`a thing that moves` comes by a look that finds one moved, gone, lit or open now (`Fresh::saw`), and not by one that wasn't there before: that is new here, by any name.

For `another person`, a `face_came` event counts when the lamp sees more people together than at any face arrival or thought in this stay. One face alone can change tracks when somebody looks away.
Seeing the same pair again also leaves the wait open. The count starts over when `here.someone` says nobody is there or the lamp forgets, and falls to how many are in view once it has been fewer for ten minutes (`TOGETHER_US`): a stay lasts all day in an office. A different person taking a seat can leave the count unchanged.
Whoever joins by that count begins a thought whether one had waited for `another person` or not (`joined`, beside `event`), as `arrived` and `known` do. Every other face event is told with the next.

**Told is what stood in a thought that came whole:** a cut or failed one leaves everything as it was. The waits lie on disk beside what it saw today (`seen.rs`), are taken up again after a new start, and go with every forget, also one that came while the program was down (`Stream::forget_waits`).

**What found no room goes out by itself** (`Stream::is_there_room`), with no thought for it: once nobody has said a word for ten seconds, and in the same silence only once it has lasted twice as long, as somebody who listens on the phone is silent for minutes.

What its voice did for a line is told as that, `your act: nod (did, by your voice, for what they had said)`: told only of a nod, the thought behind "just nod" nodded once more.

**Why a look was asked** stands beside it in the day's record, in its row's `events`: `differs N`, how many of 100 cells of its picture were another than at the last look there, `cells ROW,COLUMN …`, which those are, `still ROW,COLUMN …`, which of them show what they showed a second before, `laid RIGHT,DOWN`, by how many points of 160 by 120 the two were laid beside each other to compare them, `brighter N`, by how much of 255 the whole is brighter, `own light` where the lamp's own light was another or moves, and `head rolled`. Numbers alone, nothing of what the picture shows. In the hour among people of 31 December 114 of 206 looks said "changed: no", and nothing said what the lamp had taken for another picture (#13331).

**Whoever looks at it is looked at** (`Describer::turns`; the product owner on 30 December: "less, but don't lose anything"). A face turned to it for a second (`people[].turned`, so that a moment in which the eyes can't tell is no new turn) has the question of how they look asked at once, below, once for each time they turn. The eyes tell a turn and no smile, and not a glance at the lamp from one at the screen behind it. **The small look isn't asked by it** since 1 January: it had been until that question was there, and then both were, for 118 of 217 looks in half an hour of four who talk, of a picture that is hardly another one by it. What somebody holds out to it is another picture, and is looked at as that: with the next look that has a reason, at the latest half a minute later.

**Whether somebody smiles is a question of its own** (`face.rs`, `deploy/robots/lamp/thought/them.md`; the same word of the product owner). While somebody is near (`people[].near`) who isn't seen turned away (`people[].turned`; where the eyes can't tell, they may be turned to it), the newest picture alone, once in 10 s, counted from when somebody came into the empty room as the thought that begins then sees how they look by itself (print 4731), and only where any cell of it differs from the last one asked of, and at once when somebody turns to it. Whoever sits there and works isn't asked of: with somebody at the desk it was 114 an hour (#13331, 31 December). As a line more of the small look it got lost, since beside an older picture that is asked what is new (print 4543). Of one picture it found a smile or a laugh in 40 of 40, the same in both askings of all 66, and in 5 of 86 of somebody who only talks (prints 4548, 4551; free pictures, most of them posed).
- **What begins a thought:** a smile or a laugh where the answer before had neither; the other word of the two is told alone. It counts anew once an answer has said that it is over, after nobody was here, or once all who are near have turned away. That somebody looks at the lamp needs two weak witnesses, the eyes that they have turned and the picture that it is the lamp they look at (by itself that says so of 52 of the 86), and counts once for each turn. It is a reason of another kind, `a glance` above.
- **"Tired" and "sad" are in the question and nothing is made of them:** it said so of 27 of the 86, every third ordinary face. The yawn the eyes tell by themselves. They stay in the question because it was counted with them.
- **How it is told:** as a guess, "by that one picture it seems to you, and you may be wrong". The label is read where it stands; it was left out in 194 of 218 answers. The answer is kept in the day's record alone (`-face`, cause `face`), and goes with a closed camera and a forget.
- *What it can't do:* tell whose face it was from one answer to the next, so a second person's smile right behind the first one's is none anew. *What it costs:* some 330 tokens, at most 360 an hour by the clock, and one for each turn. By the count some 15 thoughts an hour about a face that shows nothing; is it more on the lamp, it goes out again (the PM on #13270).

That somebody is speaking or has paused is a state its moment tells and no event of its list any more: these were three in four, and with a thought a minute they pushed out of its text who had come and who had left. Of who came and is out of sight as it thinks it is told both.

**Whose time it is** (`Stream::whose_time`, `View::with_it`, `OwnTime`). A moment says "Somebody is turned to you or talking with you now.", or
"You have the time to yourself:" and then either "you are on your own" or "the people here are busy without you, none of them turned to
you or talking with you" (where the eyes can't tell which way somebody is turned, in the dark, out of the picture or with the slide shut, "nobody here is
talking with you, and you can't see whether anybody is turned to you": no direction that no eye saw, contract 0.486), for how long, and how often its body has moved in that time and when last, by the world's word of its arm (`turning::ArmMoves`, `signals.now.arm`): one of them stands elsewhere
than within the last second by as much as a move of the head takes, some six degrees, and it is one move to its end, whoever wished it. What moves again within the same act (`now.doing`) is that move still: most gestures hold still in their middle. What had ended before the act began is none of it. A breath is under that. Until 30 December it was an act that had ended, or its base at rest elsewhere: a nod for somebody's
face and a lamp that got up were none, and of 743 pages that said "you haven't moved" 83 were wrong, on a morning on which it took itself for stuck (#13196). A time that was so already as the program started is told as "at least". While its voice owes somebody
an answer, or somebody is in need, it has no time to itself either, and neither is said: they may be out of the room, and each has its
own line. `steps.md` goes by it: with somebody the curious kid, else the cat on its windowsill.

**Alone, three kinds more and a sign-in make it a change** (`WorldEventKind::starts_a_step_alone` with `weigh::always`, `Stream::alone`; step 1 of
[when it thinks](when-it-thinks.md)): a job that has ended, the microphones open again, quiet hours over. (That its slide is open begins one
only with the first picture, as `first sight`.) Until 30 December it was whatever
happened there, each line of any voice too; since then that goes in an empty room as it goes among people: told with the next thought, or waited for.
It goes by who was there as the last step *began*. Whether a step begins is decided elsewhere ("It asks its model only to understand something new"), so
this changes what a step is called, and that it waits for no start of a skill's. After a failed step it
waits that step's time. With somebody there nothing is different.

**What they left there** (contract [0.527](contract/0.527.md), `Stream::they_left`). An exchange that memory calls left there, in which
the lamp asked something and they went on to something else, is in neither the time so far nor the moment any more: not their line, nor
what the lamp said to it. With it there the lamp asked again as they came back. As the mark comes, its notes for the next step go once
too, and the next step writes them anew.

**Who is with it** (contract 0.245, `src/who.rs`). Each moment has a line for every person in view: their
name when memory has it; whether they are the one it lives with, somebody it knows, or somebody whose face the eyes don't name (a visitor, one not matched yet, or a doubt: nobody has said which); how long they have been
there; and how long it had not seen them before that (`people[].away_s`). For one alone in view also what the
two said last before they came, with how long ago. The current moment also receives that person's
own list from `pai-learn`, through `memory/page` with `{page: "learned", who: ID}`. A background read
starts on arrival, a change of identity or a change in memory's run, learned count or forget mark.
Until the answer arrives the step proceeds without it. A second person, departure or forget clears
the list immediately and invalidates an outstanding answer. The old personal profile stays out.
Memory is asked for them once, as they first come into view, and then
followed on `memory/people/<person>` from `pai-memory` alone (`src/people.rs`); a forget lets go of all of
it, so it holds from the next step. Beside somebody else only the name, and how long they
were away, is told. Of somebody whose face was added from a photo (`people[].photo`, contract 0.300), that is told, and
whether they were asked if the lamp may remember them; the voice asks that by itself. These are facts; whether it says hello is the model's.
The reader checks each person's page against the latest `forgot` mark on
`memory/pages`. A different mark invalidates an old page even if the
forget event never arrived. Late topic messages and replies to earlier
requests cannot replace a page bearing the current mark. Memory keeps
the same mark across a restart unless something was forgotten.
After any forget the day's pages leave the opening at once and are read again beside the loop, so
nobody's line waits for a memory that is still forgetting. Until memory
has given them or failed, what comes is taken and nothing begins, no step and no question about a skill or about what
waits: what they asked of the lamp isn't known then, which is not that they asked for nothing.

A line is told with `called` only once `pai-mind` has said something of it, or when the voice
itself heard the name or felt a touch. A line the stream is to judge itself carries no `called`:
before 24 Dec it carried the voice's own `open: false`, which reads as a no nobody had said.
`your_voice_is_answering_this: true` stands on every line that called the lamp: the talk has the same line, answers
it and does what it asks, so nothing is left for the stream to start. It isn't on a line nobody has judged yet.
`said_turned_to_you: true` stands on a line said by someone who looked at the lamp: by their eyes where
those were read, else by their head (the line's own
`faced`, 0.141, so no step can judge the line before it knows);
without it, nobody was seen turned to it.

It runs while it can think (`stream::awake`): **online, and with a fresh `world/state`**
([below](#what-the-lamp-feels-is-asked-for)). It never runs in either of these cases:
- offline (`signals.now.online` says no);
- there's no fresh `world/state`.

**A mute doesn't stop its thinking** (the PM's ruling, 08:50 on #12464, c7975499673, on the
product owner's one rule and his word that privacy comes last in development). A muted lamp
with someone at it goes on thinking, whenever something is new or has come that it waited for, and **a step still sends the
picture to the model through the relay**: what the eyes see of the person and what they are
doing. A mute still does what it does: no hearing (a muted voice tells no `hearing/line`, so no
words go) and no speech of its own; the stream can still nod and light. The privacy slide, quiet
hours and the gate's holds don't stop it either: each closes the lamp's ears or eyes, or holds
its own speech, as it already does. **A gap is no sleep and no new day:**
offline, or with `pai-world` gone, it begins no step, and nothing is forgotten by that. The step under way ends, and what it wished goes out: whoever carries it out asks for the facts of then. What people said, what they
did after, what it looked up and what it keeps to say stay, and what comes meanwhile waits for the first step after. That one is told the gap as a gap, once: `for 40 s you couldn't tell who or what was around you`, or `for 40 s you
couldn't think, as your connection was gone`. That its eyes and ears were shut, put to sleep, muted or by its slide, is told alike as they open, once: `for 1 h your eyes and ears were shut: you don't know what was in between`. No quiet is counted over it: until 30 December an hour asleep read `Nothing has been said for 1 h`. That it couldn't tell who was there is told only if that was so the whole time. Who turned to it in the gap and is turned to it still gets what it kept for them, without turning again. Until 27 December one look without a world cleared all that, as for a night (#13006). What it keeps to say until somebody turns to it is for
whoever was in view as it chose it (`Stream::is_theirs`). Chosen for somebody it knows, it is let go when somebody else it knows turns (`let go, somebody else is there`), and waits while the eyes haven't said who
this is. Of somebody it doesn't know by name nobody can tell, as another number is no other person: it is said to whoever turns.

"Hey Lamp" and a tap stay `pai-mind`'s, so the lamp answers them meanwhile where it can. **A step in flight is never cut by a new
moment** (the PM's design change, 23 Dec 06:50, #12464: on the main test lamp a line came every
1 to 3 s, and every step was cut before it ended). Words said to the lamp alone let a step go that has none (`Stream::theirs_first`, above). What comes meanwhile waits for the next step,
which carries all of it. That one starts as soon as this one ends if something came that begins a step (the table above), and else with the next such thing.
Only a forget, a person's stop or the camera closing lets a running step go. **A stuck step is let go: one that has no
first word after 10 s** (`STEP_WITHIN`), journaled as failed, and the next one starts. One that writes may finish, however slow the evening: a connection that stands still in the middle is ended by the model's own `NEXT_WITHIN`, and an answer without an end by its length (`WRITES_MOST`, 1,000 tokens; a record has some 500 letters, the longest of a day 1,400). The same holds for what it sees, a moment kept and the page of the day (`Call::start`); where a thing is is two numbers, and has 100.
While the ten seconds held for the last word, 39 of 434 thoughts in an hour were let go as they wrote, and with the wait of a failed one behind each the lamp had no thought for a third of that hour (30 December, #13196). The day's record says of each how many letters had come (`letters`); the day-so-far summary has 30 s. At most 96 events and 96 lines wait between
whole steps, and ten pictures; older ones are let go, and of the first two it is told how many.

**The acts go to `pai-act`** (`act/request`, contract 0.52; the design's row 19). After each
published step, `pai-thought` sends one `act/request` for each action, in the record's order:
`id` `<step>-<n>` (`n` the action's place), `cause` the step, `from: "thought"`, and the action as
the record gives it (`stream::act_requests`). A rest sends none, an `intention` goes nowhere (nothing keeps one, so the opening offers none: what is to be brought up later is written again in `my notes`), a `talk` that waits for them to turn goes later (above), and a `search` is no act (next). The stream holds, rests and follows nothing itself: `pai-act` gives each device one turn
by its fixed rank and carries the act out, and its end on `act/progress` names the act's `id`.

**What it asks to know** (contract 0.180, `lookup.rs`): `- web_search: words` looks something up on the web
(`search/ask`). It is a read, so this program asks the service itself, on a thread of its own, one
after the other, and no step waits. The answer is one of the things that happened, with the words it
belongs to, and is told in the next step that begins after it: `you looked up "small blue bird" on the
web. A web page (birds.example, 2026-11-20) says: "…"` (at most 3 results, 500 characters of each, each with the page's date, or that it isn't known). A page's words are told as a page's, never as somebody's. Nothing found, a
late answer, a service that is away or one that is looking up something else is told too, with its why, so
it doesn't ask again blindly. Until something comes it is told as under way (`you are looking up "small blue bird" on the web (nothing has come back yet)`), and one that was never sent as wished for (`you wanted to look up …: not asked: …`). It starts no step. How often it asks is the model's to say; past one step's
worth (8) still waiting, the next is told as not asked. **A search's words leave the house:** a step whose
words may be kept nowhere (`withheld`, 0.121 and 0.124) sends none, and is told that they stay here. The
journal says that it looked and how many things came, never the words. A forget lets go of every
search still waiting, which is never asked, and of every answer on its way. **To tell somebody** what it found, its
`talk` names the look-up by its words, `{"looked_up": "gold price today"}` (contract 0.423): the talk goes out with the
look-up's id in their place, and `pai-mind` reads the pages by it on `thought/found`, which this program answers, and
words them as it words its own finds. So one place says what the web says, by the newest page's date. Words no look-up
has, or one that found nothing, are left out of the talk, which goes as any other. What it learns from one it writes in `learning` or keeps with a `note`, as anything else.

**Who asked for an act** (stage 1, seam 1): the model writes `(asked)` after an act a person asked it
for (`record::ASKED`). **What a person says to the lamp is the talker's alone** (the product owner,
24 Dec, #12831): it hears the same line, answers it and does what they asked, so the stream asks for
none of it. A `talk`, a `task` and an act marked `(asked)` belong to the line the step is about. When
the step says that line was for the lamp, or `pai-mind` called it, they are left out of the step
(`stream::its_own`) before the rest is packaged, and the journal counts them (`N action(s) left to the
talker`). Not so a `talk` in a thought that an event, a hand, a look or a turned face began, and that says itself the line wasn't for it: somebody came in while its voice
answered, and that word is of them. No thought is begun by the line, so this is the first that is told of it, and none would come behind it to say hello (`BESIDE_THEIR_WORDS`). The stream's history keeps
the step without them (`record::without`), as the model writes again what it sees it wrote: with the
old answers still there it repeated them as remarks of its own in 6 of 9 runs, though none was sent
(core-loop-m2, 24 Dec). The next step is told of a talk left out so, and why: `0 s ago, your talk: tell him the
time (not said, your voice is answering them now)`, and the history has it from then on, `(not said, your voice answered them)`.
Why is what is known of that line as it is told (`Stream::why_left`), and not the step's own "for me": `pai-mind`'s word on whom
it was for (`not said: that wasn't said to you`, or that this `isn't known yet`), and its decision (`mind/decision`, 0.349), also
when `your voice said nothing to it`. Told that its voice had answered a line said on the phone, it wished the same again. With
nothing said of it, it wished it again in 27 of 30 steps; told so, in none, nor a step later (told once and not kept, 7 of
30; core-loop-m2, 25 Dec, on #12964). The step's own nod, light and feeling go on. Beside any other line they are the lamp's own
idea, and answer nobody.

The journal says `pai-thought: its model answers (HTTP 200): a chat in <ms> ms` or `pai-thought:
its model can't be reached: why` at start, and after the second `pai-thought: its model answers by now` with the first answer. Then it gives one line per step:
- `pai-thought: step <id>: <cause>, <n> actions, <ms> ms` when the step is published;
- `refused: why` when the answer was no record;
- `failed: why` when the call failed, a refusal with the service's reason (`failed: status 400:
  type=... message=...`);
- `let go`, with why, or `cut by a forget` when one let it go.

A cut, refused or failed step adds nothing to the history, so no request ever carries a half or
empty turn. A step the service refuses (a 4xx but 408 and 429) lets its moment go, as a whole step
does, so the next step never sends what was refused again; a step that failed on the way (no
answer in time, a 5xx, the connection) keeps its moment for the next.

It never logs the moment or the answer's words.

## The record

The model answers each moment with twelve short lines and the actions:

```
seeing: …
listening: …
people: …
mood: …
awareness: …
thought: …
attending: …
habits: …
action selection: …
learning: …
my notes: …
waits for: …
actions:
- act: glance
- light: warm {"seconds": 60}
```

`record::parse` reads it (`crates/thought/src/record.rs`) into the contract's own types
(`pai_msgs::StepAnswers`, `StepAction`). It allows small slips: any case, a bullet or number before
a line, `action_selection` or `selection`, a missing answer, and `actions: none` or `actions: nothing`. Each answer is cut
to the contract's 480 bytes on a character's edge. It refuses the whole record for an action kind
not on the contract's list (body, light, skill, talk, task, note, intention, timer, search; a `talk` is what
to say, and the talker words it). The model writes a tool by the name the one list has, `act`, `look` and `web_search`
([0.195](contract/0.195.md)): `look` is read as `body`, `web_search` as `search`, and `act` as an act of the library. It refuses it also for args that are no object, an action with nothing to do, an action the
contract refuses (more than 8 args, or args past 1,024 bytes), or more than 8 actions. A step is
checked by `ThoughtStep::check` before it goes out. A `timer` is read and never goes out (below). A step that fails the check is said as refused. A refused
answer isn't kept in the history.

**Did the wake-up call work?** When a scheduled call finishes, World reports `signals.rang` while
it has seen no movement from anyone and heard no one speak since the call. The stream pairs the speaker's completion time
with the words it heard on `voice/line`. The next step that has both facts can choose
`- talk: wake_again`. For example, a person who asked to wake up at seven may need a second call.
A reminder to take out the bins can be left alone. The model can wait and consider the same unanswered call on a later step.
If someone moves or answers while it thinks, the step loses the chance to call again.

**With somebody turned to it, talking or waiting, the opening asks one question: "would a curious kid do something now?"** With the time to itself it is what is new, and whether a cat on its windowsill would lift its head for it (`record.md`, "action selection"). (The
product owner's point 1, the PM's 22:30 on #12464). If so it does it, several actions together
when they fit; if not it takes no action, which is what the prompt says in place of "rest". The
model decides, with no timer and no rule in code. `the mood` is one of twelve feelings: curious,
excited, happy, amused, playful, calm, surprised, scared, shy, sad, sleepy, confused (the PM's 22:57).
Looking is most of what it does, and the big moves are for big moments (his 23:07). `the people`
also says whether they seem busy or open. **Nobody is a he or a she before they said so:** the examples
say "they", and `the people` has the fact beside it that it can't be seen, only told. With "he" in 88
places of the examples the model wrote "he" of somebody it knew nothing of in 42 of 42 answers, now in
none, and "she" of Mai, who had said it, in 6 of 6 both times (Qwen, 27 Dec). `record.md` names the body's moves, small and big, by
the names `record::parse` takes.

**What it feels is said with since when** (`felt` on `thought/step`, contract 0.116): from the first of
the steps that named it one after another. Another feeling takes its place, `calm` ends it, and an
answer that names none leaves it. The talker is told it (`You feel happy, since 40 s ago.`), the stream
isn't: told its own word it names it again, and a small sadness over a hard report held for all 200 s of
quiet in 4 of 15 talks, against 0 of 15 (24 Dec, off the lamp).

**`my notes` are the stream's own running notes** (`StepAnswers::notes`, contract 0.91): what it is
curious about, how the person seems, something to bring up. They come back once, at the next step,
after the newest entry of the history; a forget drops them. They are not `note` actions, which
`pai-memory` keeps.

**A step that speaks hands over a package** (`record::packaged`, contract 0.97): its move, light and
feeling go in the talk's `args` as `moves`, `light` and `feeling`, and are no acts of
their own, so nothing plays twice and `pai-mind` has the last say. The moves go by their acts' names in
the library, and a look by the body's own (`look` as `look_at_face`), the only ones the talker has marks for; what it has none for, such
as a colour or a light at a `level`, stays an act. With no talk they all stay acts.

**A step's `task` goes in its talk too** (`task`, contract 0.109), or as a talk of its own when the step has none, about the line the step was about as any talk is: the talker asks the person first, and nothing starts without a yes. One that names a skill starts at once (`record::offered_work`).

The `habits` line asks it to name a routine on the person's page that is due within 5 minutes of now,
else nothing.
The routines come from the night's tidy (Builder 2b's `## Routines` section of a person's page, read
for the schedule alone). The stream sees which routine is due and decides whether to act.

A `note` records an event on today's page. The parser strips `today:` and leaves the target unset.
It drops a legacy `about them:` note or an explicit `about` target while keeping the rest of the
step. A `to keep:` event still takes its picture. Only `pai-learn` writes the personal list.

A `look` names one of the tool's places, and is the whole-arm look there (`left` is
`aim_left`). `act: look desk` is the same look, under the other label. **A `light` says for how many seconds,** and is then the `light` tool's call, checked by the one
list and sent to `pai-act` as `kind: call`; one the list refuses is left out, as a loose move is (0.195).
With `until: "someone"` it is for while nobody is there, and ends as somebody comes ([light.md](light.md)).
**A step of light, `brighter`, `dimmer`, `warmer` or `cooler`, is a wish for the light its moment told of.** Another one by the time it is written, and the step isn't taken, nor
kept in its history (`Running::is_another_light`); a colour, a level and `off` go as they are. Somebody said "a bit dimmer", the talk made 3 a 2, and a thought that had been
told 3 wished it dimmer too: 1. In the evening of 29 December the light went once more like that behind 11 of the 34 steps somebody had asked for, and of 32 such wishes 20 came
of a page that didn't have their light yet (prints 3740 and 3760, #13165). Where no light was told, or none is known by now, the step goes.

An `act` names an act of the library (contract 0.197), as its file is called: `happy wiggle` is
`happy_wiggle`, and so is `act happy wiggle`, the label written twice. How a person wrote in the app that they would like the lamp to be (`setup/character`,
[0.375](contract/0.375.md)) stands right after who it is, and a change of it is in the next step. The opening ends with the list `pai-act` says on `act/library`, each name with what
it shows, and takes a newer one with no restart. The stream judges no name: `pai-act` refuses one it
lacks, `unknown_act`, and the next moment says so. Five words are the body's and no file's: `stand`,
`fold`, `shift`, `glance` and `turn away`.

A `body` action, the older form, is read as an `act` is. The body's own is one of its names exactly
(`pai_msgs::BodyMoveRequest::NAMED`, `look down` written for `look_down`), or begins with one of its
words (`record::MOVES`: stand, fold, shift, glance, look, turn away), in any case, with `turn_away`
taken as `turn away`. What follows the move goes in `args.at` ("glance at the door" gives
`what: glance`, `at: "at the door"`), unless the model gave its own `at`. `look` turns the head to the
face in view, so it takes no aim but "at …": "look away" would turn it the opposite way. Anything else
is the act of that name, and the stream judges no name of either kind (contract 0.357): "shrug" ends as
`unknown_act`, and the rest of the record stands.

Which line a `talk` would answer, to know whether it is the talker's (above); no action goes out with
an `answers`:
- the model may name it in the talk's args (`{"answers": "line-9"}`), and it must be a line this
  moment told, or the record is refused;
- with none named, a talk answers the line that started its step, or else the newest line the
  moment told (a clock step after a failed one can tell a line again);
- a talk in a moment that told no line is the lamp's own and answers nobody.

A line may be judged the lamp's only after the step that heard it. What that step would say goes out with
the line (`args.heard`, contract 0.233), and `pai-mind` doesn't say it once the line was said to the lamp:
the talk answers that. The next moment tells why. So too one step later, in a moment that tells no new line: where the
step says "for me", the newest line it had been told goes along (`name_the_line`). One the talk came to nothing with
is still to be answered: that is said, and the line has its answer with it, so the step after says nothing to it.

`tests/opening40.rs` reads forty answers Qwen 4 wrote with this opening, one for each of desk trial 3's
synthetic cases (`tests/fixtures/opening40-qwen.jsonl`, written 23 Dec at the tip `4fcbcfb844`). It
pins which ones `record::parse` refuses, and how many name their mood with one of the four words, so a
change to the parser or the opening's form shows there. To refresh it, run the forty again and keep the
first answer for each case.

## The page of what was

When the history passes 24,000 characters, a second call writes a page of what was from all but the
newest 4 entries, what happened in them included, starting from the previous summary. It's swapped in at a
quiet moment, with no step running and no change waiting, and what it holds is then told by it alone. A failed
summary is asked again only once the history has grown by another entry. After that, the opening is followed by
the page and the entries since.

**What happened belongs on it, and how things are doesn't** (`deploy/robots/lamp/thought/page.md`): whether its body works, its light and who is there now, each moment tells anew. A page is written from the one before, so nothing takes such a thing off again: "the body still does not work" was so for two minutes at a switch, and stood on 51 of a day's 186 pages. **Owed** is what the lamp has promised somebody, or somebody has asked it for and hasn't had yet; its own questions that nobody answered were on 169 of them (28 December, #13038).

**The page says from when to when it is** ("Your page of what was, from 08:01 on Monday 21 December 2026 to 00:14 on Tuesday 22 December 2026"), and in it
each thing has its day by name, also in place of "tomorrow". Called "the day so far" it was still that on the next
morning: the day's calendar was taken for read in 9 of 30, against 0 of 30 now, and "the dentist tomorrow" stayed
tomorrow in 9 of 10, against none.

## What it saw today

A picture is shown to the stream as it comes and then dropped. What it showed is written down
fully (`describe.rs`; the PM's 23:49 on #12464, point 5), so the stream can remember it later in
the day.

- **Beside the thought:** a call of its own to the stream's model, so no step waits for it. One runs
  at a time, and by the clock one starts at most every 10 s; at a face that has turned to it one starts at once. One with no first word in 20 s is let go.
- **Only of a picture that is another one** (the product owner on #13196, 30 December: nothing changed, nothing sent). The lamp tells it by itself, as
  for a thought (`another.rs`), but finer: *any* cell differs from the last picture the model answered to in this place.
  So the cheap question finds the cup, and `looked` begins the thought. It doesn't wait until nothing moves: waiting three seconds for that found 44 of 75 moments
  among people within 5 s, asking at once finds 74, for 338 looks an hour in place of 205 (the PM, 30 December). *What gets worse:* a look can fall on a hand that hides a cup.
  Once the hand is gone the picture is another one, so it's asked again, 10 s later at the soonest.
  **A thing found beside a picture in which something moved is asked of once more,** beside the last one written down in which nothing did (`Describer::once_more`): the cup that
  was there all along is no news then, and one put down behind the hand is new beside both. Only a clear no takes it back, and only a new thing: what is gone, moved or changed is told in any case, with what is different beside the still one, and that one is let go then. Where nobody is, it goes too. With no such picture yet it is told as before. While nothing differs nothing is sent, and the day is told
  every 10 s that the place still shows the same, as when the model says so. An answer that can't be used is none, a place it has no picture of is asked of as before,
  and so is each picture that can't be read. What the model once overlooked it isn't asked about again until something else changes there.
  Who came or went is told in whole words, each of them where one goes and another comes, "somebody has gone, and isn't here any more: …" (`come_or_gone`): the look's own label, "left, the person with long hair", was taken for a place, and whoever had just gone was greeted, 5 of 5 on a film (31 December).
  **What no sense bears out begins no thought** (31 December: in an empty office at night 7 of 16 looks found something, "moved, the grey mouse", "came, somebody"). Has nobody been here since the older picture was taken, by the world's `here`, then nothing has moved; "came" counts only where the eyes have seen more at once since then than there were, "left" where there are fewer now, or either where another is there by name (`Sight`): whoever looks down and up again hasn't come. Such a find is told with the next thought, with "you may be wrong" (`New::borne_out`). Is it that somebody *came*, a picture taken since is asked of at once beside the same older one (`Describer::asks_who_came`): both say so, and it begins one, some two seconds later; whom only the camera sees had else to wait up to 155 s. What it saw at a place it has no older picture of is told as before, and with nobody there with that said before it (`Describer::saw_there`); a time in which the world isn't known bears out everything. *What it loses:* somebody whom neither the eyes nor the ears had noticed, and what they changed, waits for the next thought.
- **What is asked** ([contract 0.123](contract/0.123.md)): what the picture of now shows
  (`deploy/robots/lamp/thought/describe.md`), beside the picture the last description *of the same place* is of, each with
  its age (`describe-again.md`). It never gets its old words: a mistake in them would be read as seen. Of a place without an older picture it writes at most 45 words (31 December): a thought is told
  its first 300 letters, and as it was asked to write "fully" the things at the end were cut off. On forty pictures of rooms 266 of 296 things are told so, and were 231.
- **The two pictures lie on each other** (`both.rs`, 31 December): both are cut to what both show, to the point, before they are asked of. The lamp breathes with its arm, and by 2 % of the width the model found something in 9 of 20
  pairs of an empty office, by 5 % in 17, unshifted in 1. Laid by how many points fit, at the step in light that most of them share, and not by how much they differ: summed up, whoever moved close by drew the picture after them. Every way is tried that lies at most two points of 160 from where the joints say that the head has gone, and what the shoulder and the elbow have carried it besides: somebody who fills the picture and moves drew the fit after them, and what stood behind them lay crookedly. Without the body's word it is what fits best. What is lost is the rim that one alone shows; what the thinking is shown is whole. Two that lie on each other already, or can't be read, go as they are.
- **What is read of the answer:** its `changed:`, `thing:`, `who:`, `doing:`, `seen:` and `near:` lines alone. On `changed: no` nothing is
  written but until when the scene was seen the same.
- **While somebody is here, what changes waits for a look with a reason, and goes along with it** (1 January, the PM on #13392: of 307 looks an hour with somebody there 204 found nothing, and each was asked by itself).
  A picture that shows something else is kept, at most one each 5 s (`APART`), and all that wait go in one question, in their order, each with its second, counted from the one last written down (`describe-several.md`): what came and went between two looks is told too. **A look goes at once, no sooner than 10 s after the last,**
  once more are in view than at the last look there, or another by name; as soon as the picture is another one while something waits that somebody asked it to do once something else happens (`waits_for_something`, from `View::once`: a book they had asked about was told after 34 s and not 3, 1 January); once something different has lain still for 3 s where nobody is, whatever moves elsewhere, by the boxes of the faces and bodies in this picture and in the last one asked of there: the cup stands, while somebody who only holds still for a moment is no such thing (`stands_beside_them`; while somebody is here and the eyes lose them, as when they look down, they are where they were last had, until the head turns; of whom the eyes never had a place all of the picture counts); and at a place without an older picture. **Without any reason they go 30 s after the first of them,** so at most seven new ones are in a question and nothing is left unseen.
  With nobody here by the senses nothing waits: nothing else tells of whoever shows an arm alone. That somebody has gone is no reason: the eyes tell it as they go. All of them lie on the newest (`both.rs`, `cut_all`).
  **Of several pictures it writes a short line for each** (`read_several`): what they do in it and how their face is, or "same"; then `thing:`, `who:` and, where one of these says something, `seen:`. Whether anything has changed isn't asked there: asked first, 43 of 50 began with a no and left half of it empty, and with a line for each 50 questions had 32 of the 44 moments of half an hour that could be seen, where 217 looks of two pictures had 24 (the PM on #13392, 1 January). The page ends with the whole form written out: without it 85 of 154 answers left out `thing:` and `who:`, with it 1 of 155. It has changed where any line says something else than "same" or "nobody", or a thing or somebody is different. Pictures that show the same are told as one stretch, by seconds from the first of them: "over 30 s, 0 to 10 s: writes; 15 s: smiles broadly". What they do begins no thought and is told with the next, as before; where nothing else is different it's what the day has of that look. An answer without `thing:` or `who:`, or with no line that fits one of its seconds, is none: its pictures wait on.
  Once somebody in them has given way to somebody else, by the same rules as the older picture, they go by themselves, and no picture of one beside one of the other; so do those of a place the head has turned away from. That the room's memory has something new is no reason: with people there it has some two hundred an hour. A question without an answer loses none of them, but those of somebody who has given way, and a shut camera, a mute and a forget end them all. *What gets worse:* a thing put down right before somebody with nothing different beside them, what they hold in their hands and how they sit is told up to half a minute later. The journal says each minute how many went along.
- **The same place** is one that the lamp's own move between the two (`Glimpse::pose`) shifted by at most 5 % of the
  picture's width and height, by the turn of the camera's aim or by any one joint alone (`Pose::moved`,
  `describe::SAME_PLACE`): with its arm up it may point the same way and see another desk. Beside a picture of another
  place the model calls what was there all along new. One of a place not seen before is described alone. While the body
  doesn't say how it stands, all its pictures are of one place, and the journal counts them. *A limit:* nothing tells
  the lamp that somebody pushed or turned it on the desk; then everything it sees is new, once for each place.
- **The pictures kept for it:** the last one written down of each place, small, of the newest 32 places, in this
  program's memory alone. A closed camera (the slide, a mute) and a forget end them all at once. One with somebody in it stays while nobody is
  there, so what came to an empty desk is new, and goes once they have left and somebody else is there. After nobody was here (`here`, not an empty picture, as while the head is turned away) whoever comes may be somebody else:
  only one it knows again by face or memory keeps the older picture, and by a body alone, before or after, nobody is (`Describer::in_view`). *That one is known again will seldom be seen:* of 825 first looks
  after an empty room 814 had a body alone (29 December). Somebody is back only once the world says so, as a faint body comes and goes in an empty room.
- **The room's memory, beside the looks, asking no model (1 January, `room_memory.rs`, `beside.rs`).** Each picture, one a second, grey and 128 by 96, is held against every view of the room it remembers, 150 at the most, and not against
  the last one from the same stand. It says what is new, what is in a state it has been in before ("back"), and what is bare now. One thing goes by it: a look that finds a thing gone or moved, while somebody is there, begins a thought once the memory had something there too, and is told with the next thought where it hadn't; so it can bring a thought forward and holds back no look and no find. All else is for the journal: for each look that ends the journal says what kind of thing that look found and whether the memory
  had something as well, before its picture or up to eight seconds after it, as a thing has to lie still first; a look at a place it took for new has a row of its own. Once an hour it says how often it would have asked, how long a picture took it and how often it was too busy for one. No word of a look stands there, no place and no person. Its pictures are in this program's memory alone, on a thread of their own, and go with a
  shut camera and with a forget like the others. Beside it, on the same thread, **everybody's own memory** (`person_memory.rs`): how each one here has sat since they came, their picture cut out where the eyes have their face, by the name of their visit (`people[].visit.id`). All of it has to be as in one of those ways, or it is new; another they have sat in before is told as "back", with no model asked. It stays through a look aside and goes as nobody is here
  any more. Whoever shows no face is counted and not remembered. The journal says both apart, "the room's memory" and "the people's". *Whether looks may go by it, those lines are to say; until then they are asked as before.*
- **One spot alone (`one_spot.rs`, `one-spot.md`; nobody asks it yet).** What is different at a spot the room's memory names, asked with that spot alone, cut out of the picture as it was and of the one as it is: one
  line comes back in place of six. On drawn things in fifteen free recordings 145 of 150 were named so, and 3 of 60 times a thing where there was none (1 January, `os/tools/brain-counts/thing-or-somebody/one_spot.py`). A spot that isn't whole in both pictures isn't
  asked of so, nor one of which a picture can't be read, and an answer that says none of what the page asks for says nothing of the spot: then it is a whole look, as today. The
  pictures of the remembered views lie with the memory and go with it. No picture of one person goes beside one of somebody else: one from before counts only if all who are in it are in the newest one too, by their visits. The hour's line says how many could be asked so,
  and whether the picture beside is from since somebody here came, from an empty place or from before: in the last two somebody may sit whom the eyes hadn't noticed.
- **Whose picture may go out beside whose: a picture of you is never sent to its model beside a picture of somebody else.** Has somebody in the older picture gone and is there somebody it
  wasn't made with, it is let go, the last still one as well (`Who::gave_way_to`). A new number of a face is somebody else, unless both have the same name: whoever only looks down and up may get one, and their picture goes too. The older picture, small, goes with each
  look at that place until one has found something changed and written the place down anew (a "no" leaves it); a forget, the slide or a mute ends it at once. What the thoughts themselves are shown keeps the same promise (`Stream`).
- **Of what kind it is** the model says in fields of their own (30 December, the PM on #13196): `thing:` how (`new`, `gone`, `moved`, `changed`) and which, or no; `who:` `came` or `left` and who, or no; `doing:` what they do now; `near:` whether somebody is at its own desk, if only by an arm. A `thing:` or `who:` that begins in no such way is none. On the lamp a mere yes stood for no thing at all in 15 of 22, and a name has to be found. All is told as before. What is a reason to ask the
  thinking what it wants to do (`Fresh::saw`): a thing, always; **whoever has sat down at its own desk, where nobody was, always** (`Describer::sits_down`: somebody sat down beside it in an office and it saw an arm at the keys, and did nothing for 27 s, 31 December): once it is sure, whichever look that is, and whether that look calls them come or not. The second had them down as sitting at the desk, and nobody as having come; else who came or went, until the room is `busy`, and a thing that changed with them is no reason of its own, as whoever
  goes lays something bare; how somebody sits, never. In an
  office on 28 December 53 of 66 differences an hour were about somebody. In 18 an hour they only sat otherwise and nothing else was new, and in 31
  somebody came or went, in a busy room each time (#13080). Of somebody who comes in at the far end of a quiet room, or with their back to it,
  nothing else tells: the world's `arrived` is for who comes to the lamp, and holds in a busy room too.
  *Counted on pairs of real pictures,* 320 wide (29 December, `os/tools/brain-counts/thing-or-somebody`, two runs of nine people each): somebody who only
  moved asked for nothing in 16 of 18, for 4 of 18 before, and a thing that came or was lit was taken for one in 36 of 36. **A thing that is gone it
  overlooks in 3 of 18:** then it isn't told of either.
- **What it can't tell:** whether a thing is gone or only behind a hand. Asked for it as `covered`, for whether it was sure and for whether it was news (30 December, 175 looks), it called 1 of 15 hidden things covered,
  wasn't sure of 6 of 12 people who came or left, and called what was gone no news in 20 of 27. So none of it is asked.
- **Whether somebody is at its own desk goes back to the world** (contract 0.580, `near` in `mind/state`, `Describer::near`), as the eyes know nobody by an arm: once a sense bears it out or a second picture has shown it too, and as of each later picture that shows nothing else. What is different on a desk where somebody sits, if only by an arm, didn't move by itself, and is a reason as where a sense has them. No look is asked for that line since 31 December (an empty office had somebody in 43 of 62 pictures by it). What says it now are two pictures that both have somebody come, whom no sense knows of, and then the place at rest with them in it, or a look that says that nothing has changed since (`Describer::there_by_two`): by the two pictures alone whoever walked past would be there too. They stay for ten minutes at most without another word of them, and are gone as a look says that they left. Two pictures don't say that they sit at the lamp's own desk, so nothing is told of that.
- **What the stream is told of it:** the words of `thing:`, `who:` and `doing:`, what is different there, once, among what happened since
  the last moment, at the time its picture was taken and with how long before it had last looked there, also where that
  look found nothing new. A step's own older picture is of the same place as its newest too, or there is none. It is the lamp's own look: a thing or somebody that is new or gone
  begins a thought (`looked`, above), how somebody sits now begins none, and no question is asked anew for it or let go. A thing that came while the lamp looked elsewhere
  is not in the pictures of a step, and a step goes on in its own last words; this look is never given any. The first
  picture of a place after a start, a closed camera or a forget has none before it, so nothing is new in it.
- **What is kept** (`seen.rs`): `{at_ms, until_ms, felt, text}` in `seen.jsonl`, for one day from
  `until_ms`: the picture's time, the newest one's that showed nothing else, what the last step said it
  felt (`calm` and `unknown` told apart), and the description, up to 4,096 bytes. The day is at most
  4 MB of words, the oldest let go first. One over a day old is gone from the file within 10 minutes.
- **Whose:** root's alone (0600 in a 0700 folder), and never in the journal. A full or unverified forget wipes the whole
  day at once, the description under way and the pictures held, since any of them may hold what was
  forgotten; so does
  a forget of one thing without a verified handoff. With one, only matching descriptions go (0.493). When the camera closes, the
  one under way and the pictures held go. A factory reset wipes the folder.
- **A forget it was down for:** the folder also keeps memory's mark of the last forget the day was let
  go for (`forgot`). When `memory/pages` says another one, the day goes ([0.123](contract/0.123.md)).
- **What it costs** is in the journal once a minute: `descriptions in the last minute: 6 asked, 4
  written, 2 the same, 0 failed, 1 as somebody turned to it, 0 once more beside a still picture, 1 of a place it kept no picture of,
  0 with no word of how it stood, the longest 3100 ms, 0 not asked as nothing else was there`, never their words.
- **Not yet:** the stream isn't shown the last minutes' descriptions (`SeenDay::recent`) and can't look
  up the rest of the day (`SeenDay::look_up`).

### Why it did what it did

Each step's own rows go to `pai-memory` (`day_rows.rs`, [contract 0.124](contract/0.124.md)), which keeps
them on the lamp for a day. So a sentence out of the blue can be followed back, by the step's id, to what
the step was told. Nothing the stream does reads them, and no step waits for them.

- **`facts`:** the `world/state` the moment was worded from, whole.
- **`asked`:** the text as it was sent. The opening with the day so far and each entry of the
  history are kept once an hour and named by a hash; the new moment is there in its own words. With it, what began the step, the model,
  when each picture was taken and how many KB they are together, never a picture.
- **`answered`:** all the model wrote, how it ended, and in ms from the ask on when its first words came (`first_ms`), when its last did (`last_ms`), and, where it was asked for its actions first, when those were all there (`acts_ms`)
  and when the step took it up (`took_ms`).
- **What has no words, only ids and times:** each step while the conversation holds a line of self-harm
  (`care` on `hearing/line`). It ends with a fresh conversation, once nothing said or noted before it, nor
  a moment it chose to keep before it, is told either. A forget, of everything or of one thing, lets all of
  that go. Such a step says so on `thought/step` (`withheld`), so the talker keeps what it says from it
  out of the record too.
- **Not in it:** the summaries of the day so far; one is in the next step's text. Its small looks and the questions about a face are in it, as
  `-look` and `-face`.

### A moment kept for good

A moment with strong feeling, like a birthday or big news, is kept with its picture (`moment.rs`,
contract 0.103). Only the model decides that: it writes `- note: to keep: <what happened>`, and the
parser gives the note `args.keep`.

- **Which picture:** the newest one taken by the time that step began, at most 15 s before it. With none,
  only the note's words are kept, as any note's are, and the journal says so.
- **Then:** a call of its own describes that picture fully, beside the thought, and both go to
  `pai-memory` as a private `memory/remember` ask, `{op: "moment", …}`, the picture attached. With no
  description the picture still goes, with what happened.
- **At most one a minute,** so a long moment named at every step is one.
- **Let go:** when the camera closes or something is forgotten, a moment not yet handed over goes.
- **The stream is told what came of it:** every moment after says which moments it chose to keep, how
  long ago, and whether the picture was kept, how old it was, or why it was lost. Only room
  limits them (`SAID_ROOM`): the oldest goes first. A forget clears them.
- **Asked once:** a memory that isn't there or refuses loses the picture; the journal says why, never
  its words.

## Which line was said to the lamp

`pai-mind`'s judge says it, on `call/verdict` ([call.md](call.md)), and the thinking is told that verdict beside the line. A
step's own `listening` answer (`stream::listened`) serves the step alone:

- **`for me`** leaves what the step would do for that line to the talk, which has the same line.
- **Which of several:** a moment numbers its lines when it tells more than one, and the model names
  those that were for it: `for me (1, 3): ...`. The step is about the newest of them.

## What the lamp feels is asked for

`pai-thought` names what the lamp feels and holds nothing: `pai-expression` does ([mood.md](mood.md)).

**The lamp stays awake,** however long nobody is there (the product owner's,
#12464 c7991606740), and thinks whenever something is new. It takes no step at all only with no fresh `world/state`, or offline. A person
can still put it to sleep, which is the gate's and the voice's.

**A timer or a reminder that sounded to its end** stands in its list with the fact that they have been told (`Said::due`,
from `voice/line`'s `own: reminder`), and nobody owes it an answer. As a line like any other it left the thinking with half of it:
"oven timer rang" went on in its notes, and 39 s later it told them once more, in the middle of a story (#13006, 27 Dec).
Not said of one that rang in an empty room, nor of a wake-up call as long as nobody has answered it, also when a step has chosen to
call again (`Stream::nobody_had`).

**It waits until it has seen what it turned to** (`turning.rs`, `Stream::waits_to_see`, contract 0.558; the PM's on #13165, 29 Dec). The next thought
began in the very moment the last one had wished for a look, so it was shown the picture from before: it had seen the new place in 20 of 147 looks and 49 of
366 acts. So a thought of the clock's waits

- behind an act of its own that takes the head (`look`, `act`): from the wish, or from when it goes out early, to the first picture from after its end, whichever
  end that is. One that `signals.now.acts` no longer names is over as well
- behind a thing it has **newly** named: until "where is it?" is answered, and then until the head has been sent there and a picture is there from after the
  body said that the camera's aim stands (`signals.now.head`, by `head_settle::head_by`). The arm begins a little after it is sent, so that counts only once a picture shows that it
  has left, or where the thing was in the middle already. An arm that is held never leaves: then it is given what the body is given to settle
  (`head_settle::SETTLE_AT_MOST_US`), from when no act of its own has the head. The head sent to no thing, for a face or a call, ends it. *By pictures alone, two in a row that stand,
  it was over on the way in 20 to 51 of 100 of a day's turns (29 Dec)*

It never waits for a picture that can't come: with the eyes shut, while pictures rest, after a look at the camera that failed, with no `pai-act` heard, no body heard, or nobody who sends the
head. And nothing waits that somebody needs now, with a hand on the lamp, in need or owed an answer: whatever begins a thought begins it at once, and so does something new to weigh. In an open talk it waits as anywhere
else: what is said there begins a thought as it comes. What people say to each other
begins none by itself, and goes with the next one, as ever. *Not in it:* a thing it goes on looking at and that has been moved.
Once a minute its journal says how many waited, behind an act of its own and behind a thing it named, what ended them (a picture; given up, as the arm never left; the head sent elsewhere; no body heard; anything else),
the longest, and one that lasts still (`turning::Waits`). None ended by a picture means that it doesn't work: on 30 December a fault of the clocks would have looked just like that, with every test green.

**Sent to sleep, it doesn't think on by the clock** (`Stream::rests`, the PM's on #13006, 27 Dec). With its eyes and ears shut
because somebody told it to sleep (`gate/senses`, `why: "put_to_sleep"`), nothing in the room is new to it, and each step
asked the model the same thing: 33 times a minute on the virtual lamp. A step still begins with an hour it had named and with what stands in the table above down to `asked for`, and what
happened is told until a step has taken it. What it waits for by name, and its own time to look up, rest. And beside a wake-up call that rang and that nobody has answered it thinks on as it does
awake, since there the silence is the news and the second call is its to decide. The slide and a mute are no sleep, but with them
these two rest as well: what can't be seen or heard can't come.

**With nobody around for fifteen minutes it falls asleep by itself** (`sleep.rs`, `Stream::sleeps`; the product owner's rule of 23 December, for homes since 31 December, #13330).
This is another sleep than the one above: its eyes and ears stay open, or it couldn't see who comes. No clock is in it.

- **Nobody around:** `world/state`'s `here.someone` is false, no face is in view, not across the room either, and for fifteen minutes nobody was seen or felt (`last_sign_us`), spoke to it
  (`last_heard_us`) or talked in the room (`heard.spoke_ms_ago`). A television that talks keeps it awake. Does the world not say who is here, as with the camera shut, it doesn't fall asleep.
- **It stays awake** for what is left to do: a talk, what it owes somebody, what it was asked to do once, work somebody asked for, a skill it has just begun, a wake-up call that nobody has answered.
  A thought under way ends as it would, and none follows.
- **What they asked of it holds here too.** "Don't fall asleep by yourself" is a wish like any other ([0.263](contract/0.263.md)), and no program reads its sense: with anything on that list its
  model is asked once, line by line, whether it holds while the lamp sleeps or keeps it awake (`thought/sleep.md`; one `awake`, a line left out or an answer that can't be read, and it stays awake), and again only as the list is another. With no answer, or before memory has said what they asked, it stays awake.
- **Asleep** no thought, no skill, no question of what it waits for and no summary begins, but for two things, at which it thinks once and sleeps on (`Stream::takes_in_asleep`): an hour it had named has come, or as much has come as one thought is told whole (`gathered`), or the oldest of a long night would be let go. It may keep a note then; whatever it wishes to move, light or say isn't asked, and it's told so (`asleep`). `mind/state` says `thinking: false`, `why: asleep`. What has been set
  rings as ever, as that isn't the thinking's. What happens is kept and told with the next thought.
- **The small look goes on**, as awake: where nothing changes it asks nothing. Whoever sits down as an arm and a sleeve is seen by it alone.
  Only somebody who is found then wakes the rest (Reviewer 6 on #13331, 31 December). It was 14 looks of a line in an hour with nobody there, where 552 whole thoughts were asked the night before.
- **It wakes** in the look in which any of this is no longer so: somebody comes, calls it or touches it, and `here.someone` is true. The thought that begins is told how long it slept.

**The feeling** is the one a step's `mood` answer names, the whole answer, with how strong it is after a
comma (`small`, `medium` or `big`; none is `small`): `curious`, `excited`,
`happy`, `amused`, `playful`, `surprised`, `scared`, `shy`, `sad`, `sleepy` or `confused`
(`pai_msgs::FeltKind::NAMED`). A step that names one, or `calm`, asks for it as its first act
(`feeling.rs`, `stream::act_requests`): `<step>-feel`, kind `feel`, `what` the name and
`args.strength`. It is not among the step's own `actions`. An empty answer and anything else ask nothing.

A step is told `energy` and `warmth` alone of `self.mood` (`picture`), never the feeling by name: told its
own word it names it again, and a small sadness no longer ends (contract 0.116).

## `mind/state`

What the mind says back to the world (`back.rs`, `pai_msgs::MindState`, contract 0.152), in one message on a change and once a
second: whether it can think, what it attends to, and what it noticed. `pai-world` passes it on as `world/state`'s `signals.mind`, where `pai-act`
([act.md](act.md#a-lamp-nobody-can-think-for)) and `pai-attention` read it, and `pai-mind` what it noticed. It has words, so it stays on the lamp.

**Whether it can think** (`thinking.rs`, 0.119): `why` is `no_model` (no key), `offline`
(`signals.now.online`), `no_world` (no fresh `world/state`) or `unanswered`: its last ask of the model
failed, the start's chat included, and none has been answered since. An answer it can't use is
still an answer.

**What it attends to** when nothing asks for its head (`attends`, `pai_msgs::ThoughtAttends`,
0.143): `person`, `thing` or `nothing`, from a step's `attending` line (`record.rs`). It is
held from the step that named it until a step names another; `still`, or the same one in the same
words, goes on with its first time, and `said_at_us` says when the newest step that did began. A step without the line changes nothing, and neither does a line
that can't be read. Coming back online and a forget end it, and it isn't said while the stream can't think. Which
thing it is, in the model's words, is on `thought/step` (`attends.what`) alone. `record.md` teaches the line.
Each moment tells where its eyes have been (`Stream::eyes`), its own choices
only: `Your eyes: on him for 27 s now. Before that: the mug on the counter, 3 s; nothing, 1 min.`, the newest
first. It names no length as long: the stream decides when to look elsewhere.

**Where a thing is** (`at`, 0.134) comes from a short question of its own (`find.rs`,
`deploy/robots/lamp/thought/where.md`), with the step's newest picture alone and none of the conversation. It is
asked behind a step that has a thing, one at a time, and no step waits for it: the head goes as the answer comes,
about half a second later. The step itself writes no numbers: beside its own last answers it wrote the old ones
again once the head had turned (12 times in 13; asked by itself it was right 14 in 14, Builder 4's count,
c8031141609 on #12872). With no place in the answer the last one stays with its own picture. The camera closing,
sleep and a forget let the question go.
**Once found it is asked for as that same one** (`where-again.md`, `find::First`): beside the picture it was first found in, small, and the place it
had there. By its words alone "the small white object" was another white thing in 5 of 10 rooms where both were in view and nothing in 3; so asked it was the
right one in 9 (29 December, #13080; `os/tools/brain-counts/qwen/which_one.py`). **While the head has turned so far that it lies outside the picture,
nobody asks:** either question then named the other one, 9 times in 10. That goes by where it was found last and how the lamp stood then and now (`First::is_out_of`); where
that isn't known it is asked. The first picture goes once whoever was in it has gone, also where they were seen by their body alone, looked at anew
before each question: then its words are all there is again, and where it was stays.

**It is asked once of each picture, and its answer counts for every later one that shows the same there** (`find::LookedFor`, `another::Grey::still_at`; #13196,
30 December: behind each thought it was asked 665 times an hour, mostly of the same thing in the same picture). The two pictures are held against each other on the lamp,
small and grey, only where the thing lies and right beside it: somebody who moves elsewhere is no reason to ask, a hand that takes it is. If it is the same there, the place
is told anew with the newer picture's time, moved as far as the breath or a push of less than a cell moved it, and not at all while no cell there differs, or the camera's noise would move it: the body knows for eight seconds only where
the head pointed (`pai-body`, `placed.rs`), and with an older time a head that somebody called away wouldn't find its way back. It is held against the picture it was *asked* in, so what changes slowly adds up.
**Nor does a turn of the head ask anew, while the thing is in both pictures** (1 January, `Grey::still_at_turned`): the joints say how far what stands still has moved in the picture, and there it is held against the
same, in light and in outline. On forty-five films with things drawn in, six in ten were found so and none in a wrong place, and of 810 that were gone none was taken for still there (`os/tools/brain-counts/looks/room/thing_kept.py`).
The last eight pictures a question was asked in are kept, each with the thing's name (`find::AskedIn`): a head that comes back to where it stood asks nobody, nor does a thing once the hand before it is gone again, nor one it comes back to
from another while nothing at all is different: the same name may mean a second mug by then. On the same films eight older pictures settle 78 of 100, where one alone settles 62; each more of them brings a few mistakes too.
It is asked all the same once something is different there, the head has turned so far that none of them shows it, it is named otherwise, whoever was in that picture has gone, or the last question brought no answer.
**Nobody asks while the head couldn't go there** (`View::has_its_head`, 31 December): in a talk it is with whoever talks, and folded it goes to no thing. Only the head goes by a thing's place. As the way gets free the thing is looked for, a second later at the most, with no thought.
**Between two thoughts it is kept in sight** (`Stream::keeps_in_sight`): in a still room none begins for minutes, so once a second the newest picture says that it is still there, and
nobody is asked. By itself it is asked again where no thought with a picture will: once nothing moves any more and something is different at its place, of a thing that a thought named without
a picture, and after a question that brought no answer, then after the wait of a thought that failed (`failed_wait`: five seconds, up to a minute).
That the thing isn't in the picture is an answer: it is asked again once anything in it is different. **What it can't tell:** a thing as bright as what it lies on, or a small one, a key on a table, moved without a hand in the picture, keeps its old place: a cell counts as different
from 8 levels of 255 in the mean of its hundred points.

**One list, two numbers** (`list.rs`, [0.592](contract/0.592.md)). What its looks find goes to the world (`look/found`, 0.584) and stands there as an entry of `happened`, like all that happens. Its own finds the thinking takes as they are made, and the entry only gives each its number: a `pai-world` that goes down on the way costs it nothing. The thinking takes each entry once, by its number, as the world tells it, and keeps it until a whole thought was given it; the list itself is full after some two minutes at a desk. `told` in `mind/state` is the last that such a thought was given: a thinking that begins anew goes on from there. What the world takes back (`taken_back`, 0.586) goes here as well, told or not: whoever no longer lets it see what they do has it unseen. Is the world not to be told of a find, the thinking has it all the same. That somebody sat down is told with what the same look found, or one who comes would begin two thoughts.

**What happened comes from `world/state` and from nowhere else** (`told.rs`, [0.592](contract/0.592.md)). A line heard, the judgment on it, what the talk made of it, the lamp's own words, how somebody else's act ended, the work there is and how far a sign-in is: each is taken from there once, as the message its own topic says. Where this page names `hearing/line`, `call/verdict`, `voice/line`, `tasks/progress`, `tasks/sign_in` or `mind/decision` on a line, it says who said it first; the thinking reads it in the world.

- **Each once.** An entry is taken by its number. One that is put right under its old number (better words, its judgment, what became of it) is told by what is new in it alone.
- **Nothing from before a forget.** What was before the newest forget the thinking knows of isn't taken from a world that hasn't heard of it yet.
- **Begun anew** it goes on behind what the thinking before it was told (`told` in `mind/state`). One that knows of none takes nothing old for new.
- **Straight from whoever has the say** (the PM's ruling, #13331, 31 December): a person's stop (`act/request`), the forgets, the camera's yes (`gate/senses`), and the answers to its own asks: how they began and ended (`act/progress`) and what became of its wishes to speak (`mind/decision`).
- **While `pai-world` is gone** the thinking hears nothing new. Whoever says a thing says it to the next `pai-world` once more (`world/missed`, [0.606](contract/0.606.md)), so it comes then.
- **Whom it knows and its last earlier day** (`parts_beside.rs`) are still asked of memory, and held against the world's parts `known/<id>` and `today` ([0.609](contract/0.609.md)) for one train, field by field (`parts: now beside:`). All that was asked of the lamp is held with when it was asked.
- **Who it is** — how a person would like it to be, and its owner's language — is the world's part `me` ([0.593](contract/0.593.md)). What was known goes on while `pai-world` is gone.
- **How things stand now** (`now_by.rs`) is `signals.now` ([0.590](contract/0.590.md)) and nothing else: whether the lamp is online, what has the head and the voice, and whether head and arm move. The asks its work has come from `act/holds/tasks` still. Where the head was sent is still read from its own topic (`body/gaze_command`) and held against `signals.now` for one train more: a wait ends at its second word that the head is sent to nothing, and the world says the same thing twice only a second later. What stands otherwise for longer than 2.5 s is in the journal by its name (`now beside:`).

**What it noticed** (`Stream::noticed`, 0.162), for the talk: `aware`, the newest step's awareness that said
anything; `saw`, what it last saw in a picture, and when that was taken; `people`, what it says of those there; `chose`, why it chose its last
acts; and `withheld`, the newest step that was told of words the record may not have. What it feels is on `thought/step` (`felt`). A forget ends them. It is said before the step's acts are asked, and a `talk` asked by a withheld step says so itself
(`act/request`'s `withheld`), as it may be worded before the world has that step.

**What its own voice is doing** comes the other way, from `world/state`'s `signals.talk` (0.162, `stream::Talk`). While the
voice answers somebody each moment says so: `They are talking with you, and your voice is answering them: "why is the sky
blue?". It has said so far: "Blue light scatters"`. What to do about it is the model's to judge.
Once it is over, an answer over 300 characters is told by its beginning and its end, half of the room each and in whole sentences:
`you said: "… […] …"`. By its first 300 alone it looked broken off in the middle, and the thinking told its end once more. While it
is told, and once it was cut, its words stand as before (`os/tools/brain-counts/long_story`).

**What its own voice still owes** (`signals.looking`, 0.315, `stream::Owed`): a look-up goes on after the answer that said "let me
look". `Your voice is answering "will it rain in London tomorrow?": it has been looking "rain London 27 December" up for 3 s, and tells
them itself what it finds.` It names each look (0.417): two questions in one line are two, and not told what they were for, it took the
second for forgotten and looked too. The same of work a person gave the agent (`tasks/progress`), until they were told what came of it, and always with how it
stands: `your agent is still at it, for 4 min now`, `is still at it and has said how it goes`, `is done with it`, `couldn't do it`,
`asks them something back`, or, while it waits its turn, `it was asked for 4 min ago and hasn't begun, as it waits its turn`. Told only that the agent had something for them, it called work ready that still went on (26 December). After these it is told that the rest stays its own: `Anything else you see
or think of is yours to say, now as ever.` Without that it kept quiet about a pan on fire in 7 of 8. And each timer and
reminder (`self.timers`, `pai_mind::timers::voices`): `Your voice keeps the time for "stretch" and says it by itself, in 42 s.` Only
one due later than in an hour has its clock time too: beside "It is 7:29", "at 7:29" was taken for now. Without these it answered the question itself, and told a
reminder as soon as it guessed that the time was over. From the moment one is due until it was heard (`signals.due`) it is told:
`A timer or a reminder is due now. Your voice tells them by itself, as soon as it can.`

**No step sets a timer** (`its_own`): it rings for a person, so it is the talk's to set as they ask for it, and `record.md` offers none. One the model writes all the same is
left out, whatever the step says of it, and out of its history too. A minute after "remind me in one minute to stretch" a step wrote the words down again and set it once more, and
it rang twice (27 December). **A job somebody asked for** is the talk's as well: beside a line said to the lamp, and in a step that says `for me` with no new line, as their words are
of before. One of its own idea goes out. **What the talk looks up for a line** (`signals.looking`) isn't looked up here too: 16 of 20
questions were searched twice (27 December). One that went out before the talk began its own is let go as it comes back. A question said in two
pieces is one: a look for one of the lines that `mind/decision` answers together (`also`) is a look for all of them. Beside something they only told it the talk looks nothing up, and the
thinking wonders by itself: a comet is coming, so what is it made of?

**Why a talk of its own wasn't said** it is told in words (`why_not_said`), where that is no failure: `not said: they had heard it from you
already`, `they spoke first, so it wasn't said, and they haven't heard it` (also while the words waited for their turn,
`user_interrupted`), `not said: they are on the phone`. That nobody has heard it is the fact it needs: told `they spoke first` alone it warned of
a burning pan again in 13 of 20, so in 19 (core-loop-m2, 26 December). As the code `unsaid` it read as a voice that had failed: a reminder that the voice
had just told was wished again and said twice (26 December).

**A skill of its own dropped as they weren't alone** (`not_alone`) is told as `not done: somebody else was with them. Nobody noticed
anything of it, so it is still to come`. Its code read as over: with them alone again, none of 24 picked it once more, 10 of 16 told so,
and none of 8 with the other one still there (Qwen, 27 Dec). One that was `cut` there had begun, and keeps its code.

**Somebody is in need** (`signals.in_need_us`, contract 0.339): `Somebody is in need: 4 min ago they said words that may mean
they might harm themselves. Your body keeps still beside them.` Told with each moment as long as `pai-mind`'s care hold holds, and the
rows of such a step have no words (`withheld`: `care`).

**A game is on, and whose turn it is** (`signals.waits_for`, contract 0.388): `You are waiting for their next guess, for 40 s now.` What is waited for is the talk's own word. It is a fact and holds nothing back: whether something can be said into it is the model's to decide.

**Its voice keeps the rest of an answer** (`signals.keeps`, contract 0.480): `Your voice keeps the rest of what it was telling, and goes
on with it if they want it.` Told in the newest moment alone, as it can end, and only of an answer the step knows was cut short. Whose the
rest is, is the fact; the thinking goes on with none of it.

## Does a skill fit this moment

Which skill runs by itself, and when, is one question (contract 0.326), a short one of its own beside the steps (`fits.rs`, `deploy/robots/lamp/thought/fits.md`), so no step waits for it.

- **What it is given:** each skill's own sentence on what it does and for whom (its `when`, by the world), how long ago it last ran and which parts finished (`did_ms` and `did_parts`, kept by `pai-skills` once a run is over; until that list has come, the lamp's own list of what it has picked and done says it, and a run still under way is told as that, over a page of the day too, until its end comes or `pai-skills` begins anew (`run` in `skills/changed`); one that was let go was never done), when the lamp last asked an agent to start work for a skill with a page, which run or request was most recent and when, the pages memory gives of the day (a wish of the person's is there), the day so far, and how things are now: how long they have sat, whether their head is down and since when, for how long music has played, that somebody has just left the desk and after how long, that somebody is in need, whether the one in view is alone, which accounts are linked by name (`linked.rs`: `services/linked`, once a minute while somebody is there), how the air feels and since when, what is under way, who is there. No picture: what was seen comes as what happened. A skill that is turned off isn't on the list, nor one that says no `when` (the smoke warning starts itself, others only when a person asks, and the lamp's own small acts are the step's own), nor one that still waits for its owner's yes to the camera (`camera_waits`).
- **Its own parts:** each one that isn't well, as the steps are told it, and, while its health is known (`ok` or a `warn`) and each of those still works (`warn`, told "Working in you, but not as it should"), the line "No part of you is told as not working now.", with each such part named beside it and the first clause of what it says, word for word ("No part of you is told as not working now (seen: the perception service is busy or unreachable)."), or its name alone where that clause is longer than 64 bytes (`fits::parts_told`, `fits::own_words`). So the line isn't read as all being as it should. It says what the health report says and judges no part: some parts report at `warn` what is a failure ("the camera stopped giving pictures"), and "none has failed" beside that was untrue. `not-feeling-well` is for a part that has failed, and nothing said that none had: on Finn on 31 December it was picked with no part told as not working, and with the eyes' service told as "busy or unreachable" and working, a glance away from the lamp the one thing new (#13317, `os/tools/brain-counts/e23-repeat/replay_finn.py --dump`). A change of its health, among what has just happened, is told in those same words, to the steps as well, not as the world's code ("health: working in you, but not as it should: seen", not "health (warn:seen)"; `fits::health_told`): at 14:30:44 on Finn the code stood there 7 s old, and `not-feeling-well` was picked in 30 of 40 asks, in 17 of 40 beside the line above (#13317).
- **When a job waits**, the picker sees whether it is queued for its turn or waiting for a person's answer. Only work seen running gives a first running time. That time stays when the job later asks a question.
- **No clock stands in a sentence:** a skill's `when` says what it does and for whom that is good, never after how many minutes or between which hours. With such numbers in them the model checked them as thresholds, and argued with itself where two met, until its time was over.
- **What its file asks for in numbers** (`starts`, contract 0.489) decides whether such a skill is offered at all (`needed.rs`): one of its ways to start must have every number met, or the question leaves it out, and with nothing left nothing is asked. The number is its maker's, whether it is met is a sum, and whether now is good stays the model's: nothing starts by it. Asked all the same, it picked skills with "(not met)" behind them: at 30 moments, each asked twice, left out they started 24 of 26 wanted and 1 of 33 unwanted. An offered one is told with what is so now, in one unit: `Now: in view for 75 s, it asks for 60 s (met).` A kind told by a fact of the world (`[seen]`) that holds is told the same way, for every skill with one: `Now: air.feel says stuffy (met).` Told only by its own sentence, stuffy air was asked about 73 times on Kai on 30 December with the air stuffy, and never picked. An answer counts only for a skill that was offered. What the lamp doesn't know, the time before its clock is set or the air without a reading, isn't met. One that starts once, as something begins, says how long ago that was, and isn't met where the rest wasn't so yet just then or where it was done since. "In view" is only who is seen now. What no number says, a pat or the lamp's name, leaves the skill offered for as long as its own numbers are met, and is told as the model's to tell; a second pat is a new one. That a skill's numbers come to be all met is a change, so it is asked then, also with nobody there and between two whole minutes; that they are met no more is none.
- **Of several that fit** any is right. How soon one hint may follow another isn't written as an hour: the question says that one soon after another is nagging, and when each was last done. The room's air is told apart from such hints: nobody feels it turn, so it is said once it has, and once said it is said until it clears. On Kai on 30 December, with the face-turn fix and `Now: air.feel says stuffy (met)`, a slow CO2 rise was picked in 1 of 3 replays; the question had been told only of hints about their body.
- **How they took it is told with it** (`taken.rs`): each skill it did by itself since they sat down, and the first thing they did after it and before the next one, as far as it was seen or heard ("sip-of-water 35 min ago: they drank 2 min later", or "nothing seen or heard of it yet"). Told only when each was last done, the model came to somebody who took no notice with 16 of them in four and a half hours; with this fact, with 8 and with 11 in two rounds. No count and no pause is behind it. One that wasn't done isn't told, nor whatever was before a forget, and no words of theirs are kept.
- **When it is asked:** behind a thought that has come whole, behind words of others once they rest, and as a fact of the world comes to be so (`Stream::fact_comes`), and only where something about the people, the room or a routine has changed since the last time, one question at a time (`Stream::fits`, `Stream::changed`). *What follows says what a change is; but for such a fact none of them asks by itself any more (30 December, #13196).* How long somebody has sat is told in whole minutes, so with somebody there each minute is one; with nothing new it isn't asked at all. Somebody who looks up after a time head down is a change, as that is the moment a word may be kept for; glances up and down again are at most one a minute. The time of day, and the lamp's own doing (its body, its moves, its light, what any act of its came to, and work it began by itself) are told, but they are no change: the body's share alone moved in nearly every step, and each asked again. With the end of an act a change too, `not-feeling-well` was picked 27 times in an evening with the body off, 20 of them within a minute of the one before, for the droop and the pale light it had just brought. Work that a person asked for is a change. A line is one once it is whole: that somebody is speaking or has paused was one too, and the question was asked anew 23 times a minute while people talked, four in five let go before a word had come. The lamp's glow over the person's own light is none, as they haven't touched it. Nor is whether it can make out sounds just now (`signals.listening`): it is told, but it came and went several times a minute, and ended 1,311 of the 3,430 questions let go on 28 December. With nobody there each minute counts while a light burns for nobody, so that `light-out` can be picked; once that is out, time alone asks nothing. Nobody there is `here.someone` false, not a picture without a face: with the desk empty each face that passed made the room full and empty again, and was behind three in ten of these questions among people (#13080). One answer takes one skill; when the numbers of another are met in that moment too, it is asked again right after the pick (`another_due`), as nothing else changes once somebody has gone. Each has one turn in a moment: one that was let go at once is still due, and the two would be picked in a circle. There is no clock behind it, no pause after a skill and no count of a day. **What happened is new once.** An event is told as soon as the world tells it, before a step has taken it; when one has, it is the same event. A sentence is new once it is known whom it was for, not before, and a pick made meanwhile waits for that. The lamp's own lines are its own doing, as its acts are. An entry that leaves the list, for its room or with the page of the day, is no news. **Who is there, for this question, is who has come to the lamp:** somebody who has been near it, or whose face it knows, for as long as their visit lasts, also from further off and under another number of their face (near to `pai-world`'s rule for somebody who is here, contract 0.539: there a word said to the lamp or a hand on it counts too, and here those are news by themselves). Whoever only passes at the edge of the picture is told of, comes, turns and goes, and asks nothing: in an afternoon in an office a face came or went behind nine in ten of these questions. **Each is new once in a stay** (`Stream::stay`), and once more when it is known who they are: that no picture shows them for a moment is no change, nor that one does again. That somebody has left is an event of its own. Until 28 December each of these asked by itself: in an office 2,882 times in 141 minutes, a third with nothing new, and half let go before their answer (#13038). What is told to one step alone, as that they are talking or have paused, is none either.
- **What ends one that is out:** words that may be for the lamp, and nothing else. It is asked anew at once, with them (`Stream::fit_passed`); one that failed is after a pause.
  Somebody who goes while another stays is told as a face that is gone, and ends none.
  Nor does a sentence known to have been for somebody else, a phone or a radio (`Stream::is_for_others`): the one that is out is answered, and all that was said meanwhile goes along with one more. What they say to themselves,
  and a line of which nobody told whom it was for, end it as one for the lamp does. Of 7,575 questions on 29 December 5,131 were let go before an answer, each of them sent (#13196).
  What is nothing new by that measure, as a head that turns to the lamp or away, ends none: the next one has it, once this one is answered. On 30 December a question was cut off by each turn of a head, 50 of 73 before a word, in air that had
  been stuffy for minutes (Sixth, #13165); one in five takes more than ten seconds.
- **Each skill has one turn in a moment** (`Stream::had`): one that was picked is offered again once a fact is another or something new to weigh has happened, by the same measure. A head that turns, or a sentence for somebody else, begins no new moment:
  whoever looks up as the lamp speaks of water would hear of it twice (Quiet 2, 30 December). Whom a sentence was for is kept beside it for
  as long as it is told of (`Stream::keep_whom`): kept of the newest 48 alone, each sentence from the 49th on began a new moment (Reviewer 5).
- **How it is asked:** the same model as the steps, but it thinks a little before it answers (`reasoning_effort: "low"`, `route::thinking_first`), as nobody waits for it. In the count that took 1.4 s in the middle. No clock ends it (`Call::as_long_as_it_takes`).
- **Nothing that happens or changes meanwhile ends a question, and nothing of it goes unasked** (until 31 December both ended it, `over_it_happened` and `over_facts_changed`: 52 of 160 in an hour among people, nearly all put again within seconds). One is out at a time. Has something happened by the time it is answered (`weigh::is_new`: a pat, a laugh, somebody who came), or changed by the measure above, or did a skill come on offer, it is asked once more at once, with all that has come till then, whether it said "none" or named a skill; that one was for how things were, and doesn't begin. So ten changes while one is out cost one question and not ten. *Its price:* a skill for what has just happened comes once the older question has been thought to its end. That time has passed is no change, so an answer that takes a minute still counts while all is as it was. The day's record says why one was let go: `over_somebody_spoke`, or, where it had named a skill for how things had been, `over_facts_changed` or `over_it_happened`.
- **What takes a pick back:** something said while the question was out. The answer was given without those words, so it is nobody's, and the question is asked anew with them. While somebody is saying a line, and until it is read (`signals.turn`: `ended` without `words`), a skill that was picked doesn't begin: "no, not now" may be on its way. A line without words leaves it standing. It is any voice's line, a television's too: with one on, each sentence holds a pick back until it is read. One known to have been for somebody else, a phone or a radio doesn't take it back (`Stream::is_for_others`). The next step of the question doesn't wait. The pick carries the time it was asked at, so a stop by a hand holds it too.
- **A skill with several kinds** (`posture`: the neck, the trunk, the arm) is asked about once more, which one (`fits-step.md`).
- **What it answers:** the skill's name and in a few words why now ("rest-your-eyes: they rubbed their eyes a minute ago"), or none. The reason goes along with the pick (`args.why`) to the talk that words the skill's line ([mind.md](mind.md)), which otherwise made one up.
- **What becomes of a pick:** it goes the way a step's own does, on `act/request` to `pai-act`, or on `tasks/request` for a skill that an agent does by its page. What that agent is to do this time is a question of its own; when no job comes back, nothing begins. Its cause is the question's id, `<step>-fits`. From then on it is told as "picked for this moment, under way", and then with what became of it, so neither the next question nor a step asks for it again. One that `pai-act` or `pai-tasks` wasn't there to take (it is starting again) is told as dropped, so it isn't "under way" for good.
- **What lets it go:** a forget, words that may be for the lamp, and that nothing is known now: no model within reach, or no world.
- **When it isn't asked:** with no skill on, asleep, and while the slide is shut or the lamp is muted (`View::closed`): it knows nothing of the moment then, and nobody would hear it.

Its asks and answers are in the day's record with the cause `skills`. In the journal: `pai-thought: ID: the skill NAME fits this moment`.

The question shows six moments with what was right in each. Bench M2 (b) counted it against the one before, which had none, on 26 moments that tests-9674 wrote and its author hadn't seen, six times each on Qwen (26 Dec):

| | before | now |
|---|---:|---:|
| none is right | 63 of 90 | 81 |
| a skill is right | 40 of 66 | 48 |
| … together | 103 of 156 | 129 |

It thinks longer where two hints both fit: one in five took more than 10 s over two whole afternoons, and up to 144 s. While a clock ended them there, those answers were lost. What it still can't tell well is which of the body's hints comes first after a long sit.

The one before was counted, 26 Dec, on twenty moments written by somebody else, who kept the key until the answers were posted (four rounds, one moment left out, as nobody tells the lamp the room's warmth):

| | |
|---|---:|
| its moment has come (nine): the right skill | 30 of 36 |
| … none | 3 of 36 |
| … no answer in time | 3 of 36 |
| nobody's moment (ten): a wrong skill | 4 of 40, all in one: a coat for rain that nobody had told it of |
| `light-out`, asked each minute with nobody there (eight spells, twice): out at 10 min | 14 of 16, never before |
| `light-out` where the light should stay (ten, three rounds): left alone | 30 of 30 |

A line in the question that what it isn't told it doesn't know was tried for the coat and left out: it mended that one only in part, and elsewhere more questions went without an answer.

Without a fact it can't choose well: "have you eaten" needs when they last ate, which the world tells.

## What happens at the desk

Eleven skills once had a trigger each for a moment at the desk. They are gone: the thinking is told the fact
and decides, as it does with everything. `made-moments` on the virtual lamp plays each once.

| The moment | The fact in the step | Where it comes from |
|---|---|---|
| A hand on its head | "A hand is on your head now, for 12 s. Any act of yours now would push your head against that hand.", and `touch {patted}` in the picture; it begins a thought once it is off (`touch`) | `signals.head`, `controls/pet` |
| That hand leaves | "The hand on your head let go 2 s ago." (contract 0.404) | `signals.head.left_us` |
| A laugh | the event `laughed`, then `heard {laughed_ms_ago}` for a minute | `ears/classes` |
| Music | `heard {music_playing_s, music_style_guess_best_first}`, and once it has stopped `music_stopped_ms_ago`, told only to the question of a reminder that waits (contract 0.471). As it begins, the first of a stay, it begins a thought; what came and went between two thoughts is told once, "music played here for 50 s, and is over" | `ears/classes` |
| They leave | the event `left`, and when the last face was seen | `room/presence` |
| They are back | the events `arrived`, `face_came` and `known`, and for how long nobody was there | the eyes |
| They drink or eat | "You last saw them drink 5 s ago" | `humans/doing` |
| They yawn, stretch or celebrate | the same words | `humans/doing_more`, off in the product since 30 Nov |

## `thought/step`

`pai-thought` alone writes `thought/step` (contract 0.33, `pai_msgs::ThoughtStep`), one message per
step: `{id, at_us, cause: change|clock, cause_id?, answers: {seeing, listening, people, mood,
awareness, thought, habits, selection, learning, notes}, actions: [{kind, what, args, answers?}]}`, and where they hold
`seen_at_us`, `last_saw`, `felt`, `attends`, `withheld` and `forgot_us`. Its
`id` is this start's mark (the boot's id, cut to 8 letters and digits, and the wall clock in
milliseconds) and the step's number (`6b1d2c3a-1766500000000-3`), so ids stay unique across
restarts, even before the clock is set. Its bus name is `thought`.
