#!/usr/bin/env python3
"""A film on the virtual lamp: what do the real programs make of it, when, and what is said and done?

    film.py make FILM.mp4 SHEET.csv ANSWERS.jsonl FOLDER    the film's folder (needs ffmpeg)
    film.py fetch FILMS.json NAME ANSWERS.jsonl FOLDER       the same from a list with addresses and checksums, as `first/count-prints` has them
    run-scene.py made-film --seed FOLDER                     plays it
    film.py read FOLDER PLAYED [PLAYED ...]                  the table, a play's folder for each
    film.py --test

**The sheet** is a film's truth, `from,until,kind,words,act,what`, and an **answer** {"film", "at", "came", "by": look, them or thought, "text"}, both as `brain-counts/films/told_by_a_film.py` has them.

**What is real there:** the gate, the world, the thinking, the talk, the acts, the body and the light, and when each looks and speaks. **What isn't:** the eyes. Who is there comes from the sheet, `came` and
`left`, two at most, a third is counted and not shown. And no model looks at the film: our Qwen's answers were given on a computer that looked at its own seconds. They're the script.

**How an answer finds its question.** The thinking asks when it wants to. A look that found something new is given to the first question behind its picture's second, once, and waits until one comes: a model
would see it then as well. A look that found nothing is given to every other. So nobody is told of a thing before the film shows it. **How far the two lie apart** is in the table: past `FAR_S` the answer
is one to another picture, and what comes of it says little."""
import csv
import glob
import json
import os
import re
import hashlib
import subprocess
import sys
import tempfile
import urllib.request

OPENS_S, FILM_S = 0, 1       # the slide opens with the scene, and the film begins a second on
BEHIND_S = 45                # how long the last picture stands: what the film's end brings is said by then
EVERY_MS, WIDE, HIGH = 200, 320, 240
FAR_S = 10.0
MOST_PEOPLE = 2
# How each question of the thinking's begins (`deploy/robots/lamp/thought`): its first look at a place, one beside an older picture, one at whoever is there.
FIRST = "this picture is what you see now. Write down"
AGAIN = "the one you last wrote down, and the one you see now"
THEM = "What would a friend at this desk notice at once of somebody who is there"
STEP = "You think all day in short steps"
NOTHING_NEW = "changed: no\nthing: no\nwho: no\ndoing: no\nseen:"
NOTHING = ("seeing: as before\nlistening: nothing\nthe people: as before\nthe mood: calm\nawareness: nothing new\nthought: nothing\nhabits: nothing\n"
           "action selection: nothing\nlearning: nothing\nactions: nothing")


def pictures(film, folder, from_s=0, to_s=None):
    os.makedirs(folder)
    # The lamp's picture is four by three: a wider film gets a dark strip above and below, and nobody at its side is cut off.
    size = f"scale={WIDE}:{HIGH}:force_original_aspect_ratio=decrease,pad={WIDE}:{HIGH}:(ow-iw)/2:(oh-ih)/2"
    done = subprocess.run(["ffmpeg", "-v", "error", "-ss", str(from_s or 0), *(["-to", str(to_s)] if to_s else []), "-i", film, "-vf", f"fps={1000 // EVERY_MS},{size}", "-q:v", "4", os.path.join(folder, "n%06d.jpg")], capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"ffmpeg: {done.stderr.strip()}")
    names = sorted(glob.glob(os.path.join(folder, "n*.jpg")))
    for n, name in enumerate(names):
        os.rename(name, os.path.join(folder, f"{n * EVERY_MS}.jpg"))
    return len(names) * EVERY_MS / 1000


def moments(sheet):
    with open(sheet, newline="", encoding="utf-8-sig") as file:
        rows = [row for row in csv.DictReader(file) if (row.get("kind") or "").strip()]
    return [{"from": float(row["from"]), "until": float(row["until"]) if (row["until"] or "").strip() else None, "kind": row["kind"].strip(), "act": row["act"].strip(), "what": row["what"].strip(),
             "words": [word.strip().lower() for word in row["words"].split("|") if word.strip()]} for row in rows]


def people(told):
    """The scene's words for who comes and goes, and how many moments of it had one too many."""
    here, words, left_out = 0, [], 0
    for one in sorted((one for one in told if one["kind"] in ("came", "left")), key=lambda one: one["from"]):
        at = FILM_S + one["from"]
        if one["kind"] == "came":
            here += 1
            word = {1: "arrive", 2: "another arrives"}.get(here)
        else:
            word = {1: "leave", 2: "another leaves"}.get(here)
            here = max(0, here - 1)
        if word:
            words.append((at, word))
        else:
            left_out += 1
    return words, left_out


