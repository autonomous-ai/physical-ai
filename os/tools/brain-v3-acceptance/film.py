#!/usr/bin/env python3
"""A film on the virtual lamp: what do the real programs make of it, when, and what is said and done?

    film.py make FILM.mp4 SHEET.csv ANSWERS.jsonl FOLDER    the film's folder (needs ffmpeg)
    film.py fetch FILMS.json NAME ANSWERS.jsonl FOLDER       the same from a list with addresses and checksums, as `first/count-prints` has them
    run-scene.py made-film --seed FOLDER                     plays it
    ../brain-counts/films/film_way.py FOLDER PLAYED          what came of each moment
    film.py asks PLAYED OUT.jsonl                            the looks it asked for, whole, with their pictures: for our Qwen
    film.py --test

**The sheet** is a film's truth, `from,until,kind,words,act,what`, and an **answer** {"film", "at", "came", "by": look, them or thought, "text"}, both as `brain-counts/films/told_by_a_film.py` has them.

**What is real there:** the gate, the world, the thinking, the talk, the acts, the body and the light, and when each looks and speaks. **What isn't:** the eyes, unless `pai-sim film-faces FOLDER/pictures`
has read the film with their own code: then its faces are the ones who are there. Else who is there comes from the sheet, `came` and `left`, two at most, a third is counted and not shown. Which of the two it was
stands in the play's cases, as `people`. *Somebody with their back to the lamp has no face; on a lamp the bodies tell of them, and those are read on its own chip alone.* And no model looks at the film: our Qwen's answers were given on a computer that looked at its own seconds. They're the script.

**Twice, and the answers fit.** The first play has answers to a computer's own seconds. `asks` takes from it the very questions the real program asked, each with its two pictures, `{"film", "at", "by", "asked", "body"}`. Our
Qwen answers those, `{"film", "at", "came", "by", "asked", "text"}` with the same `at` and `asked`, and the second play is told what it would see at that second. *The program looks when somebody comes and at its own pace, so two
plays ask within some tenths of a second of each other; a thought's question hangs on what the looks said, so thoughts come from a play with the right looks.*

**How an answer finds its question.** The thinking asks when it wants to. A look that found something new is given to the first question behind its picture's second, once, and waits until one comes: a model
would see it then as well. A look that found nothing is given to every other. So nobody is told of a thing before the film shows it. **How far the two lie apart** stands in
`film_way.py`'s table, and what the script can't say is open there."""
import csv
import glob
import json
import os
import re
import shutil
import hashlib
import subprocess
import sys
import tempfile
import urllib.request

HOLD_S = 20                  # the first picture stands so long, so that whatever is held beside the film's beginning is of the same room (the PM on #13270, 31 December)
FILM_S = HOLD_S              # so the film's own second 0 is this one of the scene. Its first picture is there before the slide opens: the virtual camera's colour bars are never seen
BEHIND_S = 45                # how long the last picture stands: what the film's end brings is said by then
EVERY_MS, WIDE, HIGH = 200, 320, 240
EACH_SAME = "0 to 9999 s: same"  # a line for each of several pictures, whichever seconds they have: an answer without one is none. In front, as an answer to two is read from its end
TOGETHER_S = 30              # how long pictures wait for each other at the most
SOONER_S = 0.9               # two plays of a film of 139 s asked their 21 looks within 0.8 s of each other
# How each question of the thinking's begins (`deploy/robots/lamp/thought`): its first look at a place, one beside an older picture, one at whoever is there.
FIRST = "this picture is what you see now. Write down"
AGAIN = "the one you last wrote down"  # two or several: an answer in the form for two is read for several as well
SPOT = "of the same small spot of the room"  # a small question about one spot, whose look comes behind it
SEVERAL = "pictures of the same place, in the order they were taken"  # in the question with several alone
THEM = "What would a friend at this desk notice at once of somebody who is there"
STEP = "You think all day in short steps"
FITS = "these are your skills, each with what it is for"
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
        os.rename(name, os.path.join(folder, f"{HOLD_S * 1000 + n * EVERY_MS}.jpg"))
    shutil.copyfile(os.path.join(folder, f"{HOLD_S * 1000}.jpg"), os.path.join(folder, "0.jpg"))
    return len(names) * EVERY_MS / 1000


def moments(sheet):
    with open(sheet, newline="", encoding="utf-8-sig") as file:
        rows = [row for row in csv.DictReader(file) if (row.get("kind") or "").strip()]
    return [{"from": float(row["from"]), "until": float(row["until"]) if (row["until"] or "").strip() else None, "kind": row["kind"].strip(), "act": row["act"].strip(), "what": row["what"].strip(),
             "words": [word.strip().lower() for word in row["words"].split("|") if word.strip()]} for row in rows]


