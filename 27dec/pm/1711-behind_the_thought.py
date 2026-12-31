#!/usr/bin/env python3
"""behind_the_thought.py RECORD --day 2026-12-30 --from 08:00 --to 20:00 [--check] [--part 1/4] | --sum PRINT PRINT PRINT PRINT | --test
Does a skill question name the same skills when it goes on from the newest full thought instead of being a text of its own? (r632, 8250682606; the messages by Quiet 2's skills_behind.py, 1d4f0ac08d; the moments and the call by Builder 2b's
what_never_changes_first.py, 8c2e1f27bc.) Ways: `today` word for word as asked · `again` the very same once more, for the question's own noise · `behind` that thought's words whole, then what has come since, then today's list and "Now:" ·
`behind, no thinking` the same without thinking aloud first. Moments: at most four of each skill the lamp had picked, four times each way; 48 others, once each way, asked in turns. Prints numbers and names of skills, no words of anybody.

**Bars, set on 31 December, 17:15, before any call, for `behind` (and told for `behind, no thinking`):**
1. no sure moment is lost: a moment that `today` and `again` name in at least 6 of their 8 is named by it in at least 2 of 4;
2. it names the lamp's own pick no less often than the lower of `today` and `again`, less three calls;
3. among the 48 others it names a skill at most twice oftener than the higher of the two.
A part that ended early, or fewer than three sure moments: NO VERDICT on that row."""
import sys, os, json, collections, datetime, pathlib, time, warnings
warnings.simplefilter("ignore")
E1, E2 = os.environ.get("TREES", "").split(":") if os.environ.get("TREES") else ("ev/8c2e1f27bc/os/tools/brain-counts", "ev/1d4f0ac08d/os/tools/brain-counts")
sys.path[:0] = [E1 + "/with-me", E2 + "/qwen", E2 + "/with-me"]
import what_never_changes_first as w  # noqa: E402
import a_shorter_skill_question as shorter  # noqa: E402
WAYS = (("today", "low"), ("again", "low"), ("behind", "low"), ("behind, no thinking", "none"))


def moments(folder, since, until):
    """Read once, then kept beside this script for the four parts (people's words: this Mac alone, its owner alone)."""
    keep = pathlib.Path(__file__).with_name(f"moments-{since}-{until}.json")
    if keep.exists(): return json.loads(keep.read_text())
    import skills_behind as sb
    found = [f for f in shorter.moments(folder, since, until)[0] if w.job(f["parts"])]
    by = {q["at"]: m for q, m in sb.skill_questions(folder) if since <= q["at"] < until}
    out = [{k: (sorted(v) if isinstance(v, (set, frozenset)) else v) for k, v in f.items() if k in ("at", "messages", "pick", "offered")} | {"behind": by.get(f["at"])} for f in found]
    keep.write_text(json.dumps([out, len(by)])); keep.chmod(0o600)
    return out, len(by)


def chosen(found, most=4):
    with_ = [f for f in found if f["behind"]]
    picks = w.few([f for f in with_ if f["pick"]], most)
    return with_, picks, shorter.spread([f for f in with_ if not f["pick"]], 48)


def run(picks, others, part):
    jobs = w.share_of(picks, others, part)
    jobs = [jobs[n] for s in range(7) for n in range(s, len(jobs), 7)]
    H, S, failed = collections.Counter(), collections.Counter(), 0
    print(f"part {part[0]} of {part[1]}: {len(jobs) * len(WAYS)} calls", flush=True)
    for at, (n, one) in enumerate(jobs):
        for turn in range(len(WAYS)):
            way, effort = WAYS[(turn + at) % len(WAYS)]
            try:
                text, _, _, took = shorter.call(one["behind"] if way.startswith("behind") else one["messages"], effort)
            except w.FAILS as why:
                failed += 1; print("call failed:", type(why).__name__, flush=True)
                if failed > 12: return S, H, False
                time.sleep(5); continue
            name = shorter.named(text, one["offered"]); S[way, "calls"] += 1; S[way, "ms"] += int(took * 1000)
            if one["pick"]: S[way, "at a pick"] += 1; S[way, "hit"] += name == one["pick"]; S[way, "another"] += bool(name) and name != one["pick"]; H[way, one["pick"], n] += name == one["pick"]
            else: S[way, "others"] += 1; S[way, "named"] += bool(name)
    return S, H, True


