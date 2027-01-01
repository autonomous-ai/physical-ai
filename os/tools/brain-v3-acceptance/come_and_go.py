#!/usr/bin/env python3
"""Somebody comes and goes: does the world have it once, is each told to a thought as new once, and are as many there in a thought's picture as in the world?

    python3 -B come_and_go.py FOLDER... [--out FILE] [--before FILE]
    python3 -B come_and_go.py --test

FOLDER: a play's, with `rec.jsonl` and `brain/thought.asked.jsonl` (`run-scene.py come-and-go --root DIR`), whose own check asks the same. --out keeps each coming's and going's time for a later head;
--before holds this head against such a file: the same comings and goings, in the same order, each within a second.

- **a coming or going:** each of `world/events` that is `arrived`, `left`, `face_came`, `face_gone` or `known`.
- **in the world:** entries of `world/state`'s `happened` of that kind, for that face, at that moment, by their numbers.
- **told as new:** a row under "Events since the last moment" of a thought's question, by its kind, its face and its second. One that was asked again before its step came counts once.
  Whoever comes in the second a question is asked stands there as in view "for 0 s", before the world has its entry: where no row tells it later, that counts.
- **as many there:** `people_in_view` in the question's picture against the world's own, any it said in the second before the question.
No words are read or printed, and no model is asked. What it can't see: whether the eyes were right."""
import argparse, collections, json, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
KINDS = ("arrived", "left", "face_came", "face_gone", "known")
AGO = re.compile(r"^  - (\d+) (s|min|h) ago[:,] (\w+)(?: \(([^)]*)\))?")
SIZE = {"s": 1, "min": 60, "h": 3600}


def text_of(message):
    content = message.get("content")
    return content if isinstance(content, str) else "\n".join(p.get("text") or "" for p in content or [])


def questions(rows, steps):
    """[(scene us, people in view, [(kind, face, earliest us, latest us)], {faces in view for 0 s})]; of two asked with no step between them the later one alone, as the first came to nothing."""
    out = []
    for r in rows:
        said = r.get("body", r).get("messages") or []
        text = text_of(said[-1]) if said else ""
        if not text.startswith("A new moment") or r.get("scene_us") is None:
            continue
        at, news, under = r["scene_us"], [], False
        for line in text.split("\n"):
            if not line.startswith("  "):
                under = line.startswith("Events since the last moment")
            elif under and (m := AGO.match(line)) and m[3] in KINDS:
                size = SIZE[m[2]] * 1_000_000
                news.append((m[3], m[4], at - (int(m[1]) + 1) * size - 600_000, at - int(m[1]) * size + 600_000))
        view = re.search(r'"people_in_view":(\d+)', text)
        if out and not any(out[-1][0] <= s <= at for s in steps):
            out.pop()
        out.append((at, int(view[1]) if view else None, news, set(re.findall(r"(?m)^In view \((\w+)\):.* for 0 s\.", text))))
    return out


def judge(events, worlds, asked):
    """events [(us, kind, face)], worlds [(us, people in view, entries)], asked as `questions` gives them -> (lines, wrong)"""
    lines, wrong, numbers = [], [], {}
    for _, _, entries in worlds:
        for e in entries:
            if e["kind"] in KINDS:
                numbers.setdefault((e["kind"], e.get("ref"), e["at_us"]), set()).add(e["n"])
    told, in_view = collections.Counter(), set()
    for at, _, news, just_there in asked:
        free = list(range(len(events)))
        for kind, face, early, late in news:
            fits = [i for i in free if events[i][1] == kind and (not face or events[i][2] == face) and early <= events[i][0] <= late]
            if fits:
                best = min(fits, key=lambda i: told[i])
                free.remove(best)
                told[best] += 1
            else:
                wrong.append(f"a thought is told {kind} {face or ''}, and the world never said it")
        for i in free:
            if events[i][1] == "face_came" and events[i][2] in just_there and at < events[i][0] <= at + 1_000_000:
                in_view.add(i)
    for i in in_view:
        told[i] = told[i] or 1
    first = events[0][0] if events else 0
    for i, (at, kind, face) in enumerate(events):
        has, name = len(numbers.get((kind, face, at), ())), f"{kind} {face or ''}".strip()
        lines.append(f"{(at - first) / 1e6:7.1f} s  {name:20} in the world {has}, told as new {told[i]}")
        if has != 1:
            wrong.append(f"{name} at {(at - first) / 1e6:.1f} s stands in the world {has} times")
        if told[i] != 1:
            wrong.append(f"{name} at {(at - first) / 1e6:.1f} s told as new {told[i]} times")
    for at, view, *_ in asked:
        near = {n for us, n, _ in worlds if at - 1_000_000 <= us <= at + 50_000}
        if near and view is not None and view not in near:
            wrong.append(f"a thought at {(at - first) / 1e6:.1f} s is told {view} in view, the world had {sorted(near)}")
    return lines, wrong


def against(before, now):
    """What differs by name or by more than a second: [(us from the first, kind, face)] twice"""
    names = lambda one: [(k, f) for _, k, f in one]
    if names(before) != names(now):
        gone, new = collections.Counter(names(before)) - collections.Counter(names(now)), collections.Counter(names(now)) - collections.Counter(names(before))
        return [f"no longer there: {k} {f or ''}" for k, f in gone.elements()] + [f"not there before: {k} {f or ''}" for k, f in new.elements()] or ["the same ones in another order"]
    return [f"{k} {f or ''} {(b - a) / 1e6:+.1f} s" for (a, k, f), (b, _, _) in zip(before, now) if abs(b - a) > 1_000_000]


