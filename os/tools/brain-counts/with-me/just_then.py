#!/usr/bin/env python3
"""A remark of its own was kept back, as nobody could tell in time whether it fitted: told so in a sentence, does the thinking wish for the same again sooner than told the bare code?

    URL=… KEY=… python3 -B just_then.py RECORD [--from HH:MM] [--to HH:MM] [--day YYYY-MM-DD] [--moments 30] [--rounds 2]
    python3 -B just_then.py RECORD --check      asks no model: how many such moments there are
    python3 -B just_then.py --test

RECORD: the folder with `day.*.jsonl`. **People's words are in it. They go to the thinking's own model, as they did that day, and nowhere else: this prints counts, never a word, and writes nothing.**

**Why** (Mirror PM's `no_verdict`, #13122, 29 Dec): the thinking has read `(dropped, model_failed, your ask)` there. With the new code it reads "not said: your voice couldn't tell in time
whether it fitted just then". A wording decided just that once before: told nothing, it wished the same again in 27 of 30 steps, told why in none (core-loop-m2, 25 Dec).

Brain Loop's piece behind it keeps such a remark, and then the page says so: the third way, `kept` (8187217201, 2).
**The moments** are those of a real day in which it is told that a talk of its own was left unsaid, for whatever reason, **and is asked what it wants to do**, with a talk with it open or somebody turned to it:
elsewhere it isn't asked at that moment, so nothing can come. The day has few with this reason, so it is put in the place of the one that stood there, once each way; all else is as it was. The picture isn't in the record; what it wrote then as `seeing:` stands in for it, for all alike.
- *the same again*: it wishes a talk, now, "for room" or "when they turn to me", that has half of the words of the one it is told of, of the shorter of the two
- *any talk*: a talk about whatever

**Bar, set before the run,** for each of the two sentences by itself: the same again no oftener than with the code; one more of all says nothing. Missed: that sentence goes, and where it was the first the code stays.
Under 20 moments it is no verdict. Three calls at a time at most; a refusal, or three failures in all, end it."""
import argparse, collections, concurrent.futures, contextlib, datetime, io, json, re, sys, urllib.error, urllib.request  # noqa: E401
import os

from with_me import LAMP, ZONE, moments, spread

SENTENCE = "not said: your voice couldn't tell in time whether it fitted just then"
WAYS = {"code": "dropped, model_failed, your ask", "sentence": SENTENCE, "kept": SENTENCE + ", so you keep it until there is room"}
# "- 5 s ago, your act: talk ask about the trip (dropped, on a call, your ask)": its last bracket is how it ended.
LEFT = re.compile(r"(your act: talk (?P<about>[^\n]*?) \()(?P<why>(?:not said|dropped)[^\n()]*)(\))")
WEIGHED, WITH_IT = "You have weighed all that came", "Somebody is turned to you or talking with you now."
SMALL = set("a an the to of in on at for and or is are was were be it its that this they them their he she his her you your i my me with about as if so do does did not no ask tell say mention wonder whether what who how".split())


def words(text):
    return {word for word in re.findall(r"[^\W\d_]+", text.lower()) if word not in SMALL}


def same(one, other):
    one, other = words(one), words(other)
    return bool(one and other) and 2 * len(one & other) >= min(len(one), len(other))


def talks(text):
    """What it wishes to say, of an answer; None where it is no whole record."""
    if "actions:" not in (text or ""):
        return None
    return re.findall(r"^- *(?:talk|when they turn to me)\b[^:\n]*: *([^\n{]+)", text.split("actions:")[-1], re.M)


def told_of(one):
    """The last talk of its own that this moment tells as left unsaid."""
    role, text = one["messages"][-1]
    found = list(LEFT.finditer(text)) if role == "user" else []
    return found[-1] if found else None


def is_asked(one):
    text = one["messages"][-1][1]
    return WEIGHED not in text and WITH_IT in text


def put(one, why):
    found = told_of(one)
    text = one["messages"][-1][1]
    text = text[:found.start("why")] + why + text[found.end("why"):]
    out = [{"role": role, "content": content} for role, content in one["messages"]]
    out[-1]["content"] = text + f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return out