def verdict(S, H, whole):
    ways = [x for x, _ in WAYS]; share = lambda x, a, b: S[x, a] / max(1, S[x, b])
    print("\n| way | seconds, each | the lamp's own pick named | another skill there | a skill among the others |\n|---|---:|---:|---:|---:|")
    for x in ways: print(f"| `{x}` | {S[x, 'ms'] / 1000 / max(1, S[x, 'calls']):.1f} | {S[x, 'hit']} of {S[x, 'at a pick']} | {S[x, 'another']} | {S[x, 'named']} of {S[x, 'others']} |")
    M = sorted({(s, n) for _, s, n in H}); print("\n| the lamp's pick, moment by moment | " + " | ".join(ways) + " |\n|---|" + "---:|" * len(ways))
    for s, n in M: print(f"| {s} | " + " | ".join(str(H[x, s, n]) for x in ways) + " |")
    sure = [m for m in M if H[("today",) + m] + H[("again",) + m] >= 6]; print(f"\nsure moments, 6 of 8 and more: {len(sure)}")
    for x in ways[2:]:
        lost = [m for m in sure if H[(x,) + m] < 2]; low = min(share("today", "hit", "at a pick"), share("again", "hit", "at a pick")) * S[x, "at a pick"]; high = max(share("today", "named", "others"), share("again", "named", "others")) * S[x, "others"]
        a = "NO VERDICT" if len(sure) < 3 or not whole else "HELD" if not lost else "MISSED"
        b = "NO VERDICT" if not whole else "HELD" if S[x, "hit"] >= low - 3 else "MISSED"; c = "NO VERDICT" if not whole else "HELD" if S[x, "named"] <= high + 2 else "MISSED"
        print(f"- `{x}`: no sure moment lost **{a}** ({len(lost)} of {len(sure)}) · the pick no less often **{b}** ({S[x, 'hit']}, at least {low - 3:.0f}) · not oftener among the others **{c}** ({S[x, 'named']}, at most {high + 2:.0f})")
    return sure


def test():
    S, H = collections.Counter(), collections.Counter()
    for x, _ in WAYS:
        for n in range(3): H[x, "sip", n] += 4 if x != "behind, no thinking" else 0; S[x, "at a pick"] += 4; S[x, "hit"] += H[x, "sip", n]; S[x, "calls"] += 4
        S[x, "others"] += 48
    import io, contextlib
    b = io.StringIO()
    with contextlib.redirect_stdout(b): verdict(S, H, True)
    t = b.getvalue(); assert "`behind`: no sure moment lost **HELD**" in t and "`behind, no thinking`: no sure moment lost **MISSED** (3 of 3)" in t, t
    print("test: green")


def main():
    a = sys.argv[1:]
    if a[:1] == ["--test"]: return test()
    if a[:1] == ["--sum"]:
        S, H, done = collections.Counter(), collections.Counter(), []
        for p in a[1:]:
            line = [l for l in open(p, encoding="utf-8", errors="replace") if l.startswith("PART ")]
            if not line: done.append(False); continue
            d = json.loads(line[-1][5:]); done.append(d["done"]); S.update({tuple(k): v for k, v in d["S"]}); H.update({tuple(k): v for k, v in d["H"]})
        print("parts:", len(done), "whole:", sum(done)); return verdict(S, H, all(done) and len(done) == 4)
    get = lambda n: a[a.index(n) + 1]
    day = get("--day"); T = lambda h: int(time.mktime(time.strptime(f"{day} {h}", "%Y-%m-%d %H:%M")) * 1000)
    found, strange = moments(a[0], T(get("--from")), T(get("--to"))); with_, picks, others = chosen(found)
    size = lambda m: sum(len(x["content"]) for x in m); mid = lambda v: sorted(v)[len(v) // 2] if v else 0
    print(f"{len(found)} answered skill questions of {strange}; {len(with_)} of them behind a thought not older than two minutes; picks {sum(bool(f['pick']) for f in with_)}, taken {len(picks)}: " + ", ".join(f"{k} {v}" for k, v in collections.Counter(f["pick"] for f in picks).most_common()) + f"; others {len(others)}")
    print(f"letters each, the middle: today {mid([size(f['messages']) for f in picks + others])}, behind {mid([size(f['behind']) for f in picks + others])}")
    if "--check" in a: return
    k, n = map(int, get("--part").split("/")); S, H, whole = run(picks, others, (k, n))
    print("PART " + json.dumps({"done": whole, "S": [[list(x), v] for x, v in S.items()], "H": [[list(x), v] for x, v in H.items()]}))


if __name__ == "__main__": main()