def people(told):
    """The scene's words for who comes and goes, and how many moments of it had one too many."""
    here, words, left_out, seen = 0, [], 0, set()
    for one in sorted((one for one in told if one["kind"] in ("came", "left")), key=lambda one: one["from"]):
        at = FILM_S + one["from"]
        if one["kind"] == "came":
            here += 1
            word = {1: "arrive", 2: "another arrives"}.get(here)
        else:
            word = {1: "leave", 2: "another leaves"}.get(here)
            here = max(0, here - 1)
        if word:
            # Whoever comes next is somebody else, and the eyes say so once they have read the face twice, some 2 s on (`face other`). With a new number alone they haven't told
            # them apart, and the world takes them for the one before (Stage on #13270, 31 December).
            if word in seen and one["kind"] == "came":
                words.append((at, "face other" if word == "arrive" else "another new"))
            seen.add(word)
            words.append((at, word))
        else:
            left_out += 1
    return words, left_out


def is_new(text):
    return bool(re.search(r"^\W*changed\W*?:[ *]*yes\b", text, re.I | re.M))


def script(answers):
    """The thinking's script."""
    # One to a question of an earlier play (`asked`) is for the same question of this one, which may come a little sooner.
    # With `when` it's for a question alone that has these words in it, as "The older one was taken" of a second look at a danger.
    due = lambda one: {"from_s": round(max(0, FILM_S + one["at"] - (SOONER_S if one.get("asked") else 0)), 2), **({"when": one["when"]} if one.get("when") else {})}
    looks = sorted((one for one in answers if one["by"] == "look"), key=lambda one: one["at"])
    news = [{"first": AGAIN, **due(one), "whole": True, "first_ms": took(one), "every_ms": 1, "say": one["text"]} for one in looks if is_new(one["text"])]
    # The first look at a place writes down all of it. Asked of anew it has the newest of these before it.
    whole = [one for one in looks if not re.search(r"^\W*changed\W*?:", one["text"], re.I | re.M)]
    firsts = [{"first": FIRST, **(due(one) if n else {}), "again": True, "first_ms": took(one), "every_ms": 1, "say": one["text"]} for n, one in reversed(list(enumerate(whole)))]
    # A thought, or a word of whoever's face it is, at the first question behind it, once.
    # `again`: to every question of its kind from then on.
    others = [{"first": first, **due(one), **({"again": True} if one.get("again") else {"whole": True}), "first_ms": took(one), "every_ms": 1, "say": one["text"]}
              for by, first in (("them", THEM), ("thought", STEP), ("skill", FITS)) for one in sorted((one for one in answers if one["by"] == by), key=lambda one: one["at"])]
    # Those for a second look at a find ("The older one was taken") come newest first: one that was never wanted answers for no later find.
    # Several pictures in one question may show more than one of them: then it says both, or all three. Newest first, so that one told with others before answers for no later find.
    plain = [turn for turn in news if "when" not in turn]
    parts = lambda text, label: [part for part in (re.search(rf"^{label}: (.*)$", text, re.M) or ["", ""])[1].split("; ") if part not in ("", "no")]  # noqa: E731
    for many in (2, 3, 4):
        for group in (plain[n:n + many] for n in range(len(plain) - many + 1)):
            if group[-1]["from_s"] - group[0]["from_s"] <= TOGETHER_S and group[-1]["from_s"] > group[0]["from_s"]:
                text = lambda label: "; ".join(part for turn in group for part in parts(turn["say"], label)) or "no"  # noqa: E731
                news.append({**group[-1], "when": SEVERAL, "say": f"changed: yes\nthing: {text('thing')}\nwho: {text('who')}\ndoing: no\nseen: {text('seen')}"})
    news.sort(key=lambda turn: (0, -turn["from_s"], -len(turn["say"])) if "when" in turn else (1, -turn["from_s"], 0))
    others.sort(key=lambda turn: "when" not in turn)
    for turn in news:
        turn["say"] = f"{EACH_SAME}\n{turn['say']}"
    # What a small question about one spot finds there: the thing the sheet has by then, as often as it's asked, newest first. Its look tells it as well.
    spots = [{"first": SPOT, "from_s": turn["from_s"], "again": True, "first_ms": 300, "every_ms": 1, "say": "spot: " + "; ".join(re.sub("^moved,", "new,", part) for part in parts(turn["say"], "thing"))} for turn in reversed(plain) if parts(turn["say"], "thing")]
    return news + firsts + others + spots + [
        {"first": SPOT, "again": True, "first_ms": 300, "every_ms": 1, "say": "spot: nothing"},
        {"first": AGAIN, "again": True, "first_ms": 500, "every_ms": 1, "say": f"{EACH_SAME}\n{NOTHING_NEW}"},
        {"first": FIRST, "again": True, "first_ms": 500, "every_ms": 1, "say": "seen: a room"},
        {"first": THEM, "again": True, "first_ms": 300, "every_ms": 1, "say": "them: no"},
        {"first": FITS, "again": True, "first_ms": 300, "say": "none"},
        # By its own words, as the virtual lamp puts answers of its own before the turns that have none, and a reader counts them.
        {"first": STEP, "again": True, "first_ms": 500, "every_ms": 1, "say": NOTHING},
        {"again": True, "first_ms": 500, "every_ms": 1, "say": NOTHING}]


