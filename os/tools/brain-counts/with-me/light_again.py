#!/usr/bin/env python3
"""Somebody asks for "a little dimmer", the talk does it, and the thinking wishes for the same once more by itself (core-loop-m2, 8202671059 on #13165: asked for at 5:55:17 and done, and by the thinking at :18, :25 and :29). Then "a little" is two or three times a little. How often does the light really go again?

    light_again.py BUS...      with act/request act/progress thought/step
    light_again.py --test

No model, no word anybody said: names of lights and counts. A thought's light that answers a line of theirs is taken out as the talk's (`its_own`, `stream.rs`), and one that names no line goes out as an idea of its own. So, for each light the *talk* asked for and that began or was done:
- did the thinking ask for a light *the same way* in the `LATELY` s after, and did one of those begin: `dimmer` after `dimmer`, a colour after the same colour. "warmer" after "warm" is the same way as well, "off" after "dimmer" isn't
- how often it did so again
- **had the thought begun before the talk's light went, or behind it?** Before: it couldn't know that it was done. Behind: it did, or could
- *by chance*: how often a light that way by the thinking began in any `LATELY` s of the same files that lie not behind such a wish
**Bars, set before the run,** over twenty lights by the talk: it's a fault if one begins again behind at least 1 in 10 of them, and at least three times as often as by chance. *Then where most thoughts began says what's missing: before, that they are asked for something the talk is doing just now; behind, that it is done.* Under twenty: too few to say.
**What it can't show:** whether the ring really changed: another light may lie over it, and at the lowest step `dimmer` does nothing."""
import bisect
import collections
import gzip
import json
import pathlib
import sys
import tempfile

LATELY = 30_000
STEPS = {"brighter": "dimmer", "dimmer": "brighter", "warmer": "cooler", "cooler": "warmer"}
WAY = {"warm": "warmer", "cool": "cooler", "white": "cooler", "bright": "brighter", "dim": "dimmer"}


def way(what):
    what = str(what or "").strip().lower().rpartition(".")[2]
    return WAY.get(what, what)


def light(action):
    """The name of the light an ask is for, or None. One with its seconds goes out as a call of the tool `light` (contract 0.195), and so go nearly all of the thinking's: without those the first run read none of them, and "0 of 54" said nothing (prints 3729 to 3731)."""
    if action.get("kind") == "light":
        return action.get("what")
    return (action.get("args") or {}).get("to") if action.get("kind") == "call" and action.get("what") == "light" else None


def rows(names):
    out = []
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if not any(topic in text for topic in ('"act/request"', '"act/progress"', '"thought/step"')):
                    continue
                try:
                    one = json.loads(text)
                    out.append((one["at"], one["t"], one["b"]))
                except (ValueError, KeyError, TypeError):
                    continue
    return sorted(out, key=lambda one: one[0])


def count(found):
    asks, went, steps, ahead = {}, {}, {}, None
    for at, topic, body in found:
        if topic == "act/request":
            if light(body.get("action") or {}) and body.get("from") in ("talk", "thought") and body.get("id") not in asks:
                asks[body["id"]] = (at, body["from"], way(light(body["action"])), body.get("cause"))
                if isinstance(body.get("at_us"), (int, float)):
                    ahead = at - body["at_us"] / 1000      # the lamp's own clock against the file's
        elif topic == "act/progress":
            if body.get("status") in ("started", "done"):
                for name in {body.get("id"), body.get("cause")} & asks.keys():
                    went.setdefault(name, at)
        elif topic == "thought/step":
            steps[body.get("id")] = body.get("at_us")
    talk = sorted((went[name], what) for name, (_, by, what, _) in asks.items() if by == "talk" and name in went)
    own = sorted((went.get(name), at, what, cause) for name, (at, by, what, cause) in asks.items() if by == "thought" and name in went)
    asked = sorted((at, what, cause) for at, by, what, cause in asks.values() if by == "thought")
    out, taken = [], set()
    for n, (at, what) in enumerate(talk):
        # Till the next light that they ask for: what comes behind that is behind that.
        until = min([at + LATELY] + [later for later, _ in talk[n + 1:n + 2]])
        # The wish may have gone out a moment before the talk's light was seen to go.
        wished = [one for one in asked if at - 2_000 <= one[0] < until and one[1] == what]
        began = [one for one in own if at <= one[0] < until and one[1] >= at - 2_000 and one[2] == what]
        taken.update(one[:2] for one in began)
        knew = collections.Counter()
        for _, _, _, cause in began:
            began_us = steps.get(cause)
            knew["not known" if began_us is None or ahead is None else "before" if began_us / 1000 + ahead < at else "behind"] += 1
        undone = any(at <= one[0] < until and one[1] >= at - 2_000 and one[2] == STEPS.get(what) for one in own)
        out.append((what, len(wished), len(began), knew, undone))
    # Chance: over all else of the files, one stretch behind the other, how many had a light by the thinking that way; "that way" as the talk's lights were spread.
    ways, stretches = collections.Counter(what for _, what in talk), []
    if found:
        starts = [at for at, _ in talk]
        for since in range(int(found[0][0]), int(found[-1][0]), LATELY):
            n = bisect.bisect_right(starts, since + LATELY) - 1
            if n < 0 or since - starts[n] >= LATELY:
                stretches.append({what for at, _, what, _ in own if since <= at < since + LATELY})
    chance = sum(times * sum(what in one for one in stretches) for what, times in ways.items()) / (len(stretches) * len(talk)) if stretches and talk else 0.0
    return out, chance, len([1 for _, by, _, _ in asks.values() if by == "thought"])


