#!/usr/bin/env python3
"""A recorded hour of a lamp, as a play for the virtual one: `run-scene.py made-film --seed FOLDER --no-build`. No model; it prints counts alone.

    python3 -B -I an_hour.py RECORD --from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM" --out FOLDER --bus FILE...
    python3 -B -I an_hour.py --test

RECORD: the folder with `day.*.jsonl` of `pai-thought` and `pai-mind`. FILES: `hearing/line` and `humans/faces/tracked`, packed or not; other topics are passed over.
**FOLDER has people's words in it. It's made for its owner alone (0700) and stays on the Mac the record lies on, as does whatever is played from it.**

- **Lines:** each line heard, with its last words, at the second it had ended.
- **People:** what the eyes said of faces, every 200 ms, as they said it. Nobody's name is in it.
- **Pictures:** none of the real ones. A grey one, that becomes another where a look was asked in the hour, so that a head has the same reason to look at the same second.
- **Answers:** what our Qwen answered then, to a look, a face, a thought and a skill question, each to the first question of its kind at its second. A head that asks less leaves some unused, one that asks more is told "nothing new".
**What it can't:** the bodies, sounds, touches, the lamp's own turning of its head, and the talk's own model: whoever calls it gets "Okay." How many calls there were is printed, so nobody takes such an hour for a talk."""
import argparse
import datetime
import json
import os
import pathlib
import random
import re
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "qwen"), str(HERE.parent.parent / "brain-v3-acceptance")]
import film  # noqa: E402
import nothing_is_lost as lost  # noqa: E402

KIND = (("-look", "look"), ("-face", "them"), ("-fits", "skill"))
WIDE, HIGH, CELL = 640, 480, 40


def said_then(folder, since, until):
    """[(asked ms, took ms, kind, answer)] of the thinking's questions, and how many answers of the talk's there were."""
    asked, answered, talk = {}, {}, set()
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        for r in lost.rows(str(path)):
            name, what = str(r.get("id")), r.get("what")
            if what not in ("asked", "answered") or not since <= r.get("at_ms", 0) < until:
                continue
            if r.get("by", "stream") != "stream":
                talk.add(name)
            elif what == "asked":
                asked.setdefault(name, r)
            else:
                answered[name] = r
    out = []
    for name, r in asked.items():
        a = answered.get(name)
        text = str(((a or {}).get("words") or {}).get("text") or "")
        kind = next((kind for end, kind in KIND if name.endswith(end)), "thought" if (r.get("facts") or {}).get("cause") in ("clock", "change") else None)
        if kind and text and (a.get("facts") or {}).get("ended") == "whole":
            out.append((r["at_ms"], max(100, a["at_ms"] - r["at_ms"]), kind, text))
    return sorted(out), len(talk)


def heard(files, since, until):
    lines, faces = {}, []
    for topic, at, body in lost.bus(files, ("hearing/line", "humans/faces/tracked")):
        if not since <= at < until:
            continue
        if topic == "humans/faces/tracked":
            faces.append((at, {k: v for k, v in body.items() if k != "age_ms"}))
        elif body.get("final") and str(body.get("words") or "").strip():
            at = lines.get(body["line"], (at,))[0]
            lines[body["line"]] = (at, " ".join(str(body["words"]).split()))
    return sorted(lines.values()), sorted(faces, key=lambda one: one[0])


