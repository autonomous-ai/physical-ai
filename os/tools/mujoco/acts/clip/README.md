# An act learned from a clip

The 529 is good because it was learned from a video: every picture of it looked at, its beat measured, then drawn as
poses with a rhythm on top. This does the first half for any clip.

```sh
python3 os/tools/mujoco/acts/clip/clip.py CLIP OUT --from 2 --to 9      # a Mac with ffmpeg; nothing to install
```

| OUT gets | For |
|---|---|
| `sheet-01.jpg`, ... | Eight pictures a second, each with its skeleton. **Look at every one first** |
| `skeleton.mp4` | The clip with its skeleton: the left half of the side by side |
| `moves.json` | The curves, the poses it holds, its beat |

It prints what moves most, the beat, and a draft for `pai_act.flow.Flow`. Apple's Vision reads people, cats and dogs. A
bird or a drawn figure it can't read: the sheets are made all the same, and the rest is by eye.

## From the clip to the lamp

| The body | The lamp |
|---|---|
| Hips to one side, or where it looks | The base's `turn`, or `sway` when it goes with the beat |
| Tall, or crouched | `shoulder` and `elbow` together |
| Leaning in, drawing back | `shoulder` |
| Face up or down | `nod` |
| Head on one side | `tilt` |
| A bounce | `dip` |

1. **Write down in beats what makes it recognisable:** which part goes first, what goes against it, the one big moment,
   how it ends. Don't copy joint by joint.
2. **The poses first,** each held long enough to be read. Then the rhythm on top. Then the light, then the words.
3. **Before a big move a small one the other way;** after it, the head comes to rest last. That is what makes a drawn
   figure look alive.
4. **Clip and lamp side by side:** the same thing at the same moment.

## Where to look

- **Free to use, as files:** Wikimedia Commons, the Internet Archive. Old cartoons and silent films are there whole, and
  they are the best teachers for a body without words.
- **Anything a person may watch openly** is good to learn from: a music video, a dance lesson, a match, a cartoon. No
  log-in, nothing around a block; where a site doesn't want programs, take another clip of the same move.
- **Take the movement, never the rest:** no song, no clip, no character's name or voice, in the repository or on a robot.
  The act has a name and words of its own. The clip's link stands in the act's notes.

## Moves people know, and what carries them

| Move | On the lamp |
|---|---|
| The glide backwards | The base slides smoothly one way while the head steps the other; then a sharp look over the shoulder, and still |
| The robot | One joint at a time, a hard stop with a tiny bounce, the light changing at each stop |
| Disco | Tall to the upper right, small to the lower left, on the beat; the light of a mirror ball |
| The twist | Quick hips while the whole body sinks slowly and comes up again |
| The wave | One joint after the other from the foot to the head, and back |
| Rock | The head thrown down on each beat, the arm after it; ends with the head thrown round |
| The club nod | Only the head, to one side on each beat. The rest stands still, dead serious |
| Poses for a camera | Pose, pose, pose, each frozen on a beat with a flash of light |
| The zombie | Head on one side, two beats left, two beats right, green |
| The DJ | One ear to the headphone, nodding; still; the drop |
| Leaving the stage | One last line, the head drops, it turns away slowly |
| The royal wave | Small, slow, side to side, very pleased |
| The boxer before the bell | Quick small bounces, two feints, chin down |
| The goal | Shoots up tall, looks round at everybody, shakes all over |
| The sneak | Low and long, three quick steps, frozen, a look both ways |
| The double take | Looks, looks away, snaps back, up tall |
| The happy dance | Nose to the sky, quick hips |
| The little hop | Down, up, down, up, forward; then a look back to see who saw it |
| Caught dancing | Dances, freezes in the middle, looks round innocently, goes on |
| The guilty dog | Head down, a look up from below, and quickly away |
| The cat and the cup | Stretches out slowly, looks at you, one push, looks down after it |
| The two bread rolls | Tiny side steps, two kicks, a split, a bow, all with a straight face |
