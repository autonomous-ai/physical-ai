# What the robot knows

`pai.world` gives what your robot knows of the moment, in parts. It only reads.

## Greet whoever comes

```python
import pai

pai.connect()
was = None                                      # whether somebody was here; None until it can tell
for now in pai.world.listen():
    here = now["here"]
    if not isinstance(here, dict):
        continue                                # "unknown": the robot can't tell just now
    if here["someone"] and was is False:
        try:
            pai.gesture("nod")                  # somebody came
        except pai.LampError as error:          # asleep, or somebody talks to it
            print("no nod:", error)
    was = here["someone"]
```

```js
import * as pai from "@autonomous-ai/physical-ai";

await pai.connect();
let was = null;
for await (const { here } of pai.world.listen()) {
  if (typeof here?.someone !== "boolean") continue;
  if (here.someone && was === false) {
    await pai.gesture("nod").catch((error) => console.log("no nod:", error.message));
  }
  was = here.someone;
}
```

It nods when somebody comes and nobody was here. Whoever is there already as it starts gets no nod, so a restart isn't a
greeting. Nor does a second person who joins the first: `here` doesn't count people.

## Somebody is here, or a face is seen

| You want to know | Read |
|---|---|
| Is somebody here? | `now()["here"]["someone"]` |
| Since when? | `now()["here"]["since_us"]` |
| How many faces does it see right now? | `now()["people_in_view"]` |

- **`here`** holds for a minute or more after the last sign of somebody: a face, words to the robot, a hand on it. Its
  `since_us` stays the same for one stay, until the robot restarts. It means at the robot: somebody seen only across the
  room isn't here yet.
- **`people_in_view`** counts the faces seen just now. It is often 0 while somebody is here: in three recorded hours no face
  was in view for 67 to 86 % of that time. Whoever looks down or turns away isn't counted, and is still there.

Counted on one lamp, in one hour of 31 December: `here["someone"]` changed 11 times, `people_in_view` 684 times.
So greet, stop and count visits by `here`.

## "unknown" is an answer

| You read | It means |
|---|---|
| `"unknown"` | The robot can't tell just now, or this robot doesn't have it. |
| `None`, in JavaScript `null` | It knows that there is none: no language chosen, nothing said yet. |
| `0`, `False` | It looked or listened, and it is so. |

So look for the answer you need, and let everything else be no:

```python
if now["muted"] is False:   # not: if not now["muted"]
    pai.say("Good morning.")
```

```js
if (now.muted === false) await pai.say("Good morning.");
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
| `now()` | [`world/state`](../reference/topics.md#topic-world-state): whether somebody is here, the faces it sees, talk, light, air, touch, what the robot does. |
| `me()` | `language`, `zone`, `voice`. |
| `can()` | `apps`: the installed ones, with the tools each offers now. |
| `apps()` | One line from each app that tells something, and how long it lasts. These are the app's words. |
| `known()`, `today()`, `happened()` | `"unknown"` for now. |
| `get()` | All of them. |
| `listen()` | Each new `now()`, and one more when the robot falls silent. |

`now()["people"]` is who is in view, without names. `known()` is for whom the robot knows.
`apps()` hears only what comes after your first call. It is `"unknown"` until a line has come, or
until 10 minutes have shown that there is none. On a robot that doesn't tell them it stays `"unknown"`.
For a second robot, use its connection: `other.world.now()`.

## Wait for a quiet moment

`someone_talking` turns `False` 2 seconds after the last sound of talk, also between two sentences. So wait until it has
been `False` for 3 seconds. The [tea timer](../examples/tea_timer.py) glows when your tea is ready, and speaks then. After
two minutes it speaks all the same, so that no tea goes cold:

```python
import time

with pai.light("orange", 3):
    since = None  # since when it has been quiet
    for now in pai.world.listen(seconds=120):
        if now["someone_talking"] is not False:
            since = None
        elif since is None:
            since = time.monotonic()
        elif time.monotonic() - since >= 3:
            break
    pai.say("Your tea is ready.")
```
