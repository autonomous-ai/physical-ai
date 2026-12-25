# The first talk of a new lamp

A page to read before any code (#12831). It takes a contract number once it is read. It adds no rule.

**Today.** `pai-voice` leads setup itself: the walk (`crates/voice/src/onboarding.rs`, about 40,000 lines with its folder) keeps the steps, says fixed lines, waits by fixed times and reads answers by word lists in seven languages. Two of its steps ask the model for functions that `pai-mind` doesn't have, `setup_step` and `remember_my_face`. So since `pai-mind` answers the talk, a new lamp asks a person's name and keeps no face with it. (By reading the code; not tried on a lamp.)

**What it becomes.** The lamp is told what it doesn't know yet, and `pai-mind` has the conversation. Nothing leads it through steps.

## The four things a new lamp doesn't know

They are the four steps of the walk in use, as facts. Each is true once its owner says so, and never by a word somebody said.

| Fact | True when | Whose word |
|---|---|---|
| `seen` | a face has been well in view from where they sit | `pai-eyes` |
| `face` | somebody's face is remembered, under their name | `pai-eyes`, after `remember_face` (0.202) |
| `petted` | the head was touched | `controls/touch` |
| `called` | the lamp heard its name from them | `name/heard` |

## The contract

- **`setup/meeting`**, new, kept, from `pai-setup`: `{began_ms, seen, face, petted, called, done_ms?}`. `pai-setup` owns what is set up, as it does the zone (0.190) and the voice (0.191). It keeps the facts in a file of its own, so a restart asks nothing again, and a factory reset clears them.
- **`done_ms`** is there once all four are true, or once the person said they don't want to go on. That is a setting, `set_setting {name: "meeting", value: "enough"}`, asked as any other (0.167).
- **`world/state` carries it as `self.meeting`** until it is done, then no more. `pai-world` copies it and works nothing out.
- **Who speaks first:** the thinking, as for anything unprompted. It sees somebody at a lamp that has never met anyone. When to speak, what to ask first and when to leave it are its own to judge.
- **What the person answers** goes to the talk, which has every function it needs: `remember_face {name}` for the name and the face, `set_setting` for the language, the voice and being named to others.
- **The lamp's owner** is the first person whose face a new lamp remembers, by memory's id, as the walk has it by name today. `pai-setup` keeps it beside the four, and the voice's mark goes.
- **The app** is told as today: `onboarding/pending` keeps its shape for `pai-cloud` and the two petting skills, and comes from `pai-setup`. `where_you_sit`, `who_you_are`, `touch` and `how_you_sound` are the four facts in that order, `walk` is true until `done_ms`, and `done_at_unix_ms` is `done_ms`.

## Kept as it is

- **R12:** a yes or no to being recorded, to room sounds and to keeping a face is still a person's own.
- **The moves:** the body rises and looks for a person by itself, as now.

## What goes

The walk with its folder, `setup_step` and `redo_setup`, the `onboarding` skill, the step words cut from a reply, and `PAI_ONBOARDING`. "Do the setup again" is a clear of the four facts, asked as a setting.

## What a person waits for

From sitting down in front of a new lamp to its first word: today 3 s of quiet and then the model. The new way has no fixed wait. To be measured on the virtual lamp before and after, for the first word and for each answer after it.

## Open, to be settled in the read

1. **The name's keeping.** `remember_face` keeps it with the face. Whether memory keeps it too is for the design of memory, which is being agreed. This page works without it.
2. **Will the thinking lead a stranger through four things without steps?** Only a count tells: core-loop-m2's method, a new lamp and a person who answers, who wanders off, who says "not now", and who leaves. If it fails, the fact it lacked is added, not a step.
3. **The pages the app opens** (`onboarding_page.rs`: try, add, create) say fixed lines of their own. They are `pai-cloud`'s and aren't touched here.

## Order

`pai-setup` with the topic and its file first, then `pai-world`, then the prompt of both minds, and the walk's removal in the same head as the count that passes. A lamp set up before this has no `setup/meeting` and is told nothing: it has met its person.
