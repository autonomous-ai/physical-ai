# The robot's tools

One list, for the robot's talk, for its thinking and for an agent at work for it. It is written once, in `os/crates/msgs/src/robot_tools.rs`, and this page and `catalog.json`'s `tools` are made from it by `gen.py`. A robot's skills and a running app's own tools come after it and aren't here.

| Tool | Who may call it | The talk is answered |
|---|---|---|
| [`move`](#move) | talk, thinking, agent | as it begins |
| [`look`](#look) | talk, thinking, agent | with what came of it |
| [`light`](#light) | talk, thinking, agent | as it begins |
| [`stop`](#stop) | talk, thinking, agent | with what came of it |
| [`go_to_sleep`](#go_to_sleep) | talk | as it begins |
| [`see`](#see) | talk, thinking, agent | with what came of it |
| [`remember_face`](#remember_face) | talk | with what came of it |
| [`forget_face`](#forget_face) | talk | with what came of it |
| [`keep_photo_face`](#keep_photo_face) | talk | with what came of it |
| [`recall`](#recall) | talk, thinking | with what came of it |
| [`remember`](#remember) | talk | with what came of it |
| [`correct`](#correct) | talk | with what came of it |
| [`forget`](#forget) | talk | with what came of it |
| [`web_search`](#web_search) | talk, thinking, agent | with what came of it |
| [`timer`](#timer) | talk, thinking, agent | with what came of it |
| [`start_task`](#start_task) | talk, thinking | as it begins |
| [`status`](#status) | talk, thinking, agent | with what came of it |
| [`account`](#account) | agent | with what came of it |
| [`account_change`](#account_change) | agent | with what came of it |
| [`ask_person`](#ask_person) | agent | with what came of it |
| [`set_setting`](#set_setting) | talk | with what came of it |

An agent is always answered at the end.

## `move`

Done by `pai-body`.

For talk and thinking:

Make one or more of your own moves, in order. stand, lower and sit set your height.

- `moves`: a list of object.

For agent:

Make one or more of your own moves, in order, each with its light. stand, lower and sit set your height; stand is the height a person asked you to have, when one did. The others are the moves status tells with of: moves.

- `moves`: a list of object.

## `look`

Done by `pai-body`, `pai-eyes`.

For talk:

Turn your head to one of these places, when someone asks you to look there. "Look at me" is person. It only turns your head and brings no picture: to know what is there, see.

- `at`: `left`, `right`, `up`, `down`, `desk`, `person`, `wall`.

For thinking and agent:

Turn your head there and see.

- `at`: `left`, `right`, `up`, `down`, `desk`, `person`, `wall`.

## `light`

Done by `pai-light`.

For talk:

Change your own light, when somebody asks for it. Without seconds it holds until you put your light out yourself, as you do when nobody is there; what they want of it for then, however they say it, is from_now_on. seconds only when they say for how long, and then it goes back to what it was: "your light on for ten minutes" is on with seconds 600, and no timer. For "a moment", 5. pattern is how it moves, beside to: "be a candle" is to warm, pattern candle; without seconds it stays for as long as they are here. A colour by its name: warm is a warm white, and white and warm are colours, not brightness ("make it warm" is warm, "make it white" is white). brighter and dimmer are one step, for more light, or for a light too bright, harsh or not soft enough; 1 to 5 goes straight to that level: "as bright as you can" is 5, "as low as you can" is 1. warmer (cosier, more golden) and cooler (whiter, more like daylight) are one step in tone, also for "a little warm" or "a bit cooler". on and off keep its colour. "Turn yourself up" or "down" is your voice, not your light.

- `pattern` (may be left out): `breathe`, `candle`, `pulse`.
- `seconds` (may be left out): integer.
- `to`: `on`, `off`, `brighter`, `dimmer`, `warmer`, `cooler`, `yellow`, `red`, `green`, `blue`, `cyan`, `purple`, `orange`, `pink`, `white`, `warm`, `1`, `2`, `3`, `4`, `5`.

For thinking:

Your own light, for so many seconds; then it is as it was. pattern is how it moves.

- `pattern` (may be left out): `breathe`, `candle`, `pulse`.
- `seconds`: integer.
- `to`: `on`, `off`, `brighter`, `dimmer`, `warmer`, `cooler`, `yellow`, `red`, `green`, `blue`, `cyan`, `purple`, `orange`, `pink`, `white`, `warm`, `1`, `2`, `3`, `4`, `5`.
- `until` (may be left out): `someone`. For while nobody is there: as it was again the moment somebody comes.

For agent:

Your own light, for so many seconds; then it is as it was. pattern is how it moves.

- `pattern` (may be left out): `breathe`, `candle`, `pulse`.
- `seconds`: integer.
- `to`: `on`, `off`, `brighter`, `dimmer`, `warmer`, `cooler`, `yellow`, `red`, `green`, `blue`, `cyan`, `purple`, `orange`, `pink`, `white`, `warm`, `1`, `2`, `3`, `4`, `5`.

## `stop`

Done by `pai-gate`, `pai-act`, `pai-tasks`.

For talk:

End what you say and do, or a piece of work.

- `task` (may be left out): integer. The work's number, for "stop that task".

For thinking and agent:

End what you asked for yourself.

It takes nothing.

## `go_to_sleep`

Done by `pai-gate`.

Go to sleep yourself, because somebody tells you to, in whatever words. Only this puts you to sleep: call it before you say a word about it. With words alone you stay awake, and go on hearing and seeing. How they wake you comes back with it: tell them so in your good night.

It takes nothing.

## `see`

Done by `pai-eyes`.

For talk:

Take a picture of what is in front of you now and look at it yourself, with no move: the room you are in and what stands in it, somebody and what they are doing, what they hold up or show you, a label or a page to read, what lies on the desk. The few words that go with this call are its `say`, which they hear while you look, so you write none beside it.

- `say`: string. What they hear meanwhile: two to four words of yours. More than that is still being said when you have the picture, and holds your answer up. You have seen nothing yet, so no answer and no guess.

For thinking:

What is in front of you now, with no move.

It takes nothing.

For agent:

What is in front of you now, with no move, and where your head points. A move such as look_left brings your head back: to see another place, use look.

It takes nothing.

## `remember_face`

Done by `pai-eyes`.

Know this person again. When they ask, or said yes when you asked if you may. What you keep of their face stays on the lamp. It takes a few seconds, and they should face you.

- `name` (may be left out): string. Their own name, as they said it. Leave it out if they haven't said it.
- `new_name` (may be left out): boolean. Only after you were told to ask whether they want to be called by the new name, and they said yes.
- `said` (may be left out): string. The words they said their name in, just as they said them. If they haven't said it, leave out both, and you'll be told to ask.
- `spelled` (may be left out): boolean. Only after you were told to ask them to spell it, and they did.

## `forget_face`

Done by `pai-eyes`.

Forget this person's face. Only when they ask.

It takes nothing.

## `keep_photo_face`

Done by `pai-eyes`.

Their yes or no, after you asked whether you should remember a face that someone added from a photo.

- `keep`: boolean. true if they said yes, false if they said no.

## `recall`

Done by `pai-memory`.

Look up what you remember, by subject or day.

- `about` (may be left out): string. In a few words.
- `day` (may be left out): string. today, yesterday, or YYYY-MM-DD.

## `remember`

Done by `pai-memory`.

Keep something a person wants kept: they ask you to remember it or to note it, or tell you something and that it mustn't be forgotten. It is kept once this says so.

- `text`: string.

## `correct`

Done by `pai-memory`.

Put right something you remember.

- `instead`: string. What is right, in their words.
- `text`: string. What you remember now.

## `forget`

Done by `pai-memory`.

Forget something for good. Only when clearly asked: "never mind", "forget it" and "I forgot" ask for nothing of the kind. If you can't tell what to forget, ask first.

- `words`: a list of string. The one to three words that name it, one word each, as it was said and with no filler: "the recheck party" is recheck, party.

## `web_search`

Done by `pai-search`.

What you can't know yourself: weather, news, a price.

- `query`: string. What to search for, in a few words.

## `timer`

Done by `pai-schedule`.

Timers and reminders. `seconds` is how long from now, ten minutes is 600; `time` is a time of day; `every`, `every_hours` and `every_minutes` are for one that comes again and again.

- `day` (may be left out): string. today, tomorrow or YYYY-MM-DD. Left out: the next time it is that time, or with change the date it has.
- `every` (may be left out): `daily`, `weekly`, `interval`.
- `every_hours` (may be left out): integer. For interval: every so many hours.
- `every_minutes` (may be left out): integer. For interval: every so many minutes.
- `fold` (may be left out): `earlier`, `later`, `reject`. Which, when the clocks go back and the time comes twice.
- `from` (may be left out): string. For interval, when it begins each day. Local time, HH:MM.
- `id` (may be left out): integer. As list gave it. Never guess one.
- `more_seconds` (may be left out): integer. With change, for a timer: so much longer than now, less than 0 for shorter.
- `op`: `set`, `change`, `cancel`, `snooze`, `list`.
- `seconds` (may be left out): integer. From now.
- `text` (may be left out): string. What it is for, in a few of their words.
- `time` (may be left out): string. Local time, HH:MM.
- `to` (may be left out): string. For interval, when it ends each day. Local time, HH:MM.
- `weekday` (may be left out): `monday`, `tuesday`, `wednesday`, `thursday`, `friday`, `saturday`, `sunday`. For weekly.
- `zone` (may be left out): string. An IANA time zone, only if they named a place.

## `start_task`

Done by `pai-tasks`.

For talk:

Hand over a skill, or longer work: research, writing, code.

- `about` (may be left out): integer. The number of work under way that their words are about: "make it shorter".
- `offer` (may be left out): string. The offer they said yes to, alone.
- `on` (may be left out): string. Only when they said where this longer work is to be done: "robot" for yourself, or a computer as your status names it.
- `skill` (may be left out): string. A skill's name, from the list.
- `task` (may be left out): string. Longer work, when no skill is meant for it. It is answered with an offer: read it back and ask.
- `words` (may be left out): string. What they said, and what the work needs to know.

For thinking:

Hand over a skill, or longer work: research, writing, code.

- `on` (may be left out): string. Only when they said where this longer work is to be done: "robot" for yourself, or a computer as your status names it.
- `skill` (may be left out): string. A skill's name, from the list.
- `task` (may be left out): string. Longer work, when no skill is meant for it. It is offered to the person first.
- `words` (may be left out): string. What they said, and what the work needs to know.

## `status`

Done by `pai-services`, `pai-tasks`, `pai-control`, `pai-voice`.

For talk and thinking:

Look up what is set up and allowed on you: whether your camera is on and whose face you may read, your volume, voice and language, whether reports go out about you and who turned them off, their linked accounts, and which computers are on, signed in, and have agents that can work.

- `of`: `accounts`, `computer`, `usage_reports`, `settings`. accounts: their linked accounts; computer: their computers and the agents on them; usage_reports: the reports about how you run, that go to your makers; settings: camera, faces, volume, voice, language.

For agent:

Look up the moves you can make, and what is set up and allowed on you: whether your camera is on and whose face you may read, your volume, voice and language, whether reports go out about you and who turned them off, their linked accounts, and which computers are on, signed in, and have agents that can work.

- `of`: `accounts`, `computer`, `usage_reports`, `settings`, `moves`. accounts: their linked accounts; computer: their computers and the agents on them; usage_reports: the reports about how you run, that go to your makers; settings: camera, faces, volume, voice, language; moves: the names move takes.

## `account`

Done by `pai-services`.

Read in an account the person linked to the robot, such as their calendar. The skill you work by says which service, what to read there, and with what.

- `service`: string.
- `what`: string.
- `with` (may be left out): object. What that read takes, by its names.

## `account_change`

Done by `pai-services`, `pai-tasks`.

Send, make or change something in an account the person linked to the robot, such as a mail or an event in their calendar. The skill you work by says which service, what to do there, and with what. The person is asked first: they are told all of it and it is done only on their yes, so don't ask them yourself. It waits until they have answered, and gives you their words, whether those were a yes, and what was done. When they want it otherwise, call it again with what they want.

- `service`: string.
- `what`: string.
- `with`: object. What that takes, by its names.

## `ask_person`

Done by `pai-tasks`.

Ask the person who gave you this work something only they can tell you: a choice, or their yes. Ask before you do what can't be undone, such as sending something, with all of it in the question, so that they know what they say yes to. Write it as the robot says it aloud to them. It waits until they have answered, however long that takes, and gives you their words and whether those were a yes.

- `question`: string.

## `set_setting`

Done by `pai-voice`, `pai-control`, `pai-tasks`, `pai-eyes`.

Change one of your settings. Only when asked.

- `name`: `volume`, `language`, `voice`, `speech_speed`, `usage_reports`, `watching_desk`, `quiet_at_night`, `work_goes_to`, `tell_others_i_was_here`, `ask_my_name`.
- `value`: string or integer. volume: louder or quieter for a step, 0 to 100 when they say a number, mute or unmute. language: what you hear and speak from then on, by its name. voice: its name. speech_speed: slow, normal or fast. usage_reports: off; back on is done in the app. watching_desk: on or off; off when they don't want to be looked at or watched, as your camera stays on when you only turn your head away. quiet_at_night: two times as 22:00-07:00, when your light and voice stay low and you don't speak first; or off. work_goes_to, who does their longer work: robot, that is you, or a computer's own name, as status tells it. Of the person who said it: tell_others_i_was_here, yes or no; ask_my_name, no.
