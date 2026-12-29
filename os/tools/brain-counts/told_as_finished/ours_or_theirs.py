#!/usr/bin/env python3
"""Can "have they finished?" go back from the talk's model to our own Qwen? On made lines with a room's talk before them, and on real pauses beside what the lamp said there.

    … python3 -B ours_or_theirs.py made                      some 450 calls of one word, four at once, a minute; prints the made lines that went wrong
    … python3 -B ours_or_theirs.py real BUS...               BUS as changed.py; at most 260 pauses, 700 calls; prints counts and times, no word
    python3 -B ours_or_theirs.py dry BUS...                  what there is to ask about, no call · --test
    (…: LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK)

Our Qwen is asked in two ways: `own`, at_a_pause.md, which the lamp puts to its own judge once `--judge talk` is out of the unit, and `yours`, at_a_pause_yours.md, which it puts to the talk's
model today. The words as `for_me::told` writes them: who is in view, what was said before with the room's lines among it, the line, how it sounded (0.546), and behind a "middle" the later looks of
`finished_by_now` at 0.9, 1.4, 1.9, 2.4 and 2.9 s: the longer question and the first one afresh, either ends it.
What was right at a real pause is known only from what came after. `went on`: the line, or the same voice within 3 s of its end, had more words. `over`: neither. Nobody asked the person, so a line
that the lamp ended too soon and whose speaker then gave up counts as over. For made lines it is known: 80 whole, 80 broken off. A pause behind its name alone isn't asked about."""
import collections, concurrent.futures, json, os, random, re, sys, time, urllib.error, urllib.request
import and_its_sound, changed, still_silent, whole_or_half as lines

OWN = (still_silent.Path(__file__).parents[3] / "crates/mind/src/at_a_pause.md").read_text().rstrip()
WAYS = {"own": OWN, "yours": lines.TODAY}
LATER = (0.9, 1.4, 1.9, 2.4, 2.9)
MOST_BEFORE, MOST_REAL = 24, 130
# People in an office, none of it for the lamp: what stood before the line as whole questions were taken for halves of one (27 Dec).
ROOM = ("Did you send the drawings to the workshop?", "Not yet, I'm waiting for the last measurements.", "They close at five today.", "Then I'll call them after lunch.", "Is the big table free this afternoon?",
        "I think somebody booked it until three.", "Okay, we'll take the small one.", "Can you bring the cable?", "The long one or the short one?", "The long one, it has to reach the window.",
        "By the way, the printer is out of paper again.", "I put a new pack in this morning.", "Somebody must have printed the whole manual.", "That was me, sorry.")
times = []


def room(seed):
    draw, ago, out = random.Random(seed), 4, []
    begin = draw.randrange(len(ROOM))
    for n in range(12):
        ago += draw.randint(3, 9)
        out.append(f'- {ago} s ago, voice {"ABC"[n % 3]} said: "{ROOM[(begin - n) % len(ROOM)]}"')
    return "\n".join(reversed(out))


def ask(question, words, before, by, behind):
    text = f'{before}\nJust now, {by} said: "{words}"{behind}'
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 20, "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}
    for last in (False, True):
        began = time.monotonic()
        try:
            request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
                "Content-Type": "application/json", "User-Agent": "ours-or-theirs-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
            with urllib.request.urlopen(request, timeout=20) as reply:
                word = re.search(r"[A-Za-z]+", json.load(reply)["choices"][0]["message"].get("content") or "")
            times.append((time.monotonic() - began) * 1000)
            return word[0].lower() if word else "nothing"
        except urllib.error.HTTPError:
            raise
        except (OSError, ValueError, KeyError):
            if last:
                return "nothing"
            time.sleep(5)


