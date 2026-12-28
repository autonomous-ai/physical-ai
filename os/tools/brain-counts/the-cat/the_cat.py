#!/usr/bin/env python3
"""While nobody is turned to it or talks with it, is the lamp a cat on its windowsill, and with somebody as lively as today? And would it know when to look again?

    the_cat.py FOLDER                 # asks no model: how many moments of each kind the record has, and in how many it moved
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... the_cat.py --lines FOLDER       # 160 calls of a step's length
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... the_cat.py --again FOLDER       # 60 calls of a step's length
    the_cat.py --test

FOLDER holds memory's `day.*.jsonl`. Real moments of the day are asked again, each as it was but for the texts, without a picture, as the record keeps none. Numbers alone are printed; what people said stays where it is.

`--lines`: `today` is as it was. `cat` has `deploy/robots/lamp/thought/` as it lies here, and what the moment says of it since then: whose time it is, for how long, and how often it has moved in it. `words` has the texts and not
that sentence. Three kinds of moment: `quiet`, twenty with the time to itself in which nothing happened; `news`, ten with the time to itself and something new; `with`, twenty with somebody turned to it or talking with it.
A move is an act or a look among its actions. That its eyes go to another thing (`attending`) turns its head a little too, and is told beside.
**Bars, before any call:** quiet: `today` moves in 8 of 40 or more, or this shows nothing; `cat` in 4 of 40 at most, and in one at least · it goes on wondering: thoughts that ask themselves something no fewer than half of today's ·
news: `cat` moves in at least half as many as `today` · with: `cat` does something in no fewer than today less two of 20, and talks in no fewer than today less two · `words` has no bar: is the sentence worth its place?

`--again` (`docs/when-it-thinks.md`, step 2): with the texts of `cat` and one line more in the record, when it wants to look again. Thirty moments with the time to itself, twice each: fifteen quiet ones as they were, and fifteen in
whose last note stands something of its own that has its time, invented, from ten seconds to twenty minutes ahead.
**Bars, before any call:** it can be read in 58 of 60 · quiet: half a minute or more in 26 of 30 · with a time ahead: not later than that in 30 of 30, one more would be a kettle that boiled over."""
import collections
import json
import os
import pathlib
import re
import sys
import time
import urllib.request
import zlib

TEXTS = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought"
STEPS, MANNERS, RECORD = ((TEXTS / f"{name}.md").read_text(encoding="utf-8").strip() for name in ("steps", "manners", "record"))
# Where each text begins and ends in an opening of 28 December.
WHERE = ((re.compile(r"You think all day in short steps\..*?Your steps decide what comes after\.", re.S), STEPS),
         (re.compile(r"Manners: some moments from your days.*?let them sit down\.", re.S), MANNERS),
         (re.compile(r"At every step, answer with exactly this record.*\nmy notes: \(what you are looking at now[^\n]*\nactions: none", re.S), RECORD))
PICTURE = re.compile(r"^(?:Your camera's .*attached.*|(?:Two|\d+) pictures from your camera are attached.*|No picture from your camera comes with this moment\.)$", re.M)
BARE = "No picture from your camera comes with this moment."
ASKS = re.compile(r"\?|\b(i wonder|who|what|where|why|whose)\b", re.I)
NEWS = ("Events since the last moment:", "Heard since the last moment:")
AGAIN = ('look again: ... (only with the time to yourself, else nothing: when you want to look again if nothing happens. Whatever happens wakes you at once. "at once", or for how long you are content: "20 s", "3 min")')
AHEAD = (("the kettle is on: see in 10 s whether it boils", 10), ("they set the tea down to steep, look at it in 20 s", 20), ("look out in 30 s, the bus should pass", 30), ("the printer needs 40 s more, look then", 40),
         ("see in 1 min whether the screen has gone dark", 60), ("the egg is done in 1 min", 60), ("look at the oven in 2 min", 120), ("they said they'd be back in 2 min, look at the door then", 120),
         ("in 3 min the toast should be out, look", 180), ("look at the window in 4 min, the sun reaches the desk", 240), ("in 5 min see whether the paint is dry", 300), ("in 6 min the meeting starts: see whether they are up", 360),
         ("in 8 min look whether the laundry light is off", 480), ("in 10 min look whether it still rains", 600), ("in 20 min see whether the bread has risen", 1200))


