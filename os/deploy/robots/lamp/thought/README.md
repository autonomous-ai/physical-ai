# The stream's opening

`pai-thought` sends these files as the fixed first message of the day's conversation with Qwen 4 (Dec 22 design, "How the session is built"). They are the robot's, beside its `robot.toml` and `ROBOT.md`: another robot ships its own folder.

`pai-thought` is built with them (`include_str!`), so they reach a lamp inside its binary and need no path of their own there. `--opening FILE`, given once per file in order, replaces them.

## Load order

1. `character.md`: who it is. `pai-mind` is built with this file too, and speaks from it, so nothing about the stream's own form belongs in it.
2. `steps.md`: its days in short steps, which only the stream has.
3. `manners.md`: notice and show it with the body; speak when there is something worth saying; read the room and never speak over anyone; ask one thing and keep the answer; write only what the moment says; when they look back, say what you were keeping.
4. The day's own parts, which `pai-thought` adds once pieces 12 and 13 give them: the person's file, yesterday's page and the skills list (from `skills/brief`).
5. `record.md`: the record it answers with. Last, so the form is the nearest instruction to the moments that follow.

Join the parts with one blank line, but `character.md` and `steps.md` with none: they are one part. The files don't change during the day, so the model server reads the opening once.

## The record

Nine lines, each `label: text`, in this order: `seeing`, `listening`, `the people`, `the mood`, `awareness`, `thought`, `habits`, `action selection`, `learning`. `the mood` is one word, `glad`, `lively`, `low` or `calm`: contract 0.41's closed answer, which `pai-mood` matches whole. Then `actions: none`, or `actions:` followed by one `- kind: what` line per action.

The kinds are contract 0.33's seven: `body`, `light`, `skill`, `talk`, `task`, `note`, `intention`. The stream never words a line: a `talk` action says what to say ("greet them", "tell them the package came"), and `pai-mind` words it through `mind/moment`, so the lamp has one voice. A `talk` that answers a person's line goes only when `pai-call` says the line was for the lamp.

A `note` about the person themselves is written `- note: about them: <one fact>`. The parser turns that into the contract's typed field, `{kind: "note", what: "<the fact>", args: {"about": "owner"}}`, and `pai-memory` puts it on the owner's page; any other note goes on today's page (the PM's 02:04, ruling 2). The model writes plain text, never JSON args, since a bad `{…}` would lose the whole record.

The body and light words are ones the lamp can carry out. Body `nod`, `glance`, `look`, `turn away`: `pai-choice` turns them into `body/move` names (`move_of` in `os/crates/choice/src/steps.rs`). `lean` passes through as it is, and the body plays it as its own named move (contract 0.39, the PM's 00:41); a body without one refuses it and the step goes on. The curious moves `peek`, `tilt`, `perk up` (the body's `perk_up`) and `bob` are the body's own names too (contract 0.64, #12592, piece Q), as is the optional `{"level": 1 to 5}`, which `record::parse` keeps in `args`; the stream names the level only when it means one. The whole moves after the kinds list are v1's recorded moves (`hal/recordings/*.csv` on `v1`), which piece Q ports as named clips (the PM's 12:28 and 12:32): one plain clause each on what it shows, and the brain picks what fits. The parser takes them as the body's own names (`happy wiggle` written for `happy_wiggle`) once they are in `BodyMoveRequest::NAMED`. The eight music dances are `skills/music-sway`'s, not the stream's, so they aren't listed. `idle` isn't listed either: it is the body's own shift at rest, so the calm between thoughts comes from asking nothing; `goodbye`, `playful` and `thinking_deep` join when they are clips (Builder #2 on #12606). Light `warm`, `dim`, `lift`, `settle`: `light_of`, in the same file. A word added here needs its branch there, and the other way round.

## Where they come from

Desk trial 3's opening (the probe3 `OPENING` on #11876), with Reviewer 1's six changes ([c7957277225](https://github.com/autonomous-ai/physical-ai/issues/11876#issuecomment-7957277225)) and the two rules the PM added after the trial ([c7958665737](https://github.com/autonomous-ai/physical-ai/issues/11876#issuecomment-7958665737)). The person's details and yesterday moved out to the day's own parts, and the actions list replaced "You can".

**The curious persona (23 Dec):** the product owner set the lamp's first persona, "a super curious creature on the desk... like a curious pet, a new dog, a new cat, a new baby, a new friend in the office... curious about the world, asks questions, wants to know things, so it learns" (the PM's 09:59 on #12464), and the brain decides when to move or speak, with no rates, caps or timers in the opening or in code (the PM's 09:54). Its model, from the product owner, is the curious monkey of the children's stories, as an inspiration only (the PM's 10:03): endlessly curious, playful and good-hearted, eager to try things and learn from what happens, a little mischievous and never harmful, with its person as the friend who explains the world, and its curiosity shown first in what it does. No name, catchphrase or story from the books is in the opening, and the lamp keeps its own name and voice. So `character.md` is that creature, and `manners.md` dropped "rest is the default" and "ask with the body, speak when met" for noticing, showing it with the body, real questions, and reading the room. After tests-9674's forty on it (c7977580027), three lines came from where curiosity went wrong: answer what you were asked before asking your own (A02), don't say aloud how someone seems (B10), and be shyer with a guest (B08). Kept as they were: never speaking over anyone, what is owed, words for someone else, a person's own wishes from their page, and writing only what the moment gave.
