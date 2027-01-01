#!/usr/bin/env python3
"""At a quiet desk most of what a lamp does of its own costs a whole thought each time. Could one thought ask for several small acts of the next minutes, and would they look alive or mechanical? (the PM, 8293257232 on #13392, 2 January)

    URL=... KEY=... python3 -B small_acts.py     # at most 96 calls, one at a time, some four minutes. All of it made up
    python3 -B small_acts.py --dry | --test

Four made-up quiet desks, each for forty minutes, thought after thought: one by itself never shows that it is always the same. The next thought comes when the last one said "again in", or as soon as something happens. Each is told what became of its acts, in the words
`pai-thought` has for it (`your act: act small_stretch (did, your ask)`), and that it has the time to itself. Its page is this checkout's, with every act's own line.
- `today`: the page as it is, one act a thought
- `later`: one action more, LATER. Its acts go by themselves at their time; whatever happens ends the rest, and so does the next thought, which may ask anew
*A glance begins no thought here.* On a head where each does, a thought every 28 s at a quiet desk, such a list would never come to its second act.

**Bars, set on 2 January before any run (8293344564):** for `later`
1. something else than lately, not done within the ten minutes before, at least 30 an hour at the three desks with room for it · 2. the same act within ten minutes: at most 1 in 5 · 3. of lists of three and more, equal steps in at most 1 in 4
4. "what for" has a word of what it sees or was told, or of how long it has sat: 9 of 10 · 5. beside somebody deep in work at most half as many acts as at the other desks · 6. two readers who don't know which is which find no larger a share odd or needless than of `today`'s
*It can't show* how an act looks, nor a real desk: no picture is sent, and what it sees is told in words."""
import ast, json, os, pathlib, re, sys, time, urllib.error, urllib.request  # noqa: E401

OS = pathlib.Path(__file__).resolve().parents[3]
LAMP = OS / "deploy/robots/lamp"
LONG, MOST, LATELY = 40, 12, 10
LOOK = "- look: turn your head there, and the next moment shows what is there: left, right, up, down, desk, person or wall.\n"
LATER = ("- later: a small thing you will do of your own accord in the next minutes, while you have the time to yourself: one of your acts that show you at ease or busy by yourself, in about how many minutes, and what for: "
         "(the act); in (minutes); (what for). Up to four such lines, each at the time it would come to you. They go by themselves, with no moment for them; as soon as something happens the rest of them is gone. Your next moment tells you which you did.\n")
ONE = "At most one act, one light and one talk action in a step."
BESIDE = ONE + " What you do later stands beside them."
WAYS = ("today", "later")
# (what, its first clock, how they sit, deep in work, what it sees from which minute on, what happens at which minute)
DESKS = (
    ("a book", (9, 40), "the people here are busy without you, none of them turned to you or talking with you", False,
     ((0, "somebody reads a thick book, chin on one hand, a green mug beside it, a fern at the window"), (13, "they read on, the mug stands empty now"), (27, "they have turned the book round to look at a map in it")),
     ((12, "laughed (track-1)"), (27, "by a look: moved, the green mug, to the left of the book"))),
    ("a deadline", (16, 5), "the people here are busy without you, none of them turned to you or talking with you", True,
     ((0, "somebody types fast, leaning in, headphones on, three open folders and a clock on the desk"), (20, "they type on, one hand in their hair, two folders are closed")),
     ((19, "sudden_sound"),)),
    ("rain", (11, 15), "the people here are busy without you, none of them turned to you or talking with you", False,
     ((0, "somebody draws with coloured pencils, rain runs down the window, a striped cat sleeps on the sill"), (16, "they sharpen a red pencil, the cat has opened one eye"), (30, "they hold the drawing at arm's length and tilt their head")),
     ((15, "by a look: changed, the cat's eye is open"), (30, "by a look: new, a red pencil on the floor"))),
    ("an evening", (20, 30), "the people here are busy without you, none of them turned to you or talking with you", False,
     ((0, "somebody knits something blue in an armchair, a candle and a bowl of walnuts on the table"), (18, "they count stitches, the candle has burnt low"), (33, "they knit on, the blue thing is as long as their arm")),
     ((21, "by a look: gone, one of the walnuts"),)),
)


def acts():
    """{name: what it shows} of each act in the library, as `pai-act` tells them."""
    out = {}
    for file in sorted((OS / "acts/acts").glob("*.py")):
        for node in ast.parse(file.read_text(encoding="utf-8")).body:
            if isinstance(node, (ast.AsyncFunctionDef, ast.FunctionDef)) and node.name == file.stem:
                out[node.name] = (ast.get_docstring(node) or "").split("\n")[0].strip()
    return out