def is_new(text):
    return bool(re.search(r"^\W*changed\W*?:[ *]*yes\b", text, re.I | re.M))


def script(answers):
    """The thinking's script."""
    due = lambda one: {"from_s": round(FILM_S + one["at"], 2)}
    looks = sorted((one for one in answers if one["by"] == "look"), key=lambda one: one["at"])
    news = [{"first": AGAIN, **due(one), "whole": True, "first_ms": took(one), "every_ms": 1, "say": one["text"]} for one in looks if is_new(one["text"])]
    # The first look at a place writes down all of it. Asked of anew it has the newest of these before it.
    whole = [one for one in looks if not re.search(r"^\W*changed\W*?:", one["text"], re.I | re.M)]
    firsts = [{"first": FIRST, **(due(one) if n else {}), "again": True, "first_ms": took(one), "every_ms": 1, "say": one["text"]} for n, one in reversed(list(enumerate(whole)))]
    # A thought, or a word of whoever's face it is, at the first question behind it, once.
    others = [{"first": first, **due(one), "whole": True, "first_ms": took(one), "every_ms": 1, "say": one["text"]}
              for by, first in (("them", THEM), ("thought", STEP)) for one in sorted((one for one in answers if one["by"] == by), key=lambda one: one["at"])]
    return news + firsts + others + [
        {"first": AGAIN, "again": True, "first_ms": 500, "every_ms": 1, "say": NOTHING_NEW},
        {"first": FIRST, "again": True, "first_ms": 500, "every_ms": 1, "say": "seen: a room"},
        {"first": THEM, "again": True, "first_ms": 300, "every_ms": 1, "say": "them: no"},
        {"first": "these are your skills, each with what it is for", "again": True, "first_ms": 300, "say": "none"},
        {"again": True, "first_ms": 500, "every_ms": 1, "say": NOTHING}]


def took(one):
    return max(100, min(10_000, round((one.get("came", one["at"] + 1) - one["at"]) * 1000)))


def fetch(films, name, answers, folder):
    """Films stay off our branches: by its address, and only if it's the one that was looked at."""
    with open(films, encoding="utf-8") as file:
        its = next((one for one in json.load(file)["films"] if one["film"] == name), None)
    if its is None:
        sys.exit(f"{name} isn't in {films}")
    with tempfile.TemporaryDirectory() as there:
        film = os.path.join(there, name + (os.path.splitext(its["address"])[1] or ".mp4"))
        with urllib.request.urlopen(its["address"], timeout=120) as page, open(film, "wb") as out:
            out.write(page.read())
        with open(film, "rb") as file:
            if hashlib.sha256(file.read()).hexdigest() != its["sha256"]:
                sys.exit(f"{name}: another film stands at its address")
        make(film, its["truth_s"], answers, folder, its.get("from_s") or 0, its.get("to_s"))


def moments_of(truth):
    """The same moments from {"came": [6, 23], ...}, seconds alone, as the first list had them."""
    if not isinstance(truth, dict):
        return []
    first = lambda at: at[0] if isinstance(at, list) else at
    named = {"smile": ("smiles", []), "fire": ("danger", ["fire", "flame", "burn", "smoke"])}
    return sorted(({"from": float(first(at)), "until": None, "kind": named.get(kind, (kind, []))[0], "act": "either", "what": kind, "words": named.get(kind, (kind, []))[1]} for kind, its in truth.items() if isinstance(its, list) for at in its), key=lambda one: one["from"])


def make(film, sheet, answers, folder, from_s=0, to_s=None):
    name = os.path.splitext(os.path.basename(film))[0]
    os.makedirs(folder)
    long_s = pictures(film, os.path.join(folder, "pictures"), from_s, to_s)
    told = moments(sheet) if isinstance(sheet, str) and os.path.isfile(sheet) else moments_of(sheet)
    with open(answers, encoding="utf-8") as file:
        its = [one for one in map(json.loads, filter(str.strip, file)) if os.path.splitext(one.get("film", ""))[0] == name and "text" in one]
    if not its:
        sys.exit(f"no answer to {name} in {answers}")
    put(folder, name, long_s, told, its)


