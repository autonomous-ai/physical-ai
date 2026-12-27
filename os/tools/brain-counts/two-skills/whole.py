"""Each skill the lamp started by itself in a list: what of it was made, by the parts' own word. No word that anybody said is printed.

    python3 whole.py CASES.json …        lists as {"id", "events": [[s, topic, body]]}

One line for each start: its words, its look, its gesture and its light, each with how it ended (`act/progress`), and for a light the colours the ring
drew meanwhile (`light/drawn`). Whole is: every step of the skill's own file done, once."""
import collections, json, pathlib, sys, tomllib

SKILLS = pathlib.Path(__file__).resolve().parents[4] / "skills"


def steps(skill, kind=None):
    page = SKILLS / skill / "skill.toml"
    if not page.is_file():
        return None
    does = tomllib.loads(page.read_text(encoding="utf-8")).get("do", [])
    first = next((step.get("on") for step in does if "say" in step), None)
    names = collections.Counter()
    for step in (step for step in does if step.get("on") == (kind or first)):
        body = step.get("body") or {}
        names["move.look_at_face"] += body.get("look_at") == "face"
        names[f"act.{body.get('gesture')}"] += "gesture" in body
        names[f"light.{(step.get('light') or {}).get('colour')}"] += "colour" in (step.get("light") or {})
        names["talk"] += "say" in step
    return +names


def main(paths):
    if not paths:
        sys.exit(__doc__)
    whole = collections.defaultdict(collections.Counter)
    for path in paths:
        for case in json.load(open(path, encoding="utf-8")):
            runs, of = {}, {}
            for at, topic, b in case["events"]:
                act = b.get("action") or {}
                if topic == "act/request" and b.get("from") == "thought" and act.get("kind") == "skill":
                    runs.setdefault(b["id"], [at, act.get("what"), {}, set()])
                    # Its steps name the ask itself, or what that was asked for.
                    of |= {b["id"]: b["id"], b.get("cause"): b["id"]}
                elif topic == "act/progress" and b.get("cause") in of and b.get("status") in ("done", "stopped", "failed"):
                    if b.get("kind") != "skill" and b["id"] not in runs:
                        runs[of[b["cause"]]][2][b["id"]] = (b.get("what"), b["status"], b.get("why"))
                elif topic == "light/drawn" and runs:
                    newest = runs[list(runs)[-1]]
                    colour = b.get("colour") or (b.get("light") or {}).get("colour")
                    if colour and at - newest[0] < 30:
                        newest[3].add(colour)
            for at, skill, ends, drawn in runs.values():
                needs = steps(skill)
                if needs is None:
                    continue
                done = collections.Counter(what for what, status, _ in ends.values() if status == "done")
                good = all(done[what] == n for what, n in needs.items())
                whole[skill][good] += 1
                told = " · ".join(f"{what} {status}{f' ({why})' if why else ''}" for what, status, why in ends.values()) or "nothing"
                print(f"{'whole' if good else 'NOT  '} {case['id']} {at:.0f} s · {skill} · {told} · drawn: {', '.join(sorted(drawn)) or 'nothing'}")
    for skill, found in sorted(whole.items()):
        print(f"{skill}: {found[True]} of {sum(found.values())}")


if __name__ == "__main__":
    main(sys.argv[1:])