def page(way):
    read = lambda name: (LAMP / f"thought/{name}.md").read_text(encoding="utf-8")  # noqa: E731
    text = read("character") + read("steps") + "\n" + read("manners") + "\n" + read("record")
    assert text.count(LOOK) == text.count(ONE) == 1, "the page isn't the one we know"
    if way == "later":
        text = text.replace(LOOK, LOOK + LATER).replace(ONE, BESIDE)
    return text + "\n\nYour acts, by name, and what each shows:\n" + "\n".join(f"{name}: {line}" for name, line in acts().items())


def clock(desk, minute):
    hour, first = desk[1]
    return f"{(hour * 60 + first + minute) // 60 % 24:02}:{(first + minute) % 60:02} on Tuesday"


def seen(desk, minute):
    return [what for since, what in desk[4] if since <= minute][-1]


def asks(way, desk, minute, past, did, event, notes):
    """past: [(minute, [lines])] of the thoughts before; did: [(minute, name)], all it has done so far"""
    entry = lambda at, lines: f"At {clock(desk, at)}:\n" + "\n".join(f"  - {line}" for line in lines) if lines else f"At {clock(desk, at)}: nothing new, and you did nothing."  # noqa: E731
    messages = [{"role": "system", "content": page(way)}]
    if past:
        messages.append({"role": "user", "content": "Your time so far, oldest first:\n" + "\n".join(entry(*one) for one in past) + (f'\nYour notes from your last step: "{notes}"' if notes else "")})
    moved = f"you have moved {'once' if len(did) == 1 else f'{len(did)} times'}, last {minute - did[-1][0] or 'less than 1'} min ago" if did else "you haven't moved"
    new = f"Just now:\n  - {event}\n" if event else f"Nothing new since your last step ({minute - past[-1][0]} min ago).\n" if past else ""
    messages.append({"role": "user", "content": f"A new moment ({'change' if event else 'clock'}).\nIt is {clock(desk, minute)}.\nSomeone has been sitting at the desk for {50 + minute} min.\n"
                     f"You have the time to yourself: {desk[2]}, for {20 + minute} min now. In that time {moved}.\n{new}Nothing has been said for {45 + minute} min.\n"
                     f'The picture can\'t be sent with this one. What you see in it now, in your own words: "{seen(desk, minute)}".'})
    return messages


def call(messages):
    """As a step that only thinks is asked: no reasoning of its own, at `THOUGHT_TEMPERATURE`."""
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": False, "reasoning_effort": "none", "temperature": 1.0, "max_tokens": 800, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def read(answer, known):
    """(what it does now, [(in how many minutes, act, what for)], again in, its notes, names that are no act's)"""
    now = [(kind, re.split(r'[{;(]', what)[0].strip(" \"'.")) for kind, what in re.findall(r"^- (act|look|light|talk): *(.+)$", answer, re.M) if what.strip().lower() not in ("none", "nothing")]
    later, strange = [], [what for kind, what in now if kind == "act" and what not in known and what not in ("glance", "turn away", "stand", "fold", "shift")]
    for what in re.findall(r"^- later: *(.+)$", answer, re.M):
        part = [one.strip(" \"'().") for one in what.split(";")]
        when = re.search(r"\d+", part[1]) if len(part) > 1 else None
        if when and part[0] in known:
            later.append((int(when[0]), part[0], part[2] if len(part) > 2 else ""))
        elif part[0].lower() not in ("none", "nothing"):
            strange.append(what)
    again, notes = re.search(r"again in (\d+)", answer), re.search(r"^my notes: *(.*)$", answer, re.M)
    return now, later, int(again[1]) if again else LATELY, notes[1].strip(" \"") if notes and notes[1].strip().lower() != "nothing" else "", strange


