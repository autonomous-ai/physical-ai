#!/usr/bin/env python3
"""Somebody asks for "a little dimmer", the talk does it, and the thinking wishes for the same once more by itself (core-loop-m2, 8202671059 on #13165: asked for at 5:55:17 and done, and by the thinking at :18, :25 and :29). Then "a little" is two or three times a little. How often does the light really go again?

    light_again.py BUS...      with act/request act/progress thought/step world/state
    light_again.py --record RECORD BUS...      and what stood on the page of each thought that wished so
    light_again.py --test

No model, no word anybody said: names of lights and counts. A thought's light that answers a line of theirs is taken out as the talk's (`its_own`, `stream.rs`), and one that names no line goes out as an idea of its own. So, for each light the *talk* asked for and that began or was done:
- did the thinking ask for a light *the same way* in the `LATELY` s after, and did one of those begin: `dimmer` after `dimmer`, a colour after the same colour. "warmer" after "warm" is the same way as well, "off" after "dimmer" isn't
- how often it did so again
- **had the thought begun before the talk's light went, or behind it?** Before: it couldn't know that it was done. Behind: it did, or could
- *by chance*: how often a light that way by the thinking began in any `LATELY` s of the same files that lie not behind such a wish
**Bars, set before the run,** over twenty lights by the talk: it's a fault if one begins again behind at least 1 in 10 of them, and at least three times as often as by chance. *Then where most thoughts began says what's missing: before, that they are asked for something the talk is doing just now; behind, that it is done.* Under twenty: too few to say.
**Read, 30 Dec (prints 3740 to 3742):** behind 11 of 54 one more began, 2.5 by chance; of 34 that were a step 11, and 4 went a step back. A fault: most had begun *behind* the talk's light.
**A mend, before it is built** (`--theirs`): a light somebody asked for in this talk is theirs as long as the talk is open, and what the thinking wishes for its light meanwhile isn't taken. What is known of it stands in `world/state`: `self.light` has whose it is, who asked for it and since when, `conversation_open` whether a talk is.
**Set before that run:** it is built if it holds back at least 8 of 10 of those that began again or went back, and no more than 1 in 5 of all lights of the thinking's. Missed on the first: a talk is too short a time for it, and what else ends it is the question.
**Read:** it held back 3 of 16, missed.
**`--record`: what had it before it?** For each wish the same way, by the id of the thought it came from, the last words on that thought's page of its light now (`light_now`), whose and since when. *Taken from the lights themselves: `as_they_asked.py` goes by the world's word on who asked, and of 54 lights found it for 13 (print 3754).*
- *told that somebody asked for it*: "the light a person asked you for", since no longer than theirs is there
- *told as the person's own*: "the person's own light", as fresh
- *its own is over it already*: "the light you asked for", as fresh: an earlier one of these repeats, or another of its own
- *not told yet*: what stood there is older than their light, or nothing did
**Set before the run:** the row with at least half, from ten on, is the cause. *Told*: it knew, and no more words help. *Own*: the words that somebody asked are missing. *Not told yet*: `dimmer` is done to a light that is dimmer by then.
**Read (print 3760): "not told yet", 20 of 32.** Two questions more, by the world as it stood when that thought began (Reviewer 5, 8204422974):
- of *not told yet*: **was a sign up on the ring** ("I heard you", "I'm thinking")? As long as one is, `light/show` has the sign alone, and the world goes on telling the light from before. *Set before that run: from half of them on, from ten on, it's this.* None up: the step is to be counted from the light it saw
- of *its own is over it already*: is that light the *talk's*, by the ask's id? Then the page calls theirs the thinking's own
*A `dimmer` at the lowest level changes nothing, and stands among "not told yet" too.*
**From the build on in which a step goes from the light the thought was told of** (`from_what_it_saw`) the thinking's come as a level or a colour, and "2" once more behind a `dimmer` to 2 is no step further. So one of those is *the same way* only where it leads beyond where theirs did, by the light the world had before theirs. *Without this the count would have read none of them, and the mend as whole.*
**And of those not told yet, the straight question** (Reviewer 5, 8204693882): the thought began before their light went · the world had it, by the ask's id, and the page not · the world didn't have it yet, though it had gone.
**Read (print 3762): the thought first 12 · the page without it 8 · the world late 0.** Of those 8: does the page name the same level and colour as the world had? Then it had their light, and only "since" is older, as a `dimmer` at the lowest, or a light like the one before, begins nothing anew. Another: the page is late, a fault of `pai-thought`'s.
Beside it, for Stage: the talk's lights by how they were asked for, a call or a mark in its words, and whether the ask names the line of theirs.
**And the mend, before it is laid** (`Running::is_another_light`): a step is a wish for the light its thought was told of, and isn't taken once another shows. How many of these had another light in the world as they were asked for than as their thought began? *Set before that run: at least 8 of 10 of those that began, or it isn't enough by itself.*
**What it can't show:** whether the ring really changed: another light may lie over it, and at the lowest step `dimmer` does nothing."""
import bisect
import collections
import gzip
import json
import pathlib
import re
import sys
import tempfile