def tell(out, chance, lights):
    n, again = len(out), [one for one in out if one[2]]
    knew = sum((one[3] for one in out), collections.Counter())
    print(f"{n} lights asked for by the talk went; the thinking asked for {lights} in all\n\n| | |\n|---|---:|\n| the thinking wished the same way again within {LATELY // 1000} s | {sum(one[1] > 0 for one in out)} |\n| **and one of those began** | **{len(again)}** |\n| *by chance, of {n}* | *{chance * n:.1f}* |")
    print(f"| so many times in all | {sum(one[2] for one in out)}, the most behind one {max((one[2] for one in out), default=0)} |\n| the thought had begun before the talk's light went · behind it · not known | {knew['before']} · {knew['behind']} · {knew['not known']} |")
    print(f"| of the {sum(one[0] in STEPS for one in out)} that were a step (brighter, dimmer, warmer, cooler): one step more began · a step back | {sum(one[0] in STEPS for one in again)} · {sum(one[4] for one in out)} |")
    ways = collections.Counter(one[0] for one in again)
    print("\nWhich way: " + (" · ".join(f"{what} {times}" for what, times in ways.most_common()) or "none"))
    said = "nothing can be said: not one light of the thinking's was read" if not lights else "too few to say" if n < 20 else "a fault" if 10 * len(again) >= n and len(again) >= 3 * chance * n else "no fault"
    if said == "a fault":
        said += ": " + ("it isn't told that the talk is doing it" if knew["before"] > knew["behind"] else "it wishes again though it was done")
    print(f"\n- **{said}**")
    return said


def test():
    def day(again, began_s, what="dimmer", lamp="dimmer", chance=False, starts=True, n=25):
        found = []
        for k in range(n):
            t = 1_000_000 + k * 200_000
            ask = lambda at, name, by, light, cause=None: (at, "act/request", {"id": name, "from": by, "cause": cause, "at_us": (at - 500) * 1000, "action": {"kind": "light", "what": light} if by == "talk" else {"kind": "call", "what": "light", "args": {"to": light, "seconds": 60}}})  # noqa: B023,E731
            went = lambda at, name: (at, "act/progress", {"id": name, "kind": "light", "status": "started"})  # noqa: E731
            found += [ask(t, f"t{k}", "talk", what), went(t + 500, f"t{k}")]
            if k % 5 < again:
                for at in (3_000, 9_000):
                    found += [(t + at - 100, "thought/step", {"id": f"s{k}-{at}", "at_us": (t + began_s * 1000 - 500) * 1000}), ask(t + at, f"o{k}-{at}", "thought", lamp, f"s{k}-{at}")]
                    found += [went(t + at + 400, f"o{k}-{at}")] * starts
            if chance:
                for at in range(40_000, 200_000, 20_000):
                    found += [ask(t + at, f"c{k}-{at}", "thought", lamp), went(t + at + 400, f"c{k}-{at}")]
        return sorted(found, key=lambda one: one[0])
    assert tell(*count(day(2, 0))) == "a fault: it isn't told that the talk is doing it"
    assert tell(*count(day(2, 2))) == "a fault: it wishes again though it was done"
    assert tell(*count(day(0, 0))).startswith("nothing can be said") and tell(*count(day(2, 0, lamp="blue"))) == "no fault"
    assert tell(*count(day(2, 0, chance=True))) == "no fault", "it does that all the time"
    assert tell(*count(day(2, 0, starts=False))) == "no fault", "wished and never begun"
    assert tell(*count(day(2, 0, what="warm", lamp="warmer"))).startswith("a fault") and tell(*count(day(5, 0, n=19))) == "too few to say"
    back = count(day(5, 0, lamp="brighter"))[0]
    assert all(one[4] and not one[2] for one in back)
    assert light({"kind": "light", "what": "warm"}) == light({"kind": "call", "what": "light", "args": {"to": "warm"}}) == "warm" and light({"kind": "call", "what": "set_volume", "args": {"to": "3"}}) is None
    out, _, _ = count(day(5, 0))
    assert {tuple(one[1:3]) for one in out} == {(2, 2)}, out
    with tempfile.TemporaryDirectory() as folder:
        name = pathlib.Path(folder, "bus.jsonl")
        name.write_text("\n".join(json.dumps({"at": at, "t": topic, "b": body}) for at, topic, body in day(2, 0)) + "\nnot json\n")
        assert tell(*count(rows([str(name)]))).startswith("a fault")
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(rows(sys.argv[1:])))