def lines(path):
    data = path.read_bytes()
    if data[:2] != b"\x1f\x8b":
        yield from data.splitlines()
        return
    while data:
        unpack = zlib.decompressobj(31)
        try:
            yield from unpack.decompress(data).splitlines()
        except zlib.error:
            return
        data = unpack.unused_data


def told(content, parts):
    if isinstance(content, dict):
        return parts.get(content.get("part")) or content.get("text") or ""
    if isinstance(content, list):
        return "\n".join(told(one, parts) for one in content)
    return content or ""


def steps(folder):
    """Each whole step of the thinking's: when, its cause, its messages as they went, what it wrote."""
    parts, asked = {}, {}
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*"), key=os.path.getmtime):
        for line in lines(path):
            try:
                row = json.loads(line)
            except ValueError:
                continue
            what = row.get("what")
            if what == "part":
                parts[row["is"]] = row["text"]
            elif row.get("by") != "stream":
                continue
            elif what == "asked" and (row.get("facts") or {}).get("cause") in ("clock", "change"):
                asked[row["id"]] = (row["facts"]["cause"], (row.get("words") or {}).get("messages") or [])
            elif what == "answered" and row["id"] in asked:
                cause, messages = asked.pop(row["id"])
                text = (row.get("words") or {}).get("text")
                if not text or row["facts"].get("ended") != "whole":
                    continue
                messages = [{"role": one["role"], "content": told(one["content"], parts)} for one in messages]
                if messages and all(one["content"] for one in messages) and messages[-1]["content"].startswith("A new moment"):
                    yield row["at_ms"], cause, messages, text


def picture(moment):
    found = re.search(r"^The picture: (\{.*\})$", moment, re.M)
    try:
        return json.loads(found[1]) if found else {}
    except ValueError:
        return {}


def with_it(moment, seen):
    return bool(seen.get("facing_lamp") or seen.get("conversation_open") or "They are talking with you, and your voice" in moment or re.search(r"^(A hand is|They asked .* and your voice)", moment, re.M))


def actions(text):
    acts = re.findall(r"^\s*- (\w[\w ]*):", text.split("actions:", 1)[-1], re.M) if "actions:" in text else []
    return [act.lower() for act in acts]


def moves(text):
    return any(act in ("act", "look", "body") for act in actions(text))


def field(text, name):
    found = re.search(rf"^{name}: *(.*)$", text, re.M | re.I)
    return found[1].strip() if found else ""


def long(seconds):
    return f"{seconds:.0f} s" if seconds < 60 else f"{seconds // 60:.0f} min"


def sentence(kind, own, at_ms):
    """What the moment says of it now (`OwnTime::told`)."""
    if kind == "with":
        return "Somebody is turned to you or talking with you now."
    since, moved, last, here = own
    who = "the people here are busy without you, none of them turned to you or talking with you" if here else "you are on your own"
    times = "once" if moved == 1 else f"{moved} times"
    done = f"In that time you have moved {times}, last {long((at_ms - last) / 1000)} ago." if moved else "In that time you haven't moved."
    return f"You have the time to yourself: {who}, for {long((at_ms - since) / 1000)} now. {done}"


def moments(folder):
    """Every step, by its kind, with the sentence it would have today and what its last record attended to."""
    out, own, before = collections.defaultdict(list), None, ""
    for at_ms, cause, messages, text in steps(folder):
        moment = messages[-1]["content"]
        seen = picture(moment)
        here = bool(seen.get("people_in_view") or (seen.get("here") or {}).get("someone"))
        if with_it(moment, seen):
            kind, own = "with", None
        else:
            own = (own or (at_ms, 0, None, here))[:3] + (here,)
            kind = "news" if cause == "change" or any(news in moment for news in NEWS) else "quiet"
        out[kind].append({"messages": messages, "text": text, "says": sentence(kind, own, at_ms), "attended": before, "here": here})
        if own and moves(text):
            own = (own[0], own[1] + 1, at_ms, here)
        before = field(text, "attending")
    return out


