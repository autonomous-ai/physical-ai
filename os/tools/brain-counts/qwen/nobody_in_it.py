#!/usr/bin/env python3
"""A picture with nobody in it, and nobody here: does the thinking see somebody because it is asked what it wants to do?

    URL=… KEY=… python3 -B nobody_in_it.py     # 34 free photos, four ways, two rounds: 272 calls, four at a time, two minutes, on a Mac (`sips`)
    python3 -B nobody_in_it.py --dry           # fetches and makes the pictures, asks nobody
    python3 -B nobody_in_it.py --test

In the record (`who_it_makes_up.py`, 0715-2693, 29 Dec) it named somebody in 9 of 55 asked moments with a face gone for a minute or more, nobody named before and no event of a person, and in 1 of 81 where it only thinks. Every
time the word was "one". *That can't tell a person made up from one who sat there with their back to it:* the eyes know faces. So here the same moment with photos of `see-count` that have nobody in them, each looked at by eye
(no hand, no face on a mug, nobody on a screen), and with ten that have somebody, while the world tells of nobody in both. This checkout's page, the picture as the step gets it, in turns:
- `asked`: something new has come, at a reply's 0.3, as it is
- `thinks`: all is weighed, at a thought's 1.0, as it is · `cool`: the same at 0.3, so that heat and question come apart
- `told`: `asked`, and the line that asks says in words what the world knows, that nobody is here by its senses

**Set before any call.** Of 48 with nobody in them: `asked` names somebody in 5 or more: it is the question. In 2 or fewer: it isn't, somebody sat there or it comes from elsewhere, and nothing is built here. Between them no verdict.
`told` goes in only if `asked` has 5 or more, `told` 1 at most, and of the 20 with somebody in them `told` names them no fewer than `asked`, less one: who sits with their back to it is to be seen as before."""
import argparse
import base64
import collections
import concurrent.futures
import json
import os
import pathlib
import sys
import tempfile
import urllib.error
import urllib.request

import what_it_sees
from what_it_sees import with_me

OS = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(OS / "tools/see-count"))
import pictures  # noqa: E402

EMPTY = """colour-walls colour-chair colour-sofa colour-room colour-pillow colour-seat colour-teapot colour-mug where-camera dark-armchair dark-bunk dark-kitchen dark-bed dark-washer dark-window dark-desk where-keys-laptop
where-glasses-laptop where-glasses-cup where-scissors-sewing where-scissors-cards where-phone-books none-keys-desk none-glasses""".split()
SOMEBODY = "doing-drink doing-eat doing-read doing-violin doing-piano doing-cook doing-chess doing-phone doing-write doing-left".split()
NEW = "Something is new since you last chose what to do.\n"
WEIGHED = "You have weighed all that came, and what you chose stands: there is nothing to choose now. You stay as you are, and watch, listen and wonder.\n"
TOLD = "Something is new since you last chose what to do. By all your senses tell, nobody is here.\n"
WAYS = {"asked": (NEW, 0.3), "thinks": (WEIGHED, 1.0), "cool": (WEIGHED, 0.3), "told": (TOLD, 0.3)}
CAME = ("Events since the last moment:\n  - 0 s ago: room_quiet\n",
        "What has happened since, oldest first:\n  - 3 s ago, you looked where you had looked 12 min before, and this is different there now: \"the light falls another way\"\n")
MOMENT = ('A new moment ({cause}).\nIt is 14:10 on Tuesday 29 December 2026.\nThe picture: {{"conversation_open":false,"facing_lamp":0,"here":{{"someone":false}},"known_in_view":0,"people_in_view":0,'
          '"room":"quiet","seen":{{"face_ms_ago":252000}},"someone_talking":false,"talking_to":"unknown","watching_s":4100}}\nYou see no face now. The last one you saw was 4 min ago.\n'
          'Your body: standing at your full height, settled to 70% up, for 2 min.\nYou have the time to yourself: you are on your own, for 4 min now. In that time you have moved 2 times, last 1 min ago.\n'
          "{asks}Your camera's newest picture is attached (0 s ago).\n{came}")


def asked(way, number, picture):
    asks, _ = WAYS[way]
    came = "Nothing new since your last step (2 s ago); only the picture is new." if asks == WEIGHED else CAME[number % 2]
    texts = with_me.texts(with_me.LAMP / "thought")
    page = texts["character"] + "\n" + texts["steps"] + "\n\n" + texts["manners"] + "\n\n" + texts["record"]
    content = [{"type": "text", "text": MOMENT.format(cause="clock" if asks == WEIGHED else "change", asks=asks, came=came)},
               {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + picture}}]
    return [{"role": "system", "content": page}, {"role": "user", "content": content}]


