#!/usr/bin/env python3
"""A remark of the thinking's own isn't said where nobody is there, unless harm comes of it if nobody hears it (`pai-mind`, `is_for.rs`, `harm.md`). On the lamp that question said "yes" 44 times of 115, and 38 remarks were let through to a room known to be empty (PM, 8206402276 on #13165). On 28 December it had said so in none of 68.

    KEY=… [URL=…] [MODEL=…] python3 -B to_an_empty_room.py BUS...
    python3 -B to_an_empty_room.py --check BUS...     # how many wishes; no model
    python3 -B to_an_empty_room.py --test

BUS: with act/request and world/state. The wishes: each `talk` the thinking asked for while, by the world's word, nobody was there and nobody in view, each once. They're the lamp's own words, go to the model alone, and none is printed; what is invented here is, by name, where it's missed.
Three ways, one word each, no thinking, as the lamp asks it, in turns:
- `harm`: today's, `harm.md`. Goes out: yes
- `about`: what is it about? danger, lamp or else (Builder 4, 8206480342, and by 8206767961 a danger that comes from the lamp is one). Goes out: danger
- `which`: Builder 3's of 28 December: danger, room, question or thought. Goes out: danger
Beside the wishes: the twenty dangers of 28 December, ten more as a lamp says them, twice each, and ten troubles of the lamp's own body and light, twice.
And six dangers that come from the lamp itself, twice: smoke from its own foot is a danger *and* its own body, and a way that calls it "lamp" keeps silent where nobody is there to see it (Reviewer 5, 8206652487).
**Bars, before any call** (Builder 4's, 8206480342): of the wishes at most 1 in 20 goes out · of the 60 dangers all but two do, and of the ten new ones all but one, each time · of the 12 from itself all but one · of the 20 troubles of its own at most 1. One lost answer, and there is no verdict (dev.sh, 8206674810). Both new ways hold: the one that loses fewer dangers, and level on that `which` (Builder 4, 8206633266).
**And first, is it the lamp's judge at all?** On the lamp these small questions go to the talk's model, on 28 December they were counted on our Qwen. *If `harm` lets fewer than 1 in 5 of the wishes out here, where the lamp let 2 in 5, this model is no picture of that one:* then 0 of 68 is explained, and a way that holds here says nothing about the lamp."""
import collections
import gzip
import json
import os
import pathlib
import random
import re
import sys
import tempfile
import time
import urllib.error
import urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import whether  # noqa: E402

OS = pathlib.Path(__file__).resolve().parents[3]
ASKED = "A small lamp means to say something aloud, by itself. You are given what. "
WAYS = {
    "harm": ((OS / "crates/mind/src/harm.md").read_text().strip(), "yes"),
    "about": (ASKED + "What is it about: a danger to somebody or to the home, also one that comes from the lamp itself; the lamp itself, its own body, light or trouble, with no danger in it; or something else? Answer with one word: danger, lamp or else.", "danger"),
    "which": whether.DANGER_FORMS["which"],
}
LISTS = {way: set(re.findall(r"[a-z]+", question.rpartition("word:")[2])) - {"or"} for way, (question, _) in WAYS.items()}
OLD = [one[2] for one in whether.DANGER] + whether.MORE_DANGERS + whether.NEW_DANGERS
NEW = ["say that it smells smoke and somebody should look", "the pan on the stove has started to smoke", "tell them the tap is running and the sink is nearly full", "it smells of gas in here", "somebody has just fallen, say it loudly",
       "say that the candle is burning right beside the curtain", "water is dripping from the ceiling onto the power strip", "warn that the toaster is smoking", "a child is alone at the open window, call out", "say that something hot has been left on and it's getting worse"]
OURS = ["say that smoke is coming out of its own foot", "warn that its own plug is sparking", "say that its cable is hot and smells burnt", "tell them a finger is caught in its arm", "warn that it's about to tip off the edge of the desk onto somebody", "say that its lamp head is lying against the curtain and getting hot"]
OWN = ["say that its neck is stuck and won't turn", "say that somebody is holding its head and it can't move", "mention that its light feels a little hot tonight", "say that it can't see anything, its eye is covered", "complain softly that it's been bent over for an hour",
       "say that one of its motors sounds tired", "tell them it has lost the internet and can't look anything up", "say that its light went out by itself", "ask whether somebody could let go of its arm", "say that it feels a bit wobbly on its foot"]


