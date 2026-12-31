# Make a lamp act on your laptop

A lamp act combines a movement with light on one clock. You’ll make a sparrow that spots a seed, pecks twice and looks up. You can see it in 3D, check the motion and change it without a lamp, an account or a model key.

An act lives in **`os/acts/acts/NAME.py`**. The function has the same name as the file. Start on a branch from `first/brain-v3`. To revise a library act, [claim it first](#claim-an-existing-act-for-revision).

## 1. See your first act

Use a terminal with [uv](https://docs.astral.sh/uv/) and `curl`. Run every shell block from the **repository root** in the same terminal. Setup creates a private Python 3.12 environment and builds the lamp in MuJoCo, the 3D simulator. Allow a few minutes the first time.

```sh
sh os/tools/mujoco/acts/setup.sh
```

Look for `peek: ok` and a path ending in `os/tools/mujoco/acts/out/peek.png`. Open it. It’s one sheet of eight stills. Read left to right across the top row, then the bottom row. Each frame shows its number at the upper left and the time at the upper right. The lamp leans out to look around a corner.

These two shortcuts last for this terminal session. Paste them again if you start a new one.

```sh
acts() {
  os/tools/mujoco/acts/.venv/bin/python os/tools/mujoco/acts/strip.py "$@"
}
viewers() {
  os/tools/mujoco/acts/.venv/bin/python os/tools/mujoco/acts/viewers.py "$@"
}
acts --front droop
```

Open `os/tools/mujoco/acts/out/droop.png`. From the front, watch the head sink and the ring turn blue.

- **Intel Mac** — Setup installs the MuJoCo 3.3.7 wheel just for this preview. Other platforms use the shared simulator requirements. If you hit a `MUJOCO_PATH` error with an earlier guide, rerun the setup command above on this branch.
- **Lamp model** — Setup reads the checked-out CAD file if present. With a Git LFS pointer it downloads and verifies a copy under `os/tools/mujoco/acts/out/`. It leaves the tracked file and Git settings alone.
- **Upgrading from the early draft** — If `git ls-files -v robots/lamp/hardware/cad/glb/lamp.glb` starts with a lowercase `h` because of the old setup, run `git update-index --no-assume-unchanged -- robots/lamp/hardware/cad/glb/lamp.glb`. Check `git status` and leave that CAD file out of your act’s commit.

## 2. Find the poses and the beat

Watch [Uusijani’s tree sparrow](https://commons.wikimedia.org/wiki/File:Eurasian_Tree_Sparrow_%28Passer_montanus%29_pecking.webm) from 3.25 to 6.75 seconds (CC0). Slow it down. A **pose** is the shape the lamp makes at one instant. Pick a few poses you can recognise in silhouette, then decide how long each takes.

| What to watch | What the lamp does | Beat |
|---|---|---|
| The bird fixes its gaze | Turn to one side, look down and hold | 1.4–2 |
| Its beak dips and rises | Reach forward, then lift halfway | 3–4 |
| It pecks again | Dip on the other side and light the table | 5 |
| It pauses | Exaggerate the pause by looking up, then return to standing | 6.8–9 |

The lamp moves more slowly than the bird. Keep the rhythm and stretch the time. Divide seconds from the start by seconds per beat. At half a second per beat, **2.1 seconds ÷ 0.5 = beat 4.2**. For your own clip, keep the link, time range, author and licence.

Joint angles are **degrees from standing**. Left and right belong to the lamp.

| Joint | Positive direction | Range to draw in |
|---|---|---|
| `shoulder` | Arm forward and up | −30 to 24 |
| `elbow` | Arm up | −30 to 30 |
| `nod` | Face up | −17 to 17 |
| `turn` | Lamp’s right, your left when you face it | −21 to 21 |
| `tilt` | Head rolls to the side | Keep `abs(tilt) + abs(turn)` within 40° |

For example, a turn of +14° with a tilt of −8° uses 22°. Leave room for any sway. Try `--no-tilt` too. Some lamps omit the roll, and it can be hard to see on a round head.

## 3. Draw the act

Create **`os/acts/acts/sparrow.py`** and copy this block into it. The source comment credits the clip. The first line of the function’s docstring tells the lamp what the act looks like when it chooses one.

```python
# Uusijani, CC0, 3.25–6.75 s. Study of a tree sparrow pecking.
# https://commons.wikimedia.org/wiki/File:Eurasian_Tree_Sparrow_(Passer_montanus)_pecking.webm
import random

from pai_act.flow import Flow, glow


async def sparrow(robot, size=1.0, speed=1.0):
    """Spots a seed, pecks twice like a sparrow, then looks up to see who's there."""
    side = random.choice((-1, 1))
    watch = {"turn": 14 * side, "tilt": -8 * side, "nod": -10, "elbow": -5}
    peck = {"shoulder": 15, "elbow": -23, "nod": -17, "tilt": 0}
    gold = glow("yellow", 0.85)
    dim = glow("warm", 0.25)
    await Flow(
        body=[
            (1.4, watch),
            (2, watch),
            (3, peck),
            (4, {"shoulder": 8, "elbow": -4, "nod": 3, "turn": 0}),
            (5, peck | {"turn": -8 * side}),
            (6.8, {"shoulder": 0, "elbow": 13, "nod": 12, "turn": -16 * side}),
            (7.6, {"turn": -16 * side}),
            (9, {}),
        ],
        light=[
            (0, dim),
            (2.7, gold, 0.4),
            (3.1, dim, 0.8),
            (4.7, gold, 0.4),
            (5.1, glow("warm", 0.55)),
            (7.4, dim),
        ],
        beat=0.5 / speed,
        size=size,
    ).play(robot)
```

- **Timing.** `async def` lets the lamp do other work while the act plays. `await` waits for the movement to finish. `Flow` keeps the body and ring on the same beat. `speed` changes the pace and `size` scales the poses.
- **Body.** Each pair gives a beat and a pose. Omitted joints keep their previous values. That’s why the first peck keeps the turn from `watch`. Repeat a pose to hold it. Use `{}` to stand again. The head follows the arm with a slight delay.
- **Variation.** `random.choice` mirrors the movement. Here `side` is a sign, +1 or −1. To add a swing, put `"sway": 6, "side": 0.5` **inside a pose**. That means 6° each way and half a beat from side to side. `throw` changes how far the head counters the swing and `dip` adds a dip in degrees on each beat.
- **Light.** A cue gives the start beat, paint and optional fade in beats. The first paint at beat zero appears immediately. Later fades default to one beat. `gold` starts at 2.7 and reaches full intensity at 3.1, just as the head dips.
- **Try one change.** Move the second peck farther to one side or hold the upward look longer. Compare both versions. For more poses, try `LEAN | {"turn": 10}` after importing `LEAN`. [flow.py](../../sdk/python/src/pai_act/flow.py) defines `COLOURS`, the paints and the poses `TALL`, `CHIN_UP`, `LEAN`, `PECK`, `CURL`, `COIL` and `REAR`.

## 4. Watch it and check the limits

```sh
acts --front sparrow
acts --check sparrow
acts --front --no-tilt --out os/tools/mujoco/acts/out/without-tilt.png sparrow
acts --front --many --out os/tools/mujoco/acts/out/sequence.png sparrow
```

Open `sparrow.png` and `sequence.png` under `os/tools/mujoco/acts/out/`. The first picks eight contrasting moments. The second shows 24 evenly spaced frames. With FFmpeg installed, `acts --front --film sparrow` makes a silent `sparrow.mp4` there too. The preview draws the requested poses. Motor lag and actual ring brightness can differ on a lamp.

Here’s the check line from the example on an Intel Mac.

```text
sparrow: ok, 4.7 to 4.7 s, the arm's motors hold 0.78 of 0.98 N m, its weight 19 of 22 mm off
```

| Output | What to do |
|---|---|
| `ok` | The sampled variations passed. The times are the shortest and longest plays at normal size and speed. |
| `SLOWED` | The act still plays. One joint needed more time, so the whole sequence stretched. Give that transition more beats or shorten the travel. In the first draft, the elbow went from +8° to −30° in one beat. Shortening the motion to −5° through −23° and adjusting the recovery brought the act from 8.1 s to 4.7 s. |
| `NOT YET` | Read the reasons underneath. A limit failed. Edit and check again before submitting. |

**Torque** in newton-metres (N·m) estimates how hard the shoulder or elbow motor works to hold the pose. The preview compares it with 0.98 N·m. **Offset** in millimetres is the horizontal distance from the centre of the base to the lamp’s centre of mass. Stay below 22 mm. Try moving the shoulder and elbow in the same direction or reducing both angles. These are estimates from the design. Leave a margin and keep new acts in simulation until the PM clears a supervised slow trial.

Run the SDK tests with your file in place. The parentheses bring you back to the repository root.

```sh
(cd sdk/python && PYTHONPATH=src uv run --no-project --python 3.12 --with pytest --with 'websockets>=15,<17' python -m pytest -q tests/test_acts.py)
```

The [whole virtual lamp](../docs/brain-v3-try.md) includes an act after a rebuild. Its keyless mode uses scripted replies, so asking for a newly named act may do nothing. The preview above runs your Python file directly.

## 5. Find out what someone else sees

Before sharing anything, write down what you’d count as recognition. For this example, look for a bird or two pecks. Mix your act with four others and make three sets.

```sh
acts --front sparrow droop startle bob yawn
viewers deal sparrow droop startle bob yawn
```

Under `os/tools/mujoco/acts/out/viewers/`, each letter has its own shuffled order. Give each of three people or fresh model sessions **only** their own folder (`a/`, `b/` or `c/`) and the matching question printed by `deal`. Keep `key.json`, the original filenames and your intended meaning to yourself.

Save the first viewer’s answers in **`os/tools/mujoco/acts/out/viewers/a.txt`** beside `a/`. Use `b.txt` and `c.txt` for the others. Each file needs one line per sheet, numbered 01 through 05. For example, a line might look like this.

```text
01 | leans out to look around a corner | 7
```

Then run `viewers count`. It matches the answers by act and averages how alive the movement looked, from 1 to 10. If two viewers recognise the movement, keep it. If two agree on another meaning, change the pose or the name. For a fresh round use a new folder, for example append `--to os/tools/mujoco/acts/out/round2` to **both** commands, and ask new viewers.

## 6. Submit your own act

Name your file and function alike. Include your source credit and open a draft pull request into `first/brain-v3`. Keep preview images, the video and viewer files local. In the [review request on #13006](https://github.com/autonomous-ai/physical-ai/issues/13006), include the PR link, full commit hash, the **whole line from `acts --check NAME`** like the one in step 4, any warnings, the three viewers’ words and the source licence. See [how the teams review changes](../docs/brain-v3-owners.md).

## The 24 that are made this way

Three viewers saw all of them on 27 December, by step 5: models with stills, no person yet. **Alive** is the average of their numbers, of 10.

### Claim an existing act for revision

Post the act’s name on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006) before you start. Keep the filename unless the meaning changes.

| act | meant | what they saw | alive | what may lift it |
|---|---|---|---:|---|
| `cower` | frightened, small, trembling | sad, droops its head, then recovers · hangs its head, sad, then recovers · ashamed, hides its face, peeks back | 7.7 | read as sad and ashamed: it sinks too slowly for a fright |
| `recoil` | starts back at something | sudden surprise, looks up, then settles · startled, snaps upright with a white flash · sudden alert, looks up, settles | 4.3 | read as a glance up: the way back is hardly seen from the front |
| `delight` | delighted | startles awake, perks up, looks excited · glances aside, then perks up, surprised · perks up, looks up, has an idea | 6.3 | read as a surprise or an idea: nothing in it goes on being glad |
| `sigh` | one long breath, tired | sighs, sinks down sadly, then slowly perks up · slowly bows, sinks shyly, then perks up · sinks shyly, rests, then slowly peeks up again (drawn anew; ten AI viewers of a film of a real lamp, 31 December, six of ten a sigh) | 6.0 | four saw it sink shyly: nothing before the breath says why |
| `yawn` | a yawn, and a stretch | ducks, then stretches up gazing at you · peers down, stretches up tall, looks again · ducks, then stretches up to look | 7.0 | read as stretching to look: it needs the sleepiness before it |
| `lean` | comes near, stays with you | looks around curiously, tilting its head · tilts head, wondering about something · leans in, curious, considering something | 6.0 | read as curious: the head's tilt says more than the coming near |
| `dance_tango` | a tango | restless, lively, looking everywhere, agitated excitement · swaying along to slow music · restless, looking about, growing annoyed | 6.7 | read as restless or as slow swaying: no beat to be seen |
| `dance_body_wave` | a wave through the body | stretches, looks all around, plays with wonder · looking around in wonder, ducking and rising · exploring, peering all around in wonder | 8.0 | very alive, and nobody saw a dance: exploring the air. *A better name may be all it needs* |
| `light_show_music` | a light show with a beat | gently swaying in a repeating colour loop · mood light slowly nodding on a loop · mood light cycling, gently bobbing | 3.0 | the least alive of all. Two redrawn lights didn't beat it (8122557559) |
| `doze` | nods off | nods twice, saying yes · slow nods, dozy or politely agreeing · slow nodding, sleepy or agreeing | 5.7 | half read as saying yes: the head has to sink further, and stay |

New ones are as welcome. Seen by strangers in older drawings, and in no act yet: a **sneeze**, a **whale** that comes up and blows, somebody **taking a photo**, a **match** that is lit.

### Already understood or claimed

Leave these as they are.

| act | meant | what they saw | alive |
|---|---|---|---:|
| `droop` | sad, loses heart | hangs head sadly, feeling down · turns blue and droops, feeling down · turns sad, hangs its head | 7.7 |
| `hide` | shy, hides its face | bows low, ashamed or tenderly sorry · goes shy, hides its face, peeks back · shy, bashful, bows its head | 7.7 |
| `startle` | startled | startled, snaps upright, alert surprise · alarmed, stretches up and stares · startled, stares up, then relaxes | 5.0 |
| `tilt` | a questioning tilt | quick curious head tilt, "hm?" · brief "hm?" head tilt · curious little head tilt | 5.3 |
| `peek` | peeks out shyly from hiding | bows shyly, peeks up, then perks up · bows bashfully, peeks up, hides again, then brightens · bows low, peeks up shyly, then perks up (drawn anew; ten AI viewers of a film of a real lamp, 31 December, ten of ten a peek) | 6.6 |
| `shrink` | afraid, makes itself small | shy, ducks its head aside, peeking down · flinches down, ashamed or disappointed · flinches, cowers, ducks again, recovers | 7.3 |
| `bob` | three glad little bounces | bobs up and down, eager, excited · two little hops, excited or calling me · eagerly nodding yes, pleased | 5.3 |
| `dance_skeleton` | dances | dancing happily to music · sweet, flirty little dance · joyful wiggly dance | 7.0 |
| `dance_strike_a_pose` | dances, with poses | dancing around, showing off joyfully · showing off in a lively party dance · excited chatter, twisting and dancing | 7.3 |
| `dance_twist` | dances the twist | happy wiggle, bouncing with delight · bouncy cheerful dance, having fun · bouncing happily, dancing to a tune | 7.3 |
| `dance_whistle_bounce` | bounces to a tune | bouncing side to side, grooving to a beat · dancing happily, bobbing side to side · grooving side to side, very lively | 7.0 |
| `light_show` | fireworks | daydreaming, slowly gazing around through moods · slow colour-changing dance, looking about · telling a story through changing moods | 5.7 |
| `light_show_calm` | the sea, calm | quietly watching, breathing slowly, calm · resting quietly, breathing, one slow look up · dozing, slow breathing, one stretch | 4.7 |
| `dance_529` | three dances with three lights | stop, then go, then bows goodnight · signals no, then yes, then switches off · says no, then yes, then bows | 4.3 |

- The two light shows are read by their ring, which is small in these pictures: seen large, three of three said fireworks and the sea. They are filmed on the real lamp next.
- `dance_529` is the oldest, a sample in three parts, and others count beats by it.

## The designer's 28 are never redrawn

An animation designer made these recordings. `os/acts/acts/NAME.py` plays `os/acts/recordings/NAME.json` with `robot.play("NAME")`. Don't change them, don't make a second one of the same meaning, and don't take a recording apart. Whoever finds that one isn't understood says so on the issue, and it goes to the designer.

`acknowledge` `confused` `curious` `excited` `fear` `goodbye` `greeting` `happy_wiggle` `headshake` `laugh` `listening` `music_chill` `music_classical` `music_groove` `music_hiphop` `music_hype` `music_jazz` `music_rock` `music_waltz` `nod` `playful` `sad` `scanning` `shock` `shy` `sleepy` `stretching` `sway`

`sway` plays the recording called `idle`. `dance_long` is no recording: it is one dance in three parts of its own, for when somebody asks for a long dance.

Five acts use sound alone. `whisper` and `drowsy` are ways to speak, `hm`, `waking` and `falling_asleep` are sounds.

How the lamp chooses, plays and ends an act: [act.md](../docs/act.md).
