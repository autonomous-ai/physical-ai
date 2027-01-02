# The mind (`pai-mind`)

Brain v3's mind ([brain-v3.md](brain-v3.md), piece 6; [the contract](brain-v3-contract.md)): a
line said to the lamp in, one fast model, the answer out, and acts asked of the parts that own them.
[`pai-hear`](programs/pai-hear.md) supplies the spoken line. [`pai-speak`](programs/pai-speak.md) turns the reply into audio. The code is
`os/crates/mind`; [its README](../crates/mind/README.md) has the module-level detail.

This page says what is on `first/brain-v3`. Drafts that change it are named where they apply.

## What it reads

| What | From | When | Into the prompt? |
|---|---|---|---|
| The person's line (`hearing/line`, by `world/state`'s `happened`) | `pai-hear`, through `pai-world` | each line `pai-mind` settles as said to the lamp, and a `talk` with `answers` whose line it hasn't heard yet | yes: the user message |
| A line said before it and not answered, as this one began over it (0.117) | the lines it still waits to answer (`Mind::waiting`) | when there is one | yes, in the talk itself, a line each before the newest (in the system message half of what they asked was never done, 10 of 20; so, 19): its words, how long ago, a move already made for it (they saw it, and without this it was made once more; one its actor let go before it began, `dropped` on `act/progress`, is none), and whether the same person said it, by the face and never by the place in the room (0.140): two faces the world has under two people in view are two people. Where the eyes can't tell, the ears' number for each voice does (`sound.voice`, 0.215), and where that is missing too, as with a word or two, the newest line is "someone" too (`whose.rs`): a scrap of somebody else's is then no change of what was asked, and what the same one takes back is still taken back. While the lines may be of more than one person, with one of them known, each call that keeps, forgets or looks up something for a person says in whose line it was asked (`asked_in`, word for word; where two of them said the same words, with who said it behind them), and the program puts that one's id in; one that doesn't say so isn't done. The one answer is to both, and `mind/decision`'s `also` names it |
| What the lamp was at as the line was said, and whether it sounded like a stop (0.122) | `pai-mind`'s settled `call/verdict` | when it was speaking or moving | yes, in plain words: "You were speaking when they said this. The sound itself was like somebody saying stop, so you went still. Your own voice lay over theirs, so their words may be written wrong.". Where that sound cut its words, the sound is told beside them and not here again, for told twice a question was taken for a stop: "your last answer … was cut off by a sound like somebody saying stop". Over a move or a show, which only waits and goes on, it is told so, and that it may ask: "… so you went still for a moment, no more: that stops nothing by itself. If it was a stop, call stop now. If you cannot tell, ask them whether you should stop. …". Of one that was a stop, which the talk hears for its "stop that", it is told that and no more: "It was a stop, and what you were doing has ended by it.", or to a still lamp "It was a stop: nothing of your own was left to end." |
| How to answer words that may mean the person might harm themselves, as the safety read has it (#7689), and the region's own line with a place to turn | the mind's own (`pai-care`); `voice/care`, which no program writes any more, would come first | each line, as the check of the words can miss some | yes, whole; beside a line, also whether the voice says it by itself after this answer or just did (`care.rs`). With no voice, the answer itself ends with the line, and the model is told that too. The stream's `talk` is told it too when it answers a line. That has no turn of the voice's, so its line doesn't follow, and the model gives it there. With `hearing/line`'s `care`, the line and its answer are not journalled |
| When the person here now last said such words | the mind itself, from the lines it answered (`care.rs`, `Hard`), for each who said some, by their very face or their name (`Sayer`); nothing of a line whose face it didn't see, and nothing over a restart | each line of theirs after such a one, and the lamp's own words with them alone in view. Nobody else is told, not even that somebody did. Not after a forget, nor once somebody asked for one, whatever memory found | yes, in plain words: "12 min ago, the person here now last said words that may mean they might harm themselves ...". The day's page and memory have none of it, so past the last 10 minutes nothing else told the talk. The day's record leaves this sentence out (`Telling::leave_out`) |
| Where the person called the lamp within a line | the `name` verdict or the judge’s `for_me`, with one greeting in the current reading | a spoken line with one clear call after other words | yes. The talker sees the whole line and learns where the name came. Earlier words may be the request itself or may belong to someone else. A mention on its own changes nothing. If a later reading removes the earlier words, the talker starts again without that note. |
| Whether the lamp saw who said the line | `hearing/line`'s `face`, known by the world view's `happened` entry of that line (`heard.person`, as they said it), else by `people[]` (`ids`, `known`, `person`) | each line said aloud: never a program's note, a typed line, or one the voice's telling of is gone | yes, in plain words, by the face alone: "You saw who said this line: somebody whose face you know.", "..., and you don't know whose face it is.", "You saw who said this line." for a face out of view that nobody put to a person, or "You didn't see who this line is from, so you don't know who is speaking." With a face it doesn't know, also that nobody has told it yet whose it is, and whom its days and memory are about, so that it doesn't take a stranger for them. Somebody in view, or seen before, says nothing of whose words they were. No name and no id |
| The world view (`world/state`, kept) | `pai-world` | each line and each moment; a stale one reads as absent | yes, as JSON, at most 3,000 bytes (counts and states only: no words, no names), without `signals`, `self.motors`, `focus.line` and a person's `ids`, which are for other programs, and without what the words after it say (`told_world`): `happened`, `news` and `self.last` are the row of what happened lately. Then, also when the JSON is cut, what is so now and for how long, by the function that tells the thinking too (`now::Now::words`; docs/thought.md, "How long things have been so"): who is here, how long somebody has sat at the desk (never whose sitting it is), whether it is dark before the lamp's eyes and since when (`seen.light`, 0.301), the person's line, the body, whether something pushes against it, and that nothing does, how its last move went and when (`happened`), the light and what it is doing. With nobody at the desk by the eyes (`signals.desk` is `away`, also while a voice alone says someone is here), how long ago the last face, words and touch were. And whether a hand is on its head, also when none is or it can't tell (`now::head`, contract 0.360), and where it was touched last, how and how long ago (`now::touched`, contract 0.371). The thinking isn't told these two yet |
| The work handed over since the lamp's start (0.184) | `world/state`'s `self.tasks` | each line, never a moment | yes, in words (`work.rs`): each with its number, how it stands and how long ago it was asked for, and that this was read as they asked. What it is for, what it asks and what came of it are told only when whoever asked for it says the line, or in a private room (`PAI_PRIVATE_ROOM`); to everybody else, and when the lamp can't tell who speaks or whose it is, only that somebody asked for it. With none, that too is said; nothing while nobody knows |
| Where the lamp is, as far as the time zone a person set says it (0.190) | `world/state`'s `zone` | each line and each moment; nothing before a person has set one | yes, in words (`whereabouts`) and not in the JSON: the country, by the system's own tables (`pai_local_time::country_of`), and that it doesn't say which town. The zone's name is told nowhere: it is one town's for all that share its clock, and read as the town the lamp is in. Nothing for a zone of no country (`Etc/UTC`). The look-up's own description says that the search doesn't know where the lamp is, so a query names the country where a price or the like hangs on it |
| The area a person set in the app for where the lamp stands (0.302) | the world's part `me`, else `setup/place` | each line, and each turn that tells what was looked up | nothing before a look: `web_search` has `here`, and says so once it finds none set. Its name goes into a search about here, and is told with what that search found |
| How a person wrote in the app that they would like the lamp to be ([0.375](contract/0.375.md)) | the world's part `me`, else `setup/character` | each line and each moment | yes, quoted in one sentence right after who it is, the one the thinking's opening has too |
| What a new lamp has not met yet (0.212) | `world/state`'s `self.meeting` | each line and each moment, until all of it has happened | yes, in words (`now.rs`), only what is still open: whether anybody has talked with it yet, that it has not yet seen anybody well, learned a face, had its head touched or been called by its name, and that it is being updated |
| The lamp's local time and date | the system's zone (`pai_local_time`) and the wall clock the mind runs on: the host's, or the scene's on the virtual lamp's scene clock (`--clock-file`); the kernel says if the host's clock is set | each line and each moment, as it is asked | yes: the time exactly, the date and how it is said, as today's voice tells its second route (`time.rs`), by its numbers in every minute, "three ten" and never "ten past three", whose round words were said again minutes later; a clock not set is told so, never a time. So "what time is it?" is answered with no round for a tool. The time in another place is the function `the_time`, with its IANA zone: read from the zones the lamp has, with how far it is from here (`from_here`), no act and no search. A day of the calendar is the function `the_calendar`, with its date: which weekday it is, how far from today, how long its month is and how many of each weekday lie between, so that nothing is counted in the head or sent to the web. A line's call is told that the time above is the one here and that another place's is asked of it. One that offers `list_reminders` is also told to call it first for the person's own timers and reminders; a moment's call has no tools, so it isn't |
| What the lamp remembers (contract [0.239](contract/0.239.md)) | the world's parts `today` and `known/<id>` (contract [0.609](contract/0.609.md)), read on a thread of their own (`parts_had.rs`) | each line, moment and talk, from what is held: nobody waits. Memory itself is asked (`memory/page`, `told`, private), at most 350 ms, only while the world can't say: at the first, for a person not asked for before or whom the world names no part of (it may not have read them yet, and of one who may have set the lamp up memory tells only whoever asks), and with `pai-world` away. **Of whoever speaks memory is asked first for one build more** (1 January): no lamp had somebody it knows before it while the two were held against each other. The journal says of each time whether the world has the same (`who speaks, by the world`), and when the source is another one. The person's page only for whoever's face said the line; for the lamp's own words, only for one who is alone in view and known Right behind a change of the list of wishes memory is asked itself, as the world has it a moment later. | yes, right after who the lamp is and before anything that moves from line to line, what changes least first, so the model keeps what it read (`remembered.rs`): the last seven days, the one who speaks with what they asked of the lamp, and today with what the room asked |
| Which of its own parts isn't well (0.321) | `world/state`'s `self.unwell` | each line and each moment | yes, in words (`now.rs`), as the thinking is: those that don't work, then those that do with something off, each with the part's own sentence and since when, and that no move plays while the body is gone; nothing while all are well |
| How far signing a person's computer in is (0.235) | `world/state`'s `self.sign_in` | each line, never a moment | yes, in words (`sign_in.rs`), with what to do next; nothing when there is none. The code and the account are given by the tool alone, as they are to be said |
| What memory recalls for the line's words, or a moment's | `memory/recall` (private) | each line, by its words and by meaning, the room's and those of whoever speaks (0.239), and each moment, by what it is to say; common words ("what", "my") find nothing on their own, a word finds its other forms, and what was told comes before what was asked (`recall_ask`); at most 400 ms, then answered with what the words had found by then, mostly after some 10 ms, and without what only the meaning finds (`Senses::find`) | yes, at most 200 entries, 32 KiB, each day told once with its entries under it; the three memory ranks best for the words (its `rank`) say "closest", and the model is told to read those first and answer from those that answer the line, that one that doesn't is no answer (`bus_door::CLOSEST`), as told by time alone, the told line among the 52 a line's recall gave wasn't answered from (Nova, 29 Dec: store id 13, journal 1798551508.89); and that who asks which people hears every person memory holds for it there, by name, as a list of names is short (`remembered::EVERY_NAME`: from a line's own recall "who came by today?" named two of the four visitors among its 83 lines, Jade, 30 Dec, journal 1798623926.22); a kept one, and a said one, with memory's number for a correction (a told line is most often only said: without its number a correction was kept beside it and the told line stayed, M4, 29-30 Dec), said to be from everyone who has talked with the lamp, each saying whose it is when memory's `speaker` does (`this`: the person here now, `other`: somebody else; `unknown` or none says nothing), since a name in one that isn't this person's may be somebody else's; each exchange with the day it was said, the day before it and the day after it (none for a line said today), in the lamp's zone (`time::said_day`), so "yesterday" or "tomorrow" in it reads from that day, and without the lamp's own side: with it in every question, 29 of 36 everyday answers were an old one word for word, and 4 of 30 look-ups were promised and not made (26 Dec). It comes, as "you answered then", when the lamp thinks back; the line says that `recall` has it, unless what was found stands there. What it looked up for a line comes with that line each time (`found`, 0.239) |
| What memory recalled ahead of the turn (`memory/ahead`) | `pai-memory` (#11841) | asked by the line's own id, `memory/recall {ahead: LINE}`, never the newest line's | **not yet**: left out of the call (`AHEAD_IN_THE_CALL`) until memory confirms at hand-over that the line is its person's; the words recall goes in as before |
| That a line is for the lamp (`call/verdict`, kept) | `pai-mind` | each settled verdict, which starts the answer | no |
| A note the lamp or one of its programs wrote for it to word (`mind/hear`, private) | `pai-cloud` | each note: a line of the app's set-up page to be worded | yes: the user message, said to be no person's |
| That the person wants it to stop (`call/verdict`'s sure `stop` and `pause`; a stop on `act/request`, kept) | `pai-mind`; `pai-gate` | as it comes | no: an answer said through `pai-act` to a line asked before it (`said_us`, 0.122) ends, or is never begun (`aloud.rs`) |
| What it may say (`gate/may_say`, kept, [0.367](contract/0.367.md)): all, only what a person set to sound at its time, or nothing | `pai-gate` | as something is due | no: a timer, a reminder or an alarm is asked for on a lamp they put to sleep too, ended work and what was looked up wait until it is awake, and nothing is asked while it is muted or its slide shut (`owed.rs`, `looked.rs`). `go_to_sleep`'s result says that what they set still rings |
| That a person asked for quiet (`gate/may_say`'s `ends_before_us`, kept): a mute, the slide, sleep. Not a fault, nor a gate that begins again | `pai-gate` | as it comes | no: it ends every such answer to a line that began before it, and the question whom a line was said to, with the talk begun beside it. Nothing more of them is said, done or kept (`aloud.rs`) |
| How stuffy it is, and for how long | `world/state` `air` (`since_us`, 0.326; `stuffy_since_us`, 0.490), `pai-air`'s | each line | yes: "Stuffiness from CO₂: stuffy for 40 min.", "very stuffy for 2 min, and stuffy for 42 min." Nobody heard it begin: "It was stuffy already when you began to read the air, so for how long in all isn't known." No reading: `air_unavailable` with why, and none of this |
| Which settings are on (`watching_desk`, `usage_reports`) | `consent/state`, `pai-setup settings`'; `reports/state`, `pai-cloud`'s | each line of a person's | yes: "Your settings now: watching_desk is on, usage_reports is off. Only set_setting changes one.", and while it doesn't watch, what that means and that only `watching_desk` on begins it again (contract 0.167); while it does, that a model out on the internet tells it what is in the picture, that it keeps the words, and the picture only of a moment that meant a lot to it, until they tell it to forget everything; what that model keeps it doesn't know (`LOOKS`). One its program doesn't say isn't told, and a program's note is told none |
| All it does by itself, whoever starts it, each in the words a person would use (`by_itself`, [0.513](contract/0.513.md)), and which of its skills are off or paused, why and until when, or wait for a yes to the camera | the world's part `can`, else `skills/brief` of `pai-skills` | each line of a person's | yes: "What you do by yourself when its moment comes: nobody has to have asked you for it". Beside each name is how it stands, also when it is on: `sip-of-water (on): …`. The answer of `list_reminders` says that none of it is on that list, which knows only what somebody set. Nothing where the list wasn't read |
| What `pai-learn` has learned | Private `memory/page` with `{page: "learned", who: ID}` ([0.176](contract/0.176.md)) | Held for each known speaker until `memory/pages` says that a list changed or something was forgotten; read alongside recall when it isn't held. For the lamp's own remark, only for one known person alone in view. | Their latest corrections follow recall and supersede older memories. Unknown speakers get no list. The old profile and the mixed room list stay out. |
| What the stream is aware of (`world/state`'s `signals.mind`, contract 0.162) | `pai-thought`, by `mind/state` and `pai-world` | each line and each `talk`, from the same world view; what is from before a forget is not told, and none is dropped for its age | yes: its `awareness` answer with how long ago that step was ("4 s ago: ..."), then its `seeing` by when its picture was taken (`saw`: "What you saw 5 s ago, and all you saw (the rest you haven't seen yet): ...", for a step shown no picture the last sight and its own age (`last_saw`, contract 0.123), or "What you have noticed with your eyes by yourself in the last minute: nothing." with none, or for a line with no such step), at most 650 characters together, as the lamp's own stream of thought. The camera's pictures go to the stream alone, so `seeing` is how the talker answers "what's on my desk?" at once |
| What its own quick looks have found (`found` in `world/state`'s `happened`, contract 0.584) | `pai-thought`, by `look/found` and `pai-world` | each line and each `talk`, from the same world view; what is from before a forget is not told | yes, below what the stream is aware of and never cut with it: all the finds the list has, twelve at most, but what somebody did there in a private room alone, by when each picture was taken ("- 2 min ago, where you had looked 10 min before: "gone, the red cup""), with what speaks against it ("Nobody had been there in between, by your eyes and ears, so you may be wrong"). So "did somebody take my cup?" is answered before a thought has been told of it, and later still, as what it saw says what is there and nothing of what went (`found.rs`) |
| What happened lately (`world/state`'s `happened`) | `pai-world` | each line and each moment | yes, in one list with what was said (`lately::note`), oldest first, each with how long ago; a mute and a shut slide with what they were, that it heard and saw nothing; what came at one moment is one entry. The room's changes are in the words `news` has for them (`WorldEventKind::in_words`), and the end of a mute, how long it was. Who came and went is told as stays, one line each (`stays.rs`, contract 0.478): from when to when, and whose it was, by the entry's own `face.n` and `person`. That is the one speaking now, a person by the name memory has (only to somebody the lamp knows; else "somebody you know"), "somebody you didn't recognise", or, with nobody known, that it can't tell whether it was the one speaking. A stay which the slide or a mute cut is told until then only; between two stays of theirs, that nobody was here that it saw. Words of somebody nobody can place are told with that their face has gone out of view since, when it has. Words of a care turn, and the lamp's answers to them, are one entry before somebody known to be another: that the two talked (`care::TALKED_WITH`). The last thing told before that one's line is then that not all is well, that only the one it is about may say so, and what to answer: to ask them (`care::ASK_THEM`). Where nobody can tell who speaks now they stay, with that beside them. The lamp's own acts are told to an answer by themselves, last in its text (`Mind::deeds`): how long ago, whose words asked for it, the thing, what it was and what it is since (`thing`, `was` and `now` in what its part answered; else its call), and how it ended, read anew before a look back. Somebody else's, one for words of need, one between the two of them and one nobody asked for are told by their kind: how it went, why it was cut or failed, and that a person had asked for it when a line in the list did. A line it heard that wasn't said to it, by the mind's last word on it (`called`, or `judged` when that came later), is told as "said, not to you" (while nobody has said, nothing is told of whom it was for), so it can answer "what did they just say?" to whoever asks. Those, and words older than the ten minutes of the row below, are told to anybody only in a private room (`PAI_PRIVATE_ROOM`, on in the product); elsewhere only to the one who said them, and the lamp's own old words not at all. Left out: words of a care turn, the lamp's own that may not be kept (`withheld`), the lines being answered, what the row of its own lines has already, and all from before a forget. How long the list is, is `pai-world`'s to say. The lamp's own line that ends by asking is told as "you asked"; when it was the last thing said, and a person speaks now, the list says right behind it that a yes to what it offered is done now, and that this time it doesn't keep the talk going by asking (`lately::ASKED`), whatever it was, a question or not, its last words go to the model as a message of its own too, with their line before it when it is known to be of the same one, and with the functions it called and what came of them (`as_talk`): neither for a program's note, nor with hard words about, nor when somebody else had been asked, nor while something waits for their yes |
| What the lamp itself said (`voice/line`, by `world/state`'s `happened`) | `pai-speak`, through `pai-world` | each line, each moment and each `talk`: the last 10 minutes' lines, the newest 12, each with how long ago and whether it was cut. Of a talk cut short, once the voice has told how much was heard (`heard` on `act/progress`): the words that were heard, and apart from them the ones they did not hear, until the lamp has said those after all. A forget in memory (`memory/forgot`) lets them all go | yes: at most 300 characters of each, as the stream is told them, so it goes on from what it said and asked. An answer just given is told from the mind's own words until the voice has told its line (a forget lets it go when the line it answers was said before it, as "The picnic is gone" names it), with that nobody said how much was heard when nobody did. A call whose actor answered in words that it wasn't done ("Ask for it, then call this again with it.") stands among them, with that answer, until the same function is called again. The lines said to the lamp in those 10 minutes are told among them, in order (the newest 16 it answered, kept in the program, let go by the same forget), but for the line being answered; one is told as "another person, not the one speaking to you now, said" when both faces are under two people in view, as "they said" when it was the one speaking now, and as "someone said" where nobody can tell, with what "someone" is beside the list. The voice tells a line only once it is over, so a moment or a `talk` worded while an answer is still being said is told that answer too, from `world/state`'s `signals.talk` (contract 0.162), as what it is still saying, for as long as it is being answered. That page is a moment behind, so once the voice itself says that it answers nobody (`voice/now`), it isn't told so, and is told what was said since it came to mind |
| The newest line (`hearing/turn`, kept) and whom it was said to (its settled `call/verdict`, by the line's id) | `pai-hear`; `pai-mind` itself | before a round's acts, and before a yes is brought to work that waits for it, every 50 ms while a newer line is under way (contract 0.20) | no: the acts wait on them (rules below) |
| How each act went (its end on `act/progress`) | the part that did it: `pai-body`, `pai-light`, `pai-sound`, `pai-schedule`, `pai-skills`, `pai-tasks` or `pai-act`; the end of the mind's own words is `pai-speak`'s | after a round's acts, kept by ask (the newest 64) | yes: each act's `state` in the result the model is told; and, on the line after a cut-in, a note that the person cut in |

Before using today's page, the week and the speaker's page together, the
talk compares their `forgot` marks with each other and with the latest
`memory/pages` mark it has heard. If any differ, it discards the cached
pages and asks for one snapshot through the existing `memory/page` read.
If memory cannot answer or its answer still conflicts, the talk proceeds
without those pages. Matching marks add no service call.

When the lamp calls `recall`, exchanges under the same date carry their
local time to the minute if the clock and timestamp are known. A timestamp
ahead of the lamp's clock has no minute shown. Kept facts have no such
label. The automatic lookup before a line or remark stays unchanged.
Asked for by days alone, and with more than two things in them, the answer also says what it is for (`to_tell`): who
asks what the two of them talked about hears the two things that mattered most, and is asked whether to go on. Who wants
all of it, or one thing, gets that, and who asks which people hears every one of them by name, as a list of names is short
(`remembered::EVERY_NAME`: told two at a time, "who came by today?" named three of four visitors, Jade, 30 Dec, journal 1798622604.71). What came of a `recall` is told again with the last exchange at the line right after
it, so a yes has the rest to go on with. What came of one person's memory is told so to them
alone. Where nobody can tell who says the line, or it is somebody else, that is said in its place, and it goes along to
the line after that one: they look at the lamp, say it again, and it is still there.

## What it asks

| Ask | Of | For | Carries |
|---|---|---|---|
| `act/ask`, kind `act` (private) | `pai-act`, which plays it | one of the lamp's acts by its name (contract 0.197), with the function `act`: when someone asks for one, the one they name or the nearest to it. Its names are those of `act/library`, `pai-act`'s own list, read as it changes (`library.rs`), so a file added on the lamp can be asked for in the next answer. The list stands once in the prompt, each name with what it shows, for the function and for the marks. Which acts there are is `pai-act`'s to say: a name it lacks is refused, `unknown_act`, and the model is told; where it is the name of a function or a skill, that too, so that it can be started. An example of a mark is told only while the lamp has the act it marks. Before the list has come no act is offered, and nothing is said of marks | `{id, cause, asked_by, from: talk, action: {kind: act, what: name}}` |
| `act/ask`, kind `call` (private) | `pai-act`, which asks `pai-sound` for the volume, `pai-light` for the light, `pai-schedule` for a timer or a reminder, `pai-cloud` to stop the reports, `pai-setup` for language, voice and consent settings, `pai-eyes` to learn or forget the face of the person who asks and whether others are told they were here (0.202), and to keep or drop their face from a photo (0.268), `pai-skills` to turn a skill off or on, or to say how it stands (0.296), and `pai-tasks` for where work goes | the lamp's own settings: `set_setting {name, value}` (volume, usage_reports, watching_desk, language, voice, work_goes_to, tell_others_i_was_here), `remember_face`, `forget_face`, `turn_skills {skills, to?}`, its light, its timers and reminders | `{id, cause, asked_by, from: talk, action: {kind: call, what: name, args}}` |
| `schedule/call` (private) | `pai-schedule` | the list of timers and reminders (`list_reminders`), a read answered in the same turn, with no outcome to wait for. So is `turn_skills` without `to` on `act/ask`, which only asks how skills stand (`acts::only_asks`): what it brings is told, also after "Let me look." A change of one is an act on `act/ask`, ended by `pai-schedule` (0.173) | `{op: call, name, args}` |
| `tasks/request` | `pai-tasks`, told on `tasks/progress` | longer work for an agent (`start_agent_task`), and a skill done by its page (`start_skill`): started on the person's asking (contract [0.217](contract/0.217.md)). The answer says that it has begun and where, or why it hasn't. When neither is known in time it says that: asked for, and not known to have begun; once it has, it is among the work the mind is told of, and a no that comes later is told to whoever asked, as the end of any work is (`owed.rs`). The mind compares each new job with work already running or queued for that person, including where they asked for it to run (`same_job.md`). If it is the same job, the talk gets its status. If the comparison fails, nothing starts. If the job is different, the mind checks that the request still stands before it queues or sends it. Whoever got no answer after `pai-tasks` began again is asked for again, under the same id, which is one piece of work. For a skill the answer says who does it: the lamp's agent, now, as the lamp, and that the end is told when it comes. It also says who has the body and the light until then (`body_and_light`): beside the skill a marked move is lost, and a marked light hides the skill's (`pai-act`'s turns). That end is told as the lamp's own doing (`task.skill` in `pai-tasks`' `get_task`), not as news of an agent's work. `on` is there only when they said where this one piece is to be done: `robot`, or a computer as `status` names it (contract [0.167](contract/0.167.md)). Beside the computers there are, the talk can say that they named another, that it is one of them and nobody can tell which, or that they said nothing of where: with the first two nothing is sent, and it is told which computers there are (`no_such_computer`, `which_computer`). A place that isn't there is told as `no_such_computer` or `no_agent_there`, and nothing is started | `{id, at_us, from: talk, skill?, on?, words, cause, line_us, person?}` |
| `act/ask`, kind `task` (private) | `pai-act`, which asks `pai-tasks` | a stop of that work on their word (`stop_agent_task`), and an agent's sign-in | `{id, cause, asked_by, from: talk, action: {kind: task, what, args: {stop, person?} \| {sign_in}}}` |
| `skills/run` (private) | `pai-skills` | one of its skills by name; arguments are numbers, yes or no, and short names only. The model is offered the installed skills' own functions, each with what it is for (at most 32, read for each line from `pai-skills`' `tools.json`, in its own folder, `/run/pai-skills` or `--skills-dir`, at most 64 KB), so a developer's skill is started by what it is for. A skill made here has no function of its own and is offered by its name and the phrases kept with it, to its owner, and in a private room (`PAI_PRIVATE_ROOM`) to whoever talks. Left out: the Move and Pose skills' (`move` and `set_pose` are offered already), any whose name is already a function here, and the functions that run no skill (`wellbeing_nudges`, `stay_plugged_in`). With no list to be read, `run_skill` with a name is offered instead. A person's stand (`set_pose`: stand up tall, back to normal, lower, sit) is the Pose skill, `{skill: "pose", args: {pose: normal \| lower \| sit}}` (contract 0.15). What a skill's function makes is made at once, never after a line: the mind's own words go beside it. A function that is only its note (the FAQ, who was here) gives it back as `next`, and so does an installed skill's that also moves or lights (a pep talk); the mind words it in its second round, whatever it had said by then, without waiting for the skill's end when nothing was heard yet. A skill that hands work to an agent (the tutorial's evening plan) is started the same way on a person's ask, and the mind says what it is starting | `{id, cause, claim, skill, args}` |
| `apps/call`, answered on `apps/called` | a running app, through pai-control | one of the app's own tools ([app-tools.md](app-tools.md)), offered as `<app>_<tool>` while the app runs (`apps/tools`, read for each line) and called once its arguments fit the tool's schema. Left out: a tool that acts outside the lamp, and a name the lamp has. Its answer, waited for at most 5 s, is told as the app's data, tidied, and the round that words it can call nothing | `{call, app, name, args}` |
| `apps/trigger`, answered on `apps/took` (contract [0.303](contract/0.303.md)) | a running app, through pai-control | `start_app` (`app_phrases.rs`): what a person said handed to a running app by one of its own phrases (`apps/triggers`, read for each line), in whatever words they asked. The app that takes it within 3 s speaks for itself, and the answer ends with no more words but for what else the line asked; one that doesn't is told to the model, which says so. Never offered on a program's note | `{turn, line, app, trigger, phrase, at_ms}` |
| `apps/help` (read, not asked) | pai-control | `app_help`: what an installed app says about itself, in its English words, told as the app's data; the round that words it can call nothing | |
| `memory/remember` (private) | `pai-memory` | something the person asked it to keep; and each line it heard, with what it said to it, once the answer ends (`journal`, off the answer's path, on a client of its own so a slow save never holds up the next line's asks; a line with no words isn't kept, nor a program's note, `called.why: computer`, which nobody said, nor a care turn, `care: true`), the room's, with `speaker`, memory's id of who said it when their face is known. Who that is goes by the line's entry in `happened` as it is written, not as the line came: until its last second of lips is read, the world may take a name back or give another. Lines of two people with one answer are kept one by one, each with its own speaker, and the answer stands with the newest. A line whose answer nobody heard is kept with the answer that takes it along; one let go of with no answer to take it along, as it had already asked for something that would be done twice if asked again, or a stop came after it, is kept by itself with nothing said; one before a forget or a person's quiet (a mute, the slide, sleep) is not (#13307: "set a timer and remember my keys are in the blue folder", cut in on, was kept nowhere; so was such a line before a stop). `correct {text, number?}` puts what is right in the place of the kept thing of that number; when memory keeps none by it, it is kept plainly | `{op: remember, at_unix_ms, text, speaker?}`, a correction with `replaces` and `shown` beside them (0.239); `{op: append, at_unix_ms, heard, said, speaker?}` |
| `memory/forget` (private) | `pai-memory` | one thing the person asked it to forget, by its key words (contract [0.105](contract/0.105.md)): the room's talk, kept things and page lines with all of the words go for good, and what the night wrote of it (0.278). The model is told to copy the words as they stand in the line it was told (recall, the note or `closest`), since memory matches them as written: "fall" never finds "fell" (#13157). A `closest` line (what memory still keeps nearest by meaning, told beside a forget's result) is a guess. Beside a forget that found nothing, the words missed and the closest is what they named in other words, and the model forgets it by its own words (#13157). Beside a forget that took something, it is a guess at what else they meant, and it is never forgotten at the line it was told at: a forget that would take it, by memory's own match of its words, is not sent and comes back `ask_first` with that line, and the talk asks whether they meant it; it can go at a later line of theirs, once they have answered. A forget whose words are in the person's own line is no guess and goes, even in the same round as the forget whose closest it was ("forget the blue Volvo and the red Fiat") (`acts::forgets_offered`; Nova, 29 Dec: "forget what I said about my car" took "my husband drives a red Fiat" too). A forget that only took the lamp's replies, keeping the person's own lines (`kept_lines`), is a forget that took something. Lines memory left, as the words can't tell whether they are about the thing (`unsure`, contract 0.105; the reply to one went), are told first among the `closest` with `next` to ask them, and held as a closest is, whether or not anything else went; with only those found it is no `nothing_found`, and no forget done either: nothing is asked of what of theirs is still on. The line that asked isn't journalled, since it names the thing. A forget ends no reminder, timer or job. Of each of theirs that stands a small question of its own asks whether it is for the very thing they had forgotten (`still_on.rs`); one with a yes stands in the result as `still_on`, and the talk tells them that it is still on and asks whether it should go too. Never offered on a program's note, which nobody said | `{op: forget_about, about: [[word]], speaker?}` |
| `memory/forget`, `schedule/call`, `tasks/forget_sessions` (private), and `pai-setup change`'s socket | `pai-memory`, `pai-schedule`, `pai-tasks`, `pai-setup` | everything about the person who asks, once they said yes to the lamp's one question (`forget_everything`, contract [0.297](contract/0.297.md)): the model's call does nothing and gives it what would go. The yes is theirs alone, the model is asked by itself whether a line is one, and with it the mind has it done ([0.320](contract/0.320.md)). Each part answers for itself, memory first, and the lamp says what is gone and what isn't. The sessions, the town and the kept logs only for who set the lamp up. Their face and name stay. Never offered on a program's note | `{op: forget_person, person, said: true}`; `{op: schedule_forget, person}`; `{}`; `{"owner_place": null}`; `{"kept_logs": null}` |
| `skills/run` (kind `skill`), with a person's yes or no | `pai-act`, for `pai-skills` | a skill that asks them once it began (`tools.json`'s `asks_then`: folding up, then whether to turn itself off): it begins at once and the talk asks; when the model, asked by itself, says a line of theirs is the yes or the no, the mind runs it again itself, with `said_yes` (contract [0.320](contract/0.320.md), `src/asked_first.rs`) | `args: {said_yes: true}` or `{said_yes: false}` |
| `memory/remember` (private) | `pai-memory` | who set the lamp up, by their own word (`ask_who_set_you_up`, contract [0.366](contract/0.366.md), `src/set_up.rs`): only while memory says on the page of whoever speaks that it may have been them (`may_have_set_up`), never on a program's note. The model's call keeps nothing and has it ask; their own yes or no, judged as for all that waits for one ([0.320](contract/0.320.md)), is then kept. | `{op: set_up, person, yes}` |
| `/var/lib/pai-peek/turns.jsonl` | a file, on a lamp whose old monitor was on | the turns the retired monitor kept with their words: each dropped at the seven days it promised, all with a "forget everything", and the file with the last (`old_monitor.rs`) |
| `memory/remember` and `memory/forget` (private) | `pai-memory` | what a person asks of the lamp from now on, and one of it taken back (contract [0.263](contract/0.263.md)): the model's `from_now_on` and `not_any_more`, never offered on a program's note. Whose it is the mind writes, by the face that said the line, else the room's. A wish is named by its place in the list as it was told. Such a line is answered, words or none (`acted`). | `{op: asked, at_unix_ms, text, person?, until_unix_ms?}`; `{op: asked_back, id, person?}` |
| `memory/recall` (private) | `pai-memory` | above; and `recall {words?, from?, to?}`, which the model may call to think back when what someone asks about isn't in what it was told, its own old answers among it: a read, by its own words, by days, or both, within 2 s. Its `to` tells the model memory's day rule: YYYY-MM-DD, `from` or a day after it, at most 13 days after it (14 days with both counted, `remembered::SPAN_DAYS`, memory's `SPAN_DAYS`, the one number `why::DAYS` says too), left out for one day; anything else memory refuses as `bad_day`, told to the model as `why::DAYS`. Nothing is swapped or cut to fit. The journal's `recall, days: …, asked: …` line says how the days asked were shaped, never the days: `from=ok to=ok days=N reversed=true|false`, `from=ok|bad to=ok|bad` when one isn't a YYYY-MM-DD memory reads (none before 1970-01-01), or `none` (#13091: Alex, 1 Jan, "on the ninth" refused with no way to tell why). The two-pass journal line appends `vector_wait_us` from the second reply, or `unavailable` if no measurement arrived. The existing elapsed times are cumulative, so subtract the first from the second before comparing the vector wait with the remaining cost. | |
| `gate/ask_stop` (private) | `pai-gate` | `stop`, when the model finds that the person asked the lamp to stop or be quiet, however they said it (contract 0.122): `pai-gate` says it to every program on `act/request`. Asked before anything else in the same answer, and once more under the same id if nobody acknowledged it. A newer line ("Okay.") doesn't lose it, as it ends only what was asked before its own line ended: the rest of the model's answer is then read for the stop alone. One that takes it back ("No, go on.") does. No outcome follows and `mind/decision` names no act. A line `pai-mind`'s lists call a stop or a pause never reaches the mind | `{line, said_us}`, when the line ended |
| `gate/mute` (private) | `pai-gate` | `go_to_sleep`, when a person tells the lamp to sleep, or by the mind itself when they want not to be heard (`unheard.rs`). Asked once nothing of theirs is open: not the line somebody was saying as the last of the rest was over (one begun later, a TV's, holds nothing back), no answer, no ear a hand has opened, and nothing they asked for that waits for the voice (a timer that is due), since a mute ends each; and once more under the same id if nobody acknowledged it. What they asked for stands however much of the good night was heard. A newer line ("Thanks.") is answered first, told that the sleep comes after it, and a question of its own (`still_sleep.md`, on the model that thinks first) says whether they want the lamp awake after all; unanswered, the sleep stands. Words in need and a mute since then end it, and the next line is told why the lamp is still awake. Never offered on a program's note | `{muted: true, reason: sleep, muted_by: sleep, by: said}` |
| `search/ask` (private, `pai-search.service`'s replies only) | `pai-search` (voice-removals-b's, #11876 21 Dec 12:21) | `web_search`, which the model may call on a line for what it can't know itself (the weather, the news, a score): a read, not an act, so no act joins the decision and no outcome is waited for. The answer says that it looks; what came is told in a turn of its own ([Quick web searches](#quick-web-searches)). The model is told all that came, at most 5 results of 1,000 characters each, or a short code (`late`, `unavailable`, `failed`, `busy`, `nothing_found`, `no_query`, `no_place`) and words that. As the voice's, the tool tells it a price found may be out of date, and Autonomous's own only from autonomous.ai's own page, and that another thing's number, price or hours is not the asked thing's: pages all about other things are told as nothing found for it, and a look of its own that nobody asked for is then left unsaid (`[quiet]`, #13308). A second search never waits behind a first: the client is taken out for each call. Never an agent's task. The query is never logged | `{query}` (at most 256 characters); answered `{results: [{title, url, text, date?, score?}]}`. The mind's side of the rows until the contract's own land (`search.rs`) |
| `camera/glimpse` (private, `pai-eyes.service`'s replies only) | `pai-eyes` | `see` (`see.rs`, contract 0.237), which the model may call on a person's line for what only eyes can answer (a label, what somebody holds up): the model is told that what is in front of it now it knows only from there, and no more: an order to look sent it to the camera for its agent's work too. What they hear meanwhile is the call's `say`, as a search's, when the model wrote no words beside it (0.393). One picture is taken then, all the camera has (1,280 on its longest side), within 0.5 s, given to the talk's own model as the tool's answer. Beside it, how long after the person's words it was taken, that nobody can see whether somebody is a he or a she (`somebody`), and `your_head: was moving` when the body was playing something. The head doesn't move for it. A `look` or a `set_pose` asked before it in the same answer ("What's on your left?") comes to its end first, at most 4 s, and the picture is one taken since, else one taken since the end of their question, and since the light if the answer changed that first ("light it up and read it to me": since it shines, also where it is for a while); one still under way then is told as `was moving`. With none: `camera_closed` (the slide or a mute), `asked_not_to_look` (`watching_desk` is off, and no person asked for the picture with their own words now: who does has said yes to that one, `they_asked`, 0.402, and both minds are told so where they are told that it doesn't watch), `no_picture` or `away`. A talk begun early takes none before the line is known to be for the lamp, and a program's note is offered no `see`. An earlier answer that took a picture is told as that, "you took a picture, and said from it: …" (`held::you`), until a forget or a new start of the mind: told as bare words, the talk copied them, "Let me look." too, and left out the look. The picture is in that one answer alone: the day's record has `a picture` in its place, the journal its size |
| `tasks/targets` (private, `pai-tasks.service`'s replies only), and kept topics | `pai-tasks`; `pai-cloud`, setup, `pai-gate`, `pai-sound` | `status {of}`, which the model may call when someone asks what is set up (contract 0.188): a read, as a search is. `computer`: whether Harness is signed in, and each computer, `office` first and the others by number, never by a name or an alias made from one, with the agents on it and whether it is online, and where new work goes, within 1.5 s. `usage_reports`: `reports/state`, with who stopped them and when. `voices`: the names it can speak in, which the mind knows itself. `settings`: `speaker/volume` (each letter has it too, with the skill that keeps it low and until when, from `output/caps`), `setup/language`, the voice it speaks in (`setup/voice`), whether the camera is open (`gate/senses`), and whether it may notice what people do and read their faces (`consent/state`, from the voice alone); one nobody says is named in `not_known_just_now`. `yourself`: what it runs on, `language_model`, the one that answers this talk and whether it is by a person's own key, which the mind knows itself, and `agent_on_you`, the agent on the robot its longer work goes to (`tasks/engines`, beside `computer` too). The page about its body (`body.md`) says that it has both and looks up their names. No answer is told in words, "not known just now: the part of you that knows doesn't answer"; the journal says which: `away`, `late` or `failed`. `accounts`: `services/linked`, asked of `pai-services` for a person's line alone (`{line}`): each linked service by name and which have to be linked again; when nobody can tell that it is their owner who asks, that is told ([0.191](contract/0.191.md)) | `{}`; answered `{targets: [{alias, engine, name, agents, status, installed}], signed_in}` (`status.rs`) |
| `speak/say` (private action) | `pai-speak` | speech for a decision, with the outcome reported on `act/progress` | `{skill: mind, text, exact, expires_in_ms: 10000, start_before_us: now + 3 s, cause: the decision's id, claim}` (claim at `skill`, the lamp's own line at an opening; its `clock_id` is the kernel's boot id, or `host` where there is none, as on a Mac: the real voice refuses that one, `claim_other_clock`, and only the virtual lamp's stand-in voice takes it) |
| the fast model | the relay | one round to answer and act, one more to word what the acts came to, unless the first round's words already said it; one round for a moment or a `talk` | see "The model" |

Every ask to an actor carries the act's id (`<decision>-a<n>`), its cause (the line) and a claim at
the person's priority for 10 s on the host's monotonic clock. An actor that refuses, isn't there or
doesn't answer within 1.5 s is told to the model as a short code (`not_there`, `no_answer`,
`not_allowed`, its own `why`), and the model words that. `not_there` it is told in words, and right after the call that asked again now
it says the same: without that it tried the calendar twice and spent 18 s on it (29 Dec). Of an earlier answer's call that isn't
said, as by then the part may be there.

An act its actor took is said to have worked only when its outcome says so (`act/progress`, the
mind's checklist test 35, `src/outcomes.rs`). After a round's acts, the mind waits for their
outcomes together, at most 1.5 s in all (0.3 s for a move, a stand or a skill's run while the person
has heard nothing yet: it goes on for seconds, and the wait is only silence), and tells the model each act's `state`: `done` on `did`;
`failed`, `dropped` or `cut` with `ok: false` and the actor's reason; or `started` while no outcome
has come (a nod still going, a long skill), which is worded as under way, never as done. A setting or a timer has no
length: with no outcome by then, nor a word that it began, nobody knows whether it was done, and it is told so (`ok: "maybe"`,
`outcomes::not_known`). A light for a while says that it shines, and is `started`. One that waits for another act (`act/ask`'s
`waits`) is `not_begun`, with that act by its name (`waits_for`) and that it comes by itself (`next`), until `act/progress` tells its start. An ask its
actor refused has no outcome and isn't waited for. On Linux an outcome is taken only from
the parts that do the acts and from `pai-act` (`ActProgress::WRITERS`).

When the person cuts in on the mind's words, the next line is answered knowing it (the mind's
checklist test 161, `src/repair.rs`). The mind keeps the decisions whose words went out, the newest
8, until the next line was told how they ended. The voice ends those words with an end on `act/progress`: the mind's own say, `cut` by
`person`. A cut by a higher
claim names that claim, and is no cut-in. The next line is given one note, once: the
person may not have heard the rest, what they say now comes first, and what was cut is repeated
only if they ask, briefly.

**A pause holds the answer** (`src/held.rs`, piece F of #12464's plan). "Wait" over the lamp's words is
no stop: the person may want the rest.

- `pai-mind` judges the line (`call/verdict`, `kind: "pause"`), and the voice cuts the speech at once.
  No word list here or in the voice decides it. On Linux the verdict is taken only from `pai-mind`.
- One that only the stop model heard, in a sound with no word in it, was none (a
  click): the pause is over, and the line settles as no stop and no pause. Where the sound could not be read, or
  only by the reader that misses a faint "stop" (`words_unknown`; second-voice.md), it is a stop, and the answer is over.
- The "wait" itself never reaches the mind, nor does a "stop": the mind starts only on a line `pai-mind` settled as
  called (contract 0.114).
- The next line is given a note in place of the cut-in's: what the person heard of the last
  answer and what they did not (its talk's `act/progress`, `heard`). The model
  answers what they say now.
- **Whether the rest is said now is asked by itself** (`src/rest.rs`), at each line while one is kept, of the model that
  thinks first (without thinking it kept 6 of 20 requests), but for the one about older rests. They
  go to the talk's model (`--judge talk`, as on the lamp), at once and thinking first, like whom a line was said to: the stream's own has its thoughts and
  their pictures before it in the same queue. The questions
  go out at a pause in the line already, beside the
  talk that is begun there, and end as every question does: answered, or failed as the service goes silent. A newer line ends
  them.
  - **Of what was cut just now, two questions side by side:** do they want the rest, and what before it: something to
    change, do or answer first, what they have heard once more, or nothing? Both are given what they had said, what they
    heard, what they did not, and what is said now. The first is asked without thinking as well, saying in a few words what they
    do: a "no" there ends the wait once the talk's answer is whole and calls nothing that lasts, for those who wanted the rest and
    got such a "no" had all asked for something to be done (29 Dec). The second is asked so too: a "yes" and a "nothing" there, and a
    talk that is whole and calls nothing at all, and the rest goes on at once, for who only listens. One in 23 who ask for a sentence
    once more hears the next one then (29 Dec). The journal says which of the ways it was. Else nothing of the talk is said or done before the two are
    answered, also where its answer is whole first: it has the words of the rest, and told them as well in 14 of 39 lines. The rest and nothing
    else: the mind says it as it was written, with the gestures still to come, from the sentence it was cut in, where the voice begins one once more too
    ([contract 0.476](contract/0.476.md)), and nothing of the talk's
    own answer. The rest and something else, also where only the second question has no answer: the talk is asked anew,
    without those words and told that they follow, and the mind says them behind that answer. What they heard once more, which
    the talk tells with all its words before it, "no", no answer, or a question of the lamp's own, for their yes or
    at the end of that answer ("What should we call him?"): the rest stays for the next line. Told that its answer ends as a statement,
    the talk asked them something in 12 of 20, and the story went on over whatever they'd have said (29 Dec). Of that next line alone it
    is asked whether it turns away (`src/rest_turns_away.md`), as that they want the rest is known by then: a plain "no", and the rest comes
    behind the answer to it; any other word, and it is one of those from before. Behind something the answer has just changed for them ("Better
    like this?") nobody has to say anything, and the rest goes on.
  - **Of what they told it to wait in before, one question** (`src/rest_later.md`), beside those two. Of an answer they only spoke over they are
    asked nothing any more once another line has come: every answer waited for that, and nobody came back to one (29 Dec); the talk is told that
    it was cut off there and that it doesn't have the words that were left. The question: the newest first, each with how
    long ago its answer began, and with what was said since: is what they say now about one of those? Whoever asks the same question again
    wants it answered from the beginning, and is told no old rest. So a line waits no longer for seven than for one. It is asked without thinking: the model writes first in a few words what they talk about, and
    then its one word, which is the answer as soon as it is there. Half a second; thinking first it took up to 2 s, and held 7 of 13
    late answers whose own words were there already (28 Dec). Where the talk has called something that lasts, a timer or a setting, they asked for something
    new: that waits for this question no longer, and the rest is kept. What takes something away, a forget or a cancel, still waits. What they want before that rest is asked once it is the one they want, and then it goes
    as above.
  - The rest of a sign-in's code is never asked of nor said: its tool gives the code again.
- **The rest waits while somebody is there who came in since,** as nobody can tell which words are private: it isn't asked of, and
  the talk is told that it waits, without its words. It is looked at once more right before the rest is said. Where everybody may
  hear everything (`PAI_PRIVATE_ROOM`) it doesn't wait.
- **What an agent wrote and the lamp reads to them** has a rest too, once it was cut. It isn't begun again by itself, and counts as
  told once they heard its end or wanted no more. Where nobody asked for it as long as a rest is kept, it is read on by itself, from
  where they stopped hearing it.
- **The rest is for whom the answer was.** Somebody known to be another is neither told of it nor can they have it said on, and it
  stays for the first one. Where nobody can tell, it is offered, but what was said to somebody in need only to the very next line.
  Whoever cuts such an answer by speaking over it, and is known to be another, isn't told its words either.
- **A request whose answer nobody heard, as somebody spoke again,** waits still: it stands in the talk before the new line, with who
  said it and what was asked for it already. Said in need, it makes that answer a care turn too. Words said in need are given to nobody else.
- Only an answer that was cut is held, and only by a pause judged after it began. It is let go once its rest is said, by a stop
  after it (said or pressed), a forget, or after 10 minutes. A newer answer that is cut stands beside it, unless it was saying that rest: then it has what is left of it. An answer cut while still being
  written has only what was written: the note, given once, says there was more to say, and the model goes on in its own words. A
  program's note (a timer that rings) isn't told of it. A `mind/moment`'s words are not held yet.
- **Its last words once more: `say_again`** (`src/say_again.rs`), a function of the talk's beside every line of a person's. The mind says
  the words as they were, and the model isn't asked again, so a story keeps its ending. Shorter, simpler, or one word they
  didn't catch is the model's to say. With no words that they heard to the end, that were said to them, and that may be told
  again, it is told `nothing_to_repeat`; a care turn has no such function. Each line has its own last words, and a forget takes them.
  Words from a picture stay words from that picture. It is an answer and no deed: the next lines are told of no call.
- **What the lamp would like to tell them itself** (`src/its_wish.rs`, [0.612](contract/0.612.md)): a skill that the thinking picked and
  that found no room, as others were talking, waits in `signals.mind.waits`. The talk is told of it behind what it is aware of, with
  what the lamp does there by itself; one for somebody is told to them alone, and none beside words said in need or to a question that
  waits for its answer. `[told stuffy-air]`, taught in that note alone, stands before the words that tell them of it. Once those were said to
  their end, `mind/decision` names the skill in `tells`, and the thinking lets the wish go. Cut short, broken off by the model, or with no words behind the mark, it waits on.
- **A dance goes on by a mark.** With no words cut, the next lines are told of the act the "wait" ended: the one whose end
  names the gate's ask in `by_ask` (`happened` in `world/state`). `[go_on]`, taught in that note alone, asks that act again, from its start.
- A line settled as called by the lamp's name or a touch, with no words come of it (0.198), is answered too. The model is told that somebody
  called, that none of it came as words, and what is known of the sound; it asks for it again, or stays quiet and the lamp only looks. It gets
  no functions, as nothing readable was asked, unless an older line that waits had words. One only the stream took as the lamp's is answered by nobody.
  One that speech to text failed on (`words_unknown`) is answered at once, as nothing reads it again. With the internet away the model fails too, and
  the lamp says so in its kept voice. Until 28 December it waited for a second reading that nobody made: five calls of five got nothing.
  Its model has 3 s for its first words (`UNHEARD_WITHIN`), then it counts as failed and the lamp says what is wrong: on a link
  where nothing connects in time the model is asked over that link too, and it waited 10.1 s for the client's own end (sl1 on #13165,
  30 Dec, 1.5 s each way). A model on a good link has begun by then; a line whose words were heard waits as long as ever.
- A sound with no words is no line: nothing is said to it.
- The words stay in the mind's memory: on no topic, in no log.

For the current calls and replies, see [the program's service table](programs/pai-mind.md#services-and-actions) and [the voice path](voice-path.md).

## What it answers

- **The chat door** (`--listen`, default `127.0.0.1:18454`; no longer the voice's: the eval uses it): `POST /v1/chat/completions`, model `lamp-mind`,
  streamed. The model's text goes on piece by piece as written, so the voice cuts its own first
  words. A whole answer ends with `[DONE]` (one that only acted, with no words, too); a cut one
  doesn't; a line with nothing said and nothing done gets a 502.
  When it can't have its port, or fails later, the journal says so and the program goes on without it.
- **A call whose arguments can't be read** does nothing: the model is told so and to call it once more, whole. The journal has
  the function's name alone (`pai-mind: cancel_reminder was called with arguments that can't be read: nothing is done of it`).
  None has been seen (27 Dec 2026). Two calls under one `index` with an id each are two.
- **More calls in one answer than are done** (`Calls::MOST`, 8): all are read, the first eight are done, and of each further one
  the model is told that it wasn't (`too_many_at_once`) and to call it again if they still want it, in the round that follows. A
  save among them counts as one that failed, so what takes away behind it is held. A stop is asked wherever it stands. What
  has no next round (what falls due, a look it promised) does the first eight and tells nobody of more. The journal has the number
  (`10 calls in one answer: the first 8 are done, and it is told that the others aren't`). Until 30 Dec 2026 the ninth was
  dropped without a word: of ten reminders to cancel two stayed, and the lamp said that all were gone. Called again and done
  or refused, that is what the next lines are told; that it was one too many before is told no more.
- **What an ask weighed, in the journal:** `pai-mind: an ask: told 21034 bytes, functions 61200, lines 4100; 26210 tokens, 24832 known from before, 41 in the answer; headers at 690 ms, begun at 1310 ms, whole at 1980 ms; by qwen/qwen4-35b-a3b (llm)`, the model that answered and its route, never an address. Between the last two the model wrote; one that was too long, or ended without saying why, is `not whole`. An ask with pictures then has `, pictures 88120 bytes`, which are in its other sizes too. One that nobody waited for any more has `an ask was given up at 410 ms` and its sizes in place of it. Where the connection broke or stood still, there is no such line. The tokens are the service's own count (`usage`), for which the lamp's own services are asked (`stream_options`), as our Qwen tells it only then; what it still had from an ask before is read sooner (`prompt_cache_hit_tokens`). Never a word of the ask.
  Scripts read this line from its front, so nothing before the route moves: what follows comes behind the pictures, in this
  order, each only when there is one. `; first piece at 950 ms`, the first chunk with anything of the answer, thinking
  included ("begun" is the first words or call); a given-up line has it too, where a piece came. `; 12 of it thinking, 1378
  read anew`, the rest of the service's count (`completion_tokens_details.reasoning_tokens`, `prompt_cache_miss_tokens`).
  `; openai-processing-ms 640`, what the service or the relay says of its own time, by the headers that tell it
  (`server-timing`, `openai-processing-ms`, `x-envoy-upstream-service-time`, `req-cost-time`, 100 bytes each at most,
  `SERVICE_TIMES`): set against the time to the headers, that tells the service's load apart from what it was asked. Last,
  for the talk, where the bytes of its system message are, part by part in order, as it was put together for the line
  (`Ask::parts`): `; told in parts: who it is 6200, remembered 3100, room 1400, time 160, recall 4200, due 60, work 900,
  settings 300, learned 500, lately 2600, aware 300, this line 500, asked and offered 200, deeds 200`; a part with nothing in
  it is left out, and together they are all of the system message's own bytes, a little less than `told`, which counts it as
  sent (quoted, with its role).
- **What an answer waited for, in the journal,** behind its reads: `pai-mind: waits for LINE: the talk begun 0 ms, the same request 0 ms, their answer 0 ms, the rest 3950 ms, not to be heard 1 ms` (`Waits`): each time it stood before its first ask for the answer to another question.
- **A line's answer** goes out by **`act/ask`** in pieces, one talk for each answer (contract 0.153, 0.160; "Every
  line said to the lamp" below). Nobody hands a line over and nobody asks for the words.
- **Words of self-harm** (`care.rs`, the crate `pai-care`): each final `hearing/line`'s words are checked here, whether or not
  its writer marked `harm`, and such a line is answered at once, whoever it was said to. The phrases, the lines and when
  one is owed are the voice's own, moved into the crate, so both check alike. No program writes `voice/care` any more, so
  the mind's answer ends with the line with a place to turn: after the model's words, or alone where
  the model failed, or its words could not be made into sound. It counts as said once it was heard whole; until then the next answer ends with it. It isn't said
  again within five minutes, unless they ask who to call. Its own words heard back are nobody's. When such an answer is
  cut and nothing is said for three seconds after it, the lamp says once that it is still here, with the line
  (`still_here`): never into words they are saying, as a line under way is heard out first and one for the lamp has
  its own answer. Somebody else's line is none to them: it says so after that. A mute lets it go. **What somebody said in need is theirs to tell:** an answer to somebody else never ends with that line, and while another is known to be there, seen or heard, only the answer to such words does. Then the lamp says that it is still here, and no more (`place_for`, `STILL_HERE_BESIDE_ANOTHER`). Where nobody can say who is there the line goes: somebody may well be alone (the PM on #12992, 26 Dec).
  If the lamp cannot tell whether a speaker has changed after a private care
  conversation, the earlier words carry a note about that uncertainty and
  who owns the exchange. It says that something happened so the lamp has no
  basis for false reassurance. This preserves continuity for the same speaker.
  The note alone cannot guarantee discretion. A known different speaker
  still gets the original redaction and the same direction to ask the person.
  `PAI_REGION_FILE` and `PAI_CARE_LINES_FILE` are the unit's copies of the voice's two files, read as the mind starts.
  In such a turn a skill, the agent's work and an act by its own name are offered to the model none of it, and a
  call for one that reaches it all the same is stopped there too; look, a setting (the light, the volume, stop)
  and sleep are each their own function and stay, and a mark in the words may still name a feeling or a light,
  never an act. One way out stands beside these (the PM's word, 26 Dec, 0.339): a message to somebody the person
  names, by the lamp's own mail skill, read out and sent only on their yes. With that skill there and built in
  (never a made one of the same name), start_skill is offered for it alone; the door lets a call for it through
  on the same two marks. Absent, start_skill is offered for nothing and the lamp says so plainly.
- **`mind/hear`** (private, `pai-cloud`'s unit alone): `pai_msgs::MindHearRequest`, checked. A note nobody said:
  it is answered at once, and worded as a line is, by a talk under the note's id. How a heard line's second reading went comes on
  `hearing/line` (`again`), and that line is answered then, by the better words.
  With `none_heard` it found none in the sound: a line only the stream took as for the lamp is then none
  (0.232), unless it is of a care turn; any other keeps its first words. Whoever the ears
  heard in it spoke, but that it was to the lamp was known by those words alone. Its last `call/verdict` takes the call back (`said_to: not_known`).
- **`mind/moment`** (private, `pai-act.service` as `pai`; off Linux and in the virtual lamp's container also the mind's own user): `{talk, opening, deadline_ms}` gives
  `{taken, said}`. See "Moments" and "The stream's talk".
- **`mind/decision`** (event): `{id, cause, cause_id, acts, said, quiet}`, the contract's
  `MindDecision`, checked before it goes out. Names and closed settings, never words. Every line that is
  the lamp's has one, also a stop, a "wait" and a line let go of (`Mind::decides_nothing`,
  [0.349](contract/0.349.md)). An answer that was said is told again, the same id, with `over` (`whole`
  or `cut`), once the last of its parts is over ([0.359](contract/0.359.md)). `models` names the models that
  answered, each once ([0.422](contract/0.422.md)). Where the line put the lamp to sleep it is told once more, with
  `sleeps`: `asked`, or `unheard` by the question below ([0.622](contract/0.622.md)). The mind
  is listed as its publisher from its start, between decisions too: it shows it is alive every
  third of the bus's lease, so `pai-bus info` names it and its readers aren't told it left. The voice
  looks at that while it waits for an answer: when the mind it asked is gone, or has started again, the
  answer has failed, and the person is told.

## A protective seat

An arm seated by its guard needs one explanation of the cause and the way to stand
again. Mind keeps this with its other pending news, keyed by the seat's start. It waits
for somebody to be there, quiet hours and mute to be over, and the voice to be free.
A missed turn leaves the explanation due. A completed telling or the listener's stop
settles it. A turn of its own lets the talker drop stale advice without losing a reminder.
It checks `world/state.signals.arm_seat` and the listener before wording the explanation
and again before speaking. A release ends the obligation.

## A line, step by step

When the judge settles a line for someone else, `call/verdict.said_to` carries its answer ([0.425](contract/0.425.md)). An answer at a pause belongs to the final words only if that pause still applies. A call, stop or wait has no such field.

1. The line comes on either door. A newer line of whoever is answered stops an older answer at once (somebody else's is
   answered behind it, [0.506](contract/0.506.md); where nobody can tell whose it is and nobody has heard a word of the answer, the
   judge is asked at the line's pause whether its words are the rest of the older line, `goes_on.md`, and nobody waits for that),
   also while its model gives nothing. One whose words were already heard reads the rest of its model's round, at most 3 s
   (`PROMISED_WITHIN`), and asks the acts it called, since its words promised them. It says
   nothing more and asks no second round. A newer line that takes it back leaves those acts unasked:
   any no word, or "not", "wait", "actually", "instead" or "hold" (`repair::takes_back`, looser
   than a task's plain no, so "No, not that." counts). A yes to work that waits for it (a mail that is to go) is brought only
   once nobody is still saying something (15 s at most, so not behind a television that never stops; another's voice that began behind
   the yes is waited for too, [0.531](contract/0.531.md)), and not with a word
   behind it that takes it back: "No, don't!" keeps the mail back, whoever says it and to whom, also to a friend beside them
   (`Whose::no_behind`, over every line heard since the yes). The question stays open, and the talk is told that somebody said
   no and asks again. The no of somebody known to be another does so once: the next yes counts whatever they say.
2. The world view, memory's recall and the settings on offer are read together.
3. The model is asked with the persona, the moment and what memory recalled, and the acts it may
   ask. The persona is who the lamp is, what it is made of, then how it speaks (`PERSONA`). Who it is comes from the
   robot's `deploy/robots/lamp/thought/character.md`, the file the stream's opening begins with
   ([thought.md](thought.md)), so a line, a moment and a `talk` are all in the one character. The
   file is built in: without it the build fails. What it is made of is the robot's `body.md` beside
   it, built in the same way, so that the lamp knows its speaker, its eye and its motors when
   somebody asks and doesn't guess; the stream doesn't read that file yet. **A robot that isn't the lamp** says who it is in its own
   `ROBOT.md` and what it has in `robot.toml` ([robot-file.md](robot-file.md)): read at the start (`robot.rs`), these take the place of both files, and with ones that can't be read it stays the lamp and
   says so in the journal. How it is asked to speak, and the functions it is offered, are still the lamp's. How it speaks is a character, not rules (the PM's 11:54 and 12:21
   on #12464): a curious kid, in short, warm, everyday words, asking about what is in front of it
   or what it remembers and then listening, shown by a few example moments ("Is that coffee?",
   "How was the dentist?") rather than a list of what not to say. Asked to do something one of its
   functions does, it calls it and a few words go with it (a look on the web says its own, and what a cancel found isn't known before it is over). With words beside the call and an act that did
   what was asked no round after it words it again (`acts::said_already`, step 6; a look back may still go, and says nothing): a bare call waited for the act and a second
   cloud round before any word, 6 of 8 asks to act on Nova (29 December). DeepSeek writes no words beside a call at all
   (Jade, tool asks t1 to t12, 29 December: round 1 the call with 0 words, round 2 the words), so every skill's
   function (`run_skill`, a skill's own) takes a `say` of its own, as a search's does (`acts::tools`): it may still tell or ask something once it runs, and this is what they hear
   meanwhile, as a look's. A move (`act`, `look`, `set_pose`) takes none: offered one, the talk called where it had marked, and somebody who told it a feeling got a lean and two
   words, 12 of 90 (#13270). With no words of the model's beside
   the call, it is said as the act begins, by the one place a search's is (`search::say_of`, each act's in order),
   heard and kept as the answer's words, so `acts::said_already` skips the round after it, but only when every call of the round came with a `say` of its own: a timer set beside a move with none is still told in the round after (#13174); a skill is never given it,
   and what is kept of the call to tell or compare later leaves it out. Two of the example moments are a move
   someone asks for ("a happy wiggle"). Two more show it called by its name and
   asked nothing: it turns to them, and says "Mm-hm?" or "Yeah?" (26 December). What goes on out in the world it looks up, and when that
   brings nothing it wonders about it with the person ("Can't tell from my desk. Is it raining?"). Longer work a person gives
   it (writing something up, looking into something for them that takes a while, comparing options in a write-up, making a
   file) is its agent's: where `start_agent_task` is offered it hands the work over and tells them what that answers. A
   question answered in a sentence or two stays its own. `start_agent_task`'s text alone names one kind more, something
   written down or done on their computer again and again over a span they set (with no computer known, something written down again and again over a span they set): told only of write-ups, files and code, the talk answered a ten-minute job
   itself and handed nothing over (Jade, 31 December, G3; #13309). The time isn't what makes it the agent's: to be quiet for an hour, to keep
   the light low or to remind them is the lamp's own, so the persona doesn't name it. With the agent named nowhere in the persona and a look
   on the web "at once", the talk looked jobs up and answered them itself: one of four went to the agent (Jade, 29
   December). The persona is the same for every line (#13151), so it says "when start_agent_task is there"; the example of
   the hand-off in words ("Okay, my agent's on it") stands in `start_agent_task`'s own text, so a lamp whose agent takes no
   work is never shown the lamp promising it. A moment's and a `talk`'s asks
   say plain everyday words too, and keep one boundary: advice, and a person's health, body and
   looks, are left out.
4. Its text goes out as it comes. A function call written as text (`<｜DSML｜…`) is no word of it and is never said: the
   answer has failed there (`model::Words`). Before the first words, the decision is published (`said: true`),
   because pai-world gives a reply to the decision said before it began.
5. Calls go to their actors in order. If a save or setting fails or gets no reply, a later
   removal in that model round stays unsent (`earlier_save_failed`). The model sees both
   results before it can ask again. The separate check for wishes that ended cannot
   remove a wish held back here. For a one-time reminder, set the replacement before
   cancelling the old one. While `forget_everything` awaits confirmation, only later
   saves and removals in the answer wait (`forget_pending`). The light can still go
   off at once. A stop still goes first.
6. If it acted, the model is asked again, told what the acts came to and with its functions still there: it words
   that, or takes the next step ("cancel the timer" reads the timers, then cancels one). The round that calls nothing is
   the last; one that never stops is ended after 8 (`MOST_ROUNDS`). Once an answer to a person has said its words, a look
   back goes: the model is shown them, all that was called and what came of it, and that nothing else was done
   (`undone::shown`). It calls then what it said, or was asked, to do, and what it writes is never said. One look follows
   another until it calls nothing. Without it "Okay, I'll remind you at nine" set nothing, and of two wishes in one
   sentence one was lost (#12992). Its words are out by then, so nobody waits, and a newer line, a stop or a mute ends it
   at once: the next line is told then what was done and what wasn't (`held::Held::looks_back`). What couldn't be done is told, and
   that ends the answer. What it asks there that only tells something (a
   picture, the time somewhere, a list, a recall) is brought and said: "Let me look." else looked at nothing. A stop is left
   out (`undone::may_follow`). An act it calls there is made, and its `say` is not heard: "Can you nod for me?" got
   "There." and no nod while it was left out, its mark dropped (Nova, 30 December, #13107). One its words marked
   (`[nod] There.`) is left out unless that mark was dropped or failed: the look is told only what was called, and in
   all 7 look backs that called an act in the test lamp's records of 29-30 December the mark had made it already
   (Builder 3 on #13287). Behind words nobody counts on no look begins;
   how often a nod of its own idea now comes a second behind words they do count on is not measured (10 of 100 plain
   lines before that question was asked, 27 December). Not in a care turn,
   nor beside a question that waits for their yes.
   Where they asked something of the
   lamp for from then on, one small question goes beside the answer: does this line let it off (`let_off.rs`, contract
   0.419)? What is over is taken back once the answer is out, by the ask of `not_any_more`; "only this once" changes
   nothing. Has the question no answer as the words are out, it is asked once more beside itself, and the second answer is held until the first has come to nothing; both have the
   time of one, 90 s. Before, no answer was taken for "nothing is over": "Okay, I'm back.", and the wish stood on (30 Dec, #13165). A next line of the same person that comes before that is known is asked together with it, and only that
   answer counts ("No, wait, not yet."): the one before is closed at the model too, and so is any as something is forgotten, here or on another device. "Later" ends nothing yet, and words before the lamp's name are left out, as they may have been for somebody else. A wish kept with
   `from_now_on` is asked about beside the answer, which waits for nothing: did anybody ask that of the lamp (`asked_for.rs`)? The question is told what the judge is told of the line: whose voice it was, what the lamp was saying just then, what was said before. Where neither yes nor no comes it is asked once more. On a no, or again no word, the wish is taken back, and once it is the lamp's turn it asks whoever said it whether they meant it, from now on; their yes keeps it. Until then it stands behind the others in the question of what a line lets the lamp off, so "you can talk again" settles it and they aren't asked any more; the lamp waits for that answer first. One that takes another's place isn't asked about, nor one between the two of them, nor a typed line. Of eleven wishes kept in two days three were nobody's (28 Dec, #13006). `remind_when` ("remind me to call the bank when I'm back") is kept as a wish to be done once (contract 0.433): it is on their list with its number, and no line lets the lamp off it but by `not_any_more`. `pai-thought` has it said when its occasion comes, and has memory take it back once somebody heard that. Each act of an answer has its own id, counted through its
   Where somebody's stop came before a call that lasts was done ("stop watching my desk", and a word like "stop" right behind it), nothing of it is done, as with any stop. Beside that it is asked whether they still want it (`taken_back.rs`), with what they asked and what was heard for the stop, once that line's words are there. Unless they took it back, it is owed (`owed.rs`): the lamp asks them whether it still should, and their yes makes just that call. Not after a stop by hand, nor for what is between the two of them. Before, it said nothing and they took it for done (28 Dec, #13038).
   rounds. From an app's answer on, no round has functions: what an app says can never make a call. After a
   picture or a `recall` no work is handed over and no computer signed in (`tasks::hands_over`): the lamp asks first. What
   a round said is whole when it ends with a call: a space goes after it before the call is made, since the voice begins
   a sentence at the space after it ("Let me look." waited for the answer to the picture, 1.3 s). Every other piece stays as written. The next
   round goes when this round's words reached the voice before its acts and every act did
   what was asked (`ok`, its outcome `done`, and not `already`), or is a move, a stand or a skill's run
   still under way: those words were the answer (the Dec 22 build), and the move isn't spoken of twice. Not where the program has something left to tell (`next`, or the schedule's `tell_them`): a timer beside another with the same words, or set while the lamp has no clock, is worded. A read or a search has no outcome, so each is always worded.
   Work the agent has begun is under way too: said as it was handed over, it isn't announced again, and its end is told by itself. Handed over
   with nothing said, or refused, it is worded.
   What it keeps, a thing or a wish, is over with memory's reply, so that is told `done` too, unless one it was to take the place of
   went for it or still holds: that is worded.
   An act that was refused is told as not done: `state: not_done` beside its code `why`
   (contract 0.226).
7. If it acted after its first words, the decision is published again, whole, under the same id. A
   line that says nothing is decided at its end, with `quiet` saying why (`no_words`,
   `model_failed`, `usage_limit`, `model_empty`, `cut`, `superseded`, `acted`).
   A sentence of the lamp's own in place of an answer that never began ("Sorry, my thoughts are slow just now") is told
   as begun like any answer, so that the voice keeps its turn for that line and not for a newer one behind it.

## Moments

A moment is a `talk` of the thinking's (below), asked by `pai-act` in its turn as `mind/moment`. No skill asks for one any
more: a skill the thinking picks says its line as a talk (contract [0.447](contract/0.447.md)). The mind asks memory what it
recalls for it (at most 400 ms, alongside the world view and the time), words it in one model call with no tools, and says the
first clause through `speak/say`. It answers `{taken, said: true}` as soon as the voice has taken those words, and says the
rest once written. **The deadline is the asker's:** `deadline_ms` counts from the ask as the bus stamped it, not from when the
mind reads it. The voice takes the first words inside it, or nothing is said: the voice ask expires with it, and any words
taken past it are stopped (`cancel`). One moment at a time: a newer one, or a person's line, stops the rest.

**One talk, at most one said decision.** The mind reserves a talk just before its words go to the voice, and lets it go if the voice refuses them or takes them too late (with no answer from the voice it isn't known, so it stays reserved: at most a line not said, never two); it remembers the newest 256. Asked again for one it said, or is saying now, it answers `{taken: [it], said: false}` and says nothing: its decision is `said: false`, `quiet: already_said` (the main test lamp's double hello, 21 Dec 14:20).

**What its words did already** is a question to the model for each remark of its own that comes behind something it said: did they do it, for the same person? **What nobody there has heard isn't said to them yet:** whom it had in view as the voice took its words, an answer's as well as a remark's, is kept beside them (`before_whom.rs`, the newest 256, by each face's own number and by memory's id), and a line that surely nobody in view now was there for isn't in that question; is none of its own left, it isn't asked. It is sure by the names or by the eyes' prints of both. A new face that may be one of them, back, one who was there beside a new one, nobody seen, as many as the world tells of, an answer to somebody who wasn't surely in view: then the line stays in it as ever. So does each line where somebody asked to be told, or it is of work done for somebody: that is theirs, whoever stands there. The wording is told every line.

**Moves inside the words** (contract 0.94, 0.96 and 0.97; the PM's 22:46 on #12464, 23 Dec). In the same
call as the words, the model may write a move's or a light's name in square brackets just before the
phrase it goes with: `[nod] Yeah, I saw that.` (Not angle ones: its model writes its own calls in those.) It is told that one or two are plenty in a short
answer, and that a story, or anything long, has one at about every second sentence (the PM's 04:34 on 24 Dec: in a long
story the body was nearly still). It is offered the acts of `pai-act`'s library (`act/library`)
and four lights (`warm`, `dim`, `lift`, `settle`). `marks.rs` takes each mark out as the text streams,
so the words that are said, kept and shown never have one; a name it doesn't know is dropped. So is a
stage direction written as a script writes it (`*tilts head*`, `[light warms]`, `<leans in>`) and
a thought in `<think>`, told by how it is written, never by its words; starred words inside a sentence, and a title,
only lose their stars (`I *love* that`). A square bracket inside a sentence that is no mark is a blank to fill in (`I noticed it on
[day].`), and its words are said. Each
becomes an `act/request` to `pai-act` (`from: talk`) sent before its words, with `when` naming the
phrase, and the voice gets where the phrase begins (`marks` on the talk's pieces, at most 32). The move
goes as the voice begins that phrase (`voice/phrase`). A mark has the name of its move's ask
(`ANSWER-m1`), so two answers to one line never share one, and a cut drops those still waiting. A feeling goes the same
way, by the mark that tells the voice how to say its words (`ANSWER-f1`, contract [0.517](contract/0.517.md)): one that
goes on is asked once, and one after the last word only where the line had none. With no
words at all, or on the chat door, whose caller says no phrase begun, it goes at once. In a moment or a
talk the marks go with the words on `speak/say`, and the moves are asked with their phrases once the
voice has taken the words, so none goes for words the voice refused. The acts are in the decision. A
move a person asks for is still the function `act`, whose outcome the model hears. The first mark of an act that the
same answer has just called, and that was taken, is that act: it isn't asked again ("[bob] Like this!"). A second one is
one more ("[bob] And again!"). The first light mark is likewise the light the same answer has set for them: behind the
call it isn't asked, and before it, still waiting for its phrase, it is taken back. Laid over theirs it hid that for 25 s, warm
at level 3 over orange at level 1. Words an act says its own way ("whispers") are
still said so. A mark may name any act of the
library, and goes as `kind: act` too.

**What is so, the talk takes from the world** (`from_world.rs`): each line heard and said, what the voice is at, how the work stands and what is due, out of `world/state`. It puts them together as the messages they were (`hearing/line`, `voice/line`, `voice/now`, `tasks/progress`, `schedule/due`), so all that reads them, and this page, names them so. A line comes once however often the world is said, and once more as its second reading ends; what the list has from before this start is left alone. A line the world is late with, or hasn't got while `pai-world` is away, the judge hands on from `hearing/line` before its verdict; told by both, it is there once. Whether the voice still has the answer comes from `voice/now` itself for as long as the world says nothing of it: an answer nobody is told of any more is taken for lost, and taken back in the middle. What stands is given as it changes, and else once a second. **What is due and how the work stands come from their own topics for as long as the world has told nothing of them for 3 s** (`Reads`): a reminder's time comes while `pai-world` is away as well. Its character, language, voice and place come from the part `me` (contract [0.593](contract/0.593.md)); a setting that the world hasn't said yet, as just after a start, is read from its own topic. So it is with how loud the lamp is set and how its agents were last found (`volume`, `agents` in `signals.now`), whether the internet is there and whether what somebody else asked for is with the voice (`online`, `acts`). **Straight from whoever has the say comes the rest:** the verdict on a line, stops, mutes, forgets, consents, words of self-harm, and whether what the mind itself asked for is there (`act/now`) and how it ended (`act/progress`).

**What it can do, by the world** (`parts_had.rs`, contract 0.609): the skills as the part `can` has them, each as `signals.now.skills` says it stands now. `pai-skills` itself is asked (`skills/brief`) only while the world can't say.

**Every line said to the lamp** (`aloud.rs`; contract 0.153, 0.160). The mind starts on `pai-mind`'s settled verdict by itself, with the words `hearing/line` had, and answers with all its tools. The judge hands it on inside the program as it says it on `call/verdict` (`Mind::has_judged`); the words come from outside, and nobody promises which is first: a verdict that came first waits for its words, until they are here or a newer word on `hearing/line` shows that they were lost (`Senses::when_heard`). Its words go out as one talk, asked of `pai-act` (`act/ask`, a `talk` with `piece`), which gives each piece on to the voice: one for all that is written so far, then one for each piece written since, 900 bytes at most in each, the last with `ended`. The voice says them in the turn it keeps open for the line, one breath after another, with no wait between two pieces. A line called `for_me` is settled seconds after its words, when the voice's turn is over: the voice opens one for its talk, and the talk waits out what the lamp was saying of its own. **What ends it:** a newer line of whoever asked, or words in need (`behind.rs`, [0.506](contract/0.506.md): an answer is owed to them, so another's line, and one nobody can tell, waits and is answered behind it), a stop or a "wait" said since the line (`call/verdict`), or a press of stop (`act/request`), also before its first piece; the model stops writing then, and what the voice still has is taken back (`withdraw`). How much was heard comes on the talk's one end on `act/progress` (`heard`), or, when that event was lost, its end is read from the world view's `self.last` and `self.passed`. The mind waits for that end while the voice says it is answering the line (`voice/now`), however long the talk waits or lasts; it gives up only when the talk's time to begin is over and the voice no longer names the line. An answer with no words ends the voice's turn with one empty piece. **Words of self-harm** (`hearing/line`'s `harm`) are answered at once, with no verdict waited for. **A line the voice reads a second time** (the speech split) is started once the voice says that reading is over. **A note and a person's line are never answered as one:** a note somebody speaks over is let go. **Each line is answered once:** it waits (`Mind::waiting`) until the voice has taken words for it. A newer line takes along those that wait as its `earlier`, so one answer is to all of them; an older line whose verdict comes later is answered after the newer one, and never cuts it. It waits while a line is being answered or its answer is still being said; a line that waits here itself is answered by nobody, though the voice keeps a place for it (`still_answering`). Words the voice never began are no answer: `mind/decision` says `said: false`, `quiet: unsaid`, memory doesn't keep them, and the line goes with the next one. One that already had something done for it, a timer or a note, isn't answered again, or it would be done twice: the next answer is told what was done and that they heard nothing of it. A look, a move or a read (`is_harmless_twice`) lets no line go. After a forget its words are gone, and whoever called the lamp by it is told that it couldn't answer; one from before a restart isn't answered. **No answer:** whoever called the lamp is told why, by one of the lamp's own lines, and told when the internet is back ([hear-and-speak.md](hear-and-speak.md#when-there-is-no-answer)). An answer to a line without the lamp's name waits out what the lamp is saying of its own, and only while it is said: a remark whose end was told holds no later answer up.

**The stream's talk** (contract 0.33, the Dec 22 build: the talker words every line, so the lamp has one voice). A `mind/moment` ask with a `talk` (`{id, what, answers}`, from `pai-act` carrying out a step's `talk` action) says what is wanted: `what` is what to say ("greet him"), never the words. Its `args` (0.97) are how the stream felt and the moves and light it had in mind: the model is told them as marks it may use, move or drop. Its `args.why` (0.326) is why the thinking picked the skill whose line this is, told as "You do it now because: …". Its `args.looked_up` (0.423) is a look-up of the thinking's own that it tells of: the mind reads the pages on `thought/found` and is asked to tell them as it tells what it looked up itself, without `what`, whose numbers may be an older page's. With no pages there any more, `what` is worded as any other. For the lamp's own remark it may also write only `[quiet]`: nothing is said (`quiet: unsaid`) and the talk is answered taken, so it isn't asked again. Its `args.chosen_us` (0.233) is when the step that chose it began: what was said since, the stream didn't know. For the lamp's own remark both sides' lines since then are told, or from the person's last line on where that came before, each with how long ago it was, and when the thought came among them. While memory recalls and the lamp finds its words, a separate question asks whether the lamp already said it. A clear yes discards the draft and its gestures (`quiet: already_said`). Words of somebody in need are left out of it unless the one who is there is known to have said them. It is worded in the language the person it is for speaks with the lamp. Where no line lately is or may be theirs, the model is told the language the lamp is set to, and to go by what it remembers of them first. Whose each line was is told by the one person in view, whom the lamp's own words are for. The mind words it in one call with no tools, in the lamp's character, with the world view, the time, what memory recalls for `what`, and the stream's awareness. It says it through `speak/say` as a moment's words are said, begun inside the deadline or never, and answers `{taken: [talk.id], said}`. A `talk.id` is said once, and a `talk` whose `answers` names a line the mind has answered is answered taken with nothing said (`quiet: already_said`): that line had its answer there, and one line gets one answer. **Heard is not answered:** when that answer came to nothing (its model failed or came back empty, or the line reached the mind with no words) and nothing was done, the talk goes, so the person isn't left in silence, and once it is said the line has its answer. While the mind is still at the line the talk waits to see, until 2 s before its deadline: 1 s at most, as `pai-act` gives a talk 3 s. A stop, a wait, a cut or a newer line is an answer meant to be silent. With `answers` it answers that person's line: `pai-act` asks it only when `pai-mind` said the line was for the lamp, the mind reads the line's words by its id from the voice's own telling of it (`hearing/line`, the newest 16 with words, let go by a forget, one thing's too (`memory/forgot_one`), and not kept where either can't be heard; one with no words there gets the instruction alone), and the decision is `cause: line` with the line's id. Without, it is the lamp's own line: `cause: moment`, named by `talk.id`.

**A wish from before a forget** (`moment.rs`). The thinking lets go of all it holds as memory forgets, but not of a talk that waits at `pai-act` or is being worded. Its `forgot_us` (0.238) says which forget its step knew of: is there a newer one, the talk isn't said (`forgotten`) and isn't asked for again; comes one while it is worded, it is let go before the voice has it. From then on nothing more of that turn goes to a model either, whichever question it is: all its asks go through one door (`turn_door.rs`). Not so what somebody asked to be told. A skill's line is said too, only without the thinking's reason for the run (`args.why`).

**Its own words beside somebody in need** (`guest.rs`, contract 0.339). They are written whole first. Then the model is asked two things of them, side by side: whether they are of a danger in the room now (`need-danger.md`), and whether they tell how somebody is or what they said (`need-somebody.md`). A yes and a no say them; anything else keeps them, as `held`.

**Its own words with nobody there** (`is_for.rs`). A remark the thinking chose, which nobody asked for, is asked about before it is put into words: is there somebody here it is for? One word, beside whatever else is looked up for it. It is told who is with it, what was said lately and the wish. Only while nobody is there by the world's own word (`here.someone` is false) and nobody is in view, also not across the room: with somebody in view, or for the minute after somebody unseen talked with it, that they are there is no question, and while the eyes can't tell nobody asks. Beside it one question of the wish alone (`harm.md`): does somebody get hurt, or something burn, flood or break, if nobody hears it now? A yes says it, as a danger is for everybody. With no it isn't said or worded, and the thinking is told "not said: nobody is here it is for" (`nobody_it_is_for`). With no answer in time it isn't either, and is told as that (`no_verdict`): nobody has said then that nobody is here. What somebody asked to be told, answers and skills' lines aren't asked about. Before, the talk was told only at the end of how to say it that it may stay silent, and it put 68 of 68 remarks to an empty chair into words; this question kept back 62 of them (28 December, #13038).

**Its own words beside a talk of others** (`guest.rs`). Whom a line was said to is known a second after it, when the thinking may have chosen a remark already. While the lamp finds its words, the mind asks whether the conversation is still going on and whether the thought it chose must be said right away. Each question gets the lines since anyone last spoke to the lamp (`world/state`, `happened`), who heard each and how long ago. The question whether the talk goes on has each as "said 46 s ago, to another person", and below them how long ago somebody's newest words were heard (`Talk::goes_on`): a line whose words nobody has judged yet counts, the lamp's own voice and a sound no person made don't. Words newer than that since the first question are a change too, and both are asked again. Told only "46 s ago, to another person", an old line may be read as a talk going on: a skill's line was kept back three times on Finn with nothing said since (31 December, #13317; suspected, not yet counted on a model, `tools/brain-counts/e23-repeat`). The other questions are told the lines as before. Where somebody is in view to whom the lamp has said nothing since they came, a third question goes out beside the two (`guest-hello.md`): would it be strange not to say this to them now? It is told how long ago they came, near or across the room, turned to it or not, talking themselves or not, and of each line whether it was theirs or nobody's in view, where the eyes know. With nobody in view near it, whoever a look alone knows, by an arm at its desk (`here.looked_us`, contract 0.580), is told of as "at the desk", and nobody else then, until the lamp has said a word. A hello has its moment, and a minute later it is odd: whether it can wait is yes for any hello, so in an office, where somebody always talks, every one was held. A yes lets it into their talk as a remark, never as a warning, and tells the voice so (`beside_talk`, contract [0.581](contract/0.581.md)), which else would hold it for that very talk; an answer the lamp waits for from somebody else still comes first. When the draft is ready the mind checks the room again. If a line, its time or its listener has changed, it asks both questions again using the finished words. It also uses the words directly when there was no initial thought to check. If the thought could wait and the conversation would keep the lamp quiet, it checks the wording once more within the same deadline; without an answer to that, what it knew stands, and the remark waits for the end of their talk. For example, “mention the pan” might become “The pan is on fire!” A repeat already ruled out stays unsaid. Words already cleared to speak skip this extra check. With no conversation to weigh, it skips both. An end to the conversation or a clear need to speak now lets the words through. Otherwise the lamp withholds the remark and its gestures (`quiet: others_are_talking` for a conversation that continues, `quiet: no_verdict` if an answer is missing or unclear; so too where nobody could tell in time whether it had brought this up before, or whether it is their turn. `model_failed` is left for the model that writes the words: on 29 December all twelve told as that had a small question beside them without an answer, #13122). A separate question checks for danger, even on the first remark. A clear yes lets the remark through the conversation check. It goes over what the others are saying, as a warning (`warns`), only if both are so: it can't wait, and somebody may be hurt. Each is asked of the thought and, where that says no, once more of the finished words; without an answer it is a warning. Where somebody may be hurt and it could wait, the finished words are asked about by themselves too (`need-danger.md`): a danger that somebody in the room has just named is one all the same. Where nobody talks to anybody else, whether it can wait was never asked: there both questions are asked of the finished words, after what was said lately, and with two times no “Are you okay?” is a remark, that stands still for whoever begins to speak. Where it is no danger after all it is a remark like any other: what is known of their talk counts for it, and while that goes on it waits for room (until 29 December, #13122, “Who is that?” came in by this door at their next breath). A remark that can't wait and hurts nobody is said by the voice at their next pause. The checks for exact repeats and for the privacy of someone in need still apply. Replies and requested reminders skip the conversation check. **News, and a question of the lamp's own** (`owed.rs`: work that ended or asks something, what couldn't start, a wish it isn't sure of, a photo, a skill that waits for a yes) go through the same two questions, with the words that were written, as their turn comes (`Mind::waits_for_their_talk`). Held back, the words are kept, and nobody is asked again until the others have rested for ten seconds or somebody speaks to the lamp. Once they have rested, a question without an answer no longer holds them: a remark may be let go of, these are still owed. A clear "it goes on" holds them by itself. Whoever said their newest words on the phone may be listening there: news waits until they have said nothing for a minute, unless it can't wait. A television that goes on is no talk of theirs. What somebody set to sound at its time rings then and says what for, whoever talks, and nothing of this is asked while somebody is in need. Until 2 January a guess of the eyes, "on a call", held them instead: beside somebody silent with a headset on it was there in 28 of 100 readings with nobody on the telephone, and would have kept news back for 10.7 minutes of 38 (#13392). Somebody who really is on the telephone talks to somebody else, and that is what the questions are told. **A skill's line that nobody asked for** goes through the same question (contract [0.394](contract/0.394.md)): `pai-act` asks it on `mind/moment` as the line's turn comes, and the words stay the skill's.

**Something new of its own while it is their turn** (`their_turn.rs`). While the talk waits for somebody's answer (`waits_for`, below), three small questions are asked of the thinking's wish beside its wording, side by side: does it belong to what is open (`turn-belongs.md`: a hint, the question once more), would it be too late in a minute (`turn-now.md`), and, once the talk is over (`conversation_open`), do they still mean to answer (`turn-still.md`, told how long nobody has said a word to the lamp)? While the lamp still listens after its question they do, and nobody asks. If it is something else, can wait, and it is still theirs to answer, it is kept back (`their_turn`), and the thinking is told so. A danger (`may_be_hurt.md`) is said whatever the three say. That is asked of the wish, and once more of the finished words, beside the three, and that answer is waited for whatever they say: "mention the pan" is no danger yet, "The pan is on fire!" is one. With no answer to one of them, and no other that lets it out, it is kept back too. What somebody asked to be told once (`asked`, contract 0.433) is asked none of this either: it is owed to them. No clock ends the wait: whoever has let a riddle be has a lamp again that speaks for itself.

**Nothing brought up twice** (`asked_before.rs`, contract [0.380](contract/0.380.md)). The thinking wishes for the same thing anew every few seconds and isn't told of its own words, so it asked a stranger's name eight times in six minutes and spoke of one bag 35 times. So while the wish of a `talk` of the thinking's is being worded, the model is asked which of the lines the lamp has said to whoever is there now was about the same thing, if any. The question about danger starts with that first question. Once the earlier line is known, the model checks whether it concerns the same thing and whether anyone took it up. As soon as both the draft and the earlier line are available it can also compare the finished words for a new subject or a change. Only a subject actually left open uses that comparison. Left open, with nothing changed and nobody hurt, it stays unsaid, and its gestures with it (answered taken, `quiet: asked_before`), and the thinking is told that it has brought this up before and they left it open. Of somebody who has just come nobody is asked: the lamp has said nothing to them yet. For some seconds `pai-world` may take them for one who left just before, by the time alone (`people[].track`); once it no longer does, what they have heard counts from when they came themselves. No answer in time is no leave to say it again: the remark waits. What somebody asked to be told once (`asked`, contract 0.433) is asked none of this: it is theirs, and the lamp's own "I'll remind you" is no remark they left open. Whether the lamp has given them that reminder by itself already, in its answer to their line say, is a question of its own (`reminded.md`): a promise to remind them isn't the reminder. A yes takes it off the list unsaid; without an answer it is said. Where somebody may be hurt it goes out if it is a danger, too: it can't wait (`guest-wait.md`), or it tells of one by itself (`need-danger.md`); without an answer it is one. A small worry, about the stuffy air say, is asked about once. Being one holds back that repeat and nothing else: said for the first time, or with words about something new, it goes on as before, and a danger that only the finished words name is a warning. Where nobody could tell whether somebody may be hurt it goes out as well, unless it is known to be left open already. **The very same words are the same thing,** whatever these questions say: held against any line of the visit, spelling aside, also one that somebody talked into. Then one question decides instead (`same_words.md`), with what was said and happened since: is there a reason to say them once more? Somebody came whom it greets, it happened again, or somebody may be hurt if it stays silent. A yes to "may somebody be hurt?" doesn't skip it. Without an answer a remark waits and a warning is said; right after its own line, with nothing since, a remark is left unsaid without asking.

**A thought from before their last words** (`moment.rs`). A remark waits for the voice behind everything a person asked for, and by then they may have said something the step that chose it didn't know: "are you okay?", chosen while somebody's words weren't clear yet, came a second after the whole answer to them. So when anybody ended a line to the lamp after that step began (`chosen_us`), the finished words are asked about once more: may somebody be hurt? A clear yes is said, as a warning, if it is a danger too, by the same two questions as beside nobody else's talk: “Are you okay?” gets a yes to the first and is none. A danger is said also without an answer to those two. Else it is left unsaid with its gestures (answered taken, `quiet: superseded`), also when no answer comes in time, and the thinking is told that they spoke first and haven't heard it, so it can choose it again. A line whose end nobody told counts for nothing here. What somebody asked to be told once stays theirs.

**Whichever way it goes, the decision tells both** ([0.456](contract/0.456.md)): `about`, the earlier remark, and `taken_up`, whether anybody answered it.

**The sign-in the stream asks about** (contract 0.235). A `talk` whose `what` is `sign_in` is the question whether a person's computer may sign in as the account they approved there. The mind asks `pai-act` for that account only as it is about to word it, since the time for their yes counts from then. With none waiting, or none read in time, it says nothing (`not_offered`). Its decision and its rows are marked `withheld: sign_in`.

**An installed skill that needs its owner's yes** (`skill_yes.rs`, contract [0.385](contract/0.385.md)). Before a skill somebody asked for starts, `pai-control` is asked what stands in the way (`control/skill_yes`). When it needs a yes nothing starts, and the talk is told in `pai-control`'s words what the skill would do. The owner's own yes to all of it is judged as every other (`asked_first.rs`), kept for the files the skill had, and then it starts. Nobody else's yes counts; while nobody is known to be the owner, that is asked first. A skill that wanted to start by itself is asked about once, when the owner is there (`control/skills_waiting`, `owed.rs`), and their yes to that starts nothing. The question and its acknowledgement use a short, stable identifier derived from the full skill name and file digest. Even a 64-character name fits, and the lamp can recognize the same question after a restart. Control still checks the full name and file digest.

**The question about a face from a photo** (contract 0.300, `src/photo.rs`). While `world/state` says beside somebody in view that their face came from a photo and that they weren't asked (`people[].photo`: `to_ask`), the question is due, as a reminder is (`src/owed.rs`). The mind asks the eyes for the name it was added under (`eyes/who`, `photo_here`), and the talk is asked for this alone: to tell them of the photo and the name, and to ask. It waits for a line, a call, or another question that waits for its answer. Once they **heard** it the eyes are told (`photo_asked`); cut or gone before it, it stays due. **Their answer** is judged as for all that waits for a yes (`src/asked_first.rs`, contract 0.320), and only what the person with that very face said is looked at. With a yes the mind has the face kept (`keep_photo_face`), with a no it has it let go: the talk needn't call anything. When it calls that by itself, it is told to ask first.

**Work the stream offers** (contract 0.109). A `talk` with a `task` is an offer of work for the lamp's agent. The model is told to say in a few words what the work is and ask. Nothing is started, and nothing waits: the person's yes is a line of theirs, which the talk answers by handing the work over (`start_agent_task`), knowing what it asked from the lines before. On a lamp with no agent the talk is said without its offer; one that is nothing but the offer (`MindTalk::OFFER_TASK`) and answers nobody stays unsaid (`quiet: not_offered`).

**Who set a reminder.** The talker compares the setter of each item with the people in view.
It tells the model in words whether it sees that person, sees company or cannot tell. World can also
say that somebody spoke out of view. This goes with the list, with a reminder due while somebody asks,
and with each item the lamp announces together. The talker checks again when given the turn. Words
prepared earlier that nobody heard are rewritten if the company changed. The model chooses how to
put it. The reminder still rings on time, even in an empty room.

**A due reminder or timer** (`owed.rs`; contract 0.177, 0.209) is a talk the mind itself asks
`pai-act` for, at a person's rank. Its words go to the voice as a talk, in as many pieces as an answer of that length has, so its end says
how much of it was heard (`heard`). A newer line doesn't drop it. **It waits for whoever speaks and for the end of the sentence that sounds,
and for no answer that hasn't begun,** also none made knowing that it is due: "is my tea ready?", said just then, gets "Your tea is ready."
first and its answer behind it. One made knowing it that is being said already is let finish, as it may have told it. Until 30 December it waited for each such answer, and with somebody talking all the while it came 21 s late.
What came of work still waits for an answer made knowing it. The journal says where that was held back and
behind which line (`HeldBack`): `what is due isn't offered yet`, or `gives its turn back`, before its words or with them written, as `the
answer to LINE, which was told of it, goes first`, or `the voice has an answer to say first`; the decision is `superseded` in each. Cut, it is asked again, and the model is first asked, by the words that were heard, whether they have had it: a yes ends it, anything else tells it. So it is after an answer made knowing it ("Yes, it's ready!"), once that answer is over. Words nobody heard any
of are said at the next ask as they were written, however often that is, but not past a forget or a mute. They are written anew only
when what they tell is another: one more is due or one less, its words or the company have changed, some of it was heard, or a hello
in them was said meanwhile. Words that come after their turn is over are kept for the next, which waits for them; a timer or a reminder
doesn't wait, and is said in the plain ones. While the voice's own service is away
(`voice/link`), the plain words are said, which it has rendered already; so they are where the model's words had no sound in them
("…"): the voice came to their end, and nobody heard a thing. Until it was heard to its end, a line's own call
is told that it is due, so "is my tea ready?" has an answer. Once the voice has its words, that call is told that they are being said
before its answer, and which they are.

**When a wake-up call goes unanswered**, the speaker's completion time and the time the person set
travel on `talk/state` as `rang`. A cut or an unheard call leaves no such record. The original
reminder is acknowledged as usual. If the thinking chooses to call again, the talk checks the same
completion time against its own record and `world/state` before wording the call and again before
speaking. It can use that record once. The second call has no schedule entry to set it off again.

**What a function tells.** Every function's text stands before every line somebody says, and the model weighs all of them.
So each says what it is for and the limits of its arguments, once. What an answer means is told with that answer: a stop's
code comes with its sentence (`tasks::after_stop`), so work that goes on isn't told as stopped. What two
functions share is told whole at the first, a list that is already in the talk (its acts) isn't told again, and a long one
(its voices) is read with `status` when somebody asks.

**What the lamp does itself at a time** (`yours.rs`; contract [0.382](contract/0.382.md)): "at seven, look up what's on at eight".
The functions that set a timer or a reminder have `yours`, for when it is the lamp who does it then. Such a call goes to
`schedule/call` (`set_yours`) from the mind itself. Come due (`yours` on `schedule/due`), its words are answered as the
line of theirs they are, with every function a line has. It begins only while nobody speaks and nothing is being said,
gives way to a newer line, and what came of it is told as any answer is. The line has when they asked and for when, the time
now, and whether whoever asked is there. Was the lamp shut or off at that time, it does nothing of it, says that it missed it once whoever asked is there, and asks:
a light for ten at night is no wish for the next morning. `pai-schedule` is told once that answer is over
and what it looked up was told. If the lamp restarts in between, it reports the missed job.
If an attempt fails or ends empty without an action, the lamp tells the person what it couldn't finish
through the reminder channel. A silent action still counts. The model can explicitly choose `[quiet]`
when the request calls for nothing, as in “if I'm still at the desk” when the person has left.
A stop ends the job. A mute before the lamp could do anything leaves it pending.

**A long talk makes room for it** ([contract 0.401](contract/0.401.md)). The speaker can prepare
a line somebody asked for, or one a part of the lamp needs to say, while a story plays.
Once that line has sound ready, the speaker waits for the end of a sentence, plays the line
and continues the same answer. Its marks and its place in the sound stay with it.
The mind marks an answer that must stay together with `unbroken` on its pieces. This includes
an answer to words that may mean harm and one that ends with a place to turn.

**What came of a person's work** (`owed.rs`; contract 0.261) goes the same way, with the same code: `tasks/progress` has the number
of its last word (`untold`) until `tasks/work_told` gives it back. To whoever asked, its end and the list of work say on which computer it was done (`on`), and none for what never began. It is asked for once somebody is there to hear it, and not into
a talk of theirs with somebody else. The talker checks the faces in view and World's `here.heard_us` with `here.someone` when asking for the turn and when it begins.
A visitor alone cannot take someone else's news. In a private room (`PAI_PRIVATE_ROOM=on`), someone the lamp cannot
identify can still hear it, including a person who spoke from beside the lamp and has since fallen silent.
Outside a private room, when nobody knows who asked, it says only that work is done, failed or waiting. Of a long result the topic has the beginning alone, so the mind reads the whole
from `pai-tasks` (`tasks/read`) before it is worded. "Read me the whole list" is answered from there too: while there is more of a
work of theirs to read, the talk's model has `read_work`, by the work's number (`work.rs`). Who asked for the short of a long result, and the model has no words for it, hears that it is done and that they can have it read, not all of it. A result they asked for word for word that was cut goes on with the sentence it was cut in, as an answer does. Work that failed before its agent had it has no words: `why` says what stood in its way. Work nobody can tell of whether it began (`unsure`, contract [0.281](contract/0.281.md)) is told as that, never as failed.
That they asked to be told as it ends ("let me know when it's done") is a part of `start_agent_task` (`tell`, contract
[0.363](contract/0.363.md)) and stays with the work.

**When work is offered.** `start_agent_task` is offered only while an agent can take the work: the lamp's own default engine
is ready (`tasks/engines`), or a computer of theirs is online with an agent there (`tasks/targets`). Work that names no place
goes to a remote default first (`pai-tasks`' `goes_to`), so with one set the lamp's own engine doesn't count: that computer
takes it, or another one online that they can name.
`web_search`, `stop_agent_task` and `sign_in_computer` stay offered either way (#13122). As `start_agent_task` comes and
goes, it stands after the functions that are always offered, so those before it are sent the same, byte for byte, and a
service that keeps what it read of the front of an ask reads them once (#13151).

**What a stop came to** (`tasks::after_stop`). The code `pai-tasks` answers with comes to the talk with its meaning in
words, in `next`: that it has stopped, hadn't begun, was over already, goes on where the lamp can't stop it, or that
nobody knows yet. A code without a sentence of its own is told as not known to have stopped. Work the lamp can't place
(`asked_by: somebody`) is said to be for somebody, never theirs.

**[Coming back to news.](contract/0.310.md)** The talker tells the model how long the listener was away and how long they have been back, when
`world/state` knows both. It includes the last words heard from the lamp in this stay, so the model can judge
whether they have already exchanged greetings. The [thinking](thought.md) knows that this turn includes
the greeting. Work for that listener and timers already waiting can go in the same reply. Each keeps its own receipt.
An alarm that rings on a lamp put to sleep takes no such news along: it waits until the lamp is awake.
For each additional item the mind checks what the person actually heard, including when they cut the lamp short.

**What an agent asks them** (`ask_person`, contract [0.312](contract/0.312.md)) is told in the same way, to the letter
(`tasks/get_observation`, by the question's own number), and only to whoever gave the work: while
another is there and they aren't, it waits. Whoever gave it from out of view is known by their voice (`Speaks`, [0.505](contract/0.505.md)), where that is known for sure (`sure`, [0.548](contract/0.548.md)): heard
last in a private room with nobody in view, they are asked, and that voice answers. Where the lamp can't tell, it says once that a question is
waiting, and nothing of it. An answer goes to the agent word for word, by `pai-act`, and the talk is told what it was.

**A computer agent that needs a reply** marks its question for `pai-tasks` ([0.485](contract/0.485.md)).
The talk reads `waiting` with the agent's words. It asks the person what the agent needs, including what a yes would do.
Only an unmarked final message needs the extra check of whether it was a question when somebody replies.
A prompt on the computer's own screen is answered there.

**What waits for their answer** (`asked_first.rs`) is one list: what an agent asked, and what the lamp asks before it does it (contract
[0.320](contract/0.320.md)). Once they have heard a question, each line of theirs is looked at for the answer, beside the talk's own
(`their_answer`), by a question of its own to the model (`they_said.md`): is it a yes, a no, a change, an answer or something else? It is given the last they
heard the lamp say, so a yes to something it asked since, or to a question's first words, is none. With two open, a line can answer the one they were asked
last; the one before stays open, and the talk is told to ask it again once the other is settled. For what can't be undone, and for an agent's question, a yes is
followed by one more question of its own (`heard_all.md`): is anything in what will be done (`Asked::will`) that they weren't told since they were first asked?
Then nothing is done, and they are asked again with the rest.

**What the talk waits for** (`asked_first.rs`, `Waits`, contract 0.388) stands beside that list: in a game it is somebody's turn, or the lamp has to know something for what they asked. After each answer to a person that was said whole, the model is asked by itself whether what it waited for is over (`waits_over.md`), told how it began (by the last words alone "Is it a bird?", "Yes!" was the game won), and what it waits for now (`waits_new.md`, or `waits_still.md` while the game goes on, which says too what they know so far: "their next guess" alone, after "Yes, it is!", read to the thinking as the end). Nobody waits for these two questions. It is told on `talk/state` as `waits_for`, and through the world to the thinking, which spoke into 17 of 70 moments of games, 13 of them while it was their turn. While somebody else is known to be there without the one it waits for, it isn't told: it isn't their turn. The same while nobody is here: who went for a glass of water goes on with the game. It ends when the model says so, with a forget, and with words that may mean harm: with these two a question under way is closed at the model too. A question that failed says nothing of it, and it stands.

## Its rules

Checked in code, before any ask, never left to the prompt ([the twelve rules](brain-v3-rules-in-code.md)):

- **A stop ends the acts too.** Once the answer is cut (the voice hung up: a person talked over the
  lamp, said stop, touched it), no act is asked. Nor is one once a newer line came, unless the
  answer's words were heard first and the newer line doesn't take it back: then the acts those
  words promised are asked (step 1).
- **A newer line under way holds the acts.** While the voice has a line newer than the answer's
  that may yet be for the lamp, the answer's acts wait. The line is `hearing/turn`'s, and whom
  it was said to is its settled `call/verdict`'s, by the line's id (`held::Calls::said_to`, contract 0.290):
  - **not said to the lamp**: the acts are asked at once, as the voice then says
    the answer in that line's place;
  - **said to the lamp**, a stop and a "wait" too: they wait until that line reaches the mind and supersedes them, or the
    voice lets the answer go (a cut), so none is asked, however long the voice waited for a name;
  - **ended with no words** (room sound; `hearing/turn`'s `words`, contract 0.78): they are asked at
    once;
  - **no verdict yet**: they wait while the line is open, and 4 s past its end, the voice's final
    and its wait for a name after the words (2.5 s, up to 3 s): then they are asked.

  **A round of only acts, heights and stops (`act`, `set_pose`, `stop`) never waits**: asked twice,
  the body plays one again and nothing is set twice (on 23 Dec a look asked for by voice came 14 s late,
  behind an 11 s line of room sound). **Nor does a look on the web (`web_search`)**: the answer says that
  it looks, the same look asked again in the same words is that look (`Mind::looks_already`), and a
  newer line already under way as it began that comes with words, a no or what they went on to say
  ("I mean Hanoi"), lets it go before what it found is told, as for an answer's acts: that line has a look
  of its own. A line begun after the look takes none of it back. On 29 Dec three of four look-ups on the test lamp waited
  1.7 to 2.8 s on a newer line with no words before `pai-search` was asked.

  Still under way after 15 s (a television, a fan), they are asked, as a person speaking over the
  answer would have been heard long before. The voice reads an answer on past a line of room sound
  or one held back ([not-speech.md](not-speech.md)), so without this a person who says it again
  ("set a timer", heard nothing, "set a timer") would get the first answer's act during the second
  line, and then the second's (Reviewer 1 and Brain Mind on #12151; `NEWER_LINE_WORDS_WITHIN`,
  `NEWER_LINE_WAIT_MOST`).
- **No hold is read here** (`gate/hold`). Every act in answer to a line is the person's, and no scope
  holds one (contract 0.9, 0.10), so a person's turn is never held in part. What the lamp says or does
  by itself is weighed by the part that begins it.
- **Only the lamp's own settings reach the model** (`rules::lamps_own`): what `set_setting` has, the asker's own face, its light, its timers and
  reminders (`pai-schedule`'s). Nothing else (a send, a task, a forget, a rename) is given or asked as a setting.
- **No service may use the chat door.** Lines come by `hearing/line`, and typed ones by a socket that root alone may use (`typed.rs`). On Linux the chat door finds its caller as the kernel names
  it (the socket in `/proc/net/tcp`, the process holding it, its cgroup). A caller inside any
  systemd service gets a 403. So does a caller in no service (a login session) where systemd runs
  the host, as on a lamp. It is taken only where no systemd runs (the simulator's container, a
  developer's machine) or with `--login-callers`, which a test on a systemd host
  passes and the lamp's unit never does. `mind/hear` and `mind/moment` take their units by the bus's writer lists.
- **No words leave it but the answer.** The decision, the journal and every topic carry ids,
  codes, counts and times only. A model's failure is logged by the client's short code.
- **Every id is new across restarts** (contract 0.2): `<kind>-<start tag>-<n>`, the start tag the
  wall clock's milliseconds and the pid. A bus server answers a repeated call id from what it kept.
- **A skill's arguments are facts only**: numbers, yes or no, short names. A thing remembered is
  words and no actor's act, so it never appears in the decision.

## Its times

| What | Time |
|---|---|
| Memory's recall on the answer's path | at most 400 ms (the bus call 350 ms), then answered without it |
| The model's first piece | at most 8 s, the request included (a ceiling: the target is a first word at about 2 s, decision 7) |
| Each later piece | at most 10 s |
| An actor's answer to an ask | at most 1.5 s |
| A round's acts' outcomes | waited for together, at most 1.5 s (a motion's 0.3 s while nothing was heard), before the words after the acts |
| A claim | holds 10 s |
| A moment's first words | ready inside `deadline_ms` less 150 ms and taken by the voice inside `deadline_ms`, both counted from the ask's stamp on the bus (`pai-act` sends 3,000 ms, less any time the ask waited in its queue) |
| A moment's words begin | within 3 s (`start_before_us`), all of them in one ask when the rest is written within 0.5 s of the first (`WHOLE_WITHIN`); a slower rest is a second ask, within 8 s as the first still play; kept by the voice at most 10 s |
| The stream's answer to a person's line begins | within 8 s, in a pause of the room's talk ([speaking-first.md](speaking-first.md), "Asking on the bus"). One the voice had no moment for is asked again, the same words, until it is heard: it ends with a newer line for the lamp, a stop, a mute or a forget, with nobody there, or once somebody is there who wasn't as it was made (in a private room it stays). Meanwhile the lamp may ask to say something else |
| The model connection | one over HTTP/2, which the talk and the questions beside it share (HTTP/1.1 where the service has no other); left for a new one when an ask on it fails or gets no answer; asked by HTTP/2's ping whether it is there once an answer is awaited and nothing came for 1 s, and gone if that has no answer in 2 s: an ask not answered yet then goes out once more on a new one; read to its end after `[DONE]` (at most 2 s) so it is kept; opened again ahead of a line when the world view shows someone just come, a conversation open or a line being said (from its first word, as the voice does), after 20 s idle |
| A request on the chat door | whole within 5 s, head at most 16 KiB, body at most 256 KiB |

Each line's journal line says how it ended, when its first words went and when it ended, in ms. Where it had no word it
says whether the model chose to stay quiet (`quiet was chosen`) or wrote no word (`no word came`). It
then gives each ask of the model: when it was asked, when its first words came (or its acts, when it said
none before them) and when it was done, all counted from when the line came. The acts are asked once an
ask is done, so a slow answer says whether the time went before the first ask, in the model, or in the
acts between one ask's end and the next. An ask's time includes opening a connection when none is warm.

An answer ends as soon as nobody waits for it, its thinking too: its stream alone is closed, the others on the
connection go on. One whose first word was all that was wanted is read to its end for at most 2 s. Some questions
nobody gives up, so each says what it is and the most tokens its answer can be (`model::Ask::of`): past that, or cut there
by the service (`finish_reason: "length"`), it is no answer, and no call in it is given on. The journal names
each that ended so by its question, without anybody's words.

A second journal line, `reads for <the line's id>`, says how long each read before the first ask took:
the world view, the time, memory's recall, the settings, the lamp's own lines and what was learned about whoever speaks. They run at once,
so the slowest one is the wait. It holds times only, never what was read.

`memory for <the line's id>` parts memory's own: when what the line's words find was there, and when
the second answer was, which has what its meaning finds too, or that it wasn't in time and the talk went on
without it. It doesn't tell whether memory looked by meaning: one that can't answers all the same.

## The model

The fast model the voice's second route asks, from the same settings file (`--second-config`, the
voice's `second.json`): DeepSeek through the relay, thinking off, at temperature 0.3, when the
settings name the relay; otherwise the configured `llm_*` chat. A small streamed chat client of its
own (reqwest, rustls with ring). The settings and the key are read as
the voice reads its private files (not a link, owned by this user or root, not open to others,
small); a file that doesn't parse is named by line and column, never with its contents. Plain
`http` only to a loopback address, for the scripted model.

**What is the same stands first.** The lamp's own service is sent the talk's system message in two: who the lamp is,
then, in a second one, what it remembers and what is so now (the room, the time, what was said). A moment's words are sent the
same way, who the lamp is first. A service puts the functions
behind the first, and reads anew all that stands after the first change: with one message that was the functions too, most of
what the talk is told, at every line. What it remembers is in the second, as it moves with who speaks and as the day's notes
grow. The functions that come and go from line to line (an app's own, `read_work`, `ask_who_set_you_up`) stand last, after
those that stay: on 29 Dec, functions that grew from 25362 to 25695 bytes between two lines left 896 fewer tokens known from before. While several people's lines wait, the functions that act for one person still name
those lines, so they change too. No word of the
system message is changed or moved, and `known from before` in the journal shows what it saves. A person's own service, which may refuse a
second one, is sent it whole.

**The relay's nearer server** (`relay/near`, contract [0.309](contract/0.309.md), `pai_ipc::near`): while
`pai-cloud` says that the relay has one for the talk's model, the lamp's own model is asked there, on a
connection of its own, which the warming opens too. When it gives no answer's head in 2 s (`NEAR_HEAD_WITHIN`:
on Nova the talk's heads came at 1181 ms p90; the warming keeps 4 s, as it connects too; with 4 s a dead one held a line's headers to 5812 ms, #13112), no
connection, a 5xx, or a 401, 403 or 404, the same ask goes to the relay's own address. One that breaks
off an answer it began loses that one. **After an answer that stopped midway it keeps its place:** it had begun, so it is there.
**After no connection, a refusal or silence it is left only until it answers one:** the next questions go to the relay's own address, and
beside them the nearer one is asked the same, one at a time, as with the next model below; and if it has answered another question since
the silent one was asked, nothing goes past it. Given up for up to ten minutes at each silence, it sent 91 of 100 questions the longer way for two hours, and each answer took about twice as long
(29 Dec 2026, #13122); at one lost connection, 296 questions in nine and a half minutes (31 Dec, #13392). Only the relay's own address gives way: never the person's
model, nor an address the settings pin elsewhere.
It stands for one route, the talk's, whose address ends `/deepseek`: a model on another of the relay's routes, as our Qwen, is
asked at its own address (`near::is_the_talks`). The check at the start goes where an ask goes, and names the model behind too.

**The next model** (`ChatModel::then`, contract [0.422](contract/0.422.md)): the stream's model, by its line in the
[door](../deploy/robots/lamp/models), stands behind the lamp's own. A question the lamp's own gives no answer to is asked of
the next at once, the same messages and functions, with the next one's own name and fields: refused with any status, no
connection, no head in 8 s (`FIRST_WITHIN`), or broken off before a word of it was handed on. An answer already begun is
never asked again. **A refusal is kept**: one that says that the
lamp may not ask at all or not now (401, 402, 403, 404, 5xx), and not what was wrong with this question. A 429 isn't kept, as it
may be the usage limit. The questions after
it go past that model at once, the talk's and the judge's, and beside them it is asked the same, one at a time, until it takes
one; then the next question is its own again. On the lamp it had been asked 352 times in twelve minutes of an outage, about
0.3 s each and three to four of them an answer (27 Dec 2026). **So is silence**, no connection or no head in 8 s, unless it
has had a word on another question since this one was asked: then one question was lost, and it is there. Until then each question
waited anew: 83 in under four minutes, 8 s each, as the network went (29 Dec 2026). There is no clock in it and no count that
decides. With no other model there it is asked each time. One refusal stays as it is,
the usage limit (`usage_limit`), which the person is told. The judge asked on the talk's model (`--judge talk`) is asked
alone: when that gives no answer the judge's own model is asked at once, in the words counted for that one
([call.md](call.md)). What is different with a model stands in its line of the door (`door::Manner`), and no
code knows one by its name: `call:web_search=look_up_web`, since that route's server keeps `web_search` for itself and would
search past `pai-search`, so the function has another name there and its call is read back as ours; `behind=/no_think`, a row behind the last
thing said wherever functions are offered, since with its thinking off it else writes its thoughts as the answer now and then;
and `look_back=off`, for
a model that isn't asked what its words left undone. `mind/decision` names who answered in `models`, and the journal says each time one gave way.

**What its words left undone** (`undone.rs`): once an answer is out, the model is shown what it has done and does the rest it promised. One that chose silence (`[quiet]`), and did nothing or only stopped, promised none: behind a "stop" a look took a reminder away unheard (30 December). Before
that the model that thinks first is asked whether they count on the answer (`counts_on.md`): on "Shall I keep that?" nobody does, on "Let me
look." they do, and on "Sorry! Is this better?" too, which says that something was changed. Only a yes brings the look. Where that one fails or has said neither within 3 s, the talk's own model is asked the same. With
no yes or no from both the look is left out, as with a newer line, and the next line is told what was done. What a
look did isn't told again, but where the answer had no word it is: nobody had heard of it. The journal says of each
answer whether they count on it, and how its look ended: what it called, by our functions' names and with what was left out of it, nothing left
to do, a newer line, not in time (3 s), or that there was none, and why.

**Who asks about before** (`about_before.rs`): "What did we decide about the logo on Wednesday?" Left to the talk, 3 of 40 such questions were looked
up and 20 answered all the same, some out of nothing (our Qwen, 2 January). So a question of its own goes beside the talk's request, of the person's words and
the dates of the last week (`about_before.md`, on the model that thinks first alone): do they ask about before, and from when? It goes out as the answer is
begun, also where nobody knows yet whether the line is the lamp's: after that it would come behind the first word. Nobody waits for it. With a yes before the talk's first word the mind itself calls `recall`, by their words and by the days they name, lets the answer begun
meanwhile go, and the talk answers from what came, told that what stands neither there nor above isn't known. An hour they name isn't searched by: each line found has its own. Days that memory would refuse (a whole
month) are left out. With a no, a later yes or no answer within 3 s all is as without it. The journal says what came and after how long, never a day.

**Who wants not to be heard** (`unheard.rs`): "Stop listening for a while, this is private." Left to the talk, the lamp said "Okay. Ears
shut." and stayed awake. So a question of its own goes beside the talk's request, of the person's words alone (`unheard.md`, on the model that
thinks first alone): do they want the lamp not to hear them from now on? **Behind a yes a second one** (`unheard_sure.md`): is it said to the lamp,
about its own ears, and for now? Both yes, and it sleeps. One question alone lost wishes or slept on "Give me fifteen seconds.", with the timer set
beside it. **A yes to the first alone is a doubt:** nothing is done, and the look back at the answer is told that they may not want to be heard; it has the
whole talk before it, and shuts the lamp's ears with `go_to_sleep` or leaves them open; where nobody counts on the answer that is all such a look may do. The look doesn't wait for it: a doubt that isn't known by then is let go, or whoever speaks next would wait for a question that hangs (2.5 s, Welcome on #13470). In a line called by its name it goes out as the answer is begun, in any other once the
line is known to be the lamp's. Nobody waits for it. With a yes before the talk's first word the mind itself calls `go_to_sleep`, lets the answer begun meanwhile go, and the talk answers from
what the call gave back. With a later yes the lamp sleeps once that answer is over, whatever it said, and what they say until then counts as after
any wish to sleep ("no, stay with us"). Each line has its own question, and a yes to a later one counts while an earlier line's is still out:
"What's the time?", "And stop listening for a bit." Behind the mind's own call the answer isn't looked back at, and what a look already on its way finds waits
for the question and is let go with a yes: after "Mute your microphone" it had muted the speaker, for when the lamp is awake again. With no yes or no within 3 s nothing is done, and the talk may still say that it doesn't hear while it
does. The journal says what came and after how long, and `mind/decision` that the lamp sleeps for it (`sleeps: unheard`). Not asked: a wish for later ("don't listen when my mother calls"), which nothing keeps for
them yet; and a line that also answers what the lamp had asked ("Yes, send it, and then don't listen for a while."): that is done, and the rest
is left to the talk.

**A no to what it does by itself** (`a_no.rs`): "How about a sip of water?" "Not today, thanks." "Okay.", and an hour later it asked again. The look
takes that for an answer to the offer and finds nothing to do. So where it did nothing, or nobody counts on the answer, one question more is
asked, of the words alone (`a_no.md`): do they tell the lamp to leave this for today, to stop it for good, to do it again, or none of these? The word
turns the skill off (`turn_skills`). It is asked only right behind a skill's own words. What brings a skill back is the talk's to hear: asked here, "Say
that again, please." was taken for it. One part of a skill alone it can't tell; that stays with the talk.

**The person's own model first** (`--own-keys`, the unit gives its credentials, copied
from `/etc/pai/voice/own`; [own-keys.md](own-keys.md)): with a model key from the app in that folder, every answer is asked of
the person's model, with the fields the voice asked it with. The unit's copies
are made as it starts, so the keys helper restarts it when a model key is given or removed, at a quiet
moment and just before the voice. The lamp's own model
answers when there is no key, when the files can't be read, and when the person's gives no first
word: refused, down, an empty answer, or no answer's head in 4 s (`OWN_HEAD_WITHIN`). An answer
already begun is never asked again. Its health is the part `mind-model`, a warning while it fails.
The journal names the service and why, never the key, the
address or a word. The stream (`pai-thought`) keeps the lamp's own model.

## Running it

    pai-mind --bus-root /run/pai-bus [--listen 127.0.0.1:18454] [--second-config FILE [--key-file FILE]] [--models FILE] [--own-keys DIR] [--skills-dir DIR] [--judge stream|talk] [--login-callers] [--clock-file FILE --boot-id ID]

Its unit, `deploy/product/pai-mind.service`, runs it as `pai`, not root. The voice's `second.json` and
its key in `/etc/pai/voice` (root's alone) reach it as the unit's credentials (`LoadCredential=`,
systemd's copies that only its user reads, made as it starts): `--second-config` names the copy of the
settings and `--key-file` the copy of the key, in place of the file the settings name. The person's
own model keys come the same way, one credential for each file, with a blank one where the person set
none. Every program that checks who it is names `pai-mind.service` as `pai`.
On a lamp whose mind ran as root since its last reboot, the unit first gives the folders of `mind/hear`
and `mind/moment` to `pai`, as only their owner may listen there. The other way has no such
step: a lamp put back to a build whose mind runs as root answers no line until it is rebooted, or, by the same
rule (not yet tried on a lamp), until the folders are root's again: as root, with the mind stopped,
`chown -h root:root` on `request` and `request/subs` of both, then start the mind. No released
build has a root mind; only the team's test lamps can meet this. `pai-sim run DIR --brain`
starts it on the virtual lamp ([brain-v3-try.md](brain-v3-try.md)).

## Was it said to me?

Whether a line was said to the lamp is a short question of its own (`mind/src/for_me.rs`), at temperature 0. With `--judge talk`, as the product's
unit has it, the talk's model is asked, in the words of `for_me_yours.md`; the stream's, in those of `for_me.md`, without that, where the sound was like "stop", and where the talk's gives no answer. The judge asks it of each line with words that
no name and no hand called, once the line is over ([call.md](call.md)). The talk's model is asked the same of the words so far,
while they still speak, for the light alone ([contract 0.399](contract/0.399.md)). It is told who is in view, how the one who spoke stood to the lamp, what
was said before, the lamp's own words too, and the line, with what the lamp itself was saying as it was heard
(`voice/saying`, [contract 0.356](contract/0.356.md)). While the lamp waits for an answer (its last words were a question,
said to the end, and nobody has said anything since), the stream's model is asked beside it whether the line answers that (`answers.md`), with its question and how long ago it was. Where it had answered somebody and the talk is still open (`conversation_open` of `world/state`), it is asked instead whether the line goes on with that talk (`talks_on.md`), with what they had said to the lamp, its answer and how long ago that was, also behind something the lamp added to its answer of its own accord: a friend tells a thing in more than one sentence, and the second has no name in it. "My cat died this morning." "Oh no. I'm so sorry." "She was sixteen." went to nobody, with nobody else in view (29 Dec). So is a line said just after its words, before the room's list has them: in an open talk they are an answer to the newest words of somebody in the list, a story it tells too, and the line behind is asked about as going on with it. Until 31 Dec only a question was, and the second line into its own story was taken 9 of 20 times (#13321). Once the talk is over, what follows by day is mostly a murmur out of a meeting: 24 of 24 on 28 Dec. What it said unasked and asks nothing is waited on by nobody. Whoever speaks next has answered, or has gone on with something else. What somebody begins to say after the line itself changes nothing for it, also when it is asked about once more with its better words. A yes
makes it the lamp's, whoever else it was taken to be for; what is taken for the lamp's waits for nothing. Among six to choose from the
talk's model gave 16 of 40 such answers to somebody else (28 Dec). When the start of the line sounded nearly like the
lamp's name (`name/heard`, under 0.9), it is told how near, and that a name at the start of the words may be its own, written down wrong, or somebody's name like it.
When the stop model heard a stop in the line (`stop/heard`) and its words name none, it is told that the
sound was much like "stop" or "wait", that the lamp went still for it, and that the words may be written
wrong. Then it may answer `stop` or `wait` too, and `pai-mind` says that verdict. It is told what those two mean: a stop
or a hold is all they want, and a line that wants more ("Wait, what did she say?") is `lamp`. While the lamp was speaking it
may also answer `own`: the words were the lamp's own voice, back by its microphone. Of every other line heard over its voice
that is asked by itself, beside the first question (`own_words.md`): what it was saying, whether that sentence is a
question, also when the rest of it wasn't said yet, and what the microphone heard. Only a line taken for the lamp's waits
for that answer, and a yes makes it `own`. A sound like "stop" over the lamp's
own voice that stands in no line gets two questions of its own, side by side. What did they want of the lamp (`stop_word.md`)? That one
sees only the words that aren't the lamp's, cut out by comparing the two texts, and may call them a `scrap`, a greeting or a piece of a sentence that asks for nothing: so a reader most often writes the lamp's own voice. And was it the lamp's own voice (`own_word.md`)? That one is
told what differs, and whether the ears had noticed somebody speaking. The arm stands still until it is known, so that nothing was wanted settles it at once. Everything else needs both. "It was said to the lamp" is true of "Lamp, stop." and ends nothing. When the ears find a noise likelier than speech
(`person_sure`, [contract 0.306](contract/0.306.md)), the judge hears how likely a noise was and may answer `nobody`.
The question about noise came from the lamp hearing its own motors as words (core-loop-m2, 26 Dec). When the ears
favour speech, give both the same chance or have no result, the ordinary question stands. A late result only
changes the question if it adds, removes or changes the evidence for noise. Voices are told as "voice A" and "voice B",
never by an id or a name. With `--judge talk`
in the unit the talk's model is asked, in the words of `for_me_yours.md`, once ([call.md](call.md), rule 3).
The stream's is asked the rest, and this too where the sound was like "stop". Whether it was the lamp's own voice (`own_words.md`) goes to the one that
is asked the first question.

`Heard::of` fills it from the line and `world/state`: all that `happened` still tells was said before
the line. A line of self-harm (`care`) and the answer to it are told too, as the stream is told
them: without them the next line of such a talk was mostly taken as said to somebody else (#12831).
The voice's own line of care has no words there, so it is told only that one was said. A face that was lost and found again is the same voice. How they
stood is told only when it is known whose face spoke; with no known face, the line is "somebody"'s.

The model answers with one word: `lamp`, `person`, `phone`, `self`, `pet` or `radio`. The first whole
word counts, and only `lamp` is a yes. Any other word, an error or an answer cut short is no answer,
which is told apart from a no. The journal has the answer as a code, with the line's id and how long it took, and never a word of what was said:

    pai-call: line h-1.2-3 was said to: Person (asked, 310 ms)

Where it was asked beside that whether the line answers what the lamp had asked, the same line of the journal says what came of it: "the judge
said Person, but it answers what the lamp asked", or "it doesn't answer what the lamp asked".

The address and the model are the stream's own line in the robot's door (`--models`, `/etc/pai/models`), and the key
is the mind's (`--key-file`). `pai-mind` runs as `pai`, so an owner's `/etc/pai/models` has to be readable by that user (mode 0644):
with one that only root can read there is nobody to ask, and `pai-mind` says so in its journal as it starts. With either missing the question has no answer, and only the name and a tap call the lamp.
A line of self-harm is asked about like any other: the stream hears it from the same model already, and nothing of it is kept.

**A verdict belongs to its words.** A line has two readings, and the better one comes behind the first (`again` on
`hearing/line`, [pai-hear.md](pai-hear.md)):

- **While its better words are still to come, no answer of the model settles it.** It is asked about the first ones at once. With the
  same words what it said stands; with others they are asked about, and the first answer counts for nothing. The judge waits for a
  message and not for a time, and the answer waits for those words as well. In last night's lists they came 0 to 2 ms behind the
  first (36 lines, 28 December).
- **Were they there at the last pause already,** nobody is asked about the first ones.
- **The lamp's name in either reading calls it.** In a talking office "Hey Lamp. Look to your left, please." was read "Amen. Look to
  your left. Please.", settled as a person's, and never answered, though the right words came 19 ms later (28 December, 10:47).
- **A line that only the model called is read better because of that,** so its better words come behind the verdict. With others in
  them it is asked about these too, beside the talk begun anew on them, and nothing is said before that. For somebody else, the line is
  let go; words of somebody in need are answered whoever they were said to. On 28 December the lamp answered two such lines in half an hour, of people who talked to each other. The
  verdict that says that the second reading was had (`again: had`) says so then: `called.open` false and `said_to`, and the decision's
  `quiet` is `to_others`. Until then every reader had the line as the lamp's: seven of the 74 lines of a day among people (28 December).
- **No later reading takes the name back,** neither the better words nor the end of the same reader, and none takes back what a touch or a stop settled. After "Hey Lamp" had become "Hey, Elaine" in them
  and the lamp answered, that was counted over 3,446 played calls to the lamp and 51 to somebody else, 830 of them with better words:
  the lamp's name was in the first words and not in the better ones in 61 calls that were rightly taken ("Hey, ma'am. What day is
  it?") and in one that was not. The better reader is better at the sentence, and worse at the lamp's own name
  (hear-m2's count of 42 calls; its script is not in the repository).
  A reader writes its own words anew at the end as well: "Hey, Lamp. I didn't get the job." ended as "Hey, ma'am. …" and got no answer. Of 34 lines
  that had the name only while they were open every one was for the lamp, and nine were let go. So a "Lamp" that the first reader wrote stands; "Hey Lam", which may as well be a person's name, doesn't. Of 31 greetings to somebody else that we played, and some 20 in a
  day among people, none was read with the lamp's name first and without it at the end (29 December).
  Where others spoke before the name, or the end has the name too, the end's own words say what it was.

### The talk begins beside it

While the model is asked, the talker's first ask of its own model goes out too (`mind/src/begun.rs`), so a yes costs
the person no second wait. That ask is made of what it would be made of after the yes, and it only reads: nothing is
said, done, kept or written in the day's record, and work that waits for a yes still waits. A yes goes on from what
the model has written by then.

**Only where the lamp may well be meant** (`Call::may_be_meant`): a talk with it is open, its name was heard in the line, or nearly, or the line is
known to be the lamp's. Out of nothing, with no name in it, a line is asked first whom it is for, and its answer is begun with the yes, at the pause
or at its end, together with whether they have finished. A yes that comes only once the line is over begins it as well, while its better words are still out: the same words
take it up, and others begin it anew. Among people nine in ten answers begun ahead were for somebody else and thrown away, 3,028 in four
hours of a morning, each one paid for (#13122, 29 Dec); of the lamp's own lines 16 in those hours had neither a name nor an open talk, and wait 0.4 s
longer. Where the world can't say whether a talk is open, it is begun ahead as before. One that was begun, and then they said more, is begun anew.

**Begun over the answer before it** (contract [0.405](contract/0.405.md)): the voice stands still while somebody speaks, and tells how
much of that answer was heard only once their line is settled. So the talk begun at the pause is told it from where the voice stands
(`silent` and `heard` on `voice/now`): what they heard, what they didn't, and that nobody heard any of it, so that the line before waits
with this one. It is only looked at: said to somebody else, the answer goes on, and nothing of this is kept. Where the end turns
out another one, the line is asked anew (`the_last_answer`, `an_older_line`).

A begun talk that isn't used is one more call of the model, thrown away. The journal says so, with why:
`not_called` (the answer was no, or there was none), `ended` (a stop, a mute, a forget, or it was answered along with a newer
line), `answered` (the line had its answer already), `no_words` (its second reading found none), `said_on` (begun at a pause,
and then the person went on: a new one is begun with all their words, and the journal says how many ms the old one was ahead), `a_forget`,
`who_said_it` (the eyes know by now who it is), `something_said` (the lamp or
a person said more meanwhile; the oldest of the last lines falling out, by number or by age, is no news) or `the_care_line` (who
says the line with a place to turn has changed; that words in need will owe it is told to the begun talk already), what the model was told of the room and is no longer so (`the_light` and
`how_it_stands` where a person asked for another one since, `a_timer`, `the_work`, `a_sign_in`, `a_setting`,
`what_was_asked_of_it` (a dance a person asked for ended), `a_hand`, `its_privacy`, `a_job` (one handed over that the room doesn't show yet), `a_skill` (off or paused): held against as the world keeps it,
so time alone changes nothing, nor what the lamp does by itself or who is in view: called, it rises and lights up, and for that and
no more 6 of 50 answers in a morning among people were asked anew, some 0.8 s each (29 December)), or what of the line itself the model would be told otherwise:
`other_words` (its better reading asks something else: see below), `called_otherwise` (its name is in the words now, and wasn't in those it was begun for: how it was called makes no other answer
where the model is told the same), `an_older_line` (one waits with it now, or no longer), `the_last_answer` (cut meanwhile),
`said_over`, `a_face`, `words_as_first_heard`, `a_voice`, `care` or `another_line`. After all of these from `a_forget` on the line is
asked anew.

**The same words at a later pause** leave the begun talk as it is, with what it is ahead, though it is asked once more whom they were
said to. It gives way only where something of the above has changed, and is then begun anew at that pause.

A better reading often has other words and still asks the same: a word is misheard, or a number is written otherwise.
By the letters 90 of 136 begun talks were thrown away on the test lamp on 26 Dec. So when the words alone
differ, the line is asked anew at once, and beside it the model is asked whether both say the same request
(`SAME_ASK`). On a clear yes the talk already begun is the answer. Whether they want the rest of what was cut is asked anew for the better words, beside this question and not after it. With any other word, no answer, or a yes that comes after the
new answer's first words, the new answer is said. Nothing is asked when the talk was begun for words that called somebody else (`called_otherwise`): told that
its name isn't in the words, it may speak to "Halen". The other way round it stays: begun for "Hey Lamp" it speaks to nobody else,
and the better reader can lose that name (see "The better words take no name back"). The word there now may be a name or what they want ("Hey, louder!"), so
the question decides, as with any other words. In ten of ten calls that woke a sleeping lamp the answer begun was thrown away, in six of them for this, and
the first sound came 1.9 s later (29 December). Where its name was heard and another word stands behind the
greeting ("Hey, mom"), the talk is begun with "Lamp" in that word's place, while the model is asked whether that word was the
name: after a yes that is what would be sent, and after a no the question whether both ask the same decides. The word itself goes only to that
question. All six such lines of two lists on the test lamp (27 Dec) were the name, and each had waited for the line's end. Nobody waits for the question, and nothing is said before it is settled:

    pai-mind: line h-1.2-3: the talk begun beside the question is thrown away: not_called
    pai-mind: line h-1.2-4: its talk was begun beside the question, 640 ms ago

A stop, a "wait" or a mute after the line ends both calls within 100 ms, and the line isn't called:

    pai-call: line h-1.2-3: a stop or a mute ended the question

## The day's record

What each answer was asked with and all the model wrote goes to the lamp's own record
(contract 0.124, `mind/src/record.rs`), a row at a time as it happens, by the decision's id:
`facts`, then for each round `asked` and `answered`, a `result` for each act, and `ended`.
A moment's and a talk's words too. `pai-memory` keeps it for a day; the mind answers as well
without it. Of a care turn, and of any answer in the 10 minutes it is told of one, only ids
and times go; so too for 10 minutes after a forget, since the lamp's own lines from before are
still told. What the stream tells the mind it is thinking of has no such mark: words of a
care turn can still come by that, until the stream marks it.

## Not yet

- `memory/ahead` in the call (waits for memory to confirm the line's person at hand-over).
- `repair` decisions: one of the mind's own when a cut-in leaves no words in a quiet room (test 120).

## Quick web searches

For current facts, `pai-mind.service` (pai), `pai-thought.service` (root, for the thinking itself) and `pai-control.service` (pai, for an agent at its work) may ask `pai-search.service` (pai) over the private
`search/ask` service. The unit uses a search-only credential from `pai-cloud`. Requests go to
`127.0.0.1:7741/v1/search/search` with a bearer header. The proxy owns the relay key, DeepSeek
request, rate limits and fallback. The service logs neither questions nor results.

**The talk says that it looks, and tells what it found when it is there** (0.240, `looked.rs`). The call
only begins the search, and carries the words the person hears meanwhile (`say`): one ask of the model, and no
"let me look" without a look. That these words are spoken for it stood in the function's
text for a day, and the lamp's model wrote its own beside 28 of 46 calls all the same (29 Dec). They go unsaid when the model wrote words of its own beside the call. When
the search is over, `pai-mind` asks `pai-act` for a turn to speak, as for a reminder that is due
(`asked_by`, id `found-…`). That nothing was found is told
too, and so is why nothing came: it took too long, too many look-ups were under way, or the search failed.

- **Right behind "let me look":** when those words of the call's are all the answer says, what came doesn't wait for
  their end. Its turn is asked for as soon as it is worded, `pai-act` grants it the next break, and the voice makes its
  sound while they are still heard. An answer with words of the model's own is heard to its end first, as those may be
  the answer. Before, a silent second lay between the two (the lamp, 27 Dec, 11 of 11). Once anything of what
  came is heard, of a second look too, the mind takes back what is left of those words (`is_crossed`): they have nothing to
  bridge any more. "One second."
  had come 22 s later, behind the whole answer (29 Dec).
- **Asked for once more meanwhile**, by the same person and with the same query, it is one look: no second search, and
  what comes is told once, as the answer to their newer line. Another person's question, another query, one after a stop,
  and one asked while they hear the answer or after it are each a look of their own.
- **Looks again** (0.250): the turn that tells it has `web_search` too, and no other function. When the pages
  don't hold the answer (pages all about other things don't), the model may look with other words, and the next turn is told every look before it
  and what came of each. Each page comes with its date, when it has one. The turn knows how long ago it was
  asked. After a look that didn't reach the web there is no other: different words wouldn't help. It is told
  that the person still waits when the pages are too old for now or disagree, and that they needn't be asked
  before another look: in the first hundred questions (26 Dec) 11 answers
  asked for leave with the answer still missing, and 2 looked again. It is told what it said to them after each
  look before: not knowing that, it told them half an answer nine times over for one question.
- **A look it says is a look** (`keeps_its_word`): "Let me try again." with nothing called was the last they heard, 4
  times of 6 (the lamp, 29 Dec). So once such an answer is out and called nothing, the model that thinks first is asked whether
  its words end with it saying that it looks once more (`says_it_looks.md`). Behind a yes the talk is shown its own words and that no
  other look has begun, and may look. It kept 48 of 48 such promises, and let 165 of 165 answers be that made none, 42 of them
  made up to be hard. Nobody waits for it: each of the two has 3 seconds (`PROMISED_WITHIN`). What was said is heard to its end and
  goes to memory as before, once. Told again, as nobody had heard it, one promise is still one look (`kept_word`). Said of the
  next find too, it is told how often it has looked, and mostly leaves it there (it looked in 8 of 48), as that turn's note tells it to. Not after a care turn, whose words go to no other question, and not after a stop, a mute or a forget.
- **About here** (0.302): while a person has set an area in the app (`setup/place`), the function has
  `here`. The model sets it for a question about where the lamp stands, and is told only that an area is
  set, not which. `pai-mind` puts its name and the country before the words it searches, and the turn that tells what
  came reads them, so the lamp can say where it looked. With none set there is no `here`; asked all the
  same, nothing is searched (`no_place`) and it asks them which place ([owner-place.md](owner-place.md)).
- **The day is in the query:** the search doesn't know what day it is, and the model is told so. Asked for
  "right now" with no date, it gave pages of October and November.
- **Waits for who asked:** while the known person who asked is out of view and somebody else is there, or nobody is: who
  fetches a coffee is told as they are back in view, in words made then. Gone between two sentences of it, they are told
  the rest then, and nobody else hears it. In a private
  room it is told to whoever is there. Who just got up is still counted as there for 20 s (`here.someone`): in that time it is still told. Other lines are told that something waits for somebody who has gone, never what, and not that it comes soon.
- **Said meanwhile:** another line for the lamp is answered first, and is told what is being looked up. Its words only
  to whoever asked, unless the room is private.
- **Two questions in one line are two looks,** each told in a turn of its own. The one that is told says what else is looked up
  for that line (`Looked::ask`): without it "the gold price I haven't looked up yet" was said while that look was under way.
- **The world is told of it** (0.315): `talk/state`'s `looking` has the line, since when and what for (0.417), from the call until what
  came is told or let go of. "Let me look" is an answer that is over, so without this the thinking took the question for its own.
  `kept` (0.475) says that what came is there and waits for whoever asked, who has gone.
- **The mind started again meanwhile** (`Mind::take_up`): the look is gone with the mind that began it, and "let me look" stays a
  promise. So the new one reads what its last `talk/state` said was looked up, and whoever asked hears
  `pai_msgs::TURN_LOST`, under the rules of this list. The question isn't kept, so it can't look by itself. A line whose
  answer was still under way is `pai-act`'s ([act.md](act.md#with-no-mind)).
- **After the answers it belongs behind:** "let me look", and any answer made knowing of the look-up, are over
  before what came is told, also when the web is faster. **It is worded meanwhile:** the model is asked as the find
  comes, told what it would be told in its turn, and its words wait for the end of "let me look" and are said
  right after it (`word_ahead`). They are written anew when the lamp says something else before that, and not
  written ahead while other words of the lamp's are still with the voice.
- **What calls for another look is no answer:** where the model, told the first find, writes "The pages don't agree. Let me look again."
  and calls one, nothing of it is said, written ahead or in its turn. They hear what came of the second look, and memory has nothing of
  the first. Such words were written in 7 look-ups of 46 (the lamp, 29 December), 13 to 20 s to say before the answer. What it says of a later
  look is heard, and so is a first one that takes over half a second from its first words to its last: those are with the voice by then.
- **Kept with its line:** once they have heard it, what they were told goes to memory beside the line it was
  asked in (`found`, 0.239), and the turn's record names that line (`answers`). Memory answers nobody while it
  forgets, so the note is told on a thread of its own and stays till memory has taken it: a due timer never waits
  behind it. One whose look-up began before a forget goes, as what was forgotten may stand in what was found.
- **Let go:** by a person's stop, a mute or a forget since the line, a newer line already under way as the look began that
  comes with words, a no or what they went on to say ("what's the weather?", "in Hamburg"): it stands in that answer's place, as for the
  answer's acts, only that the look no longer waits on it before it begins (`looks_in_place_of`; a line begun after the look takes none
  of it back), or when nobody is there any more
  and the lamp doesn't know who asked: nobody could say whether whoever comes next is that person.
  After any of the first four no other look goes out either, also when the model was still writing.
- **Said once:** the thinking may know the answer by itself and say it while the web is asked. What was found
  waits until the voice has said that, or let go of it. Its turn is told what the lamp has said since the
  question, as far as they heard it, and may leave it at that (`[quiet]`). Cut short before the answer, it is
  still told. What they missed isn't written there: read beside the line, the answer was taken as told. A line cut short with nobody saying how much was heard isn't listed (`pai-speak` reports how much of each line played): the find is told then.
- **Its turn dropped, or nobody heard it:** asked for again. Begun and cut, or left unsaid: over.
- **Worded once:** words that came after the turn's time, or that nobody heard, are said at the next turn as
  they are, unless the lamp has said something else since they were written: then the model words it anew. If the model fails, the lamp says `pai_msgs::TURN_LOST` in its owner's language, and that ends it.
- **While the voice's service is away** (`voice/link`) it waits.
- **Nobody's words on an open topic:** the ask of a turn names neither the question nor the answer.

Several run at once, and a slow one holds up no other. `pai-search` has no limit of its own: how many at
once, whose come first and when a slow one ends are the proxy's to say (`X-Lamp-Own`, [cloud.md](cloud.md)).
The answer contains at most five short results, each of 1,000 letters at most, or a reason. See the
[service contract](brain-v3-contract.md).

To replace the search backend, implement `Provider` in `pai-search` and select it at
startup in the binary. The implementation returns SearXNG-shaped JSON and must cancel
when dropped. The service enforces the deadline and filters results for every caller.

**What a skill can't do now, it doesn't promise** (`Listed::by_itself_now`): a part that only a fact in `world/state` tells is told as "you have no
reading" while that fact isn't there. The skill as a whole is then told by what its other parts do, no longer by its own sentence: asked what it does,
the lamp said "I watch how you sit, and when you slouch I tell you", with nothing that reads how anybody sits. With the fact there, or with none
of its parts able to come, its own sentence stands.
