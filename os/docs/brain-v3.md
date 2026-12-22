# Brain v3

The lamp's brain, modelled on a person's: what each part of a human brain does, which program does that job in the lamp, how the programs work together, and the order we build it in.

**Status, 22 Dec 2026, 23:5x.** The Dec 22 build starts tonight, on the product owner's go: one stream that thinks all day, below in §0. It changes who decides: §1 to §6 are the 20 Dec design, and §0 says where the Dec 22 build replaces it. It is built on this branch, in pull requests that merge once marked ready, green and read at their head, and it goes on the main test lamp by 06:30 for the product owner to try. Nothing here is in the product yet.

**For a team building its own program on it:** [brain-v3-teams.md](brain-v3-teams.md) lists every rule a program meets, and [brain-v3-first-program.md](brain-v3-first-program.md) walks through one.

## 0. The Dec 22 build: one stream

**Not yet on the branch.** This section is the build the PM set out on 22 Dec at 23:46 and 23:48, with the product owner's change at 23:57 ([#11876](https://github.com/autonomous-ai/physical-ai/issues/11876)). Each line says **not yet** until the code that does it is merged here, and then names its pull request.

**The idea in one line:** one stream on Qwen 4 thinks all day, the body answers first, and each step of the stream ends in a set of actions. **The stream never words a line:** the talker, `pai-mind`, words every line, so the lamp has one voice. Glue first: the contract, thin programs talking, and every flow working on the virtual lamp, then on the main test lamp. Depth comes after.

**The stream, `pai-thought`** (new: a crate and a unit). One conversation with Qwen 4 through the door, kept open, with thinking off. It opens with a fixed opening: the character file, the person's file, yesterday's page and the skills list. Each step adds the new moment: the picture, the events, the lines heard since the last step, and a few frames; a frame becomes one line after its step. A step runs at once on a change, otherwise every 5 to 15 s while the lamp is awake. It is busiest when the lamp is alone, and never runs asleep or offline. A new moment cancels a step under way and drops its half answer. When the history grows long, a second call writes the day so far, and it is swapped in at a quiet moment. **Not yet.**

**One step, one message: `thought/step`,** with one writer, `pai-thought` (contract 0.33). It carries the step's id, its time, its cause (a change or the clock), nine short answers (seeing, listening, the people, the mood, awareness, thought, habits, action selection, learning), and `actions`: up to 8 of `{kind, what, answers, args}`, where `kind` is one of `body`, `light`, `skill`, `talk`, `task`, `note` or `intention`. There is no `voice` kind: a `talk` carries what to say, such as "greet him" or "tell him the package came", never the words, and `answers` names the `hearing/line` a `talk` answers. Each answer and each `what` is one line of at most 480 bytes. Its inputs are topics and asks that already exist: `world/state`, `world/events`, `hearing/line`, `camera/decoded` and `camera/ring`, the mood, `memory/ahead` and `memory/recall`. The owner's name (`memory/person`) stays `pai-skills`' alone and never reaches the stream. **The message is merged:** the contract's row and its `pai_msgs` type, `ThoughtStep` (`os/crates/msgs/src/brain_thought.rs`), in #12371. Its writer, `pai-thought`, is not yet.

**What each program does in the Dec 22 build**

| Program | In the Dec 22 build | On the branch |
|---|---|---|
| `pai-thought` (new) | The stream above. Its record parser reads the nine answers and the actions from the model's text, takes small format slips, and refuses any kind not on the list | not yet |
| `pai-choice` | **Carries out the step's actions; it no longer decides when.** It reads `actions` from `thought/step` and asks each actor: `body/move`, `light/request`, `skills/run`, `pai-mind` for a `talk` (as `mind/moment`: the lamp's own line, or the answer to the line it names in `answers`), `pai-tasks` for a task, `pai-memory` for a note. An intention goes back to the stream. One act at a time for each of the head, the light and the voice, with every gate hold kept. Its own impulse firing goes. A `talk` action that answers a person's line goes only when `pai-call` says the line was for the lamp | the contract's rows for it are merged (#12379: `pai-choice` asks `body/move` by name at most at `conversation`, writes `light/request`, reads `call/verdict`, and `mind/moment` takes a `talk`); the program is not yet (#12370) |
| `pai-voice` | **It hears the way it sees:** every line heard while awake reaches the stream (what was said, who said it, how it sounded), not only lines for the lamp; how its words travel is settled with piece 4, as `hearing/line` carries no words today. Mute and the privacy slide stop it. **What gets answered doesn't change:** its name, a tap, and the 20 s after its own words, as today. "Hey Lamp" and a tap still go straight to `pai-mind` | not yet |
| `pai-call` | Its verdict stays on today's rule. The step's listening answer is published and logged, and answers nothing: answering without its name needs a session with a real person first | not yet |
| `pai-world` | **Decides nothing:** one picture of now, and a `world/events` change each time something changes, which is the stream's "at once" trigger. Its hand-written good-moment rule goes | not yet |
| `pai-skills` | **Keeps each skill's how; the stream picks when.** Each skill's own triggers, caps and waits go. The opening's skills list comes from `skills/brief` | not yet |
| `pai-mind`, the talker | **Words every line.** It words the stream's `talk` in the lamp's character, with the step's awareness from `thought/step`, in one call, and says it; its decisions go back to the stream as moments. When every act worked and its words were already said, the second model call is skipped. Later it becomes `pai-talk`, in one pull request, with the old names linking | not yet |
| `pai-memory` | **Plain files:** each person, the place, the lamp itself, and a page for each day, written from the stream's notes and the talk. Yesterday's page goes into the morning's opening. `pai-tasks` tidies it at night | not yet |
| `pai-learn` | Takes the step's learning answer, how the last act landed, into notes the stream reads | not yet |
| `pai-ears` | **First version:** laughter and a voice's feeling, as facts in the picture. If it isn't steady by 05:00, the stream ships without it | not yet |
| `pai-body`, `pai-expression`, `pai-light`, `pai-voice` | **The first second belongs to the body.** **An arrival** (a face after nobody for 8 s) lifts the ring one level over the person's light at once, for 1.5 s, and **a look** (0.6 s of a face looking at the lamp) gets the same lift for 1 s, at most once a minute (`pai-expression`'s `notice.rs`). **The head turns** to an arrival (for the body, a face after nobody for 10 s) within a second, once the eyes' three sights agree: 0.62 s in the test, one move, no search (`pai-body`'s `gaze.rs`). **The name's glance and the look up at a touch vary** a little each time. **The yield fades** in the product: from the first sound heard over a reply, the reply ramps down to −12 dB until the yield is decided (`pai-voice`'s `turn_taking.rs`) | merged #12364 (the light and the touch), #12366 (the head and the name's glance), #12363 (the fade). Not yet measured on the lamp against Builder 4's #11876 table, and the empty-desk arrival's first sight (the eyes look every 600 ms when nobody's there) is Brain Loop's next item |

