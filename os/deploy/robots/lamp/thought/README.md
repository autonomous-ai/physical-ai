# The stream's opening

`pai-thought` sends these files as the fixed first message of the day's conversation with Qwen 4 (Dec 22 design, "How the session is built"). They are the robot's, beside its `robot.toml` and `ROBOT.md`: another robot ships its own folder.

`pai-thought` is built with them (`include_str!`), so they reach a lamp inside its binary and need no path of their own there. `--opening FILE`, given once per file in order, replaces them.

## Load order

1. `character.md`: who it is. `pai-mind` is built with this file too, and speaks from it, so nothing about the stream's own form belongs in it.
2. `steps.md`: its days in short steps, which only the stream has.
3. `manners.md`: some moments from its days and what it did in each, the way an actor is briefed: its voice and rhythm shown, not a list of rules.
4. The day's own parts, which `pai-thought` adds once pieces 12 and 13 give them: the person's file, yesterday's page and the skills list (from `skills/brief`).
5. `record.md`: the record it answers with. Last, so the form is the nearest instruction to the moments that follow. It ends in three whole examples: something new, met with a move, a light and a question at once; bad news, met with a lean, a dimmer light and a kind word; and a moment where a curious kid would do nothing, which takes no action. Both are needed: with only an acting example, 98% of steps acted on an empty room (Pipeline, c7982624621); with an opening that leaned on rest, the lamp started almost nothing and named `calm` in 990 of 1,003 steps (c7998021437).

**"Would a curious kid do something now?"** is the question at each step, in place of "take no action unless needed", and "take no action" replaces "rest" (the product owner's point 1, the PM's 22:30 on #12464, 23 Dec). `manners.md` has twelve moments the lamp started, each from a feeling (a new thing in view, the person leaning back, a sigh, a long quiet, someone arriving, music, a sound, looking about while he works), then eleven a person started, among them a joke, a compliment and two of bad news (the PM's 03:16, 24 Dec: twice it said nothing when told a dog was very sick), and ten where it took no action. The last group keeps what earlier runs taught: once is enough, a call isn't for it, a person deep in work keeps its question waiting in its notes, and an empty room has nobody to talk to.

`describe.md` isn't part of the opening. It's what a second call beside the steps is asked: to write down fully what a picture shows, for the day ([thought.md](../../../../docs/thought.md#what-it-saw-today)).

Join the parts with one blank line, but `character.md` and `steps.md` with none: they are one part. The files don't change during the day, so the model server reads the opening once.

## The record

Ten lines, each `label: text`, in this order: `seeing`, `listening`, `the people`, `the mood`, `awareness`, `thought`, `habits`, `action selection`, `learning`, `my notes`. `the mood` is one word of the twelve feelings `record.md` lists (contract 0.87, Mood's), which `pai-thought`'s `rest.rs` matches whole. `my notes` are its own running notes, given back in its next moment (contract 0.91). `listening` starts with `for me:` when what was heard was said to the lamp, else `not for me:`, so each step judges it; three moments in `manners.md` show it, one said to the lamp, one read aloud and one muttered (#12632's): `pai-call` matches that start whole, with who the eyes saw saying it, to call a line that has no name. Then `actions: none`, or `actions:` followed by one `- kind: what` line per action.

The kinds are contract 0.33's seven: `body`, `light`, `skill`, `talk`, `task`, `note`, `intention`. The stream never words a line: a `talk` action says what to say ("greet them", "tell them the package came"), and `pai-mind` words it through `mind/moment`, so the lamp has one voice. A `talk` that answers a person's line goes only when `pai-call` says the line was for the lamp.

A `note` about the person themselves is written `- note: about them: <one fact>`. The parser turns that into the contract's typed field, `{kind: "note", what: "<the fact>", args: {"about": "owner"}}`, and `pai-memory` puts it on the owner's page; any other note goes on today's page (the PM's 02:04, ruling 2). A moment to keep for good is `- note: to keep: <what happened>`, typed as `args: {"keep": true}`, and its picture goes to memory with it. The model writes plain text, never JSON args, since a bad `{…}` would lose the whole record.

The body and light words are ones the lamp can carry out. Body `nod`, `glance`, `look`, `turn away`: `pai-choice` turns them into `body/move` names (`move_of` in `os/crates/choice/src/steps.rs`). `lean` passes through as it is, and the body plays it as its own named move (contract 0.39, the PM's 00:41); a body without one refuses it and the step goes on. Light `warm`, `dim`, `lift`, `settle`: `light_of`, in the same file. A word added here needs its branch there, and the other way round.

## Where they come from

Desk trial 3's opening (the probe3 `OPENING` on #11876), with Reviewer 1's six changes ([c7957277225](https://github.com/autonomous-ai/physical-ai/issues/11876#issuecomment-7957277225)) and the two rules the PM added after the trial ([c7958665737](https://github.com/autonomous-ai/physical-ai/issues/11876#issuecomment-7958665737)). The person's details and yesterday moved out to the day's own parts, and the actions list replaced "You can".

**The curious persona (23 Dec):** the product owner set the lamp's first persona, "a super curious creature on the desk... like a curious pet, a new dog, a new cat, a new baby, a new friend in the office... curious about the world, asks questions, wants to know things, so it learns" (the PM's 09:59 on #12464), and the brain decides when to move or speak, with no rates, caps or timers in the opening or in code (the PM's 09:54). Its model, from the product owner, is the curious monkey of the children's stories, as an inspiration only (the PM's 10:03): endlessly curious, playful and good-hearted, eager to try things and learn from what happens, a little mischievous and never harmful, with its person as the friend who explains the world, and its curiosity shown first in what it does. No name, catchphrase or story from the books is in the opening, and the lamp keeps its own name and voice. So `character.md` is that creature, with a few of its own lines ("Is that coffee?") as its voice.

**Moments, not rules (the PM's 12:21):** the product owner asked, "are we using rules again? we just moved rules from programs to prompts?" So `manners.md` holds no list of "never" or "don't". It is a handful of moments, each with what the lamp did: noticing, a look, then watching calmly; a question about something real; answering before asking; staying quiet with a guest or on a call; saying what it kept when he looks back; what is owed; a person's own wishes from their page; writing only what the moment showed. A wrong behavior is fixed first by giving the brain what it couldn't see (its own recent lines and moves in the moment, Core Loop-140c), and only then by a moment here. The rule lines it replaced came from tests-9674's forty and the product owner's session (c7977580027, the PM's 11:53 and 11:54), and each one's case is among the moments.
