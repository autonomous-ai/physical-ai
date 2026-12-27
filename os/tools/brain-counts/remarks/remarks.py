"""What the thinking wishes to say by itself in a list, in what moment, and what became of it: to be read, one line each.

    python3 remarks.py CASES.json …        a list's cases ({"id", "events": [[s, topic, body]]}); it prints the lamp's own words, so run it where they may lie

For each wish: how long ago somebody's line was read, whether the lamp's voice sounded, whether a story, timer or answer was its voice's to tell just
then, what it wished, its thought, and whether it was said. Below: how many wishes stand for how many different ones (the same once more, in any
words with most of the same nouns, counts to the first), and what became of all."""
import collections, json, re, sys

SMALL = set("a about again ask at for from in is it its me my of on or that the them then they to up was what when with you your".split())
nouns = lambda text: {word for word in re.findall(r"\w+", text.lower()) if word not in SMALL}


def main(paths):
    if not paths:
        sys.exit(__doc__)
    ends, groups, steps = collections.Counter(), [], 0
    for path in paths:
        for case in json.load(open(path, encoding="utf-8")):
            heard = answer = None
            events = case["events"]
            decided = {b.get("cause_id"): b for _, t, b in events if t == "mind/decision" and b.get("cause") == "moment"}
            stopped = {b.get("id"): b.get("why") for _, t, b in events if t == "act/progress" and b.get("status") == "stopped"}
            for at, topic, body in events:
                if topic == "hearing/line" and body.get("final") and body.get("words"):
                    heard = at
                elif topic == "act/progress" and body.get("kind") == "speech" and str(body.get("id", "")).startswith("d-"):
                    answer = body["id"] if body.get("status") == "started" else None if answer == body["id"] else answer
                elif topic == "thought/step":
                    steps += 1
                    for n, act in enumerate(body.get("actions") or []):
                        if act.get("kind") != "talk":
                            continue
                        what, ask = act.get("what") or "", f"{body['id']}-{n}"
                        decision = decided.get(ask) or {}
                        end = "said" if decision.get("said") else decision.get("quiet") or stopped.get(ask) or "no end"
                        ends[end] += 1
                        same = next((g for g in groups if len(nouns(what) & g[0]) >= 0.5 * max(1, min(len(nouns(what)), len(g[0])))), None)
                        if same:
                            same[1] += 1
                        else:
                            groups.append([nouns(what), 1, what])
                        since = "nobody yet" if heard is None else f"{at - heard:.0f} s after a line"
                        thought = ((body.get("answers") or {}).get("thought") or "")[:120]
                        print(f"{case['id']} {at:.0f} s | {since} | {'its voice speaks' if answer else 'silent'} | {end} | {what} | {thought}")
    print(f"\n{sum(ends.values())} wishes in {steps} steps, {len(groups)} different ones · " + " · ".join(f"{end} {n}" for end, n in ends.most_common()))
    for _, n, what in sorted(groups, key=lambda g: -g[1]):
        print(f"  {n:3}  {what}")


if __name__ == "__main__":
    main(sys.argv[1:])
