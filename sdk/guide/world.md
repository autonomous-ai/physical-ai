# What the robot knows

`pai.world` gives what your robot knows of the moment, in parts. It only reads.

```python
import pai

pai.connect()
now = pai.world.now()
print(now["people_in_view"], now["someone_talking"])
```

```js
import * as pai from "@autonomous-ai/physical-ai";

const robot = await pai.connect();
const now = await pai.world.now();
console.log(now.people_in_view, now.someone_talking);
robot.close();
```

## "unknown" is an answer

| You read | It means |
|---|---|
| `"unknown"` | The robot can't tell just now, or this robot doesn't have it. |
| `None`, in JavaScript `null` | It knows that there is none: no language chosen, nothing said yet. |
| `0`, `False` | It looked or listened, and it is so. |

So look for the answer you need, and let everything else be no:

```python
if now["someone_talking"] is False:   # not: if not now["someone_talking"]
    pai.say("Your tea is ready.")
```

```js
if (now.someone_talking === false) await pai.say("Your tea is ready.");
```

When the robot says nothing for 3 seconds, all of `now()` is `"unknown"`. The fields stay. Only your
first call can be given a moment that is up to 6 seconds old.
A list can be `"unknown"` too, and that word has a length: ask `isinstance(now["people"], list)`, in
JavaScript `Array.isArray(now.people)`, before you count.
On a robot whose `now()["unknown"]` is `"unknown"`, a `0` or `False` can also come from a part that has
stopped: it doesn't say which. Newer robots list there what they can't tell.

## The parts

| Call | What it gives |
|---|---|
| `now()` | [`world/state`](../reference/topics.md#topic-world-state): who is in view, talk, light, air, touch, what the robot does. |
| `me()` | `language`, `zone`, `voice`. |
| `can()` | `apps`: the installed ones, with the tools each offers now. |
| `apps()` | One line from each app that tells something, and how long it lasts. These are the app's words. |
| `people()`, `today()`, `happened()` | `"unknown"` for now. |
| `get()` | All of them. |
| `listen()` | Each new `now()`, and one more when the robot falls silent. |

`now()["people"]` is who is in view, without names. `people()` is for whom the robot knows.
`apps()` hears only what comes after your first call. It is `"unknown"` until a line has come, or
until 10 minutes have shown that there is none. On a robot that doesn't tell them it stays `"unknown"`.
For a second robot, use its connection: `other.world.now()`.

## Wait for a quiet moment

The [tea timer](../examples/tea_timer.py) glows when your tea is ready, and speaks once nobody talks.
After two minutes it speaks all the same, so that no tea goes cold:

```python
with pai.light("orange", 3):
    for now in pai.world.listen(seconds=120):
        if now["someone_talking"] is False:
            break
    pai.say("Your tea is ready.")
```