def put(folder, name, long_s, told, answers):
    with open(os.path.join(folder, "film.json"), "w", encoding="utf-8") as out:
        json.dump({"film": name, "long_s": long_s, "moments": told, "answers": answers}, out, indent=1)


def scene(folder):
    """(events, turns, cases, yesterday, thoughts), as made-scene.py wants them."""
    folder = os.path.abspath(os.path.expanduser(folder))
    with open(os.path.join(folder, "film.json"), encoding="utf-8") as file:
        film = json.load(file)
    words, left_out = people(film["moments"])
    events = [(OPENS_S, "camera open"), (FILM_S, "camera film " + os.path.join(folder, "pictures")), *words, (round(FILM_S + film["long_s"] + BEHIND_S, 1), "end")]
    # What it wishes to say is said as the thinking wrote it: how the talk would word it is a count's to say.
    wishes = dict.fromkeys(wish.strip() for one in film["answers"] if one["by"] == "thought" for wish in re.findall(r"^\W*talk\W*?:[ *]*(.+)$", one["text"], re.I | re.M))
    turns = [{"when": wish[:60], "again": True, "first_ms": 400, "say": wish} for wish in wishes] + [{"again": True, "first_ms": 400, "say": "Okay."}]
    return events, turns, [{"film": film["film"], "film_from_s": FILM_S, "not_shown": left_out, "moments": film["moments"]}], None, script(film["answers"])


def rows_of(played):
    """[each moment, with what came of it], and the looks' distance from their answers."""
    import check
    with open(os.path.join(played, "cases.json"), encoding="utf-8") as file:
        case = json.load(file)["cases"][0]
    with open(os.path.join(played, "made.thought.json"), encoding="utf-8") as file:
        turns = json.load(file)["turns"]
    messages = check.read(os.path.join(played, "rec.jsonl"))
    with open(os.path.join(played, "brain", "thought.asked.jsonl"), encoding="utf-8") as file:
        asked = [one for one in map(json.loads, file) if one.get("scene_us")]
    zero = asked[0]["scene_us"]
    second = lambda us: (us - zero) / 1e6 - FILM_S
    looks = [{"asked": second(one["scene_us"]), "at": turns[one["turn"]]["from_s"] - FILM_S, "text": turns[one["turn"]]["say"]} for one in asked
             if one.get("turn") is not None and turns[one["turn"]].get("first") == AGAIN and "from_s" in turns[one["turn"]]]
    thoughts = [second(one["scene_us"]) for one in asked if any("a new moment" in text for text in check.texts(one, newest=True))]
    steps = [(second(m.at_us), [f"{a.get('kind')}: {a.get('what')}" for a in m.payload.get("actions") or [] if a.get("kind") != "note"]) for m in check.on(messages, "thought/step")]
    said = [(second(m.at_us), m.payload["text"]) for m in check.lines_of_its_own(messages) if m.payload.get("text")]
    out = []
    ends = [one["from"] for one in case["moments"][1:]] + [float("inf")]
    for one, until in zip(case["moments"], ends):
        look = next((look for look in looks if look["at"] >= one["from"] - 1 and look["at"] <= (one["until"] if one["until"] is not None else float("inf")) and fits(one, look["text"])), None)
        thought = look and next((at for at in thoughts if at >= look["asked"]), None)
        did = next((what for at, what in steps if thought is not None and at >= thought - 0.2), [])
        word = next(((at, text) for at, text in said if thought is not None and thought <= at < max(until, thought + 20)), None)
        out.append({**one, "look": look, "thought": thought, "did": did, "said": word})
    return case, out, looks, len(asked), len(thoughts)


def fits(one, text):
    who = re.search(r"^\W*who\W*?:[ *]*(.*)$", text, re.I | re.M)
    if one["kind"] in ("came", "left"):
        return bool(who) and one["kind"] in who[1].lower()
    return any(word in text.lower() for word in one["words"]) if one["words"] else one["kind"] in text.lower()