def one(job):
    """The first word, and when the line was over: 0 at the first look, the look it was ended at, or None after 3 s. Whoever is in the middle is asked about once:
    what the later looks do to them is look_after_look.py's."""
    way, words, before, by, sound, over = job
    fact = "" if sound is None else and_its_sound.FACT.format(sound)
    first = ask(WAYS[way], words, before, by, fact)
    if first == "done" or not over:
        return first, 0 if first == "done" else None
    waited = [0.5]
    for now in LATER:
        if ask(still_silent.QUESTION, words, before, by, still_silent.silence(waited, now)) in ("done", "ask") or ask(WAYS[way], words, before, by, fact + f"\nThen silence, {now:.1f} s now.") == "done":
            return first, now
        waited.append(now)
    return first, None


def all_of(jobs):
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        try:
            out = list(pool.map(one, jobs))
        except urllib.error.HTTPError as error:
            pool.shutdown(cancel_futures=True)
            sys.exit(f"**Refused ({error.code}): no count.**")
    lost = sum(first == "nothing" for first, _ in out)
    if lost > len(jobs) // 50:
        sys.exit(f"**{lost} of {len(jobs)} had no answer: no count.**")
    return out


def took():
    its = sorted(times)
    return f"\n{len(its)} calls, each {its[len(its) // 2]:.0f} ms in the middle, {its[int(len(its) * .9)]:.0f} at nine in ten, from here and not from a lamp"


def made():
    some = [(over, words, others, sound) for over, words, others, sound, _ in and_its_sound.cases()]
    jobs, keys = [], []
    for way in WAYS:
        for n, (over, words, others, sound) in enumerate(some):
            jobs.append((way, words, "In view: one person.\nSaid before, oldest first:\n" + room(n), "somebody", sound, over))
            keys.append((way, over, words, sound))
    said = all_of(jobs)
    print("| 12 lines of a room before it | done at once | over within 3 s | open after 3 s |\n|---|---:|---:|---:|")
    for way in WAYS:
        for over in (True, False):
            its = [end for key, (_, end) in zip(keys, said) if key[:2] == (way, over)]
            print(f"| `{way}`, {'whole' if over else 'broken off'}, of {len(its)} | {sum(end == 0 for end in its)} | {sum(end is not None for end in its) if over else '-'} | {sum(end is None for end in its) if over else '-'} |")
    for way in WAYS:
        print(f"\n{way}, whole and not done at once: " + " · ".join(f"{key[2]} ({first}, {key[3]}, {'open' if end is None else f'over at {end}'})" for key, (first, end) in zip(keys, said) if key[0] == way and key[1] and end != 0))
        print(f"{way}, broken off and done at once: " + " · ".join(f"{key[2]} ({key[3]})" for key, (_, end) in zip(keys, said) if key[0] == way and not key[1] and end == 0))
    print(took())


def letters(words):
    return [word.strip(".,;:!?…\"'").lower() for word in (words or "").split()]