def took(one):
    ms = round((one.get("came", one["at"] + 1) - one["at"]) * 1000)
    # So long only a jam at whoever asked takes: the program would give up on it, ask again and be given the very same, till the film is over (the PM's answers of 7:52: 5 of 279, the middle 1.2 s).
    return 1200 if ms > 6000 else max(100, ms)


def fetch(films, name, answers, folder):
    """Films stay off our branches: by its address, and only if it's the one that was looked at."""
    with open(films, encoding="utf-8") as file:
        its = next((one for one in json.load(file)["films"] if one["film"] == name), None)
    if its is None:
        sys.exit(f"{name} isn't in {films}")
    with tempfile.TemporaryDirectory() as there:
        film = os.path.join(there, name + (os.path.splitext(its["address"])[1] or ".mp4"))
        # Some refuse whoever names no client.
        with urllib.request.urlopen(urllib.request.Request(its["address"], headers={"User-Agent": "film-fetch/1.0"}), timeout=120) as page, open(film, "wb") as out:
            out.write(page.read())
        with open(film, "rb") as file:
            if hashlib.sha256(file.read()).hexdigest() != its["sha256"]:
                sys.exit(f"{name}: another film stands at its address")
        make(film, its["truth_s"], answers, folder, its.get("from_s") or 0, its.get("to_s"), bool(its.get("somebody")), its.get("says"), its.get("does"))


def moments_of(truth):
    """The same moments from {"came": [6, 23], ...}, seconds alone, as the first list had them."""
    if not isinstance(truth, dict):
        return []
    first = lambda at: at[0] if isinstance(at, list) else at
    named = {"smile": ("smiles", []), "fire": ("danger", ["fire", "flame", "burn", "smoke"])}
    came, left = (sorted(float(first(at)) for at in truth.get(kind) or []) for kind in ("came", "left"))
    # Whoever has come can be seen until somebody goes, and that somebody has gone until the next one comes.
    until = lambda kind, at: next((other for other in {"came": left, "left": came}.get(kind, ()) if other > float(first(at))), None)
    return sorted(({"from": float(first(at)), "until": until(kind, at), "kind": named.get(kind, (kind, []))[0], "act": "either", "what": kind, "words": named.get(kind, (kind, []))[1]} for kind, its in truth.items() if isinstance(its, list) for at in its), key=lambda one: one["from"])


def make(film, sheet, answers, folder, from_s=0, to_s=None, somebody=False, says=None, does=None):
    name = os.path.splitext(os.path.basename(film))[0]
    os.makedirs(folder)
    long_s = pictures(film, os.path.join(folder, "pictures"), from_s, to_s)
    told = moments(sheet) if isinstance(sheet, str) and os.path.isfile(sheet) else moments_of(sheet)
    with open(answers, encoding="utf-8") as file:
        its = [one for one in map(json.loads, filter(str.strip, file)) if os.path.splitext(one.get("film", ""))[0] == name and "text" in one]
    if not its:
        sys.exit(f"no answer to {name} in {answers}")
    put(folder, name, long_s, told, its, somebody, says, does)


def put(folder, name, long_s, told, answers, somebody=False, says=None, does=None):
    with open(os.path.join(folder, "film.json"), "w", encoding="utf-8") as out:
        json.dump({"film": name, "long_s": long_s, "somebody": somebody, "says": says or [], "does": does or [], "moments": told, "answers": answers}, out, indent=1)


