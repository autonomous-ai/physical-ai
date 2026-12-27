# The lamp's acts, and how to make one

An act is one thing the lamp does as a whole: a sneeze, a sad droop, a dance. It is **one Python file**, `acts/NAME.py`. Nothing else has to know of it: the lamp reads the name and the first line of its text, and from then on its mind can choose it.

You have never drawn one? About an hour, on a laptop, with no lamp.

| | what you do | about |
|---|---|---:|
| 1 | set up the 3D lamp, once | 3 min |
| 2 | find a video, and write down its poses and its beat | 15 min |
| 3 | write the act | 15 min |
| 4 | look at it, and make it go further | 15 min |
| 5 | ask three viewers who aren't told its name | 10 min |

## 1. Set up, once

You need Python 3, `curl` and [uv](https://docs.astral.sh/uv/). From the repository's root:

```sh
sh os/tools/mujoco/acts/setup.sh          # the lamp's 3D model; it ends with a picture of `peek`
alias acts='os/tools/mujoco/acts/.venv/bin/python os/tools/mujoco/acts/strip.py'
acts --front droop                        # eight pictures of one that people understand
```

Open the picture it names. If the head moves with its ring, you are ready.

## 2. From a video to poses and a beat

**Learn it from something real:** a person, an animal, a plant that closes. Look for a short clip in which one thing happens (Pexels, Mixkit and Wikimedia Commons say what you may use), and take two to eight seconds of it. Nobody copies the video; you take its *timing* and its *shape*.

Play it slowly and write down:

- **The poses it holds.** Three to six, no more. For each: is it high or low, near or drawn back, where does it look?
- **The time of each,** in seconds.
- **The beat.** Count along: how long is one step, one breath, one bounce? Half a second is a good beat. The poses then fall on beats: 1.5, 4, 6.
- **The one big moment,** and what gets ready for it. A sneeze is two breaths in; the "choo" is short.

The lamp has five joints. What each does, in degrees from standing:

| | + is | to use |
|---|---|---|
| `shoulder` | the arm forward and up | −30 to 24 |
| `elbow` | up | −30 to 30 |
| `nod` | the face up | −17 to 17 |
| `turn` | to the lamp's own right, so to the left as you look at it | −21 to 21 |
| `tilt` | the head on its side | −40 to 40, less what it turns. *And never the only thing that tells it: a lamp may leave it out* |

(A sway comes on top of these; the tool of step 4 says when it is too much.) Shapes that are measured already, to be bent: `from pai_act.flow import LEAN`, then `LEAN | {"turn": 10}`.

| | what you see |
|---|---|
| `TALL` | full height, looking level |
| `CHIN_UP` | high, its face to the sky |
| `LEAN` | 7 cm toward the person, looking at them |
| `PECK` | forward and down, its nose to the table |
| `CURL` | its head down over its own foot |
| `COIL` | small and low, looking level |
| `REAR` | drawn back 7 cm, watching |

## 3. Write it

`os/acts/acts/sneeze.py`, whole. It isn't in the library: write it off, and change it until it is yours.

```python
# Learned from: LINK, seconds 2 to 6, by AUTHOR, LICENCE.
from pai_act.flow import CHIN_UP, PECK, Flow, breathe, burst, glow


async def sneeze(robot, size=1.0, speed=1.0):
    """Draws its head back twice, higher each time, then sneezes down at the table and shakes itself."""
    await Flow(
        body=[
            (1.5, {"shoulder": -6, "elbow": 14, "nod": 9}),  # ah
            (2.2, {"shoulder": -4, "elbow": 9, "nod": 5}),
            (4.2, CHIN_UP),  # aah: twice as far, and slowly
            (5.0, CHIN_UP),  # held: two shapes alike are a stillness
            (7.6, PECK),  # choo
            (9.0, {"sway": 10, "side": 0.5}),  # a shake of the head
            (11.0, {}),  # and it stands again
        ],
        light=[
            (0, glow("warm", 0.35)),
            (2.2, glow("warm", 0.8), 2),
            (6.6, burst("white", beats=1.5), 0.3),  # brightest where the move is biggest
            (8.6, breathe("warm", 0.2, 0.45), 1),
        ],
        beat=0.5 / speed,
        size=size,
    ).play(robot)
```

- **`body`:** (beat, shape). A joint you don't name stays where it was; `{}` is standing again. Two shapes alike are a stillness. `sway`, `throw`, `dip` and `side` swing on top of a shape, for a dance or a shiver.
- **`light`:** (beat, paint, beats it takes to come). Paints: `glow`, `breathe`, `run`, `burst`, `fill`, `twinkle`, and `over` for two at once. Colours by name, as in `COLOURS`. An act without a light leaves the ring to what the lamp feels.
- **`beat`** is how long one beat is, in seconds. Take `size` and `speed`, as all do: the lamp makes an act smaller or quicker by them.
- **The first line of its text** is what the lamp's mind reads when it chooses. Say what somebody *sees* and what it means. End it with a full stop.
- **The first line of the file** says where you learned it: link, seconds, author, licence.
- More in [flow.py](../../sdk/python/src/pai_act/flow.py). To begin differently, read `droop.py` and `startle.py`, two that people understand.

**What makes people understand it**

- **Go further than the video.** One full reach, one real low, and the second time bigger than the first. Small moves are seen as a machine that adjusts itself.
- **All at one moment:** the biggest reach and the brightest light on the same beat.
- **Colour speaks first.** Blue with a sinking head is sad, pink is shy or in love, green is yes, red is anger. One colour for a fear or a hurt: changing ones look broken. *No red at the end of something calm.*
- **A dip of the head is a nod or a bow.** To hide or to sleep, go all the way down, and stay.
- **As soon as the body moves, people read the body** and hardly the ring. The light can help a move; it can't tell something else.
- **This body is good at** rising, sinking, swelling, peering, diving, going out. Hands, wings and hops are hard for it.
- **Never twice alike:** `random.choice((-1, 1))` for the side it turns to.

## 4. Look at it, and stay under the limit

```sh
acts --front sneeze           # eight pictures, as somebody sees it who sits before the lamp
acts --front --many sneeze    # 24, for a long one
acts --film sneeze            # a film (needs ffmpeg)
acts --check sneeze           # the limits alone, a second
```

It prints one line, and what is wrong under it:

```
sneeze: ok, 6.1 to 6.1 s, the arm's motors hold 0.78 of 0.98 N m, its weight 20 of 22 mm off
```

| the limit | why | where the others are |
|---|---|---|
| **0.98 N·m** held by a motor of the arm | what it is made to hold for long. More, and it gets hot and wears | the 24 below hold 0.62 to 0.77, the designer's as the lamp plays them at most 0.86 ([the PM's table](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123978144), part 3) |
| **22 mm** the lamp's weight off the middle | at 22 the body refuses the whole move, so that the lamp doesn't tip | 6 to 21 |
| how far and how quickly each joint goes | every lamp has to be able to | the tool says which joint, and by how much |

