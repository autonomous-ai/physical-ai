# The first talk of a new lamp

The page behind contract 0.212 (#12831). It adds no rule.

**Before the split.** In Software V2, `pai-voice` led setup itself. The walk (`crates/voice/src/onboarding.rs`, about 40,000 lines with its folder) keeps the steps, says fixed lines, waits by fixed times and reads answers by word lists in seven languages. Two of its steps ask the model for functions that `pai-mind` doesn't have, `setup_step` and `remember_my_face`. So since `pai-mind` answers the talk, a new lamp asks a person's name and keeps no face with it. (By reading the code; not tried on a lamp.)

**What it becomes.** The lamp is told what it doesn't know yet, and `pai-mind` has the conversation. Nothing leads it through steps.

## The four things a new lamp doesn't know

They are the four steps of the walk in use, as facts. Each is true once its owner says so, and never by a word somebody said.

| Fact | True when | Whose word |
|---|---|---|
| `seen` | a face has been well in view from where they sit | `pai-eyes` |
| `face` | somebody's face is remembered, under their name | `pai-eyes`, after `remember_face` (0.202) |
| `petted` | somebody patted its head: a tap, or a hand that goes to and fro. Not the button, nor a hand that stays or turns it | `touch` in `world/state` |
| `called` | the lamp heard its name from them | `name/heard` |

**What it doesn't know and what is going on now are two things.** The four may stay open for weeks and hold nothing up. Only the first talk itself does, and it is over when it is over, whatever is still open.

## The contract

- **`setup/meeting`**, new, kept: `{began_ms?, ended_ms?, greeted_ms?, seen_ms?, face_ms?, petted_ms?, called_ms?, updating}`. Each of the four is the time it came true, or absent.
- **Who says it:** `pai-setup meeting`, a small service of `pai-setup`'s that waits on the bus as its `watch-reset` does. (`pai-setup` itself stops once setup is done.) It keeps the facts in `/var/lib/pai-setup/meeting.json`, so a restart asks nothing again. It reads `pai-world` alone, whose `world/state` has each of the four from its owner (somebody `near`, somebody `known`, `touch`, `heard.called_ms_ago`), so a fact that came true while it wasn't running isn't lost. It works out nothing. With all four true, the talk over and no update owed, it has nothing left to do and ends.
- **The first talk is going on** from `began_ms` to `ended_ms`: from the first `conversation` on `world/events` after setup until a `world/state` newer than `began_ms` says `conversation_open` is false. `pai-world` says `conversation` only once a person has a part in it, so the lamp's own words in an empty room begin nothing (`conversation_open` is true for those too). Once, for good. A later talk about something still open is a talk as any other. There is no time limit, and nobody has to say "enough".
- **The end is read from the kept state, never from an event,** so neither this service nor `pai-world` can miss it by starting again in the middle of a talk.
- **If the beginning was missed,** a `conversation_over` with none before it was a talk with a person all the same, so it gives both times.
- **`updating`** is true while the first update after setup is owed, by the file setup writes for it today.
- **`world/state` carries it as `self.meeting`** while one of the four is open or `updating` is true, then no more. `pai-world` copies it, as it does the zone (0.190).
- **Who speaks first:** the thinking, as for anything unprompted. It steps by its own clock while the lamp is awake, with nobody in view too, and asks for its moves itself. So the rise, the look around for a person and the invitation to sit are its own, from what it is told: it has just been set up, has met nobody and sees no face.
- **The first hello** belongs to the thinking. Both minds learn when setup is saved and the open gate and advancing microphone input show that the lamp can hear a person. They are told so, and that whoever set the lamp up can't see it, until somebody there has heard its first words whole (`greeted_ms`) or the first talk begins. While `updating`, a fresh active round on `update/status` supplies the actual phase. The owed check alone promises no restart.
- **What the person answers** goes to the talk, which has every function it needs: `remember_face {name}` for the name and the face, `set_setting` for the language, the voice and being named to others.

## What both minds are told

A few words, from the one function that already tells the talk and the thinking how things are now (`pai_mind::now::Now`), with only what is still open:

> You are new here: nobody has talked with you yet, and everything is a first time. What you don't know yet and would love to: who this is, their name and their face, so that you know them again tomorrow; you can keep a face once they have said their name and that you may; how it feels when somebody pats your head; how your own name, Lamp, sounds when somebody says it to you; what the person here looks like, close by.

Once the first talk has begun, it starts `You are new here: this is your first talk with anybody, and everything is a first time.` After that talk, only what is still open is told, as a fact: `You have not yet learned anybody's face or been patted on the head.` How long ago it was set up isn't told: a new lamp's clock may not be right yet.

When the updater reports a check, the minds also hear this.

> You are checking for an update.

Nothing says what to ask, in which order, or when to stop.

**Why as its own curiosity (counted 25 Dec, two models, invented people):** told the open things as bare facts, the lamp asked the person's name in 6 of 15 first talks and kept a face in none; told them as what it would love to know, 20 of 20 and 8 of 20. Both ways it said nothing to an empty room, and after "not now" it said one line and was quiet.

**`remember_face` changes with it:** its line was "Only when they ask", which forbids the lamp's own question. It is now "When they ask, or said yes when you asked if you may", and says that what is kept of a face stays on the lamp, which is true and which nobody had told it when a person asked.

## Who reads the walk today, and what each gets

| Reader | Today | Then |
|---|---|---|
| `lamp-update` (`walk.rs`) | `progress.json` and the unit's `PAI_ONBOARDING`: an update waits while the walk is on | `meeting.json`: it waits from setup's end to `ended_ms`. Its own bound stays (8 rounds in all), so a lamp nobody talks to is updated too. The first update after setup goes before the talk, as today |
| `pai-cloud`, "Update now" | refused while `walk` is true | the same, and `walk` is true only from `began_ms` to `ended_ms` |
| The two petting skills | silent while `walk` is true | that condition goes: a pet in the first talk is answered as any other |
| The app, `onboarding.step` | each step's end, `done` or not | each of the four, `done`, when it comes true. At `ended_ms` those still open are told `skipped`. One that comes true later is told again with its new time, which the app already takes for a step done again |
| The app, `onboarding.done` | the walk's done line | `ended_ms` |
| `walk_id` | when the walk began | `began_ms` |
| `asking` | only with `PAI_ONBOARDING_WALK_V2`, which the product doesn't set: the app isn't sent it today | gone |

`lamp-update` reads the file and `pai-cloud` reads `setup/meeting`, which stays on the bus after `pai-setup meeting` has ended. So a phone that was away still gets `onboarding.done`, and `onboarding/pending` goes with the walk. What the app is sent keeps its shape: the app doesn't have to change. A lamp set up before this has no `setup/meeting`: the date it told the app is the one `pai-cloud` keeps in its own file.

## Lamps that are set up already

- **What tells them apart:** setup writes `meeting.json` just before its `done` marker, as it writes the first update's file. A lamp with the marker and no such file was set up before this, and `pai-setup meeting` goes once by the walk's `progress.json`. If that walk was over, the lamp has met its person, and there is no `self.meeting`.
- **Half-way through the walk:** it takes over the steps that were `done` with their times. That first talk is then over, and what is still open is told as on any new lamp. This is read once, and the reading goes a release later.
- **Set up by an older build and updated before anybody talked with it:** its first update brings this in before the walk has a file. No `progress.json` is a walk that never began, as `lamp-update` reads it today, so such a lamp is as new.
- **The owner** stays where they are kept today, in the voice's file, and that one field outlives the walk until memory's design says where a person's part lives. 0.202 already follows the owner by memory's id, learned from the eyes, so no lamp has to turn a name into an id here. On a new lamp nobody is marked: the one face it knows may be a guest's, and no new program asks who the owner is.
- **A factory reset** wipes `meeting.json`: it goes into the three reset plans and their test's list.

## Kept as it is

- **R12:** a yes or no to being recorded, to room sounds and to keeping a face is still a person's own.
- **The camera's own permission:** what a new lamp may see before the first yes is unchanged.

## What goes

The walk with its folder, `setup_step` and `redo_setup`, the `onboarding` skill, the step words cut from a reply, and `PAI_ONBOARDING`. "Do the setup again" needs nothing of its own: a person asks to be remembered anew, or to be called something else.

## What a person waits for

From sitting down in front of a new lamp to its first word: today 3 s of quiet and then the model. The new way has no fixed wait. To be measured on the virtual lamp before and after, for the first word and for each answer after it.

## Open, to be settled in the read

1. **The name's keeping.** `remember_face` keeps it with the face. Whether memory keeps it too is for the design of memory, which is being agreed. This page works without it.
2. **Will the thinking lead a stranger through four things without steps?** Counted first, on the prompt alone, before anything is built: core-loop-m2's method, with a person who answers, who wanders off, who says "not now", who leaves, who touches the head and never says the name, and a lamp that has just been set up with nobody there. If it fails, this page changes.
3. **A talk that begins with a wrong hearing** ends the first talk early for the app and the updates. The four stay open, so the lamp still brings them up.
4. **The pages the app opens** (`onboarding_page.rs`: try, add, create) say fixed lines of their own. They are `pai-cloud`'s and aren't touched here.

## Order

The count. Then `pai-setup meeting` with its topic and file, then `pai-world`, `pai-cloud`, `lamp-update` and the skills, then the prompt of both minds. The walk goes in the same head as the scenes that pass: two programs never lead one talk.