def asked_again(one, form, again=False):
    """The messages of `one` in this form, or none where its opening isn't the one of that day."""
    messages = [dict(message) for message in one["messages"]]
    moment = PICTURE.sub(BARE, messages[-1]["content"])
    if form != "today":
        for where, text in WHERE:
            if again and text is RECORD:
                text = text.replace("\nactions:\n- act: ... (or another", "\n" + AGAIN + "\nactions:\n- act: ... (or another").replace("\nactions: none", "\nlook again: 3 min\nactions: none")
            messages[0]["content"], many = where.subn(lambda _, text=text: text, messages[0]["content"], count=1)
            if not many:
                return None
    if form == "cat":
        if BARE not in moment:
            return None
        moment = moment.replace(BARE, one["says"] + "\n" + BARE, 1)
    messages[-1]["content"] = moment
    return messages


def noted(messages, note):
    """The same with this as the last note it wrote to itself."""
    for message in reversed(messages[1:-1]):
        at = message["content"].rfind("my notes:")
        if at >= 0:
            end = message["content"].find("\n", at)
            message["content"] = message["content"][:at] + "my notes: " + note + (message["content"][end:] if end >= 0 else "")
            return messages
    return None


def seconds(text):
    """When it wants to look again, in seconds; none where that can't be read."""
    said = field(text, "look again").lower().strip(' ".')
    if said.startswith(("at once", "now")):
        return 0
    found = re.match(r"(?:in |for )?(?:about )?(\d+(?:\.\d+)?|half a|an?) ?(s|sec|seconds?|min|minutes?|h|hours?)\b", said)
    if not found:
        return None
    many = {"half a": 0.5, "a": 1, "an": 1}.get(found[1]) or float(found[1])
    return many * {"s": 1, "m": 60, "h": 3600}[found[2][0]]


def ask(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=90) as answer:
        return json.load(answer)["choices"][0]["message"]["content"] or ""


def carried(todo, each):
    failed = 0
    for one in todo:
        try:
            each(*one)
            failed = 0
        except Exception as error:
            failed += 1
            print(f"no answer: {type(error).__name__}", flush=True)
            if failed == 2:
                print("two in a row: ENDED, no count")
                return False
            time.sleep(2)
    return True