def pictures(folder, looks_ms, faces, long_ms):
    """A picture every 200 ms, each look's own, and who was there in it."""
    folder.mkdir(parents=True)
    draw, shades = random.Random(7), [128] * (WIDE // CELL * (HIGH // CELL))
    raw = []
    for _ in range(len(looks_ms) + 1):
        raw.append(b"".join(b"".join(bytes([shades[y // CELL * (WIDE // CELL) + x]]) * CELL for x in range(WIDE // CELL)) for y in range(HIGH)))
        for at in draw.sample(range(len(shades)), 12):
            shades[at] = draw.choice([shade for shade in (40, 90, 140, 190, 240) if abs(shade - shades[at]) > 30])
    with tempfile.TemporaryDirectory() as made:
        subprocess.run(["ffmpeg", "-v", "error", "-f", "rawvideo", "-pix_fmt", "gray", "-s", f"{WIDE}x{HIGH}", "-i", "-", "-pix_fmt", "yuvj420p", "-q:v", "8", os.path.join(made, "%d.jpg")], input=b"".join(raw), check=True)
        jpegs = [pathlib.Path(made, f"{n + 1}.jpg").read_bytes() for n in range(len(raw))]
    hold = film.HOLD_S * 1000
    look = face = 0
    seen = {"faces": []}
    # Beside each other in one folder, and each of the few different ones written once.
    firsts = {}
    with open(folder / "faces.jsonl", "w", encoding="utf-8") as out:
        for at in [0, *range(hold, hold + long_ms, film.EVERY_MS)]:
            t = at - hold
            # Half a second before the question: a head looks at the newest picture.
            while look < len(looks_ms) and looks_ms[look] - 500 <= t:
                look += 1
            while face < len(faces) and faces[face][0] <= t:
                seen, face = faces[face][1], face + 1
            name = folder / f"{at}.jpg"
            if look in firsts:
                os.link(firsts[look], name)
            else:
                name.write_bytes(jpegs[look])
                firsts[look] = name
            out.write(json.dumps({"ms": at, **seen}) + "\n")


def make(record, files, since, until, folder):
    folder = pathlib.Path(folder)
    if folder.exists():
        sys.exit("the folder is there already")
    os.umask(0o077)
    folder.mkdir(parents=True, mode=0o700)
    answers, talk = said_then(record, since, until)
    lines, faces = heard(files, since, until)
    if not answers or not lines:
        sys.exit(f"{len(answers)} answers and {len(lines)} lines in that time: nothing to play")
    s = lambda at: round((at - since) / 1000, 2)
    pictures(folder / "pictures", [at - since for at, _, kind, _ in answers if kind == "look"], [(at - since, body) for at, body in faces], until - since)
    told = [{"film": "an-hour", "at": s(at), "came": s(at + took), "by": kind, "asked": True, "text": text} for at, took, kind, text in answers]
    told.append({"film": "an-hour", "at": 0.0, "came": 0.5, "by": "mind", "first": "yes or no", "text": "no"})
    film.put(str(folder), "an-hour", (until - since) / 1000, [], told, says=[[s(at), words] for at, words in lines])
    count = {kind: sum(one[2] == kind for one in answers) for kind in ("thought", "look", "them", "skill")}
    print(f"{(until - since) / 60000:.0f} minutes: {len(lines)} lines, {sum(bool(re.match(r'(?i)(hey )?lamp', words)) for _, words in lines)} that begin with its name, {len(faces)} words of the eyes, answers "
          + ", ".join(f"{n} {kind}" for kind, n in count.items()) + f"; {talk} answers of the talk's, not played")
    return count


def test():
    base = 1798624800000
    row = lambda at, name, what, **more: json.dumps({"at_ms": base + at, "id": name, "what": what, "by": more.pop("by", "stream"), **more})
    whole = {"ended": "whole"}
    with tempfile.TemporaryDirectory() as made:
        there = pathlib.Path(made)
        (there / "day.1.jsonl").write_text("\n".join([
            row(3000, "r-1-look", "asked", facts={"cause": "look"}), row(4000, "r-1-look", "answered", facts=whole, words={"text": "seen: a desk"}),
            row(5000, "r-2", "asked", facts={"cause": "clock"}), row(9000, "r-2", "answered", facts=whole, words={"text": "seeing: a desk"}),
            row(9100, "r-2-fits", "asked", facts={"cause": "skills"}), row(9900, "r-2-fits", "answered", facts=whole, words={"text": "none"}),
            row(12000, "r-3-face", "asked", facts={"cause": "face"}), row(12500, "r-3-face", "answered", facts={"ended": "cut"}, words={"text": "them"}),
            row(13000, "l-1", "asked", by="mind"), row(90000, "r-9", "asked", facts={"cause": "clock"})]) + "\n")
        line = lambda at, n, words, final=True: json.dumps({"t": "hearing/line", "at": base + at, "b": {"line": n, "final": final, "words": words}})
        face = lambda at, *ids: json.dumps({"t": "humans/faces/tracked", "at": base + at, "b": {"faces": [{"id": one} for one in ids], "age_ms": 3}})
        (there / "bus").write_text("\n".join([line(1000, "a", "Is it", False), line(2000, "a", "Is it late?"), line(2500, "a", "Is it late  now?"), line(14000, "b", "Hey Lamp, hello."), face(0, "f1"), face(6000), face(70000, "f2")]) + "\n")
        count = make(there, [str(there / "bus")], base, base + 20000, there / "out")
        assert count == {"thought": 1, "look": 1, "them": 0, "skill": 1}, count
        events, _, _, _, turns = film.scene(there / "out")
        assert [one for one in events if one[1].startswith("say")] == [(film.FILM_S + 2.0, "say Is it late now?"), (film.FILM_S + 14.0, "say Hey Lamp, hello.")], events
        assert {turn["say"] for turn in turns if turn.get("whole")} >= {"seeing: a desk", "none"}, turns
        seen = [json.loads(one) for one in (there / "out/pictures/faces.jsonl").read_text().splitlines()]
        names = sorted(int(one.stem) for one in (there / "out/pictures").glob("*.jpg"))
        assert [one["ms"] for one in seen] == names and names[:2] == [0, film.HOLD_S * 1000]
        at = lambda ms: next(one for one in seen if one["ms"] == film.HOLD_S * 1000 + ms)
        assert at(200)["faces"] and at(5800)["faces"] and not at(6000)["faces"] and "age_ms" not in at(200)
        jpeg = lambda ms: (there / f"out/pictures/{film.HOLD_S * 1000 + ms}.jpg").read_bytes()
        assert jpeg(0) == jpeg(2400) != jpeg(2600) == jpeg(19000)
        assert (there / "out").stat().st_mode & 0o77 == 0
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        parser = argparse.ArgumentParser()
        parser.add_argument("record")
        for name in ("--from", "--to", "--out"):
            parser.add_argument(name, required=True, dest=name.strip("-") + "_")
        parser.add_argument("--bus", nargs="+", required=True)
        given = parser.parse_args()
        when = lambda text: int(datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=lost.ZONE).timestamp() * 1000)
        make(given.record, given.bus, when(given.from_), when(given.to_), given.out_)
