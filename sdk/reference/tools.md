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

Change your own light. A colour by its name: warm is a warm white, and white and warm are colours, not brightness. brighter and dimmer are one step, warmer and cooler too, and 1 to 5 is how bright. With seconds it goes back by itself; without, it stays, which is only for when somebody asks for it.

Done by `pai-light`.

For talk:

- `pattern` (may be left out): `breathe`, `candle`, `pulse`.
- `seconds` (may be left out): number.
- `to`: `on`, `off`, `brighter`, `dimmer`, `warmer`, `cooler`, `yellow`, `red`, `green`, `blue`, `cyan`, `purple`, `orange`, `pink`, `white`, `warm`, `1`, `2`, `3`, `4`, `5`.

For thinking and agent:

- `pattern` (may be left out): `breathe`, `candle`, `pulse`.
- `seconds`: number.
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

Forget something for good, only when the person clearly asks you to: "forget about the party". Never for "never mind", "forget it" or "I forgot". Everything you kept with all of the words goes. If you can't tell what to forget, ask first.

Done by `pai-memory`.

- `words`: a list of array. The one to three words that name it, one word each, as it was said and with no filler: "the recheck party" is recheck, party.

## `web_search`

Look something up on the web that you cannot know yourself: the weather, today's news, a score, opening hours, a price. One short query, with the place and the month and year when they matter. Never a place you guessed.

Done by `pai-search`.

- `query`: string. What to search for, in a few words.

## `timer`

Timers and reminders, only when asked. set: with text, and either seconds from now ("in ten minutes" is 600) or a local time; add every for one that repeats. change, cancel and snooze: with its id, or its text. list: all that is set. Never work out a clock time from "in ten minutes", and never choose a length or a time they didn't give: ask. Say that it is set only once this says so.

Done by `pai-schedule`.

- `day` (may be left out): string. today, tomorrow or YYYY-MM-DD. Left out: the next time it is that time.
- `every` (may be left out): `daily`, `weekly`, `interval`.
- `fold` (may be left out): `earlier`, `later`, `reject`. Which, when the clocks go back and the time comes twice.
- `from` (may be left out): string. For interval, when it begins each day. Local time, HH:MM.
- `hours` (may be left out): integer. For interval: hours or minutes.
- `id` (may be left out): integer. As list gave it. Never guess one.
- `minutes` (may be left out): integer.
- `op`: `set`, `change`, `cancel`, `snooze`, `list`.
- `seconds` (may be left out): integer. From now.
- `text` (may be left out): string. What it is for, in a few of their words.
- `time` (may be left out): string. Local time, HH:MM.
- `to` (may be left out): string. For interval, when it ends each day. Local time, HH:MM.
- `weekday` (may be left out): `monday`, `tuesday`, `wednesday`, `thursday`, `friday`, `saturday`, `sunday`. For weekly.
- `zone` (may be left out): string. An IANA time zone, only if they named a place.

## `start_task`

Hand something over to be done: one of your skills, by its name, or longer work (research, writing, code) in the person's words, whole. Never do such work yourself. A skill begins at once. For longer work it answers with an offer: read the work back in a few words and ask, and once they have said yes, call this with that offer alone.

Done by `pai-tasks`.

For talk:

- `offer` (may be left out): string. The offer they said yes to.
- `skill` (may be left out): string. A skill's name, from the list.
- `task` (may be left out): string. Longer work, as they asked for it.
- `words` (may be left out): string. What they said, and what the work needs to know.

For thinking:

- `skill` (may be left out): string. A skill's name, from the list.
- `task` (may be left out): string. Longer work, as they asked for it.
- `words` (may be left out): string. What they said, and what the work needs to know.

## `status`

Read what is set up: accounts (which are linked), computer (whether theirs is connected), reports, or settings (your voice, language, volume, and what you watch for).

Done by `pai-services`, `pai-tasks`, `pai-control`, `pai-voice`.

- `of`: `accounts`, `computer`, `reports`, `settings`.

## `set_setting`

Change one of your settings, only when the person asks. volume: 0 to 100, louder, quieter, mute or unmute. language and voice: by name. reports: off. watching_desk: on or off. work_goes_to: robot, or a computer as status names it. Of the person who said it: tell_others_i_was_here, yes or no; ask_my_name, no.

Done by `pai-actions`, `pai-voice`, `pai-control`, `pai-tasks`, `pai-eyes`.

- `name`: `volume`, `language`, `voice`, `reports`, `watching_desk`, `work_goes_to`, `tell_others_i_was_here`, `ask_my_name`.
- `value`: string or integer.