**Rules kept:** every arrow is a topic with one writer, and nothing is switched on or off. **Tested on:** the virtual lamp, with `pai-thought` in the scene and `model-standin` answering records (a moment becomes a step and its actions reach the body, the light and the voice; "Hey Lamp" goes to `pai-mind` and the stream hears it; a cancel; a summary), then a preflight and a two-hour soak on the M2 guest, then the main test lamp, switched under its lock by the arm script with the voice resting.

## 1. The brain's parts, and the lamp's programs

| Part of the brain | In a person | The lamp today | Brain v3 |
|---|---|---|---|
| **The whole** | No conductor. Most of it runs at once. Only deliberate thought goes one thing at a time. | **partly:** One conductor in name. In fact the voice's rules, the skills and the body each decide alone. | Many parts decide at once on the lamp, one choice starts things, and one mind finds the words. |
| 1. **Sensory cortex** | Turns light, sound and touch into things, and feels where the body is. | **partly:** Eyes, ears, name, touch and air each detect. Hearing is inside the voice. "Is someone there" is worked out in 10 programs. Nothing says whether the lamp is standing or folded. | One detector for each sense turns raw data into features. `pai-posture` is new. Presence is worked out once. |
| 2. **Thalamus** | Relays the senses, and closes in sleep. | **partly:** The bus relays everything. The one gate, the permission to capture, is held by the voice, so a voice restart blinds and deafens the lamp. | The bus, and `pai-gate`: a tiny program that only closes. |
| 3. **Association cortex** | Joins the senses into one scene. | **partly:** `pai-world` publishes a world view and one program reads it. Every other part joins the senses for itself. | Every part reads the one world view. It gains the lamp itself, touch, the air and whether the person is open to a word. |
| 4. **Hippocampus** | Records what happens, and recalls a whole memory from one cue. | **partly:** Memory works: what you told it comes back right 90% of the time. It is asked on the answer's path, about 0.3 s, and it sees only what the voice writes to it. | It recalls ahead of the turn, and reads the talk's thread itself. |
| 5. **Amygdala** | A fast, coarse feeling before any thought. | **partly:** `pai-mood` names a feeling, glad, lively or low, and `pai-expression` shows it in the head and the ring together. The choice and the mind don't read it yet. | The feeling shows at once in the light and the head, and the choice and the mind read it. |
| 6. **Hypothalamus** | The body clock, sleep, and needs that build until they are met. | **missing:** No needs. Six places can put the lamp to sleep. | Needs for company, rest and curiosity build and are met. One sleep state. |
| 7. **Basal ganglia** | Many impulses arise at once. One is let through. Habits live here. | **partly:** 11 of 21 skills start themselves on their own timers. Five places say go or no-go, and none learns. | Skills raise impulses. One choice lets one through at the right moment. |
| 8. **Prefrontal cortex** | Deliberate thought: a conversation, a plan, stopping yourself. | **partly:** Rules decide whether to answer, which tool to use and many of the sentences: 170 hooks around the model. The model words what the rules let through. | One mind: a fast model decides the words and the acts on purpose. Twelve rules stay in code. |
| 9. **Anterior cingulate** | Notices "that went wrong" within a tenth of a second. | **missing:** The lamp's decisions are published and no program reads them. Only our tests notice, afterwards. | Every actor reports how its act went. `pai-learn` notes what happened next. |
| 10. **Motor cortex** | Plans a movement and sends it down one final path. | **partly:** The body has 5 entrances in 3 formats, and the newest ask wins. Seven programs write to the mouth's socket. Only the light arbitrates. | One program owns each output, with one entrance. Each ask carries a claim and ends with one outcome. |
| 11. **Cerebellum** | Timing, and the smooth correction of every movement. | **works:** The body plays every move smoothly, and body, light and voice follow one clock. A nod at a pause ships, not yet checked on a lamp. | Unchanged. The nod is proven and tuned on a lamp. |
| 12. **Brainstem, spinal cord** | Reflexes in a few hundredths of a second, before the cortex knows. | **works:** Fast and fine: it looks up at its name, startles, and stops on a tap. But a reflex tells nobody what it did, and obeys no shared hold. | The same reflexes. They report what they did and obey the gate. |
| 13. **Language areas** | One area understands words. Another produces them. | **partly:** Both are inside `pai-voice`, together with the thinking. | `pai-voice` still hears and speaks, and no longer thinks: the mind is a program of its own. |

