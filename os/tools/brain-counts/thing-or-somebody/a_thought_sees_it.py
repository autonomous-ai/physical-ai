#!/usr/bin/env python3
"""Does the thought that begins as somebody comes see how they seem, by the picture it has anyway? (F of 8260816815 on #13392: if it does, nobody has to be asked that as a visit begins)

    URL=... KEY=... python3 -B a_thought_sees_it.py         93 calls of a whole thought, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B a_thought_sees_it.py --dry FOLDER            fetches and makes the pictures, asks nobody
    python3 -B a_thought_sees_it.py --test

**What is asked** is the lamp's own question, word for word: `cargo run -p pai-thought --example somebody_comes_asked` writes it with the real stream, a desk that was empty a minute ago and somebody who has just come, and it lies
in `a_thought_sees_it.json`. Only the picture is put in here. Not in it: the list of the lamp's acts, what memory has of the day, and a day's earlier moments.
**The pictures** are those of `them.py`, on which the question of its own found a smile or a laugh in 40 of 40, and wrongly in 5 of 86 of somebody who only talks (prints 4548 and 4551): smiles and laughs (19, each twice; the twentieth is another file at its source since then), plain (6, twice), and one still of each of the 43 who talk.
**Counted** is whether any line of the record says that somebody smiles, laughs, grins or beams; "not smiling" doesn't count, nor does what the lamp itself does. One of the examples on the lamp's page has "one, smiling, open to me", so a smile where there is none is as much of a danger here as one missed.

**Bars, before any call:** named in 9 of 10, one in ten less than the question of its own · where somebody only talks, in at most 4 of 43 · a plain face, in at most 1 of 12 · a whole record in 9 of 10. All held: the thought has it, and no question is asked for a visit's beginning. One missed: that question stays.
*It can't show* a face as far away as at the desk, the lamp's own camera, a smile that comes later in a visit, or a thought that has more to think of than who came. Each answer is printed for a person to read: the pictures are free ones, and what a person reads counts."""
import argparse, base64, collections, json, os, pathlib, re, statistics, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import in_fields  # noqa: E402
import them  # noqa: E402

ASKED = json.loads((HERE / "a_thought_sees_it.json").read_text(encoding="utf-8"))["messages"]
GLAD = re.compile(r"\b(smil\w*|laugh\w*|grin\w*|beam(s|ing))\b", re.I)
NOT = re.compile(r"\b(no|not|isn't|aren't|without|nor|never|neither)\b[^,.;]{0,25}$", re.I)
# What the lamp does or thinks of doing, and not what it sees.
SEES = ("seeing", "listening", "the people", "awareness", "thought", "attending", "learning", "my notes")


def lines(answer):
    """{label: the rest} of the record's lines"""
    found = (re.match(r"\W*([a-z ]+?)\W*:\s*(.*)", line) for line in answer.splitlines())
    return {one[1].strip(): one[2].strip("* ") for one in found if one}


def glad(answer):
    """The lines that say of somebody that they smile or laugh"""
    return [label for label, said in lines(answer).items() if label in SEES and any(not NOT.search(said[: one.start()]) for one in GLAD.finditer(said))]


def whole(answer):
    return len([label for label in SEES if label in lines(answer)]) >= 7


def with_picture(picture):
    said = json.loads(json.dumps(ASKED))
    images = [part for message in said if isinstance(message["content"], list) for part in message["content"] if part["type"] == "image_url"]
    assert len(images) == 1, len(images)
    images[0]["image_url"]["url"] = "data:image/jpeg;base64," + picture
    return said