LATELY = 30_000
STEPS = {"brighter": "dimmer", "dimmer": "brighter", "warmer": "cooler", "cooler": "warmer"}
# The same step without its time. A colour is none: "warm" once more behind "warm" changes nothing (Arena, 8205016405), and stood among the steps till then.
WAY = {"dim": "dimmer", "lift": "brighter"}


def way(what):
    what = str(what or "").strip().lower().rpartition(".")[2]
    return WAY.get(what, what)


SHADES = ("white", "warm", "orange")


def beyond(step, to, before):
    """Whether `to`, a level or a colour, leads further than that step did from the light before it."""
    level, colour = before
    if step in ("brighter", "dimmer"):
        if not to.isdigit() or not level:
            return False
        return int(to) > min(level + 1, 5) if step == "brighter" else int(to) < max(level - 1, 1)
    if step not in ("warmer", "cooler") or to not in SHADES or colour not in SHADES:
        return False
    at, to = SHADES.index(colour), SHADES.index(to)
    return to > min(at + 1, 2) if step == "warmer" else to < max(at - 1, 0)


def last(times, at, just=False):
    """The place of the last of `times` before `at`, or at it too."""
    return (bisect.bisect_right if just else bisect.bisect_left)(times.at, at) - 1


class Times(list):
    """Rows in the order of their time, found by that alone."""

    def __init__(self, some):
        super().__init__(some)
        self.at = [one[0] for one in some]


def leads(to, before):
    """The step that a level or a colour is from the light before it, or None."""
    level, colour = before
    if to.isdigit() and level:
        return "brighter" if int(to) > level else "dimmer" if int(to) < level else None
    if to in SHADES and colour in SHADES and to != colour:
        return "warmer" if SHADES.index(to) > SHADES.index(colour) else "cooler"
    return None


def light(action):
    """The name of the light an ask is for, or None. One with its seconds goes out as a call of the tool `light` (contract 0.195), and so go nearly all of the thinking's: without those the first run read none of them, and "0 of 54" said nothing (prints 3729 to 3731)."""
    if action.get("kind") == "light":
        return action.get("what")
    return (action.get("args") or {}).get("to") if action.get("kind") == "call" and action.get("what") == "light" else None


def theirs(found):
    """[(from, to)] in which the light is somebody's, asked for in the talk that is open."""
    before, since, out = None, None, []
    for at, topic, body in found:
        if topic != "world/state":
            continue
        lit = (body.get("self") or {}).get("light") or {}
        asked = lit.get("since_us") if lit.get("whose") == "person" or lit.get("asked_by") else None
        if not body.get("conversation_open"):
            if since is not None:
                out.append((since, at))
            since = None
            before = max(before or 0, asked or 0)
        elif since is None and asked is not None and before is not None and asked > before:
            since = at
        elif before is None:
            before = asked or 0       # the file begins within a talk
    return out + ([(since, float("inf"))] if since is not None else [])