The lamp today is graded as it works, partly works or is missing, from audits of the code.

## 2. How the parts work together

The brain has no conductor, and neither does this design. Many parts read the same world view and decide at once, on the lamp, with no model. Only words go one at a time, through the mind.

```mermaid
flowchart LR
    D["Devices (hardware): camera, microphones, servo joints, touch pads, air sensor"] -->|raw data| S["Detectors: raw data into features"]
    S -->|features| W["The world view: pai-world"]
    W -->|one picture, to every part| A["On the lamp, at once, no model: reflexes, where it looks, feelings and needs, habits"]
    A -->|impulses, held inside the lamp| C["The choice: pai-choice"]
    S -.->|a line said to the lamp| M["The mind: pai-mind (one fast model)"]
    C -.->|with words, at an opening| M
    A -.->|asks| X["Actors: pai-voice, pai-body, pai-light, pai-actions, pai-skills, pai-tasks"]
    C -.->|no words: go| X
    M -.->|say, do| X
    M -.->|recall| Y["Memory: pai-memory, pai-schedule"]
    X -->|how each act went| W
    X -->|outcomes| R["Learning: pai-learn"]
```

Solid arrows are topics and dashed arrows are services. Reflexes, the gaze, the feelings and the idle life ask the actors directly, so the body never waits for a thought. What the lamp would start by itself passes the choice. Only what needs words reaches the mind.

### The words, one meaning each

- **Program.** One process with one job. It meets the others only on the bus.
- **Topic.** News. One program publishes it, any program may read it, and nobody answers.
- **Service.** An ask. One program asks one other program and gets an answer. A busy reader can miss a topic; an ask cannot go unnoticed.
- **Message type.** The form a message is written on: its boxes, what each one means, and its unit. Two topics that say the same kind of thing share one. All of them are defined in one place.
- **Detector.** A program that turns raw data into features: pictures into faces, sound into words, joint angles into a posture. It reports, and never decides.
- **Action.** Not a bus word. It is plain English for something the lamp does in the room: it speaks, it moves, it changes its light. A deliberate, one-off action is asked with a service. A continuous one, such as where the lamp looks, travels as a topic. A reflex has no ask at all.
- **Impulse.** How the lamp starts something by itself. A skill does not act the second its timer fires. It raises an impulse inside the lamp, and the choice lets it through at the right moment, holds it or drops it. The lamp never asks the person anything.

The bus has two kinds of traffic, topics and services. The third kind the docs taught is built from those two: a long job such as `voice/say` or `tasks/run` is two services and three topics under one name (`pai_bus::action`, which pai-body, pai-seen and pai-cloud call for `voice/say` today). So v3 teaches it as services and topics, not as a kind of its own.

## 3. The programs and their topics

Each "in" names the program it comes from, and each "out" where it goes. A name marked (ask) is a service. A service is listed with the program that provides it in the last column.

The table is the design. Where `first/brain-v3`'s code doesn't do a link yet, the link says **not yet**, with what the code does today where something else does it. **Today also** lists what a program does now that the design doesn't give it: mostly the old way of reading the senses directly, which the world view replaces. Read against the code at `257a417298` (20 Dec, after Brain train 1), from each program's bus declarations, its readers and its `Client`/`Server` calls, as `os/tools/no-orphans/orphans.py` lists them. A call over the socket beside a service is counted as a call of it ([bus.md](bus.md), the private services).

