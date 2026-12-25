# The robot's tools

One list, for the robot's talk, for its thinking and for an agent at work for it. It is written once, in `os/crates/msgs/src/robot_tools.rs`, and this page and `catalog.json`'s `tools` are made from it by `gen.py`. A robot's skills and a running app's own tools come after it and aren't here.

| Tool | Who may call it | The talk is answered |
|---|---|---|
| [`move`](#move) | talk, thinking, agent | as it begins |
| [`look`](#look) | talk, thinking, agent | with what came of it |
| [`light`](#light) | talk, thinking, agent | as it begins |
| [`stop`](#stop) | talk, thinking, agent | with what came of it |
| [`see`](#see) | talk, thinking, agent | with what came of it |
| [`remember_face`](#remember_face) | talk | with what came of it |
| [`forget_face`](#forget_face) | talk | with what came of it |
| [`recall`](#recall) | talk, thinking | with what came of it |
| [`remember`](#remember) | talk | with what came of it |
| [`correct`](#correct) | talk | with what came of it |
| [`forget`](#forget) | talk | with what came of it |
| [`web_search`](#web_search) | talk, thinking, agent | with what came of it |
| [`timer`](#timer) | talk, thinking, agent | with what came of it |
| [`start_task`](#start_task) | talk, thinking | as it begins |
| [`status`](#status) | talk, thinking, agent | with what came of it |
| [`set_setting`](#set_setting) | talk | with what came of it |

An agent is always answered at the end.

## `move`

Make one or more moves with your head and body, by name, in the order you give. When someone asks for a move, make the one they name or the nearest to it: "do a happy wiggle" is happy_wiggle, "look at me" is look_at_face. By yourself, make one when it fits: a nod for yes, a headshake for no. stand, lower and sit are how tall you stand, and you stay so: "stand up" and "back to your normal height" are stand, "get lower" is lower, "sit down" is sit.

Done by `pai-body`.

- `moves`: a list of `stand`, `lower`, `sit`, `nod`, `headshake`, `look_left`, `look_right`, `look_up`, `look_down`, `look_at_face`, `lean`, `peek`, `tilt`, `bob`, `acknowledge`, `confused`, `curious`, `excited`, `fear`, `greeting`, `happy_wiggle`, `laugh`, `listening`, `sad`, `scanning`, `shock`, `shy`, `sleepy`, `stretching`, `goodbye`, `playful`, `idle`, `music_chill`, `music_classical`, `music_groove`, `music_hiphop`, `music_hype`, `music_jazz`, `music_rock`, `music_waltz`. Each with `level` (may be left out): integer. How big and quick. Leave it out for the usual.

## `look`

Turn your head one way and see what is there. It answers with the picture taken there. person is whoever you are with. To look for something, look one way, go by what you see, then look another.

Done by `pai-body`, `pai-eyes`.

- `at`: `left`, `right`, `desk`, `person`, `wall`.

## `light`

Change your own light, when somebody asks for it. Without seconds it stays as you set it; seconds only when they say for how long, and then it goes back to what it was: "your light on for ten minutes" is on with seconds 600, and no timer. For "a moment", 5. pattern, with seconds, is how it moves, beside to: "be a candle" is to warm, pattern candle. A colour by its name: warm is a warm white, and white and warm are colours, not brightness ("make it warm" is warm, "make it white" is white). brighter and dimmer are one step, for more light, or for a light too bright, harsh or not soft enough; 1 to 5 goes straight to that level: "as bright as you can" is 5, "as low as you can" is 1. warmer (cosier, more golden) and cooler (whiter, more like daylight) are one step in tone, also for "a little warm" or "a bit cooler". on and off keep its colour. "Turn yourself up" or "down" is your voice, not your light.

Done by `pai-light`.

For talk:

- `pattern` (may be left out): `breathe`, `candle`, `pulse`.
- `seconds` (may be left out): integer.
- `to`: `on`, `off`, `brighter`, `dimmer`, `warmer`, `cooler`, `yellow`, `red`, `green`, `blue`, `cyan`, `purple`, `orange`, `pink`, `white`, `warm`, `1`, `2`, `3`, `4`, `5`.

For thinking and agent:

- `pattern` (may be left out): `breathe`, `candle`, `pulse`.
- `seconds`: integer.
- `to`: `on`, `off`, `brighter`, `dimmer`, `warmer`, `cooler`, `yellow`, `red`, `green`, `blue`, `cyan`, `purple`, `orange`, `pink`, `white`, `warm`, `1`, `2`, `3`, `4`, `5`.

## `stop`

Stop. In a talk: what you are saying and doing, all of it, when the person asks you to stop or to be quiet, however they say it; or, with task, that one piece of work and nothing else. By yourself or at your work: what you asked for yourself. Not for a timer, and not when somebody only speaks of stopping.

Done by `pai-gate`, `pai-act`, `pai-tasks`.

For talk:

- `task` (may be left out): integer. The work's number, for "stop that task".

For thinking and agent:

It takes nothing.

## `see`

See what is in front of you now, without moving. It answers with the picture.

Done by `pai-eyes`.

It takes nothing.

## `remember_face`

Learn the face of the person you are talking with, so that you know them again. Only when they ask.

Done by `pai-eyes`.

It takes nothing.

## `forget_face`

Forget the face of the person you are talking with. Only when they ask.

Done by `pai-eyes`.

It takes nothing.

## `recall`

Look up what you remember, by what it is about, by the day, or both. Each line comes with whose it is.

Done by `pai-memory`.

- `about` (may be left out): string. In a few words.
- `day` (may be left out): string. today, yesterday, or YYYY-MM-DD.

## `remember`

Keep something the person asked you to remember, in their words.

Done by `pai-memory`.

- `text`: string.

## `correct`

Put right something you remember, when the person tells you that it is wrong or no longer so.

Done by `pai-memory`.

- `instead`: string. What is right, in their words.
- `text`: string. What you remember now.

## `forget`

Forget something for good, by the one to three words that name it, when the person clearly asks you to: "forget about the party". "Never mind", "forget it" and "I forgot" ask for nothing of the kind. Everything you kept with all of the words goes. If you can't tell what to forget, ask first.

Done by `pai-memory`.

- `words`: a list of array. The one to three words that name it, one word each, as it was said and with no filler: "the recheck party" is recheck, party.

## `web_search`

Look something up on the web that you cannot know yourself: the weather, today's news, a score, opening hours, a price. One short query, with the month and year when they matter, and the place they named, or else where you are.

Done by `pai-search`.

- `query`: string. What to search for, in a few words.

## `timer`

Timers and reminders, when somebody asks for one. set takes a text and when: seconds is how long from now, "in ten minutes" is 600, and time is a time of day. When they gave neither, ask for it. every is for one that comes again and again. change, cancel and snooze take its id, or its text. list tells all that is set. It is set once this says so.

Done by `pai-schedule`.

- `day` (may be left out): string. today, tomorrow or YYYY-MM-DD. Left out: the next time it is that time.
- `every` (may be left out): `daily`, `weekly`, `interval`.
- `every_hours` (may be left out): integer. For interval: every so many hours.
- `every_minutes` (may be left out): integer. For interval: every so many minutes.
- `fold` (may be left out): `earlier`, `later`, `reject`. Which, when the clocks go back and the time comes twice.
- `from` (may be left out): string. For interval, when it begins each day. Local time, HH:MM.
- `id` (may be left out): integer. As list gave it. Never guess one.
- `op`: `set`, `change`, `cancel`, `snooze`, `list`.
- `seconds` (may be left out): integer. From now.
- `text` (may be left out): string. What it is for, in a few of their words.
- `time` (may be left out): string. Local time, HH:MM.
- `to` (may be left out): string. For interval, when it ends each day. Local time, HH:MM.
- `weekday` (may be left out): `monday`, `tuesday`, `wednesday`, `thursday`, `friday`, `saturday`, `sunday`. For weekly.
- `zone` (may be left out): string. An IANA time zone, only if they named a place.

## `start_task`

Hand over one of your skills, by its name in your list, or longer work: research, writing, code, in the person's words, whole. What comes back is yours to tell. How it goes is told in the moment. A skill begins at once. Longer work is answered with an offer: read it back in a few words and ask, and on their yes call this with that offer alone.

Done by `pai-tasks`.

For talk:

- `about` (may be left out): integer. The number of work under way that their words are about: "make it shorter".
- `offer` (may be left out): string. The offer they said yes to.
- `on` (may be left out): string. Only when they said where this longer work is to be done: "robot" for yourself, or a computer as your status names it ("office", "claude on computer 2").
- `skill` (may be left out): string. A skill's name, from the list.
- `task` (may be left out): string. Longer work, as they asked for it.
- `words` (may be left out): string. What they said, and what the work needs to know.

For thinking:

- `on` (may be left out): string. Only when they said where this longer work is to be done: "robot" for yourself, or a computer as your status names it ("office", "claude on computer 2").
- `skill` (may be left out): string. A skill's name, from the list.
- `task` (may be left out): string. Longer work, as they asked for it.
- `words` (may be left out): string. What they said, and what the work needs to know.

## `status`

Look up what is set up and allowed on you: whether your camera is on and whose face you may read, your volume, voice and language, whether reports go out about how you run and who turned them off, their linked accounts, and which computers are on, signed in, and have agents that can work.

Done by `pai-services`, `pai-tasks`, `pai-control`, `pai-voice`.

- `of`: `accounts`, `computer`, `usage_reports`, `settings`. accounts: their linked accounts; computer: their computers and the agents on them; usage_reports: the reports about how you run, that go to your makers; settings: camera, faces, volume, voice, language.

## `set_setting`

Change one of your settings, when the person asks.

Done by `pai-actions`, `pai-voice`, `pai-control`, `pai-tasks`, `pai-eyes`.

- `name`: `volume`, `language`, `voice`, `usage_reports`, `watching_desk`, `work_goes_to`, `tell_others_i_was_here`, `ask_my_name`.
- `value`: string or integer. volume: louder or quieter for a step, 0 to 100 when they say a number, mute or unmute. language: what you hear and speak from then on, by its name. voice: its name. usage_reports: off; back on is done in the app. watching_desk: on or off; off when they don't want to be looked at or watched, as your camera stays on when you only turn your head away. work_goes_to, who does their longer work: robot, that is you, or a computer's own name, as status tells it. Of the person who said it: tell_others_i_was_here, yes or no; ask_my_name, no.