def parts(check, messages, rows):
    """What `judge` holds against each other, out of a play's messages and what its thinking was asked"""
    events = [(m.payload["at_us"], m.payload["kind"], m.payload.get("ref")) for m in check.on(messages, "world/events") if m.payload.get("kind") in KINDS]
    worlds = [(m.at_us, m.payload.get("people_in_view"), (m.payload.get("happened") or {}).get("entries") or []) for m in check.on(messages, "world/state")]
    return events, worlds, questions(rows, [m.at_us for m in check.steps(messages)])


def test():
    s = 1_000_000
    events = [(10 * s, "arrived", None), (10 * s, "face_came", "a"), (100 * s, "left", None)]
    entry = lambda n, i: {"n": n, "kind": events[i][1], "ref": events[i][2], "at_us": events[i][0]}
    worlds = [(10 * s, 1, [entry(1, 0), entry(2, 1)]), (100 * s, 0, [entry(1, 0), entry(2, 1), entry(3, 2)])]
    say = lambda at, view, *news: {"scene_us": at * s, "body": {"messages": [{"content": f'A new moment (change).\nThe picture: {{"people_in_view":{view}}}\nEvents since the last moment:\n' + "".join(f"  - {n}\n" for n in news)}]}}
    good = [say(10, 1, "0 s ago: arrived", "0 s ago: face_came (a)"), say(101, 0, "1 s ago: left")]
    run = lambda rows, steps=(12, 103), e=events, w=worlds: judge(e, w, questions(rows, [x * s for x in steps]))[1]
    assert run(good) == [], run(good)
    assert any("told as new 0" in x for x in run(good[:1]))
    assert any("told as new 2" in x for x in run(good + [say(104, 0, "4 s ago: left")]))
    assert run([good[0], say(10, 1, "0 s ago: arrived", "0 s ago: face_came (a)"), good[1]]) == [], "asked again before its step"
    assert any("never said it" in x for x in run(good + [say(150, 0, "0 s ago: arrived")]))
    assert any("in view" in x for x in run([say(10, 2, "0 s ago: arrived", "0 s ago: face_came (a)"), good[1]]))
    assert any("in the world 2" in x for x in run(good, w=worlds + [(101 * s, 0, [entry(9, 0)])]))
    joins = events + [(50 * s, "face_came", "b")]
    seen = {"scene_us": 49_500_000, "body": {"messages": [{"content": 'A new moment (clock).\nThe picture: {"people_in_view":1}\nIn view (b): somebody; who it is isn\'t known just now, for 0 s.\n'}]}}
    has = [(50 * s, 1, [entry(1, 0), entry(2, 1), {"n": 5, "kind": "face_came", "ref": "b", "at_us": 50 * s}])] + worlds
    assert run([good[0], seen, good[1]], (12, 51, 103), joins, has) == [], run([good[0], seen, good[1]], (12, 51, 103), joins, has)
    assert any("face_came b" in x for x in run(good, e=joins, w=has))
    later = say(101, 0, "1 s ago: left", "51 s ago: face_came (b)")
    assert run([good[0], seen, later], (12, 51, 103), joins, has) == [], "in view as they came, and once as news"
    assert any("told as new 2" in x for x in run([good[0], seen, later, say(104, 0, "54 s ago: face_came (b)")], (12, 51, 103, 105), joins, has))
    assert any("in the world 0" in x for x in run(good, w=worlds[:1]))
    assert against(events, events) == [] and against(events, events[:2]) == ["no longer there: left "]
    assert against(events, events[:2] + [(103 * s, "left", None)]) == ["left  +3.0 s"]
    print("test ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("folders", nargs="*"), ap.add_argument("--out"), ap.add_argument("--before"), ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    import check
    if not a.folders:
        sys.exit("no folder: NOT COUNTED")
    kept, before, red = [], json.load(open(a.before)) if a.before else [], 0
    for n, folder in enumerate(a.folders):
        messages = check.read(os.path.join(folder, "rec.jsonl"))
        messages = messages[0] if isinstance(messages, tuple) else messages
        rows = [json.loads(line) for line in open(os.path.join(folder, "brain", "thought.asked.jsonl"), encoding="utf-8")]
        events, worlds, asked = parts(check, messages, rows)
        if not events or not asked:
            print(f"play {n + 1}: {len(events)} comings and goings, {len(asked)} thoughts: NOT COUNTED")
            red += 1
            continue
        lines, wrong = judge(events, worlds, asked)
        kept.append([(at - events[0][0], kind, face) for at, kind, face in events])
        if before:
            wrong += [f"against before: {x}" for x in against([tuple(x) for x in before[min(n, len(before) - 1)]], kept[-1])]
        print(f"play {n + 1}: {len(events)} comings and goings, {len(asked)} thoughts, {len(wrong)} wrong", *lines, *(f"  WRONG {x}" for x in wrong), sep="\n")
        red += bool(wrong)
    if a.out:
        json.dump(kept, open(a.out, "w"))
    sys.exit(bool(red))


if __name__ == "__main__":
    main()