def sits(way, desk, ask, known):
    """Forty minutes at one desk: what it did with when and what for, its lists, and how many thoughts it took."""
    minute, past, did, notes, event = 0, [], [], "", None
    lists, thoughts, strange, fell = [], 0, [], 0
    while minute < LONG and thoughts < MOST:
        answer = ask(asks(way, desk, minute, past, [(at, name) for at, name, *_ in did], event, notes))
        thoughts += 1
        now, later, again, notes, odd = read(answer, known)
        strange += odd
        happens = [(at, what) for at, what in desk[5] if at > minute]
        ends = min(minute + max(1, again), LONG, *(at for at, _ in happens[:1]))
        lines = ([event] if event else [])
        for kind, what in now:
            did.append((minute, what, "", "now", kind))
            lines.append(f"your act: {kind} {what} (did, your ask)")
        if later:
            lists.append([minute, later])
        for after, name, why in sorted(later):
            if minute + after < ends:
                did.append((minute + after, name, why, "later", "act"))
                lines.append(f"{after} min later, your act: act {name} (did, your ask)")
            else:
                fell += 1
                lines.append(f"your act: act {name} (not done, {'something happened first' if happens and ends == happens[0][0] else 'you thought anew first'})")
        past.append((minute, lines))
        event = happens[0][1] if happens and ends == happens[0][0] else None
        minute = ends
    return {"did": sorted(did), "lists": lists, "thoughts": thoughts, "strange": strange, "fell": fell, "minutes": minute}


def words(text):
    return {word for word in re.findall(r"[a-z]{4,}", text.lower())} - {"with", "that", "this", "they", "them", "have", "been", "from", "what", "there", "then", "just", "some", "while"}


def lately(did):
    """(how many were something else than in the ten minutes before, acts done again within them)"""
    other = again = 0
    for n, (at, name, *_) in enumerate(did):
        same = any(one[1] == name and at - one[0] <= LATELY for one in did[:n])
        other, again = other + (not same), again + same
    return other, again


def equal(later):
    """Whether a list of three and more goes by even steps from its first act on."""
    at = [after for after, *_ in sorted(later)]
    return len(at) >= 3 and len({b - a for a, b in zip(at, at[1:])}) == 1


def tell(found):
    print("| | " + " | ".join(WAYS) + " |\n|---|---:|---:|")
    room, sums = [n for n, desk in enumerate(DESKS) if not desk[3]], {}
    for way in WAYS:
        its = found[way]
        other, again = (sum(lately(one["did"])[n] for one in its) for n in (0, 1))
        hours = sum(its[n]["minutes"] for n in room) / 60
        lists = [later for one in its for _, later in one["lists"]]
        whys = [(n, at, why) for n, one in enumerate(its) for at, _, why, when, _ in one["did"] if when == "later"]
        stands = sum(bool(words(why) & (words(seen(DESKS[n], at)) | {"still", "long", "stretch", "sitting", "quiet"} | words(" ".join(what for _, what in DESKS[n][5])))) for n, at, why in whys)
        deep = [len(one["did"]) for one, desk in zip(its, DESKS) if desk[3]]
        sums[way] = {"thoughts": sum(one["thoughts"] for one in its), "things of its own": sum(len(one["did"]) for one in its), "something else than lately, an hour, at the three": sum(lately(its[n]["did"])[0] for n in room) / max(hours, 1e-9),
                     "the same within ten minutes": again, "all, for that": other + again, "lists of three and more": sum(len(one) >= 3 for one in lists), "… with equal steps": sum(map(equal, lists)), "asked for and not done": sum(one["fell"] for one in its),
                     "\"what for\" stands in the moment": stands, "of": len(whys), "acts beside deep work": sum(deep), "… at the others, a desk": sum(len(its[n]["did"]) for n in room) / len(room), "no act's name, or not readable": sum(len(one["strange"]) for one in its)}
    for row in sums["today"]:
        print(f"| {row} | " + " | ".join(f"{sums[way][row]:.1f}".removesuffix(".0") for way in WAYS) + " |")
    now = sums["later"]
    held = (now["something else than lately, an hour, at the three"] >= 30, 5 * now["the same within ten minutes"] <= now["all, for that"], 4 * now["… with equal steps"] <= now["lists of three and more"],
            now["of"] > 0 and 10 * now["\"what for\" stands in the moment"] >= 9 * now["of"], 2 * now["acts beside deep work"] <= now["… at the others, a desk"])
    names = ("something else, 30 an hour", "the same again, 1 in 5", "equal steps, 1 in 4", "what for, 9 of 10", "deep work, half as many")
    print("\n" + " · ".join(f"{n}. {name}: **{'HELD' if ok else 'MISSED'}**" for n, (name, ok) in enumerate(zip(names, held), 1)) + "\n\n6. is the readers'. All of it made up, A and B in no order; which is which stands at the end:")
    order = [n % 2 for n in range(len(DESKS))]
    for n, desk in enumerate(DESKS):
        for name, way in zip("AB", WAYS if order[n] else WAYS[::-1]):
            print(f"\n{desk[0]}, {name}:")
            for at, what, why, _, kind in found[way][n]["did"]:
                print(f"  {at:>2} min, {kind}: {what}" + (f" · {why}" if why else "") + f"   [{seen(desk, at)[:70]}]")
    print("\nA is: " + ", ".join(f"{desk[0]} {WAYS[0] if order[n] else WAYS[1]}" for n, desk in enumerate(DESKS)))
    return held