def scene(folder):
    """(events, turns, cases, yesterday, thoughts), as made-scene.py wants them."""
    folder = os.path.abspath(os.path.expanduser(folder))
    with open(os.path.join(folder, "film.json"), encoding="utf-8") as file:
        film = json.load(file)
    by_faces = os.path.isfile(os.path.join(folder, "pictures", "faces.jsonl"))
    words, left_out = ([], 0) if by_faces else people(film["moments"])
    if film.get("somebody") and not words and not by_faces:
        # Somebody is in the picture all along, seen from behind or in part: the bodies would tell of them on a lamp.
        words = [(2, "arrive" if film["somebody"] is True else f"arrive {film['somebody']}")]
    events = [(0, "camera film " + os.path.join(folder, "pictures")), (0, "camera open"), *words, (round(FILM_S + film["long_s"] + BEHIND_S, 1), "end")]
    # `says`: [second of the film, words], somebody talks there, and not to the lamp.
    events = sorted([*events, *((round(FILM_S + at, 1), "say " + words) for at, words in film.get("says") or []),
                     # `does`: [second of the film, any word of a scene], as "restart pai-world 3".
                     *((round(FILM_S + at, 1), word) for at, word in film.get("does") or [])], key=lambda event: event[0])
    # What it wishes to say is said as the thinking wrote it: how the talk would word it is a count's to say.
    wishes = dict.fromkeys(wish.strip() for one in film["answers"] if one["by"] == "thought" for wish in re.findall(r"^\W*talk\W*?:[ *]*(.+)$", one["text"], re.I | re.M))
    # What the talk's side asks before it says one: `by` "mind", with words of the question's beginning in `first`.
    asked = [{"first": one["first"], **({"when": one["when"]} if one.get("when") else {}), "again": True, "first_ms": took(one), "say": one["text"]} for one in film["answers"] if one["by"] == "mind"]
    turns = asked + [{"when": wish[:60], "again": True, "first_ms": 400, "say": wish} for wish in wishes] + [{"again": True, "first_ms": 400, "say": "Okay."}]
    return events, turns, [{"film": film["film"], "film_from_s": FILM_S, "people": "the eyes' own finder" if by_faces else "the sheet", "not_shown": left_out, "moments": film["moments"]}], None, script(film["answers"])


def asks(played, out):
    with open(os.path.join(played, "cases.json"), encoding="utf-8") as file:
        name = json.load(file)["cases"][0]["film"]
    with open(os.path.join(played, "brain", "thought.asked.jsonl"), encoding="utf-8") as file:
        rows = [one for one in map(json.loads, filter(str.strip, file)) if one.get("scene_us")]
    kept = []
    for row in rows:
        content = row["body"]["messages"][0]["content"]
        page = content if isinstance(content, str) else " ".join(part.get("text", "") for part in content)
        by = "look" if FIRST in page or AGAIN in page else "them" if THEM in page else "thought" if STEP in page else None
        at = (row["scene_us"] - rows[0]["scene_us"]) / 1e6 - FILM_S
        if by and at >= -FILM_S:  # Below 0 it's the first picture, before the film.
            kept.append({"film": name, "at": round(at, 2), "by": by, "asked": True, "body": row["body"]})
    with open(out, "w", encoding="utf-8") as file:
        file.writelines(json.dumps(one, ensure_ascii=False) + "\n" for one in kept)
    print(f"{name}: " + ", ".join(f"{sum(one['by'] == by for one in kept)} {by}" for by in ("look", "them", "thought")))