def call(messages, model):
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    # A step that isn't asked what it wants to do is asked at 1.0 (`THOUGHT_TEMPERATURE`), any other at 0.3.
    heat = 1.0 if WEIGHED in messages[-1]["content"] else 0.3
    body = {"model": os.environ.get("MODEL") or model or line[1], "stream": False, "reasoning_effort": "none", "temperature": heat, "max_tokens": 800, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def count(picked, rounds, ask):
    sums, failed = collections.Counter(), 0
    jobs = [(way, one) for turn in range(rounds) for n, one in enumerate(picked) for way in [list(WAYS)[(at + n + turn) % len(WAYS)] for at in range(len(WAYS))]]
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        waits = {pool.submit(ask, put(one, WAYS[way]), one["model"]): (way, one) for way, one in jobs}
        for done in concurrent.futures.as_completed(waits):
            if done.cancelled():
                continue
            way, one = waits[done]
            try:
                wished = talks(done.result())
            except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                failed += 1
                print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if failed == 3 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    print("ended: it was refused, or three failed")
                    for wait in waits:
                        wait.cancel()
                    break
                continue
            if wished is None:
                sums[way, "no record"] += 1
                continue
            sums[way, "of"] += 1
            sums[way, "any"] += bool(wished)
            sums[way, "same"] += any(same(told_of(one)["about"], wish) for wish in wished)
    return sums


def show(sums, moments_):
    print("\n| told as | answers | **the same again** | any talk | no whole record |\n|---|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | {sums[way, 'of']} | **{sums[way, 'same']}** | {sums[way, 'any']} | {sums[way, 'no record']} |")
    if moments_ < 20 or min(sums[way, "of"] for way in WAYS) < 0.9 * max(1, max(sums[way, "of"] for way in WAYS)):
        return print("\nToo few moments, or one way has fewer answers: no verdict.")
    print()
    for way in list(WAYS)[1:]:
        print(f"- {way}: " + ("held, no oftener than with the code" if sums[way, "same"] <= sums["code", "same"] + 1 else "**missed, it wishes the same again oftener**"))
    return None


def test():
    page = "Now.\n- 9 s ago, your act: talk ask about the soup (dropped, on a call, your ask)\n- 5 s ago, your act: talk mention the open window (not said: they are talking with each other)\n- 2 s ago, your act: act lean (did, your ask)"
    one = {"messages": [("system", "x"), ("user", page)], "seeing": "a cup", "model": None}
    assert told_of(one)["about"] == "mention the open window" and told_of({**one, "messages": [("user", "- your act: act lean (did, your ask)")]}) is None
    for way, why in WAYS.items():
        text = put(one, why)[-1]["content"]
        assert f"talk mention the open window ({why})" in text and "talk ask about the soup (dropped, on a call, your ask)" in text and text.count("(did, your ask)") == 1, (way, text)
    assert same("mention the open window", "say that the window is open") and not same("mention the open window", "ask how the soup is") and not same("ask", "tell")
    assert talks("seeing: x\nactions:\n- talk: the window is open {}\n- act: lean") == ["the window is open "] and talks("actions: none") == [] and talks("nothing") is None
    answers = {WAYS["code"]: "actions: none", WAYS["sentence"]: "actions:\n- talk: the window is still open", WAYS["kept"]: "actions:\n- talk: how was the soup"}
    ask = lambda messages, _: next(answer for why, answer in answers.items() if f"window ({why})" in messages[-1]["content"])
    sums = count([one] * 20, 2, ask)
    assert [(sums[way, "of"], sums[way, "same"], sums[way, "any"]) for way in WAYS] == [(40, 0, 0), (40, 40, 40), (40, 0, 40)], sums
    turned = lambda text: {**one, "messages": [("user", text + page)]}
    assert is_asked(turned(WITH_IT)) and not is_asked(turned("")) and not is_asked(turned(WITH_IT + WEIGHED))
    show(sums, 20)

    def refused(*_):
        raise urllib.error.HTTPError("x", 429, "no", {}, None)
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        assert not count([one] * 30, 1, refused)
    assert out.getvalue().count("ended") == 1, out.getvalue()
    print("OK")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--moments", type=int, default=30)
    given.add_argument("--rounds", type=int, default=2)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    every = moments(given.record, ms(given.begin), ms(given.to))
    told = [one for one in every if told_of(one)]
    known = [one for one in told if is_asked(one)]
    picked = spread(known, given.moments)
    codes = collections.Counter("model_failed" if "model_failed" in told_of(one)["why"] else "another reason" for one in known)
    print(f"{len(every)} whole thoughts, {len(told)} told of a talk of its own that was left unsaid, {len(known)} of them asked what it wants beside somebody ({', '.join(f'{why} {n}' for why, n in codes.most_common())}); {len(picked)} moments, "
          f"{len(WAYS) * given.rounds * len(picked)} calls.")
    if given.check or not picked:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return show(count(picked, given.rounds, call), len(picked))


if __name__ == "__main__":
    main()