| Program | Status | In | Out | Services it provides |
|---|---|---|---|---|
| `pai-body`<br>owns the servos: moves them and reads them | to improve | the servos' own readings (hardware)<br>`body/gaze_command` from `pai-attention`, and a skill's look from `pai-skills` (the eyes' own aim still comes by a datagram on the body's `gaze.sock`, until it goes)<br>`expression/body` from `pai-expression`<br>`name/heard` from `pai-name`<br>today also `controls/state` from `pai-controls` and `room/presence` from `pai-eyes` | the servos (hardware)<br>`body/joint_states` to `pai-posture`<br>`body/limits` to `pai-posture`<br>`body/hand` to `pai-world`<br>`robot/outcome` (new) to `pai-world`, `pai-learn`, `pai-choice`, `pai-mind`<br>`voice/say` (ask) to `pai-voice`: the seat line | `body/move` (new) called by `pai-mind`; by `pai-skills` not yet |
| `pai-voice`<br>hears and speaks: the microphone, the turn, the words, speech, the speaker | to improve | microphone 2 (hardware)<br>`name/heard` from `pai-name`<br>`humans/faces/tracked` from `pai-eyes`: who is seen saying a line, for `hearing/line`'s `who`<br>`gate/hold` (new) from `pai-gate`: the lamp's own `voice/say` asks it holds are refused<br>`call/verdict` (new) from `pai-call` (not yet: read after a real-person session; until the detector alone is enough, it still sends every line to be transcribed)<br>`light/show` (new) from `pai-light`: the light at rest, which it draws<br>today also some 60 more topics, mostly for its old deciding code, which Brain v3 replaces: among them `world/state`, `mood/state`, `schedule/due` and `tasks/status` | the speaker (hardware)<br>`mic2/audio` to `pai-name`<br>`hearing/turn` (new) to `pai-world`, `pai-expression`, `pai-call`, `pai-mind`<br>`hearing/line` (new) to `pai-learn`, `pai-attention`<br>`mind/hear`, `mind/words` (ask) (new) to `pai-mind`: the voice's only way to the mind (the loopback chat door is gone from the voice)<br>`voice/progress` to `pai-expression`<br>`voice/progress` to `pai-light` (not yet)<br>`voice/level` (new) to `pai-light` (not yet)<br>`robot/outcome` (new) to `pai-world`, `pai-learn`, `pai-choice`, `pai-mind`: today `pai-world` says the voice's part for it | `voice/say` called by `pai-skills` (by its socket), `pai-mind` |
| `pai-name`<br>hears its name | built | `mic2/audio` from `pai-voice` | `name/heard` to `pai-voice`, `pai-world`, `pai-body`, `pai-call`; to `pai-attention` not yet<br>`name/rising` to `pai-attention`: the name's first sign, for a glance to who calls (today `pai-voice` reads it too) |  |
| `pai-call`<br>was the lamp called? One verdict for each line, before its words are known ([call.md](call.md)) | new: a skeleton, deciding nothing on a lamp until a real-person session | `hearing/turn` (new) from `pai-voice`<br>`name/heard` from `pai-name`<br>`controls/touch` from `pai-controls`: taps of the head and the main button<br>`voice/state` from `pai-voice`: whether the lamp speaks<br>`robot/outcome` (new) from `pai-voice`: where the lamp's words ended | `call/verdict` (new) to `pai-voice` and `pai-attention` (neither reads it yet) |  |
| `pai-posture`<br>where its own body is | new | `body/joint_states` from `pai-body`<br>`body/limits` from `pai-body` | `body/posture` (new) to `pai-world` |  |
| `pai-eyes`<br>reads the camera: faces, who, doing | to improve | the camera (hardware)<br>today also `body/joint_states` from `pai-body` and `mic2/audio` from `pai-voice` (its own speech) | `humans/faces/tracked` to `pai-world`, `pai-attention`<br>`room/presence` to `pai-world` | `eyes/who` called by `pai-memory`, `pai-mind` (neither yet: today by `pai-voice`, `pai-cloud`, `pai-skills` and the bridge) |
| `pai-ears`<br>reads microphone 1: the room's sounds | built | microphone 1 (hardware) | `ears/classes` to `pai-world`<br>`ears/sudden` to `pai-expression` |  |
| `pai-controls`<br>reads touch pads, button and slide | built | touch pads, button, slide (hardware)<br>today also `body/hand` from `pai-body` | `controls/touch` to `pai-world`, `pai-expression`, `pai-call`<br>`controls/state` to `pai-gate` |  |
| `pai-air`<br>reads the air sensor | built | the air sensor (hardware) | `air/state` to `pai-world` |  |
| `pai-gate`<br>the hard stops | new | `controls/state` from `pai-controls`<br>`mood/state` from `pai-mood` | `gate/senses` (new) to every sense, and the choice: today only the choice (`pai-choice`) reads it<br>`gate/hold` (new) to every actor, and the choice: today the choice, `pai-world` and `pai-expression` read it, and `pai-actions` and `pai-skills` with #11901 and #11902, and `pai-voice` at its `voice/say` door, and `pai-mind` obeys it in the world view |  |
| `pai-world`<br>the world view | to improve | `humans/faces/tracked` from `pai-eyes`<br>`hearing/turn` (new) from `pai-voice`<br>`body/posture` (new) from `pai-posture`<br>`robot/outcome` (new) from every actor (today `pai-body`'s; it says the others' itself, below)<br>`room/presence` from `pai-eyes`<br>`name/heard` from `pai-name`<br>`controls/touch` from `pai-controls`<br>`body/hand` from `pai-body`: `world/state`'s `self.hand`, `hand_on`/`hand_off` on `world/events`<br>`air/state` from `pai-air`<br>`ears/classes` from `pai-ears`<br>`mood/state` from `pai-mood`<br>`tasks/status` from `pai-tasks`<br>`schedule/due` from `pai-schedule`<br>today also `gate/hold` from `pai-gate`, `attention/focus` from `pai-attention`, `mind/decision` from `pai-mind`, `skills/impulses` | `world/state` to `pai-mood`, `pai-mind`, `pai-choice`, `pai-expression`; to `pai-skills` not yet (today `pai-attention`, `pai-memory` and `pai-voice` read it too)<br>`world/events` (new) to `pai-learn`; to `pai-mood`, `pai-skills` not yet<br>today also `robot/outcome`, made from the actors' own topics until each says its own, and `world/doing` (new) |  |
| `pai-mood`<br>feelings and needs | to improve | `world/state` from `pai-world`<br>`world/events` (new) from `pai-world` (not yet)<br>`learn/notes` (new) from `pai-learn` (not yet)<br>today also the senses themselves: `voice/state`, `voice/heard`, `humans/faces/tracked`, `humans/familiar`, `humans/seems`, `name/heard`, `ears/sudden`, `controls/state`, `controls/gesture`, `air/state` and `schedule/due`<br>`thought/step` (new) from `pai-thought`: the feeling a step's mood answer names, held 90 s | `mood/state` to `pai-gate`, `pai-world`, `pai-expression`, `pai-thought` (no step while it says `asleep`); to `pai-choice` not yet<br>`mood/impulses` (new) to `pai-choice`, `pai-mind` |  |
| `pai-memory`<br>what is known | to improve | `mind/thread` (new) from `pai-mind` (not yet)<br>`eyes/who` (ask) from `pai-eyes` (not yet) | `memory/forgot` to `pai-mind` (not yet: today `pai-voice` and `pai-seen` read it) | `memory/recall` called by `pai-mind`<br>`memory/person` called by `pai-skills` |
| `pai-schedule`<br>what is due | built |  | `schedule/due` to `pai-world`, `pai-skills` | `schedule/call` called by `pai-actions` (by its socket) |
| `pai-learn`<br>what happened next ([learn.md](learn.md)) | new | `robot/outcome` (new) from every actor<br>`hearing/line` (new) from `pai-voice`<br>`world/events` (new) from `pai-world`<br>`mind/decision` (new) from `pai-mind` (later)<br>`policy/decisions` from `pai-choice` (later) | `learn/notes` (new) to `pai-choice`; to `pai-mood` not yet |  |
| `pai-attention`<br>one focus: where it looks | new | `humans/faces/tracked` from `pai-eyes`<br>`name/rising` from `pai-name`<br>`name/heard` from `pai-name` (not yet)<br>`hearing/line` (new) from `pai-voice`<br>today also `world/state` from `pai-world` | `body/gaze_command` to `pai-body`: the head's aim, after each look<br>`attention/focus` (new) to `pai-world`, which shows it as `world/state`'s `focus` |  |
| `pai-expression`<br>idle life, listening signs, reactions | to improve | `world/state` from `pai-world` (kept beside the senses it still reads itself)<br>`mood/state` from `pai-mood`<br>`hearing/turn` (new) from `pai-voice`<br>`ears/sudden` from `pai-ears`<br>`controls/touch` from `pai-controls`<br>`voice/progress` from `pai-voice`<br>`gate/hold` (new) from `pai-gate`<br>today also the senses themselves: `humans/faces/tracked`, `name/heard`, `body/joint_states`, `light/command`, `schedule/due` | `expression/body` to `pai-body`<br>`light/request` to `pai-light`: what the lamp feels, with the head |  |
| `pai-skills`<br>habits: an impulse, then a run | to improve | `world/state` from `pai-world`: who is in view and turned to the lamp, for whether a resting skill's run was noticed (a skill's own trigger not yet)<br>`world/events` (new) from `pai-world` (not yet)<br>`schedule/due` from `pai-schedule`<br>`gate/hold` (new) from `pai-gate`<br>today also `body/hand`, `body/limits`, `humans/faces/tracked` (a skill's trigger, and a face moved, whose place the world view doesn't hold), `policy/decisions` | `skills/impulses` (new) to `pai-choice` (today `pai-world` reads it too, and `pai-mind` only to word the ids a `mind/moment` hands it: it never speaks one by itself, and says one at most once)<br>`voice/say` (ask) to `pai-voice` (by its socket)<br>`body/move` (ask) (new) to `pai-body` (not yet)<br>`light/request` to `pai-light`<br>`robot/outcome` (new) to `pai-world`, `pai-learn`, `pai-choice`, `pai-mind`<br>`memory/person` (ask) to `pai-memory`<br>today also `body/gaze_command` to `pai-body`: a skill's look | `skills/run` (new) called by `pai-choice`, `pai-mind`<br>`skills/call` (new) called by `pai-voice`: its skill calls, made runs and stops, off `call.sock` (#10709) |
| `pai-choice`<br>the choice ([choice.md](choice.md)) | new: split out of `pai-policy`, unchanged | `skills/impulses` (new) from `pai-skills`<br>`mood/impulses` (new) from `pai-mood`<br>`world/state` from `pai-world`<br>`gate/senses`, `gate/hold` (new) from `pai-gate`<br>`robot/outcome` (new) from every actor<br>`mind/decision` (new) from `pai-mind`: a moment's words matched to the impulse they say<br>`memory/rules` from `pai-voice`: a person's kept rules about speaking first<br>`mood/state` from `pai-mood` (not yet)<br>`learn/notes` (new) from `pai-learn` (read: a `cut_in` or `left` on its own act ends that impulse, and the skill's own wait 10 min to 1 h until one is welcome)<br>`thought/step` (new) from `pai-thought`: the step's actions, which it carries out (0.33)<br>`call/verdict` (new) from `pai-call`: a `talk` that answers a line goes only on that line's yes | `policy/decisions` to `pai-learn` (later; today `pai-skills` and `pai-voice` read it)<br>`skills/run` (ask) (new) to `pai-skills`<br>`mind/moment` (ask) (new) to `pai-mind`: and a step's `talk`, which the mind words<br>`body/move` (ask) (new) to `pai-body`: a step's move, by name, up to `conversation`<br>`light/request` to `pai-light`: a step's light |  |
| `pai-policy`<br>the old decision model | leaving: its model calls and questions go, then the program | today `humans/faces/tracked`, `name/heard`, `tasks/status` and the voice's turn topics | today `policy/decisions` to `pai-skills` and `pai-voice` |  |
| `pai-thought`<br>the stream: one continuing conversation with the model, a step at a time ([thought.md](thought.md); [brain-v3-contract.md](brain-v3-contract.md), 0.33) | new: the Dec 22 design | `world/state` from `pai-world`<br>`world/events` (new) from `pai-world`<br>`hearing/line` (new) from `pai-voice`<br>`camera/decoded` (new) from `pai-eyes`, the ring's holder: the picture of each step<br>`camera/ring` (ask) from `pai-eyes`<br>`mood/state` from `pai-mood`<br>`memory/ahead` (new) from `pai-memory`<br>`memory/recall` (ask) from `pai-memory` | `thought/step` (new) to `pai-choice`, which carries out its actions, `pai-call`, which takes its listening answer, `pai-mind`, which words a `talk` with its awareness, `pai-learn`, which takes its learning, `pai-memory`, which keeps its notes, and `pai-mood`, which holds the feeling it names. It carries words, so it stays on the lamp, has one writer, and no skill reads it |  |
| `pai-mind`<br>words, and acts on purpose | new | `world/state` from `pai-world`<br>`eyes/who` (ask) from `pai-eyes` (not yet)<br>`memory/recall` (ask) from `pai-memory`<br>`robot/outcome` (new) from `pai-body`, `pai-actions`, `pai-skills`, `pai-tasks`, `pai-voice` and `pai-world`, the units it names<br>`hearing/turn` (new) from `pai-voice` (today made by `pai-world`), and `voice/turn` from `pai-voice`: an answer's acts wait while a newer line is under way, until it is judged<br>`memory/forgot` from `pai-memory` (not yet)<br>today also `skills/impulses` and `mood/impulses` (new) | `voice/say` (ask) to `pai-voice`<br>`body/move` (ask) (new) to `pai-body`<br>`actions/call` (ask) to `pai-actions`<br>`skills/run` (ask) (new) to `pai-skills`<br>`tasks/run` (ask) to `pai-tasks` (not yet: #11875)<br>`mind/decision` (new) to `pai-learn` (later; today `pai-world` and `pai-choice` read it)<br>`mind/thread` (new) to `pai-memory` (not yet)<br>today also `memory/remember` (ask) to `pai-memory` | `mind/hear`, `mind/words` (new) called by `pai-voice`, its only way<br>`mind/moment` (new) called by `pai-choice` |
| `pai-tasks`<br>the agents: long work | built |  | `tasks/status` to `pai-world` | `tasks/run` called by `pai-mind` (not yet: #11875) |
| `pai-light`<br>drives the ring of light | new | `light/request` from `pai-expression`, `pai-skills`; a paired computer and the app ask too<br>`light/command` from `pai-actions`; the app's Light row too<br>`voice/progress` from `pai-voice` (not yet): the turn's face<br>`voice/level` (new) from `pai-voice` (not yet): how loud the voice in play is<br>today also `light/reached` from `pai-voice`: that a light was shown<br>(it settles the light; for now `pai-voice` draws it, [light.md](light.md)) | `light/show` (new) to `pai-voice`<br>`light/outranked` to `pai-skills`<br>the ring of light (hardware, not yet)<br>`robot/outcome` (new) to `pai-world`, `pai-learn`, `pai-choice`; to `pai-mind` not yet |  |
| `pai-actions`<br>settings: volume, light, timers | built | `gate/hold` (new) from `pai-gate` | `light/command` to `pai-light`<br>`schedule/call` (ask) to `pai-schedule` (by its socket)<br>`robot/outcome` (new) to `pai-world`, `pai-learn`, `pai-choice`, `pai-mind`: its own, one for each act (#11829) | `actions/call` called by `pai-mind` |

- **Raw data, then detectors.** Hardware gives raw data: pictures, sound, joint angles. A detector turns raw data into features the rest can use. Most detectors read their own hardware. Two raw streams are shared on the bus: the microphone's sound, which `pai-name` reads, and the joints' angles, which `pai-posture` reads.
- **`pai-voice` hears and speaks, and it does not think.** It keeps the microphone, the turn, the words, the speech and the speaker in one program, because they have to stay in step every hundredth of a second. The thinking is what moves out, to `pai-mind`: the voice hands it the line and speaks what comes back.
- **`pai-body` is the same kind of program.** It moves the servos, and it also reads them.
- **The lamp does not feel its own body today.** `pai-body` already publishes the raw angle of every joint and its own folded and standing poses. Nothing reads them to say "standing" or "folded". `pai-posture` is that missing detector, and the body itself does not change.
- **No orphans.** Every name above has a program that puts it out and a program that takes it in. The page this file is made from does not build otherwise.

## 4. How we build it

The architecture first, then one piece at a time. First the skeleton is made right. Then each piece is added by itself, works by itself, and makes the earlier pieces better.

### Step one: the architecture

Most of the skeleton exists. Step one finishes it. Nothing a person sees or hears changes.

| Part of the architecture | Today | What step one does |
|---|---|---|
| The bus: topics and services | **built:** `pai-bus` runs on every lamp | It stays. The docs teach two kinds, not three |
| The shared message types | **built:** one place defines the shape of every message, so that programs understand each other. The lamp has 143 topics and 24 services today | It stays. Step one creates no new message. A message is created in the same step as the program that sends it and the program that uses it (the table below) |
| The world view | **to improve:** `pai-world` publishes `world/state`, and one program reads it. It holds nothing about the lamp's own body | Its shape gains the lamp itself: its body (standing or folded, where its head points), what it is doing and how its last act went. Also touch, the air, and whether the person is open to a word |
| How each act went | **to improve:** only the skills report it, and nobody reads it | One shape for every actor, `robot/outcome`, and the world view reads it |
| One entrance for each actor | **to improve:** the light has one. The body has three private doors and the mouth a private socket | The entrance and the claim are written down for all of them. Each actor then moves in its own piece |
| The test rig | **to improve:** the virtual lamp runs the body and the skills. It has no clock to move, no known person and no world view | A virtual desk: a scripted person, a clock we can move and a scripted model. **new:** a recorder that keeps the order of arrival, and a "why" tool ([`os/tools/brain-v3-why`](../tools/brain-v3-why/README.md): one act's chain by id, from the recording) |
| The voice's safety net | **to improve:** the voice has about 9,700 tests, but none runs a whole turn through its two halves together off a lamp | **new:** a whole-turn test of the real voice on recorded sound, and one lamp check run before and after every step. Both exist before anything in the voice changes |
| The no-orphans check | **new:** nothing today stops a topic that nobody reads | A check on every pull request: each topic has a reader, and each service a caller |
| The written architecture | **to improve:** the docs describe three older designs | One page in the repo: this one |

Three rules keep it flexible. A program reads topics, usually the world view. It publishes its own topic, or raises an impulse. And it asks an actor only through that actor's one entrance. A program that keeps to these can be added, replaced or removed without touching any other program.

### The new messages, and who uses each

v3 adds one kind of message and changes five that exist. Each message is created in the same step as the program that sends it and the program that uses it, not in a step of its own beforehand.

| Message | Replaces today's | Written by | Read by | What the lamp does with it | Piece |
|---|---|---|---|---|---|
| How an act went<br>`robot/outcome` | `robot/did`, which only the skills wrote and no program read: no longer said | `pai-voice`, `pai-body`, `pai-light`, `pai-actions`, `pai-skills` | `pai-world`, `pai-learn`, `pai-choice`, `pai-mind` | It says so when something failed, and keeps a reminder until it has really been said | 1 |
| The posture<br>`body/posture` | nothing: it is new | `pai-posture` | `pai-world` | It knows whether it is standing or folded | 2 |
| The turn<br>`hearing/turn` | `voice/activity`, which cannot say "pausing" or "ended" | `pai-voice` | `pai-world`, `pai-expression` | It nods at your pause, looks away while it thinks, and stops talking when you cut in | 3 |
| An impulse<br>`skills/impulses` | `skills/ask`, a single shout that can be lost | `pai-skills` | `pai-choice` | It starts things at a good moment, one at a time, and what it owes you is never lost | 4 and 5 |
| A decision<br>`policy/decisions` | today's record of decisions, with the reason added | `pai-choice` | `pai-learn` | It can answer "why did it say that now?", and learning has something to learn from | 5 |
| The heard line<br>`hearing/line` | `voice/heard` and `voice/line` | `pai-voice` | `pai-learn`, `pai-attention` | It knows which lines were meant for it, and what came after each thing it did | 6 |

### When is a piece done?

1. **Another program reads it.** Every topic it publishes has a reader, and every service it answers has a caller.
2. **It changes what the lamp does.** On the test rig there is a scenario where the lamp acts differently with the piece than without it, and the trace runs from the piece to that action.
3. **A person can tell.** Where a person can see or hear it, its measure moved, with real people.

### Then the pieces, in this order

| # | The piece | Who reads it | What the lamp then does differently |
|---|---|---|---|
| 1 | Every actor reports how its act went | `pai-world`, `pai-mind`, `pai-choice` | It says so when something failed, and keeps a reminder until it has really been said |
| 2 | The world view grows. Its first new sense is the lamp's own body: `pai-posture` | `pai-mood`, `pai-expression`, `pai-skills`, `pai-choice` | It knows whether it is standing or folded. Every part agrees whether someone is there, so the hello fits the moment |
| 3 | The body answers first. `pai-voice` publishes the turn | `pai-expression` reads the turn | It nods at your pause and looks away while it thinks |
| 4 | What you asked for is always told | `pai-choice` reads the impulses | A reminder is said in plain words when the model is slow, and never lost |
| 5 | The choice | `pai-skills` and `pai-mind` take its go | It starts things at a good moment, one at a time. The hello comes first |
| 6 | The mind, `pai-mind`, built beside the voice. The voice hands it your line and speaks what comes back | `pai-voice`, `pai-body` and the other actors take its asks | It answers, and it words everything the lamp says. The voice's old deciding code is then deleted, one family at a time, so the voice shrinks without being cut open |
| 7 | Three programs of their own: `pai-attention`, `pai-light`, `pai-gate`. Hearing and speaking stay together in `pai-voice` | The same readers as before | The same behaviour, but each part restarts alone. Its test: stop each program in turn, and the lamp stays alive |
| 8 | Needs, quick reactions, habits and learning | `pai-expression`, `pai-choice`, `pai-mind` | It looks up when it wants company, reacts to a laugh, and offers a routine after the third ask |

Each piece is compared with the build before it on a test lamp. What a person can see or hear is tried with real people before it reaches a customer.

## 5. The voice

`pai-voice` is about 634,000 lines. About one fifth of it hears and speaks. The rest is thinking, features and rules that sit inside it.

**What stays in `pai-voice`:** the microphone and the speaker, taking its own voice out of what it hears, noticing when a person starts and stops talking, turning speech into words and words into speech, playing the sound, stopping when a person cuts in, and deciding whose turn it is to make sound. These stay together because one authority hands the speaker a permit for each 10 ms of sound and stops the answer within a tenth of a second.

**What comes out, and how.** Nothing is cut out by hand. Each new part is built beside the voice and compared on a test lamp. The old code is deleted only after the new part has won.

1. **The safety net first.** A test that runs a whole turn through the real voice on recorded sound, and one lamp check run before and after every step. Today no test runs a whole turn through both halves of the voice together.
2. **`pai-mind`, built beside the voice.** The voice hands it the final line and speaks the answer as it streams back. That hand-over already exists in the voice.
3. **Delete, don't operate.** When the new mind is at least as good, the voice's old deciding code is deleted, one family at a time: the model call and its rules, memory's side of a talk, skills made by voice, the agents' work and news, the first-run walk.
4. **The light ring and the privacy slide** become `pai-light` and `pai-gate`, later.

There is no separate hearing, mouth or sound program. Splitting them can be looked at again when the voice is small and fully covered.

## 6. Decided on 20 Dec 2026

1. **Who decides what.** Many parts decide at once on the lamp, one choice starts things, and one mind finds the words.
2. **The mind is built new,** beside the voice, and compared with today's on a test lamp before it replaces anything.
3. **The skeleton and the test rig first,** then one piece at a time. The work lives on its own branch, with draft pull requests only. The migration is released first, and this work blocks nothing else.
4. **The lamp may want company:** a lean, a look, and one line only once the look is met. The goal is a robot that feels alive.
5. **No off switches.** Two builds are compared on one lamp. The model call nothing uses stops, and `pai-addons` is removed.
6. **Three changes ship only after a test with real people.** The tests come once the pieces they test are built.
7. **Answer time:** a sign of listening within half a second, a first word at about two seconds, never past three. Good enough is the bar; it is not to be over-optimised.
8. **Two kinds on the bus:** topics and services. An action is something the lamp does.
9. **The voice stays one program that hears and speaks.** Only the thinking moves out. Its safety net is built before anything in it changes.


## 7. Future work, once Brain v3 is stable

These come from comparing the design with how a human brain works (21 Dec 2026). None of them starts before every arrow in §2 flows on a real lamp and v3 is stable. Each one starts as a design note here and contract rows, like the rest.

1. **A focus in the world view.** In the Global Workspace Theory (Baars; Dehaene's brain-wide version), many specialists work at once and one item wins the competition for attention. That item is broadcast to all of them: a spotlight. `pai-world` holds the whole situation, which makes it a blackboard rather than a spotlight. The next step is one field, the focus right now, chosen by `pai-attention` and read first by every part. For example, "someone just said its name" beats "the room got quieter", so the reflexes, mood, Proactive and the mind agree on what matters this second.
2. **A part that notices its own mistakes.** This is the anterior cingulate, part 9 in §1, still missing. It watches decisions and outcomes as they happen: an answer dropped before a sound, a called line that never reached the mind, an act that failed. It lets the lamp recover at once ("sorry, say that again?") instead of the team finding the fault in the logs afterwards. It reads `mind/decision`, `robot/outcome` and the voice's turns, and raises an impulse for the repair.
3. **Prediction.** A brain is wired mostly backwards: what it expects shapes what it perceives. The lamp could get ready before it's asked, waking the mind and opening listening when a person turns to it, or guess where a sentence ends. It could also expect the next step of a routine, and let an expected voice or name tune its hearing.
4. **Learning everywhere, and at night.** Today the lamp learns in a few places (`pai-learn`'s notes, memory), and its models are trained elsewhere. Each part could tune itself from its own outcomes. A nightly pass, like sleep, would retrain the name model on the day's real calls and sort memory.
5. **A mood shaped by the body and the day.** A person's feelings ride on the body: tiredness, hours awake, how the day's talks went. The lamp's mood is a few numbers. It could take in time awake, how much it moved and spoke, and how its last acts went.