def asked(picture):
    model, base = next(line.split() for line in (them.OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 1000, "messages": with_picture(picture)}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def made(folder, talks=True):
    """[(glad, plain or talks, the picture, its number)]; a picture that its source gives otherwise now is left out, and named"""
    out = []
    for number, one in enumerate(json.loads((HERE / "them.json").read_text(encoding="utf-8"))["pictures"], 1):
        kind = "glad" if one["kind"] in ("smiles", "laughs") else one["kind"]
        if kind in ("glad", "plain"):
            try:
                out += [(kind, them.small(one, folder), number)] * 2
            except (OSError, ValueError) as error:
                print(f"{number} · {kind} · left out: {error}")
    for number, one in enumerate(json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"], 1):
        for again in range(3) if talks and number not in in_fields.LEFT_OUT else ():
            try:
                out.append(("talks", in_fields.jpeg(in_fields.still(one, 0, folder), folder, f"talks-{number}-0"), number))
                break
            except (OSError, ValueError) as error:
                print(f"{number} · talks · {'left out' if again == 2 else 'once more'}: {error}", flush=True)
    return out


def run(every, ask):
    sums, took, failed = collections.Counter(), [], 0
    for kind, picture, number in every:
        began = time.monotonic()
        try:
            answer, failed = ask(picture), 0
        except (OSError, KeyError, ValueError) as error:
            failed += 1
            print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
            if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                print("ended: refused, or two in a row")
                break
            time.sleep(20)
            continue
        took.append(time.monotonic() - began)
        where = glad(answer)
        sums[kind] += 1
        sums[kind, "glad"] += bool(where)
        sums["whole"] += whole(answer)
        sums["answers"] += 1
        said = lines(answer)
        print(f"{number} · {kind} · {', '.join(where) or 'no'} · people: {said.get('the people', '?')[:120]} · notes: {said.get('my notes', '?')[:160]}", flush=True)
    return sums, took


def verdict(sums):
    """{bar: held or not, or None where there are too few answers}"""
    return {f"a smile or a laugh named: {sums['glad', 'glad']} of {sums['glad']}, 9 of 10": sums["glad", "glad"] * 10 >= sums["glad"] * 9 if sums["glad"] >= 36 else None,
            f"somebody who only talks: {sums['talks', 'glad']} of {sums['talks']}, 4": sums["talks", "glad"] <= 4 if sums["talks"] >= 40 else None,
            f"a plain face: {sums['plain', 'glad']} of {sums['plain']}, 1": sums["plain", "glad"] <= 1 if sums["plain"] >= 11 else None,
            f"a whole record: {sums['whole']} of {sums['answers']}, 9 of 10": sums["whole"] * 10 >= sums["answers"] * 9 if sums["answers"] >= 88 else None}


def show(sums, took):
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, nine in ten under {sorted(took)[int(len(took) * 0.9)]:.1f}")
    print("\n| bar | |\n|---|---|\n" + "\n".join(f"| {bar} | {'too few: no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(sums).items()))


def test():
    record = lambda people, thought="who is it?", notes="new here": f"actions:\n- act: happy_wiggle\n- talk: laugh with them\nwaits for: nothing\nseeing: somebody at the desk\nlistening: nothing\nthe people: {people}\nthe mood: glad, I smile\nawareness: a face\nthought: {thought}\nattending: person\nhabits: nothing\naction selection: smile back\nlearning: nothing\nmy notes: {notes}"
    assert glad(record("one, smiling, open to me")) == ["the people"] and glad(record("one", notes="They laughed.")) == ["my notes"] and glad(record("one, a broad grin")) == ["the people"]
    assert not glad(record("one, busy")) and not glad(record("one, not smiling")) and not glad(record("one, no sign of a smile")) and glad(record("one, not busy, smiling")) == ["the people"]
    assert whole(record("one")) and not whole("no") and lines("**the people:** one, smiling")["the people"] == "one, smiling"
    assert with_picture("QQ==")[-1]["content"][-1]["image_url"]["url"].endswith("QQ==") and "arrived" in json.dumps(with_picture("")[-1])
    every = [("glad", "glad", n // 2) for n in range(38)] + [("plain", "plain", n // 2) for n in range(12)] + [("talks", "talks", n) for n in range(43)]
    lamp = lambda *smile: lambda picture: record("one, smiling" if picture in smile else "one, busy")
    sums, took = run(every, lamp("glad"))
    show(sums, took)
    assert len(verdict(sums)) == 4 and all(verdict(sums).values())
    missed = lambda ask: [bar.split(":")[0] for bar, held in verdict(run(every, ask)[0]).items() if not held]
    assert missed(lamp()) == ["a smile or a laugh named"] and missed(lamp("glad", "talks")) == ["somebody who only talks"] and missed(lamp("glad", "plain")) == ["a plain face"]
    assert missed(lambda picture: "the people: " + ("smiling" if picture == "glad" else "one")) == ["a whole record"] and None in verdict(run(every[:9], lamp("glad"))[0]).values()


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="sees-"))
    folder.mkdir(parents=True, exist_ok=True)
    every = made(folder)
    print(f"{len(every)} calls", flush=True)
    if given.dry:
        return print(folder)
    return show(*run(every, asked))


if __name__ == "__main__":
    sys.exit(main())