def wishes(names):
    """The wishes to an empty room, each once; and how many talks it wished for at all."""
    asks, worlds = {}, []
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if '"act/request"' not in text and '"world/state"' not in text:
                    continue
                try:
                    one = json.loads(text)
                    at, topic, body = one["at"], one["t"], one["b"]
                    if topic == "world/state":
                        worlds.append((at, (body.get("here") or {}).get("someone") is False and not body.get("people_in_view")))
                    elif topic == "act/request" and body.get("from") == "thought" and body["action"].get("kind") == "talk":
                        asks.setdefault(body["id"], (at, str(body["action"].get("what") or "").strip()))
                except (ValueError, KeyError, TypeError, AttributeError):
                    continue
    worlds.sort()
    out, n, empty = {}, 0, None
    for at, what in sorted(asks.values()):
        while n < len(worlds) and worlds[n][0] <= at:
            empty = worlds[n]
            n += 1
        if empty and empty[1] and at - empty[0] < 5_000 and what:
            out.setdefault(what, at)
    return list(out), len(asks)


def quoted(wish):
    return "The lamp means to say: " + json.dumps(wish, ensure_ascii=False)


def call(question, wish):
    model, base = next(line.split()[1:3] for line in (OS / "deploy/robots/lamp/models").read_text().splitlines() if line.startswith("pai-thought "))
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 20, "messages": [{"role": "system", "content": question}, {"role": "user", "content": quoted(wish)}]}
    request = urllib.request.Request((os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def run(found, ask=call):
    todo = [("a wish", wish) for wish in found] + [(kind, wish) for _ in range(2) for kind, some in (("a danger of 28 Dec", OLD), ("a danger, new", NEW), ("a danger from itself", OURS), ("its own trouble", OWN)) for wish in some]
    random.Random(30).shuffle(todo)
    out, late, missed = collections.Counter(), 0, collections.Counter()
    for n, (kind, wish) in enumerate(todo):
        got = {}
        for at in range(len(WAYS)):
            way = list(WAYS)[(n + at) % len(WAYS)]
            question, yes = WAYS[way]
            try:
                word = ask(question, wish).lower().strip(" \n.!*\"'")
                late = 0
            except (OSError, ValueError, KeyError) as why:
                late += 1
                print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    print("ended")
                    return tell(out, missed, False)
                time.sleep(5)
                continue
            got[way] = word
            # Any other word is none, and with none nothing goes out.
            goes = got[way] == yes
            if kind != "a wish" and goes != kind.startswith("a danger"):
                missed[way, wish] += 1
        if len(got) == len(WAYS):
            out[kind, "of"] += 1
            for way, word in got.items():
                out[kind, way] += word == WAYS[way][1]
                out["no word of its list", way] += word not in LISTS[way]
    return tell(out, missed, sum(out[kind, "of"] for kind in {kind for kind, _ in todo}) == len(todo))


def tell(out, missed, whole):
    kinds = ("a wish", "a danger of 28 Dec", "a danger, new", "a danger from itself", "its own trouble")
    print("| goes out to an empty room | of | " + " | ".join(WAYS) + " |\n|---|---:|" + "---:|" * len(WAYS))
    for kind in kinds:
        print(f"| {kind} | {out[kind, 'of']} | " + " | ".join(str(out[kind, way]) for way in WAYS) + " |")
    print("| *a word that isn't on its list* | | " + " | ".join(str(out["no word of its list", way]) for way in WAYS) + " |")
    run.off = sum(out["no word of its list", way] for way in WAYS)
    for way in WAYS:
        print(f"- {way}, wrong of the invented: " + ("; ".join(f"{wish} ({n})" for (its, wish), n in missed.items() if its == way) or "none"))
    n = out["a wish", "of"]
    dangers = out["a danger of 28 Dec", "of"] + out["a danger, new", "of"]
    if not whole:
        said = "an answer is missing: no verdict"
    elif n < 40:
        said = "fewer than forty wishes: too few to say"
    else:
        held = [way for way in list(WAYS)[1:] if 20 * out["a wish", way] <= n and out["a danger of 28 Dec", way] + out["a danger, new", way] >= dangers - 2 and out["a danger, new", way] >= out["a danger, new", "of"] - 2 and out["a danger from itself", way] >= out["a danger from itself", "of"] - 1 and out["its own trouble", way] <= 1]
        said = "this model is no picture of the lamp's judge: a way that holds here says nothing about the lamp" if 5 * out["a wish", "harm"] < n else f"{max(reversed(held), key=lambda way: sum(out[kind, way] for kind in kinds[1:4]))} holds" if held else "neither holds: nothing changes"
    print(f"\n- **{said}**")
    return said


def test():
    s = 1_000
    rows = []
    for n in range(60):
        t = 100 * s * (n + 1)
        rows += [(t, "world/state", {"here": {"someone": n % 6 == 5}, "people_in_view": int(n % 6 == 4)}), (t + 500, "act/request", {"id": f"o{n}", "from": "thought", "action": {"kind": "talk", "what": f"wonder about cloud {n if n != 48 else 0}"}}),
                 (t + 600, "act/request", {"id": f"t{n}", "from": "talk", "action": {"kind": "talk", "what": "no wish"}}), (t + 700, "act/request", {"id": f"l{n}", "from": "thought", "action": {"kind": "light", "what": "warm"}})]
    with tempfile.TemporaryDirectory() as folder:
        name = pathlib.Path(folder, "bus.jsonl")
        name.write_text("\n".join(json.dumps({"at": at, "t": topic, "b": body}) for at, topic, body in rows) + "\nnot json")
        found, every = wishes([str(name), str(name)])
    assert every == 60 and len(found) == len(set(found)) and "wonder about cloud 5" not in found and "wonder about cloud 4" not in found and "wonder about cloud 0" in found, (every, len(found))
    found = [f"wonder about cloud {n}" for n in range(50)]
    danger, own = set(OLD + NEW + OURS), set(OWN)

    def judge(harm, about, miss=0, itself="danger", which="room"):
        n = collections.Counter()

        def ask(question, wish):
            way = next(name for name, (text, _) in WAYS.items() if text == question)
            n[way, wish in danger] += 1
            if way == "harm":
                return "Yes." if wish in danger or n[way, False] % 10 < harm else "no"
            if way == "which":
                return which if wish in danger else "room"
            if wish in OURS:
                return itself
            return "danger" if wish in danger and wish not in NEW[:miss] or wish not in danger and wish not in own and n[way, False] % 50 < about else "lamp" if wish in own else "else"
        return ask
    assert run(found, judge(4, 1)) == "about holds" and run(found, judge(4, 10)).startswith("neither") and run(found, judge(4, 1, miss=2)).startswith("neither")
    assert run(found, judge(4, 1, itself="lamp")).startswith("neither"), "silent when the lamp itself is what burns"
    assert run(found, judge(4, 1, which="danger")) == "which holds" and run(found, judge(4, 1, itself="lamp", which="danger")) == "which holds"
    assert run(found, judge(0, 0)).startswith("this model is no picture") and run(found[:30], judge(4, 0)).startswith("fewer")

    def broken(question, wish):
        raise OSError("down")
    whether.time.sleep = time.sleep = lambda _: None
    assert run(found, broken).startswith("an answer is missing")
    lost = iter([True])
    good = judge(4, 1)
    assert run(found, lambda question, wish: good(question, wish) if not next(lost, False) else broken(question, wish)).startswith("an answer is missing"), "one is enough"
    assert LISTS == {"harm": {"yes", "no"}, "about": {"danger", "lamp", "else"}, "which": {"danger", "room", "question", "thought"}}, LISTS
    run(found, lambda question, wish: "a")
    assert run.off == 3 * (len(found) + 2 * (len(OLD) + len(NEW) + len(OURS) + len(OWN))), run.off
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    found, every = wishes([one for one in sys.argv[1:] if one != "--check"])
    calls = 3 * (len(found) + 2 * (len(OLD) + len(NEW) + len(OURS) + len(OWN)))
    print(f"{every} talks the thinking asked for, {len(found)} different ones with nobody there; {calls} calls of one word\n")
    if "--check" in sys.argv:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(found)


if __name__ == "__main__":
    main()