def pauses(told):
    """Each pause the lamp's judge answered: the words, what stood before, how it sounded, its first answer, and what came after."""
    told = sorted(told, key=lambda row: row[0])
    finals, before, called, first, follow = {}, [], set(), {}, {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("final"):
            finals.setdefault(body["line"], (at, body))
        elif topic == "call/verdict" and (body.get("called") or {}).get("open"):
            called.add(body.get("line"))
        elif topic == "call/pause" and body.get("finished") in ("yes", "no"):
            key = (body["line"], body["until_us"])
            first.setdefault(key, body["finished"])
            # At any look of this pause: the first "no" can come before the others do.
            follow[key] = follow.get(key, False) or bool(body.get("others_follow"))
    who = lambda body: (body.get("sound") or {}).get("voice")
    out, seen = [], set()
    ordered = sorted(finals.values(), key=lambda one: one[0])
    for at, topic, body in told:
        if topic == "voice/line" and body.get("by") == "lamp" and body.get("text"):
            before.append((at, "you", body["text"]))
        elif topic == "hearing/line" and body.get("final"):
            if body.get("words"):
                before.append((at, "somebody" if who(body) is None else f"v{who(body)}", body["words"]))
        elif topic == "hearing/line" and body.get("until_us") and body.get("words") and not body.get("again"):
            key = (body["line"], body["until_us"])
            # Its name alone is whole by itself, whatever follows.
            if key not in first or key in seen or body["line"] not in finals or set(letters(body["words"])) <= {"hey", "hi", "hello", "lamp"}:
                continue
            seen.add(key)
            end_at, end = finals[body["line"]]
            more = len(letters(end.get("words"))) > len(letters(body["words"]))
            soon = next((next_ for next_at, next_ in ordered if 0 < next_at - end_at and next_.get("line") != body["line"] and next_.get("start_us", 0) - body["until_us"] < 3_500_000 and next_.get("words")
                         and who(next_) is not None and who(next_) == who(end)), None)
            names = {}
            told_as = lambda name: name if name in ("you", "somebody") else "voice " + chr(65 + names.setdefault(name, len(names)) % 26)
            rows = [f'- {(at - when) // 1000} s ago, {told_as(name)} said: "{words}"' for when, name, words in before[-MOST_BEFORE:]]
            out.append({"words": body["words"], "before": "\n".join(rows) or "- nothing", "by": told_as("somebody" if who(body) is None else f"v{who(body)}"), "sound": (body.get("sound") or {}).get("finished"),
                        "lamp": first[key], "went_on": more or soon is not None, "called": body["line"] in called, "follow": follow[key], "line": body["line"], "until_us": body["until_us"], "at": at, "after": max(end_at - at, 0)})
    return out


def real(names, dry):
    changed.WANTED = ("hearing/line", "voice/line", "call/pause", "call/verdict")
    some = [one for name in names for one in pauses(list(changed.rows(name)))]
    kinds = collections.Counter((one["called"], one["went_on"], one["lamp"]) for one in some)
    print("| pauses the lamp's judge answered | it said yes | no |\n|---|---:|---:|")
    for called in (True, False):
        for went_on in (False, True):
            print(f"| {'for the lamp' if called else 'for others'}, {'went on' if went_on else 'over'} | {kinds[called, went_on, 'yes']} | {kinds[called, went_on, 'no']} |")
    left = [one for one in some if one["called"] and not one["went_on"] and one["lamp"] == "no"]
    ms = lambda its: "-" if not its else f"{sorted(one['after'] for one in its)[len(its) // 2] / 1000:.1f} s"
    print(f"\n| for the lamp, over, and it said no at first: {len(left)} | pauses | line over that long after the pause was told, the middle | after 3 s and more |\n|---|---:|---:|---:|")
    for name, which in (("others spoke on in the same line, by the judge", lambda one: one["follow"]), ("nobody else, the sound sure of the end (50 and more)", lambda one: not one["follow"] and (one["sound"] or 0) >= 50),
                        ("nobody else, the sound not sure", lambda one: not one["follow"] and one["sound"] is not None and one["sound"] < 50), ("nobody else, no word of the sound", lambda one: not one["follow"] and one["sound"] is None)):
        its = [one for one in left if which(one)]
        print(f"| {name} | {len(its)} | {ms(its)} | {sum(one['after'] >= 3000 for one in its)} |")
    print(f"\nand of the {sum(one['called'] and not one['went_on'] and one['lamp'] == 'yes' for one in some)} with a yes at first: {ms([one for one in some if one['called'] and not one['went_on'] and one['lamp'] == 'yes'])}")
    if dry:
        return
    draw, picked = random.Random(6), []
    for went_on in (False, True):
        its = [one for one in some if one["called"] and one["went_on"] == went_on]
        picked += draw.sample(its, min(len(its), MOST_REAL))
    jobs = [(way, one["words"], "Said before, oldest first:\n" + one["before"], one["by"], one["sound"], not one["went_on"]) for way in WAYS for one in picked]
    said = all_of(jobs)
    print(f"\n| for the lamp | of | the lamp's own first answer: yes | " + " | ".join(f"`{way}`: done at once" for way in WAYS) + " | " + " | ".join(f"`{way}`: open after 3 s" for way in WAYS) + " |\n|---|---:|---:|" + "---:|" * 4)
    for went_on in (False, True):
        its = [n for n, one in enumerate(picked) if one["went_on"] == went_on]
        end = lambda way, n: said[list(WAYS).index(way) * len(picked) + n][1]
        print(f"| {'went on' if went_on else 'over'} | {len(its)} | {sum(picked[n]['lamp'] == 'yes' for n in its)} | " + " | ".join(str(sum(end(way, n) == 0 for n in its)) for way in WAYS) + " | "
              + " | ".join("-" if went_on else str(sum(end(way, n) is None for n in its)) for way in WAYS) + " |")
    print(took())


def test():
    base = 1_798_000_000_000
    line = lambda ms, name, **body: (base + ms, "hearing/line", {"line": name, "start_us": ms * 1000 - 900_000, **body})
    pause = lambda ms, name, until, word: (base + ms, "call/pause", {"line": name, "until_us": until, "finished": word})
    told = [line(500, "x", words="They close at five.", final=True, sound={"voice": 3}), (base + 700, "voice/line", {"by": "lamp", "text": "Mm-hm."}),
            line(2000, "a", words="What time", until_us=1_900_000, sound={"finished": 9, "voice": 4}), pause(2400, "a", 1_900_000, "asked"), pause(2500, "a", 1_900_000, "no"),
            line(4000, "a", words="What time is it?", until_us=3_900_000, sound={"finished": 97, "voice": 4}), pause(4300, "a", 3_900_000, "yes"), line(4400, "a", words="What time is it?", final=True, sound={"voice": 4}),
            (base + 4500, "call/verdict", {"line": "a", "called": {"open": True}}),
            line(20_000, "b", words="And in", until_us=19_900_000, sound={"voice": 4}), pause(20_400, "b", 19_900_000, "yes"), line(20_450, "b", words="And in", final=True, sound={"voice": 4}),
            line(22_600, "c", words="Peru?", final=True, sound={"voice": 4})]
    got = pauses(told)
    assert [(one["words"], one["lamp"], one["went_on"], one["called"]) for one in got] == [("What time", "no", True, True), ("What time is it?", "yes", False, True), ("And in", "yes", True, False)], got
    assert [(one["follow"], one["after"]) for one in got] == [(False, 2400), (False, 400), (False, 450)], got
    assert got[0]["before"] == '- 1 s ago, voice A said: "They close at five."\n- 1 s ago, you said: "Mm-hm."' and got[0]["by"] == "voice B" and got[1]["sound"] == 97, got[0]
    seen = []

    class Reply:
        def __enter__(self): return self
        def __exit__(self, *_): pass
        def read(self, *_): return b'{"choices": [{"message": {"content": "' + (b"wait" if "you said middle" in seen[-1] else b"done" if "2.4 s now" in seen[-1] else b"middle") + b'"}}]}'
    os.environ.update(TALK="m", LAMP_SENSOR_RELAY_BASE="http://x", LAMP_SENSOR_RELAY_KEY="k")
    urllib.request.urlopen = lambda request, timeout: seen.append(json.loads(request.data)["messages"][1]["content"]) or Reply()
    assert one(("own", "What time", "Said before, oldest first:\n" + got[0]["before"], "voice B", 9, True)) == ("middle", 2.4) and one(("own", "What time", "- nothing", "voice B", 9, False)) == ("middle", None)
    assert seen[0].startswith("Said before, oldest first:\n- 1 s ago, voice A") and 'Just now, voice B said: "What time"\nHow they sounded' in seen[0], seen[0]
    assert room(1).count("\n") == 11 and room(1).startswith("- ")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["made"]:
        made()
    elif sys.argv[1:2] in (["real"], ["dry"]) and sys.argv[2:]:
        real(sys.argv[2:], sys.argv[1] == "dry")
    else:
        sys.exit(__doc__)