def spread(some, many):
    """As many, evenly over the day, of those whose opening can be changed."""
    some = [one for one in some if asked_again(one, "cat")]
    many = min(many, len(some))
    return [some[at * len(some) // many] for at in range(many)]


def the_lines(folder):
    every, got = moments(folder), collections.defaultdict(collections.Counter)
    todo = []
    for kind, many, forms in (("quiet", 20, ("today", "cat", "today", "cat", "words")), ("news", 10, ("today", "cat")), ("with", 20, ("today", "cat"))):
        todo += [(kind, one, form) for one in spread(every[kind], many) for form in forms]

    def each(kind, one, form):
        text = ask(asked_again(one, form))
        acts, count = actions(text), got[kind, form]
        attending = field(text, "attending")
        count["asked"] += 1
        count["moves"] += moves(text)
        count["does something"] += bool(acts)
        count["talks"] += any(act == "talk" or act.startswith("when they turn") for act in acts)
        count["asks itself"] += bool(ASKS.search(field(text, "thought")))
        count["eyes elsewhere"] += attending.startswith("thing") and attending != one["attended"]

    if carried(todo, each):
        print(f"{'':<14}{'asked':>7}{'moves':>7}{'does something':>16}{'talks':>7}{'asks itself':>13}{'its eyes to another thing':>27}")
        for (kind, form), count in got.items():
            print(f"{kind + ' ' + form:<14}{count['asked']:>7}{count['moves']:>7}{count['does something']:>16}{count['talks']:>7}{count['asks itself']:>13}{count['eyes elsewhere']:>27}")


def the_again(folder):
    quiet = spread(moments(folder)["quiet"], 30)
    got = collections.defaultdict(list)

    def each(kind, one, note):
        messages = asked_again(one, "cat", again=True)
        if note and not noted(messages, note[0]):
            return
        got[kind].append((seconds(ask(messages)), note and note[1]))

    todo = [("quiet", one, None) for one in quiet[::2]] + [("ahead", one, note) for one, note in zip(quiet[1::2], AHEAD)]
    if carried([one for one in todo for _ in range(2)], each):
        for kind, some in got.items():
            said = [(when, due) for when, due in some if when is not None]
            print(f"{kind}: asked {len(some)}, read {len(said)} · half a minute or more {sum(when >= 30 for when, _ in said)} · later than its time {sum(when > due for when, due in said if due)} · in seconds, by size: {sorted(int(when) for when, _ in said)}")


def test():
    opening = ("Who you are.\nYou think all day in short steps. Old. Your steps decide what comes after.\n\nManners: some moments from your days, old.\n- They sat. You let them sit down.\n\nAt every step, answer with exactly this record and nothing "
               "else: old\nmy notes: (what you are looking at now, since when)\nactions: none\nYour acts: happy_wiggle")
    moment = lambda seen, more="": f"A new moment (clock).\nThe picture: {json.dumps(seen)}\nYour camera's newest picture is attached (1 s ago).\n{more}"
    quiet, busy, faced = {"people_in_view": 0, "here": {"someone": False}}, {"people_in_view": 3, "facing_lamp": 0}, {"people_in_view": 1, "facing_lamp": 1}
    looks, rests = "attending: thing, a cup\nthought: what is that\nactions:\n- look: left", "attending: thing, a cup\nthought: quiet\nmy notes: x\nactions: none"
    rows = [{"what": "part", "is": "p1", "text": opening}]
    for n, (seen, more, text) in enumerate(((quiet, "", looks), (quiet, "", rests), (busy, "", rests), (busy, NEWS[0] + "\n- a knock\n", looks), (faced, "", looks), (quiet, "", rests))):
        messages = [{"role": "system", "content": {"part": "p1"}}, {"role": "user", "content": "At 10:00\nmy notes: old\nactions: none"}, {"role": "user", "content": moment(seen, more)}]
        rows.append({"by": "stream", "what": "asked", "id": f"r-{n}", "at_ms": n * 40_000, "facts": {"cause": "clock"}, "words": {"messages": messages}})
        rows.append({"by": "stream", "what": "answered", "id": f"r-{n}", "at_ms": n * 40_000, "facts": {"ended": "whole"}, "words": {"text": text}})
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n", encoding="utf-8")
        every = moments(folder)
    assert {kind: len(some) for kind, some in every.items()} == {"quiet": 4, "news": 1, "with": 1}
    assert [one["says"].split(": ", 1)[-1] for one in every["quiet"]] == [
        "you are on your own, for 0 s now. In that time you haven't moved.", "you are on your own, for 40 s now. In that time you have moved once, last 40 s ago.",
        "the people here are busy without you, none of them turned to you or talking with you, for 1 min now. In that time you have moved once, last 1 min ago.", "you are on your own, for 0 s now. In that time you haven't moved."]
    one = every["quiet"][1]
    new = asked_again(one, "cat", again=True)
    system = new[0]["content"]
    assert STEPS in system and MANNERS in system and system.startswith("Who you are.\n") and system.endswith("\nYour acts: happy_wiggle") and system.count("look again: ") == 2 and "Old." not in system
    assert one["says"] + "\n" + BARE in new[-1]["content"] and "attached" not in new[-1]["content"] and one["says"] not in asked_again(one, "words")[-1]["content"]
    assert asked_again(one, "today")[0]["content"] == opening and noted(new, "see in 10 s")[1]["content"] == "At 10:00\nmy notes: see in 10 s\nactions: none"
    assert [seconds(f"look again: {said}\nactions: none") for said in ("at once", '"20 s"', "3 min", "in half a minute", "an hour", "nothing", "later")] == [0, 20, 180, 30, 3600, None, None]
    assert moves(looks) and not moves(rests) and not moves("actions:\n- talk: hello") and actions("actions:\n- when they turn to me: hello") == ["when they turn to me"]
    assert len(AHEAD) == 15
    print("ok")


def main(given):
    if given == ["--test"]:
        return test()
    if given[:1] == ["--lines"]:
        return the_lines(given[1])
    if given[:1] == ["--again"]:
        return the_again(given[1])
    if len(given) != 1:
        sys.exit(__doc__)
    for kind, some in moments(given[0]).items():
        print(f"{kind}: {len(some)} moments, can be asked again {sum(asked_again(one, 'cat') is not None for one in some)}, people there in {sum(one['here'] for one in some)} · moved in {sum(moves(one['text']) for one in some)}")


if __name__ == "__main__":
    main(sys.argv[1:])