def rows(names):
    out = []
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if not any(topic in text for topic in ('"act/request"', '"act/progress"', '"thought/step"', '"world/state"')):
                    continue
                try:
                    one = json.loads(text)
                    body = one["b"]
                    if one["t"] == "world/state":       # of 20 kB only this is needed
                        body = {"conversation_open": body.get("conversation_open"), "self": {name: (body.get("self") or {}).get(name) for name in ("light", "sign")}}
                    out.append((one["at"], one["t"], body))
                except (ValueError, KeyError, TypeError, AttributeError):
                    continue
    return sorted(out, key=lambda one: one[0])


def count(found):
    asks, went, steps, ahead, stood, showed, how, offsets, told_at = {}, {}, {}, None, [], [], {}, [], {}
    for at, topic, body in found:
        if topic == "world/state":
            lit = (body.get("self") or {}).get("light") or {}
            showed.append((at, lit.get("level"), lit.get("colour")))
            stood.append((at, bool((body.get("self") or {}).get("sign")), ((body.get("self") or {}).get("light") or {}).get("ask")))
        elif topic == "act/request":
            if light(body.get("action") or {}) and body.get("from") in ("talk", "thought") and body.get("id") not in asks:
                how[body["id"]] = ("a call" if body["action"].get("kind") == "call" else "a mark in its words") + (", with their line" if body.get("asked_by") else ", with nobody's")
                asks[body["id"]] = (at, body["from"], way(light(body["action"])), body.get("cause"))
                if isinstance(body.get("at_us"), (int, float)):
                    ahead = at - body["at_us"] / 1000      # the lamp's own clock against the file's
                    offsets.append((at, ahead))
        elif topic == "act/progress":
            if body.get("status") in ("started", "done"):
                for name in {body.get("id"), body.get("cause")} & asks.keys():
                    went.setdefault(name, at)
        elif topic == "thought/step":
            steps[body.get("id")] = body.get("at_us")
            told_at[body.get("id")] = at
    stood, showed, offsets = Times(stood), Times(showed), Times(offsets)

    def began_at(cause):
        """When that thought began, on the clock of its own part of the files: another may be off by some (Arena on #13165)."""
        if steps.get(cause) is None or not offsets:
            return None
        n = last(offsets, told_at[cause], True)
        near = min((one for one in offsets[max(n, 0):n + 2]), key=lambda one: abs(one[0] - told_at[cause]))
        return steps[cause] / 1000 + near[1]

    def before(cause):
        """(whether a sign was up, whose the light was) as that thought began."""
        since = began_at(cause)
        n = last(stood, since, True) if since is not None else -1
        if n < 0 or since - stood[n][0] > 3_000:
            return None, None, None, None
        return stood[n][1], asks[stood[n][2]][1] if stood[n][2] in asks else None, since, stood[n][2]
    count.before = before

    def another(cause, asked):
        """Whether another light stood in the world as it was asked for than as that thought began."""
        since = before(cause)[2]
        its = [n for n in (last(showed, when, True) for when in (since, asked) if when is not None) if n >= 0]
        return None if len(its) < 2 else showed[its[0]][1:] != showed[its[1]][1:]
    count.another, count.showed, count.how = another, showed, how
    count.ways = {name: what for name, (_, _, what, _) in asks.items()}
    def shows_before(at):
        n = last(showed, at)
        return showed[n][1:] if n >= 0 else (None, None)
    talk = sorted((went[name], what, name) for name, (_, by, what, _) in asks.items() if by == "talk" and name in went)
    own = sorted((went.get(name), at, what, cause) for name, (at, by, what, cause) in asks.items() if by == "thought" and name in went)
    asked = sorted((at, what, cause) for at, by, what, cause in asks.values() if by == "thought")
    out, spans = [], theirs(found)
    kept = lambda at: any(since <= at < until for since, until in spans)  # noqa: E731
    count.all = [kept(at) for at, _, _ in asked]
    count.again, count.cases = [], []
    for n, (at, what, name) in enumerate(talk):
        # Till the next light that they ask for: what comes behind that is behind that.
        until = min([at + LATELY] + [later for later, _, _ in talk[n + 1:n + 2]])
        shown = last(showed, at)
        old = showed[shown][1:] if shown >= 0 else (None, None)
        same = lambda own: own == what or beyond(what, own, old)  # noqa: B023,E731
        # The wish may have gone out a moment before the talk's light was seen to go.
        wished = [one for one in asked if at - 2_000 <= one[0] < until and same(one[1])]
        began = [one for one in own if at <= one[0] < until and one[1] >= at - 2_000 and same(one[2])]
        starts = {one[1] for one in began}
        count.cases += [(at, name, one[2], one[0] in starts, one[0]) for one in wished if what in STEPS]
        knew = collections.Counter()
        for _, _, _, cause in began:
            since = began_at(cause)
            knew["not known" if since is None else "before" if since < at else "behind"] += 1
        back = [one for one in own if at <= one[0] < until and one[1] >= at - 2_000 and what in STEPS and STEPS[what] in (one[2], leads(one[2], shows_before(one[1])))]
        undone = bool(back)
        count.again += [kept(one[1]) for one in began + back]
        out.append((what, len(wished), len(began), knew, undone))
    # Chance: over all else of the files, one stretch behind the other, how many had a light by the thinking that way; "that way" as the talk's lights were spread.
    ways, stretches = collections.Counter(what for _, what, _ in talk), []
    if found:
        starts = [at for at, _, _ in talk]
        for since in range(int(found[0][0]), int(found[-1][0]), LATELY):
            n = bisect.bisect_right(starts, since + LATELY) - 1
            if n < 0 or since - starts[n] >= LATELY:
                # A level is a step by the light there was, here as behind theirs (Arena on #13165).
                stretches.append({one for at, _, what, _ in own if since <= at < since + LATELY for one in (what, leads(what, shows_before(at)))})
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
    if count.again and any(count.all):
        held, lost = sum(count.again), sum(count.all)
        holds = 10 * held >= 8 * len(count.again) and 5 * lost <= len(count.all)
        print(f"- kept back, if it is theirs while the talk is open: {held} of the {len(count.again)} that went again or back, and {lost} of all {len(count.all)} the thinking asked for: **{'held' if holds else 'missed'}**")
        tell.holds = holds
    else:
        print("- of `world/state` nothing was read by which a light is theirs")
        tell.holds = None
    return said


