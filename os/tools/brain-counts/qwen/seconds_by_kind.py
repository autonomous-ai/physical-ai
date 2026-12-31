#!/usr/bin/env python3
"""How long do a lamp's questions keep our Qwen busy, by kind? (The PM, 8253712481 on #13331, 31 December.) From the thinking's and the talk's own `day.*.jsonl`; no model, no word printed.

    python3 -B -I seconds_by_kind.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM

**Seconds:** `took_ms` of the answer, from the asking to the last letter. *With it the way there and any wait at the server: where others ask as well it's longer, and that's no more work for the server.* So two hours are only as alike as what else the servers had to do.
**Never ended:** an answer that says by itself that it didn't end whole. Its seconds count: the server worked for it. A question with no answer in the record is counted apart, with no seconds.
**A second question** has the first one's id and names no model: it goes to the same. One answer stands for both, with the time from the first asking: so the second is counted as asked, and its seconds are in the first one's.
**At once:** in how much of the time at least one was being answered; less than the sum, where two run side by side."""
import argparse, collections, datetime, json, pathlib, sys  # noqa: E401
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import same_facts as same  # noqa: E402


def test():
    import contextlib, io, tempfile  # noqa: E401
    ask = lambda i, s, rnd=1, **f: {"what": "asked", "by": "stream", "id": i, "at_ms": 1798698600000 + s * 1000, "facts": {"round": rnd, **f}, "words": {"messages": [{"content": "x"}]}}  # noqa: E731
    end = lambda i, took, how="whole": {"what": "answered", "by": "stream", "id": i, "at_ms": 0, "facts": {"round": 1, "took_ms": took, "ended": how}}  # noqa: E731
    q = {"model": "qwen/x"}
    rows = [ask("a-fits", 0, cause="skills", **q), ask("a-fits", 3, 2), end("a-fits", 5000), ask("b-fits", 4, cause="skills", **q), end("b-fits", 2000, "failed"), ask("c", 100, cause="clock", **q), end("c", 1000), ask("d", 4000, cause="clock", **q)]
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
        pathlib.Path(folder, "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows))
        sys.argv = ["", folder, "--day", "2026-12-31", "--from", "13:30", "--to", "14:30"]
        main()
    said = out.getvalue()
    assert "| 3 | 1 | 1 | 5.0, 5.0 | **7** |" in said and "| **our Qwen, all** | 4 | 1 | 1 | | **8** |" in said, said
    print("test: green")


def main():
    a = argparse.ArgumentParser(); a.add_argument("record"); a.add_argument("--day"); a.add_argument("--from", dest="since"); a.add_argument("--to")  # noqa: E702
    a = a.parse_args()
    ms = lambda c: datetime.datetime.fromisoformat(f"{a.day}T{c}").replace(tzinfo=same.lost.ZONE).timestamp() * 1000  # noqa: E731
    since, to, asked, answered = ms(a.since), ms(a.to), {}, {}
    for path in sorted(pathlib.Path(a.record).rglob("day.*.jsonl*")):
        for one in same.lost.rows(str(path)):
            if not isinstance(one, dict):
                continue
            if one.get("what") == "asked" and since <= one["at_ms"] < to:
                asked[one["id"], (one.get("facts") or {}).get("round") or 1] = one
            elif one.get("what") == "answered":
                answered[one["id"], (one.get("facts") or {}).get("round") or 1] = one
    kinds, spans, models = collections.defaultdict(lambda: [0, [], 0, 0]), [], collections.Counter()
    for id_, one in asked.items():
        model = (one.get("facts") or {}).get("model") or ((asked.get((id_[0], 1)) or {}).get("facts") or {}).get("model") or "not said"
        models[model] += 1
        it = kinds[same.kind_of(one) + ("" if "qwen" in model.lower() else " (another model)")]
        it[0] += 1
        facts = (answered.get(id_) or {}).get("facts") or {}
        if facts.get("took_ms") is None:
            it[3] += 1
            continue
        it[1].append(facts["took_ms"] / 1000)
        it[2] += facts.get("ended") not in ("whole", "stop", None, True)
        spans.append((one["at_ms"], one["at_ms"] + facts["took_ms"]) if "qwen" in model.lower() else (0, 0))
    print("| the question | asked | didn't end whole | second ones, or no answer | s: the middle, nine in ten | **s in all** |\n|---|---:|---:|---:|---|---:|")
    for kind, (n, took, broken, none) in sorted(kinds.items(), key=lambda x: -sum(x[1][1])):
        took.sort()
        print(f"| {kind} | {n} | {broken} | {none} | " + (f"{took[len(took) // 2]:.1f}, {took[int(len(took) * .9)]:.1f}" if took else "") + f" | **{sum(took):.0f}** |")
    ours = [x for k, x in kinds.items() if "another model" not in k]
    print(f"| **our Qwen, all** | {sum(x[0] for x in ours)} | {sum(x[2] for x in ours)} | {sum(x[3] for x in ours)} | | **{sum(sum(x[1]) for x in ours):.0f}** |")
    busy = end = 0
    for one, two in sorted(spans):
        busy += max(0, two - max(one, end)); end = max(end, two)  # noqa: E702
    print(f"\nat least one under way: {busy / 60000:.0f} of {(to - since) / 60000:.0f} min · models: " + ", ".join(f"{m} {n}" for m, n in models.most_common()))


test() if sys.argv[1:] == ["--test"] else main()