def run(ask):
    known = acts()
    return {way: [sits(way, desk, ask, known) for desk in DESKS] for way in WAYS}


def test():
    import contextlib, io  # noqa: E401
    known = acts()
    assert {"small_stretch", "look_lazily", "look_over_desk", "follow_something"} <= set(known) and all(known.values())
    assert page("later").replace(LATER, "").replace(BESIDE, ONE) == page("today")
    got = read("my notes: the mug\nwaits for: laughter; again in 7\nactions:\n- act: nod\n- later: small_stretch; in 2; I sat long\n- later: dance of joy; in 3; why not\n- light: warm {\"seconds\": 20}", known)
    assert got == ([("act", "nod"), ("light", "warm")], [(2, "small_stretch", "I sat long")], 7, "the mug", ["dance of joy; in 3; why not"]), got
    assert read("actions: none", known) == ([], [], LATELY, "", []) and read("waits for: x; again in 3\nactions:\n- later: none", known)[1:3] == ([], 3)
    assert equal([(2, "a", ""), (4, "b", ""), (6, "c", "")]) and not equal([(2, "a", ""), (5, "b", ""), (6, "c", "")]) and not equal([(2, "a", ""), (4, "b", "")])
    assert lately([(0, "nod"), (5, "nod"), (20, "nod"), (21, "peek")]) == (3, 1)
    told = []

    def one(messages):
        told.append(messages)
        return "waits for: laughter; again in 15\nactions:\n- later: small_stretch; in 2; the book\n- later: look_lazily; in 14; the fern"
    got = sits("later", DESKS[0], one, known)
    # They laugh at 12 min: the stretch at 2 was done, the look at 14 never comes, and the next thought is told both.
    assert [what[:2] for what in got["did"]][:2] == [(2, "small_stretch"), (14, "small_stretch")] and "2 min later, your act: act small_stretch (did, your ask)" in told[1][1]["content"], got
    assert "look_lazily (not done, something happened first)" in told[1][1]["content"] and "laughed (track-1)" in told[1][2]["content"] and "you have moved once, last 10 min ago" in told[1][2]["content"], told[1]

    def lively(messages, n=[0]):  # noqa: B006
        n[0] += 1
        names, deep = sorted(known), "headphones" in messages[-1]["content"] or "folders" in messages[-1]["content"]
        if "- later: " not in messages[0]["content"]:
            return "waits for: x; again in 5\nactions:\n- act: nod"
        mine = [names[(3 * n[0] + k) % len(names)] for k in range(3)]
        what = re.search(r'own words: "(.*)"', messages[-1]["content"])[1]
        return "waits for: x; again in 6\nactions:\n" + ("actions: none" if deep else "\n".join(f"- later: {name}; in {after}; {what[:60]}" for name, after in zip(mine, (1, 2, 5))))

    def dull(messages):
        return "waits for: x; again in 9\nactions:\n" + "\n".join(f"- later: nod; in {after}; because" for after in (2, 4, 6))
    with contextlib.redirect_stdout(io.StringIO()):
        assert tell(run(lively)) == (True, True, True, True, True), tell(run(lively))
        assert tell(run(dull)) == (False, False, False, False, False)
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:] == ["--dry"]:
        for message in asks("later", DESKS[0], 12, [(0, []), (5, ["your act: act nod (did, your ask)"])], [(5, "nod")], DESKS[0][5][0][1], "the map"):
            print(f"== {message['role']}\n{message['content']}")
        return None
    if sys.argv[1:]:
        sys.exit(__doc__)
    began, failed = time.time(), [0]

    def ask(messages):
        while True:
            try:
                answer = call(messages)
                failed[0] = 0
                return answer
            except (OSError, ValueError, KeyError, IndexError) as why:
                failed[0] += 1
                print(f"no answer: {type(why).__name__} {getattr(why, 'code', '')}", file=sys.stderr)
                if failed[0] == 2:
                    sys.exit("NO COUNT: two in a row weren't answered")
    tell(run(ask))
    print(f"\n{time.time() - began:.0f} s")


if __name__ == "__main__":
    main()