- **Too much?** Shoulder and elbow the same way, or less of both. Give a quick shape more beats.
- **`SLOWED`** means that one joint couldn't follow, so *all* of it got slower, and your beat with it. More beats there, or less way.
- *These are sums on the drawing's masses. Nobody has weighed the arm,* so stay well under, and nobody plays a new act on a real lamp before the PM says yes: the first time is slow, by daylight, with somebody beside it.
- `PYTHONPATH=src uv run --with pytest python -m pytest -q tests/test_acts.py`, from `sdk/python`, tries all acts as the body takes them.

**In the whole virtual lamp,** with its mind and its voice, an act is there after a build: `os/tools/virtual-lamp-docker.sh --build --brain`, and then ask for it ([brain-v3-try.md](../docs/brain-v3-try.md)).

## 5. Ask viewers who aren't told its name

You know what it is, so you can't see it any more. Three others can: people, or three fresh sessions of a model that can look at pictures.

```sh
alias viewers='os/tools/mujoco/acts/.venv/bin/python os/tools/mujoco/acts/viewers.py'
acts --front droop startle bob yawn sneeze
viewers deal sneeze droop startle bob yawn     # without names, in another order for each; prints the question
viewers count                                  # once their answers lie in a.txt, b.txt, c.txt
```

1. **Before anybody looks, write down which words you'd count as right.** Afterwards everything seems to fit.
2. **Say nothing:** not the name, not "is it a sneeze?". Only the question that it prints.
3. **Mix yours with four others.**
4. **Two of three say it:** good. **Two of three say the same *other* thing:** then that is what you have drawn. Give it that name, it is the better act.
5. **Read their reasons too.** A speck in the picture has once made a whole result.
6. **Twice not understood:** take another idea. New viewers each time, nobody looks twice.

## 6. Bring it in

As with every piece ([brain-v3-start.md](../docs/brain-v3-start.md)): say on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006) in one line which act you take, branch from `first/brain-v3`, and ask for a read with your picture's line, the words of your three viewers and the clip's licence.