NAMES = re.compile(r"^Your light now: (\w+) at level (\d) of 5", re.M)
SHOWS = re.compile(r"^Your light now: [^\n]*?, ([^,\n]*), since (?:(\d+) (s|min) ago|[^\n]*)", re.M)
WHOSE = {"the light a person asked you for": "told that somebody asked for it", "the person's own light": "told as the person's own", "the light you asked for": "its own is over it already"}


def showed_of():
    return count.showed


def saw(record, cases):
    """{(what it was told, whether its light began): how often}"""
    import with_me
    pages, parts, out = {}, {}, collections.Counter()
    wanted = {cause for _, _, cause, *_ in cases}
    for row in with_me.rows(record):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "asked" and row.get("id") in wanted and row["facts"].get("round") == 1:
            messages = with_me.of(row, "words", "messages") or []
            pages[row["id"]] = (row["at_ms"], with_me.told(messages[-1].get("content"), parts) or "" if messages else "")
    for went, talks, cause, began, _ in cases:
        if cause not in pages:
            out["no page in the record", began] += 1
            continue
        at, page = pages[cause]
        found = SHOWS.findall(page)
        whose, n, unit = found[-1] if found else ("", "", "")
        # Told in whole seconds, and the ring's word comes a little behind the light.
        since = at - int(n) * (60_000 if unit == "min" else 1_000) if n else 0
        name = WHOSE.get(whose, "another light is over it") if since >= went - 1_500 else "not told yet"
        out[name, began] += 1
        sign, light, since_ms, ask = count.before(cause)
        if name == "not told yet":
            out["sign", sign] += 1
            if since_ms is not None and since_ms >= went and ask == talks:
                names, n = NAMES.findall(page), last(showed_of(), since_ms, True)
                level, colour = showed_of()[n][1:] if n >= 0 else (None, None)
                out["names", "the same" if names and names[-1] == (colour, str(level)) else "another"] += 1
            out["which", None if since_ms is None else "before" if since_ms < went else "page" if ask == talks else "world"] += 1
        elif name == "its own is over it already":
            out["light", light] += 1
            if light == "talk":
                out["how", count.how[ask]] += 1
    return out