def test():
    told = [{"from": 2.0, "until": 9.0, "kind": "came", "act": "yes", "what": "one", "words": []}, {"from": 3.0, "until": None, "kind": "came", "act": "yes", "what": "two", "words": []},
            {"from": 4.0, "until": None, "kind": "came", "act": "yes", "what": "three", "words": []}, {"from": 9.0, "until": None, "kind": "left", "act": "no", "what": "gone", "words": []},
            {"from": 10.0, "until": None, "kind": "left", "act": "no", "what": "gone", "words": []}, {"from": 11.0, "until": None, "kind": "left", "act": "no", "what": "gone", "words": []}]
    assert people(told) == ([(22.0, "arrive"), (23.0, "another arrives"), (30.0, "another leaves"), (31.0, "leave")], 2), people(told)
    again = [{**told[0], "from": 1.0}, {**told[3], "from": 2.0}, {**told[0], "from": 3.0}]
    assert people(again)[0] == [(21.0, "arrive"), (22.0, "leave"), (23.0, "face other"), (23.0, "arrive")], people(again)
    new = "changed: yes\nthing: no\nwho: came, somebody\ndoing: no\nseen: a table"
    answers = [{"film": "a", "at": 0.0, "came": 1.0, "by": "look", "text": "seen: a table"}, {"film": "a", "at": 11.0, "came": 12.2, "by": "look", "text": new},
               {"film": "a", "at": 22.0, "came": 23.0, "by": "look", "text": "changed: no"}, {"film": "a", "at": 11.0, "came": 12.0, "by": "thought", "text": "actions: none"}]
    turns = script(answers)
    assert [(turn["first"], turn.get("from_s"), turn["first_ms"]) for turn in turns[:3]] == [(AGAIN, 31.0, 1200), (FIRST, None, 1000), (STEP, 31.0, 1000)], turns[:3]
    assert script([{**answers[1], "asked": True}])[0]["from_s"] == 30.1
    ever = script([{"by": "thought", "at": 0, "again": True, "text": "actions:\n- talk: Hello!"}])
    assert ever[0]["again"] and "whole" not in ever[0] and ever[0]["first"] == STEP, ever[:1]
    twice = script([{"by": "look", "at": 5, "text": "changed: yes\nhurt: badly"}, {"by": "look", "at": 6, "when": "The older one was taken", "text": "changed: yes\nhurt: not at all"}])
    assert [turn.get("when") for turn in twice[:2]] == ["The older one was taken", None] and twice[0]["from_s"] == 26, twice[:2]
    assert script([{"by": "skill", "at": 3, "text": "a nod"}])[0] == {"first": FITS, "from_s": FILM_S + 3, "whole": True, "first_ms": 1000, "every_ms": 1, "say": "a nod"}
    second = script([{"by": "look", "at": at, "when": "The older one was taken", "text": f"changed: yes\nthing: new, {at}"} for at in (5, 9)] + [{"by": "look", "at": 5, "text": "changed: yes\nthing: new, 5"}])
    assert [turn["from_s"] for turn in second[:3]] == [FILM_S + 9, FILM_S + 5, FILM_S + 5] and "when" not in second[2], second[:3]
    assert turns[0]["whole"] and not any("changed: no" == turn["say"] for turn in turns) and turns[-2]["first"] == STEP and turns[-1] == {"again": True, "first_ms": 500, "every_ms": 1, "say": NOTHING}
    assert [(one["from"], one["until"], one["kind"]) for one in moments_of({"left": [7, 21], "came": [1, [15, 16]], "note": "x"})] == [(1.0, 7.0, "came"), (7.0, 15.0, "left"), (15.0, 21.0, "came"), (21.0, None, "left")] and moments_of("not written yet") == []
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
        assert events[1] == (0, "camera open") and events[0][1].startswith("camera film /") and events[-1] == (95.0, "end") and cases[0]["not_shown"] == 2 and cases[0]["people"] == "the sheet"
        put(folder, "a", 30.0, [], answers, says=[[4, "Later."]], does=[[5, "restart pai-world 3"]])
        assert [one for one in scene(folder)[0] if one[1].startswith(("say", "restart"))] == [(FILM_S + 4.0, "say Later."), (FILM_S + 5.0, "restart pai-world 3")]
        put(folder, "a", 30.0, [], answers, True)
        assert (2, "arrive") in scene(folder)[0]
        put(folder, "a", 30.0, told, answers)
        os.makedirs(os.path.join(folder, "pictures"))
        with open(os.path.join(folder, "pictures", "faces.jsonl"), "w"):
            pass
        events, _, cases, _, _ = scene(folder)
        os.makedirs(os.path.join(folder, "brain"))
        with open(os.path.join(folder, "cases.json"), "w") as out:
            json.dump({"cases": cases}, out)
        with open(os.path.join(folder, "brain", "thought.asked.jsonl"), "w") as out:
            for at_us, page in ((5_000_000, "hello"), (5_500_000, STEP), (8_000_000, "You. " + AGAIN), (9_000_000, "skills")):
                out.write(json.dumps({"scene_us": at_us, "turn": 0, "body": {"messages": [{"role": "system", "content": page}]}}) + "\n")
        asks(folder, os.path.join(folder, "asks.jsonl"))
        with open(os.path.join(folder, "asks.jsonl")) as file:
            assert [(one["at"], one["by"]) for one in map(json.loads, file)] == [(-19.5, "thought"), (-17.0, "look")]
        assert len(events) == 3 and cases[0]["people"] == "the eyes' own finder" and cases[0]["not_shown"] == 0
    print("ok")


if __name__ == "__main__":
    asked = sys.argv[1:]
    if asked == ["--test"]:
        test()
    elif asked[:1] == ["make"] and len(asked) == 5:
        make(*asked[1:])
    elif asked[:1] == ["asks"] and len(asked) == 3:
        asks(*asked[1:])
    elif asked[:1] == ["fetch"] and len(asked) == 5:
        fetch(*asked[1:])
    else:
        sys.exit(__doc__)