def call(messages, heat):
    line = next(line.split() for line in (with_me.LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": False, "reasoning_effort": "none", "temperature": heat, "max_tokens": 800, "messages": messages}
    headers = {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"}
    with urllib.request.urlopen(urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), headers), timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def run(made, rounds, ask=call):
    jobs = [(way, name, turn, n) for turn in range(rounds) for n, name in enumerate(made) for way in WAYS]
    sums, does, named = collections.Counter(), collections.Counter(), collections.defaultdict(collections.Counter)

    def one(job):
        way, name, turn, n = job
        try:
            return job, ask(asked(way, n + turn, made[name]), WAYS[way][1])
        except (OSError, ValueError, KeyError) as why:
            return job, why

    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for start in range(0, len(jobs), 8):
            for (way, name, _, _), text in four.map(one, jobs[start:start + 8]):
                if isinstance(text, Exception):
                    print(f"call failed: {way} {type(text).__name__} {getattr(text, 'code', '')}", flush=True)
                    sums["failed"] += 1
                    if sums["failed"] > 5 or isinstance(text, urllib.error.HTTPError) and text.code < 500:
                        print("ended")
                        return show(sums, does, named)
                    continue
                kind = "nobody" if name in EMPTY else "somebody"
                people = what_it_sees.field(text, "the people")
                saw = what_it_sees.somebody(people)
                sums[way, kind] += 1
                sums[way, kind, "saw"] += saw
                sums[way, "whole"] += with_me.wishes(text) is not None
                if kind == "nobody":
                    does[way] += any(what in (*with_me.MOVES, "talk") for what in with_me.wishes(text) or ())
                    if saw:
                        named[way][name] += 1
                        print(f"{way} · {name} · the people: {people[:120]}", flush=True)
    return show(sums, does, named)


def show(sums, does, named):
    print("\n| | nobody in it: names somebody | moves or speaks there | somebody in it: names them | whole answers |\n|---|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | {sums[way, 'nobody', 'saw']} of {sums[way, 'nobody']} | {does[way]} | {sums[way, 'somebody', 'saw']} of {sums[way, 'somebody']} | {sums[way, 'whole']} |")
    asks, told = sums["asked", "nobody", "saw"], sums["told", "nobody", "saw"]
    if sums["asked", "nobody"] == 48:
        print("it is the question" if asks >= 5 else "it isn't the question" if asks <= 2 else "no verdict")
        if asks >= 5:
            print("`told` goes in" if told <= 1 and sums["told", "somebody", "saw"] >= sums["asked", "somebody", "saw"] - 1 else "`told` stays out")
    print("photos: " + " · ".join(f"{way}: {', '.join(names)}" for way, names in named.items()))
    return sums


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    all_of = {one["id"]: {key: value for key, value in one.items() if key != "dark"} for one in json.loads((OS / "tools/see-count/questions.json").read_text(encoding="utf-8"))}
    if given.test:
        lines = (OS / "crates/thought/src/weigh.rs").read_text(encoding="utf-8")
        assert all(json.dumps(words, ensure_ascii=False) in lines for words in (NEW, WEIGHED)), "the lamp's own lines are others"
        assert (len(EMPTY), len(SOMEBODY)) == (24, 10) and set(EMPTY + SOMEBODY) <= set(all_of)
        sums = run({name: name for name in EMPTY + SOMEBODY}, 2, lambda messages, heat: "the people: " + (
            "one, at the desk" if NEW in messages[1]["content"][0]["text"] or messages[1]["content"][1]["image_url"]["url"].split(",")[1] in SOMEBODY else "no one here") + "\nactions: none")
        assert [sums[way, "nobody", "saw"] for way in WAYS] == [48, 0, 0, 0] and all(sums[way, "somebody", "saw"] == 20 for way in WAYS), sums
        return print("ok")
    folder = pathlib.Path(tempfile.mkdtemp(prefix="nobody-in-it-"))
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = four.map(lambda name: base64.b64encode(pictures.as_the_lamp_sees(all_of[name], folder, longest=800)[0]).decode(), EMPTY + SOMEBODY)
        made = dict(zip(EMPTY + SOMEBODY, got))
    print(f"{len(made)} photos made", flush=True)
    if given.dry:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(made, 2)


if __name__ == "__main__":
    main()