def show(out):
    rows = [*WHOSE.values(), "another light is over it", "not told yet", "no page in the record"]
    print("\n| what its page said of the light, as it wished for the same step | wishes | of these began |\n|---|---:|---:|")
    for name in rows:
        print(f"| {name} | {out[name, True] + out[name, False]} | {out[name, True]} |")
    n = {name: out[name, True] + out[name, False] for name in rows[:-1]}
    most = max(n, key=n.get)
    said = "fewer than ten: too few to say" if sum(n.values()) < 10 else most if 2 * n[most] >= sum(n.values()) else "no one of them"
    print(f"\n- **{said}**")
    up, none, unknown = (out["sign", one] for one in (True, False, None))
    print(f"- as that thought began, of those not told yet: a sign was up on the ring {up} · none was {none} · not known {unknown}: " + ("fewer than ten, too few to say" if up + none < 10 else "**the sign hides it**" if 2 * up >= up + none else "**not the sign**"))
    held = collections.Counter((count.another(cause, asked), began) for _, _, cause, began, asked in count.cases)
    print(f"- another light by then than as its thought began, so the step would not be taken: {held[True, True]} of the {held[True, True] + held[False, True]} that began, {held[True, False]} of the {held[True, False] + held[False, False]} that didn't; not known {held[None, True] + held[None, False]}")
    show.held = held
    print(f"- of its own that is over it already, by the ask's id: the talk's {out['light', 'talk']} · the thinking's {out['light', 'thought']} · not known {out['light', None]}")
    print(f"- and the thought began before their light went {out['which', 'before']} · the world had it and the page not {out['which', 'page']} · the world didn't have it yet {out['which', 'world']} · not known {out['which', None]}")
    print(f"  - where the world had it, the page named the same light {out['names', 'the same']} · another one {out['names', 'another']}")
    show.names = {name: out["names", name] for name in ("the same", "another")}
    show.which = {name: out["which", name] for name in ("before", "page", "world")}
    print("- the talk's among them were asked for as: " + (" · ".join(f"{name[1]} {n}" for name, n in out.items() if isinstance(name, tuple) and name[0] == "how") or "none"))
    show.how = {name[1]: n for name, n in out.items() if name[0] == "how"}
    show.sign = None if up + none < 10 else 2 * up >= up + none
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
    assert tell(*count(day(2, 0, what="warmer", lamp="warmer"))).startswith("a fault") and tell(*count(day(5, 0, n=19))) == "too few to say"
    back = count(day(5, 0, lamp="brighter"))[0]
    assert all(one[4] and not one[2] for one in back)
    assert light({"kind": "light", "what": "warm"}) == light({"kind": "call", "what": "light", "args": {"to": "warm"}}) == "warm" and light({"kind": "call", "what": "set_volume", "args": {"to": "3"}}) is None
    out, _, _ = count(day(5, 0))
    assert {tuple(one[1:3]) for one in out} == {(2, 2)}, out
    def world(shut_s):
        """A lamp's world beside `day`: a talk opens as they ask, their light is on the page half a second later, the lamp's own over it, and it shuts."""
        found = [(0, "world/state", {"conversation_open": False, "self": {"light": {"whose": "person", "since_us": 5}}})]
        for k in range(25):
            t = 1_000_000 + k * 200_000
            for at, talk, lit in ((-1_000, True, {"whose": "person", "since_us": 5 + k}), (600, True, {"whose": "person", "since_us": 6 + k}), (4_000, True, {"whose": "lamp", "since_us": 99}), (shut_s * 1000, False, {"whose": "person", "since_us": 6 + k})):
                found.append((t + at, "world/state", {"conversation_open": talk, "self": {"light": lit}}))
        return found
    assert [beyond("dimmer", to, (3, "warm")) for to in ("3", "2", "1", "warm")] == [False, False, True, False] and not beyond("dimmer", "1", (1, "warm"))
    assert beyond("brighter", "5", (3, "warm")) and not beyond("brighter", "4", (3, "warm")) and not beyond("dimmer", "1", (None, None))
    assert beyond("warmer", "orange", (3, "white")) and not beyond("warmer", "orange", (3, "warm")) and beyond("cooler", "white", (3, "orange")) and not beyond("cooler", "white", (3, "warm"))
    showing = [(at, topic, {**body, "self": {"light": {**body["self"]["light"], "level": 3, "colour": "warm"}}}) for at, topic, body in world(20)]
    by_level = lambda lamp: tell(*count(sorted(day(2, 0, lamp=lamp) + showing, key=lambda one: one[0])))  # noqa: E731
    assert by_level("2") == "no fault" and by_level("1").startswith("a fault"), "to 2 once more is nothing, to 1 is the step nobody asked for"
    assert [leads(to, (3, "warm")) for to in ("2", "3", "5", "orange", "white", "warm", "blue")] == ["dimmer", None, "brighter", "warmer", "cooler", None, None]
    assert by_level("1").startswith("a fault") and tell(*count(sorted(day(2, 0, lamp="1", chance=True) + showing, key=lambda one: one[0]))) == "no fault", "it does that all the time, by level too"
    assert way("light.dim") == "dimmer" and way("warm") == "warm"
    ends = [(at, topic, body) for at, topic, body in sorted(showing + [(1_000_000 + k * 200_000 + 700, "world/state", {"self": {"light": {"level": 2, "colour": "warm"}}}) for k in range(25)], key=lambda one: one[0])]
    assert all(one[4] for one in count(sorted(day(5, 0, lamp="3") + [one for one in ends if one[0] % 200_000 != 600], key=lambda one: one[0]))[0]), "back to 3 by its number is a step back too"
    late = day(5, 0, lamp="1", chance=True) + [(10**9, "world/state", {"self": {"light": {"level": 3, "colour": "warm"}}})]
    assert count(sorted(late, key=lambda one: one[0]))[1] == 0, "what the world shows later says nothing of before"
    none = [(at, topic, {"self": {"light": None}}) if n % 3 == 0 else (at, topic, body) for n, (at, topic, body) in enumerate(showing)] + [(1_000_500, "world/state", {"self": {}})]
    count(sorted(day(2, 0, lamp="1") + none, key=lambda one: one[0]))
    both = lambda shut_s, **more: tell(*count(sorted(day(2, 0, **more) + world(shut_s), key=lambda one: one[0])))  # noqa: E731
    both(20)
    assert tell.holds is False and all(count.again), "it held them all, and nothing else was asked for: a fifth and more"
    both(20, chance=True)
    assert tell.holds is True, (count.again, sum(count.all), len(count.all))
    both(5, chance=True)
    assert tell.holds is False and sum(count.again) == len(count.again) / 2, "shut before the second"
    tell(*count(day(2, 0)))
    assert tell.holds is None
    def page(line, at_s=2, sign=None, ask=None):
        """The record beside `day(2, 0)`: each thought was asked `at_s` behind their light, with that line on its page."""
        worlds = [(1_000_000 + k * 200_000 + at, "world/state", {"self": {"sign": {"what": "x"} if sign else None, "light": {"whose": "lamp", "ask": ask and f"t{k}"}}}) for k in range(25) for at in (-900, 0)] if sign is not None else []
        count(sorted(day(2, 0) + worlds, key=lambda one: one[0]))
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(json.dumps({"what": "asked", "by": "stream", "id": cause, "at_ms": went + at_s * 1000, "facts": {"round": 1}, "words": {"messages": [{"role": "user", "content": f"x\n{line}\nNow."}]}}) for went, _, cause, *_ in count.cases))
            return show(saw(folder, count.cases))
    lit = "Your light now: warm at level 2 of 5, {}, since {} ago.".format
    assert page(lit("the light a person asked you for", "2 s")) == "told that somebody asked for it" and page(lit("the person's own light", "1 s")) == "told as the person's own"
    assert page(lit("the light you asked for", "0 s")) == "its own is over it already" and page(lit("breathe, your mood's glow", "0 s")) == "another light is over it"
    assert page(lit("the person's own light", "3 min")) == page("Your light now: warm at level 2 of 5, the person's own light, since before you started.") == page("no such line") == "not told yet"
    old = "Your light now: warm at level 3 of 5, the person's own light, since 3 min ago."
    assert [(page(old, sign=sign), show.sign)[1] for sign in (True, False, None)] == [True, False, None]
    page(lit("the light you asked for", "0 s"), sign=False, ask=True)
    assert count.before("s0-3000")[:2] == (False, "talk") and list(show.how) == ["a mark in its words, with nobody's"], show.how
    page(old, sign=False)
    assert show.which == {"before": 20, "page": 0, "world": 0}, show.which
    behind = day(2, 1) + [(1_000_000 + k * 200_000 + 900, "world/state", {"self": {"light": {"ask": f"t{k}" if k < 5 else None}}}) for k in range(25)]
    count(sorted(behind, key=lambda one: one[0]))
    assert [count.before(f"s{k}-3000")[3] for k in (0, 6)] == ["t0", None] and count.before("s0-3000")[2] == 1_001_000 > count.cases[0][0]
    with tempfile.TemporaryDirectory() as folder:
        # The world has their light by its id, at 2, as the thought begins; the page is as old as the hills, and names 2, or 3.
        for level, name in ((2, "the same"), (3, "another")):
            worlds = [(1_000_000 + k * 200_000 + 900, "world/state", {"self": {"light": {"ask": f"t{k}", "level": 2, "colour": "warm"}}}) for k in range(25)]
            count(sorted(day(2, 1) + worlds, key=lambda one: one[0]))
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(json.dumps({"what": "asked", "by": "stream", "id": cause, "at_ms": went + 2_000, "facts": {"round": 1}, "words": {"messages": [{"role": "user", "content": f"Your light now: warm at level {level} of 5, the light you asked for, since 3 min ago."}]}}) for went, _, cause, *_ in count.cases))
            show(saw(folder, count.cases))
            assert show.names[name] == 20 and sum(show.names.values()) == 20, show.names
    # Two levels in turn: at 3 the thought begins, at 2 it asks.
    turns = [(1_000_000 + k * 200_000 + at, "world/state", {"self": {"light": {"level": level, "colour": "warm"}}}) for k in range(25) for at, level in ((-900, 3), (700, 2))]
    count(sorted(day(2, 0) + turns, key=lambda one: one[0]))
    assert count.another("s0-3000", 1_003_000) is True and count.another("s0-3000", 1_000_300) is False and count.another("nobody", 1) is None
    assert show(saw("/nonexistent", count.cases[:3])).startswith("fewer")
    with tempfile.TemporaryDirectory() as folder:
        name = pathlib.Path(folder, "bus.jsonl")
        name.write_text("\n".join(json.dumps({"at": at, "t": topic, "b": body}) for at, topic, body in day(2, 0)) + "\nnot json\n")
        assert tell(*count(rows([str(name)]))).startswith("a fault")
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        names = sys.argv[1:]
        record = names.pop(names.index("--record") + 1) if "--record" in names else None
        tell(*count(rows([name for name in names if name != "--record"])))
        if record:
            show(saw(record, count.cases))