def show(played):
    case, rows, looks, asked, thoughts = rows_of(played)
    print(f"\n### {case['film']}" + (f" · {case['not_shown']} who came or went beside two others weren't in the scene" if case["not_shown"] else ""))
    print("| second | the film | a friend | looked, behind it | thought, behind it | did | said, behind it |\n|---:|---|---|---:|---:|---|---|")
    behind = lambda at, one: "never" if at is None else f"{at - one['from']:.1f} s"
    for one in rows:
        look = one["look"]
        print(f"| {one['from']:g} | {one['what']} | {one['act']} | {behind(look and look['asked'], one)} | {behind(one['thought'], one)} | {', '.join(one['did']) or '-'} | "
              + (f"\"{one['said'][1]}\", {behind(one['said'][0], one)}" if one["said"] else "-") + " |")
    far = [look for look in looks if look["asked"] - look["at"] > FAR_S]
    print(f"\n{asked} questions, {thoughts} thoughts; {len(looks)} looks were told of something new, {len(far)} of them more than {FAR_S:g} s behind the picture that the answer is of")


def test():
    told = [{"from": 2.0, "until": 9.0, "kind": "came", "act": "yes", "what": "one", "words": []}, {"from": 3.0, "until": None, "kind": "came", "act": "yes", "what": "two", "words": []},
            {"from": 4.0, "until": None, "kind": "came", "act": "yes", "what": "three", "words": []}, {"from": 9.0, "until": None, "kind": "left", "act": "no", "what": "gone", "words": []},
            {"from": 10.0, "until": None, "kind": "left", "act": "no", "what": "gone", "words": []}, {"from": 11.0, "until": None, "kind": "left", "act": "no", "what": "gone", "words": []}]
    assert people(told) == ([(3.0, "arrive"), (4.0, "another arrives"), (11.0, "another leaves"), (12.0, "leave")], 2), people(told)
    new = "changed: yes\nthing: no\nwho: came, somebody\ndoing: no\nseen: a table"
    answers = [{"film": "a", "at": 0.0, "came": 1.0, "by": "look", "text": "seen: a table"}, {"film": "a", "at": 11.0, "came": 12.2, "by": "look", "text": new},
               {"film": "a", "at": 22.0, "came": 23.0, "by": "look", "text": "changed: no"}, {"film": "a", "at": 11.0, "came": 12.0, "by": "thought", "text": "actions: none"}]
    turns = script(answers)
    assert [(turn["first"], turn.get("from_s"), turn["first_ms"]) for turn in turns[:3]] == [(AGAIN, 12.0, 1200), (FIRST, None, 1000), (STEP, 12.0, 1000)], turns[:3]
    assert turns[0]["whole"] and not any("changed: no" == turn["say"] for turn in turns) and turns[-1] == {"again": True, "first_ms": 500, "every_ms": 1, "say": NOTHING}
    assert fits(told[0], new) and not fits(told[3], new) and fits({"kind": "new", "words": ["cup", "mug"]}, "thing: new, a mug") and not fits({"kind": "new", "words": ["cup"]}, new)
    assert [(one["from"], one["kind"]) for one in moments_of({"left": [7, 21], "came": [1, [15, 16]], "note": "x"})] == [(1.0, "came"), (7.0, "left"), (15.0, "came"), (21.0, "left")] and moments_of("not written yet") == []
    assert is_new("**changed:** yes") and not is_new("changed: no\nseen: yes")
    # The questions are told apart by words that are on the pages.
    pages = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../deploy/robots/lamp/thought")
    for name, words in (("describe.md", FIRST), ("describe-again.md", AGAIN), ("them.md", THEM), ("steps.md", STEP)):
        with open(os.path.join(pages, name), encoding="utf-8") as page:
            text = page.read()
        assert words in text and not any(words in open(os.path.join(pages, other), encoding="utf-8").read() for other in ("describe.md", "describe-again.md", "them.md", "steps.md") if other != name), name
    with tempfile.TemporaryDirectory() as folder:
        put(folder, "a", 30.0, told, answers)
        events, _, cases, _, _ = scene(folder)
        assert events[0] == (0, "camera open") and events[1][1].startswith("camera film /") and events[-1] == (76.0, "end") and cases[0]["not_shown"] == 2
    print("ok")


if __name__ == "__main__":
    asked = sys.argv[1:]
    if asked == ["--test"]:
        test()
    elif asked[:1] == ["make"] and len(asked) == 5:
        make(*asked[1:])
    elif asked[:1] == ["fetch"] and len(asked) == 5:
        fetch(*asked[1:])
    elif asked[:1] == ["read"] and len(asked) > 2:
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        for played in asked[2:]:
            show(played)
    else:
        sys.exit(__doc__)