## The 24 that are made this way

Three viewers saw all of them on 27 December, by step 5: models with stills, no person yet. **Alive** is the average of their numbers, of 10.

**Free to take.** Say so on the issue first. The file is there; keep its name unless it shows something else.

| act | meant | what they saw | alive | what may lift it |
|---|---|---|---:|---|
| `cower` | frightened, small, trembling | sad, droops its head, then recovers · hangs its head, sad, then recovers · ashamed, hides its face, peeks back | 7.7 | read as sad and ashamed: it sinks too slowly for a fright |
| `recoil` | starts back at something | sudden surprise, looks up, then settles · startled, snaps upright with a white flash · sudden alert, looks up, settles | 4.3 | read as a glance up: the way back is hardly seen from the front |
| `delight` | delighted | startles awake, perks up, looks excited · glances aside, then perks up, surprised · perks up, looks up, has an idea | 6.3 | read as a surprise or an idea: nothing in it goes on being glad |
| `sigh` | one long breath, tired | looks up, then ponders something off side · perks up, then cocks its head, curious · looks up, then tilts, pondering | 6.3 | read as wondering: the sinking is the weak half |
| `yawn` | a yawn, and a stretch | ducks, then stretches up gazing at you · peers down, stretches up tall, looks again · ducks, then stretches up to look | 7.0 | read as stretching to look: it needs the sleepiness before it |
| `lean` | comes near, stays with you | looks around curiously, tilting its head · tilts head, wondering about something · leans in, curious, considering something | 6.0 | read as curious: the head's tilt says more than the coming near |
| `dance_tango` | a tango | restless, lively, looking everywhere, agitated excitement · swaying along to slow music · restless, looking about, growing annoyed | 6.7 | read as restless or as slow swaying: no beat to be seen |
| `dance_body_wave` | a wave through the body | stretches, looks all around, plays with wonder · looking around in wonder, ducking and rising · exploring, peering all around in wonder | 8.0 | very alive, and nobody saw a dance: exploring the air. *A better name may be all it needs* |
| `light_show_music` | a light show with a beat | gently swaying in a repeating colour loop · mood light slowly nodding on a loop · mood light cycling, gently bobbing | 3.0 | the least alive of all. Two redrawn lights didn't beat it (8122557559) |
| `doze` | nods off | nods twice, saying yes · slow nods, dozy or politely agreeing · slow nodding, sleepy or agreeing | 5.7 | half read as saying yes: the head has to sink further, and stay |

New ones are as welcome. Seen by strangers in older drawings, and in no act yet: a **sneeze**, a **whale** that comes up and blows, somebody **taking a photo**, a **match** that is lit.

**Understood, or taken: please leave them.** A new drawing of something that people understand has nothing to win.

| act | meant | what they saw | alive |
|---|---|---|---:|
| `droop` | sad, loses heart | hangs head sadly, feeling down · turns blue and droops, feeling down · turns sad, hangs its head | 7.7 |
| `hide` | shy, hides its face | bows low, ashamed or tenderly sorry · goes shy, hides its face, peeks back · shy, bashful, bows its head | 7.7 |
| `startle` | startled | startled, snaps upright, alert surprise · alarmed, stretches up and stares · startled, stares up, then relaxes | 5.0 |
| `tilt` | a questioning tilt | quick curious head tilt, "hm?" · brief "hm?" head tilt · curious little head tilt | 5.3 |
| `peek` | peeks to the side | leans to peek at something beside it · quick curious look off to one side · quick interested glance to one side | 6.0 |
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

They are recordings that an animation designer made: `acts/NAME.py` plays `recordings/NAME.json` in one line, `robot.play("NAME")`. Don't change them, don't make a second one of the same meaning, and don't take a recording apart. Whoever finds that one isn't understood says so on the issue, and it goes to the designer.

`acknowledge` `confused` `curious` `excited` `fear` `goodbye` `greeting` `happy_wiggle` `headshake` `laugh` `listening` `music_chill` `music_classical` `music_groove` `music_hiphop` `music_hype` `music_jazz` `music_rock` `music_waltz` `nod` `playful` `sad` `scanning` `shock` `shy` `sleepy` `stretching` `sway`

`sway` plays the recording called `idle`. `dance_long` is three of them in a row, for when somebody asks for a long dance.

The other five have no move: `whisper` and `drowsy` are ways to speak, `hm`, `waking` and `falling_asleep` are sounds.

How the lamp chooses, plays and ends an act: [act.md](../docs/act.md).
