#!/usr/bin/env python3
"""A skill it had picked was held as others were talking, and picked anew 19 times in an hour (print 1103-t-one-remark, 8243789051 on #13331). `pai-thought` means to keep such a one for a gap (`skill_for_room`). Was it never kept, or kept and let go, and why?
From the lamp's own words about its own acts; no model is asked, nothing is written. **It prints the names of skills and, of what stands behind them, only sentences of our own program that stand in `ENDS`; anything else is counted as "other words".**

    python3 -B what_became_of_a_pick.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM [--bus BUS...]        RECORD: the folder with `day.*.jsonl`; BUS: act/progress
    python3 -B what_became_of_a_pick.py --test

Each entry about a skill that any question of that time was told ("Just now", `why_a_skill_again.read`), once, by its skill, its words and its time. With `--bus`: how each run ended there and whether it had *begun*: one that had begun something isn't kept
(`outcome_told`: somebody has noticed it).

**What decides, set on 31 December, before any run:** more than half of those held stand as begun: it's never kept, and the cause is in `pai-skills`' word for it. More than half "let go": the cause is the reason named most often."""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "restless"))
import real_talk  # noqa: E402
import why_a_skill_again as again  # noqa: E402
from with_me import ZONE, of, rows, told  # noqa: E402

real_talk.WANTED = ("act/progress",)
ENDS = ("let go, they went before there was room for it", "let go, it is no longer so", "let go, somebody else is there", "let go, you have spoken since", "let go, they muted you", "let go, they stopped you", "let go", "not said: they are talking with each other", "not said: they are on the phone",
        "not done: somebody else was with them", "others_are_talking", "their_turn", "nobody_it_is_for", "already_said", "superseded", "picked by you", "under way", "busy", "stopped", "failed", "dropped", "cut", "did")


def entries(folder, since, until):
    """{(skill, which of `ENDS`, second)} of what the questions and thoughts of that time were told of its skills."""
    parts, names, out = {}, set(), set()
    texts = []
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and since <= row["at_ms"] < until:
            each = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            if None not in each and each:
                names |= set(re.findall(r"^- ([a-z0-9-]+): ", each[0], re.M)) if (row.get("facts") or {}).get("cause") == "skills" else set()
                texts.append((row["at_ms"], each[-1]))
    for at, text in texts:
        for second, near, what in again.read(text, at)[0]:
            # A line somebody said stands in quotes; it's none of these, whatever it names.
            if near > 3 or '"' in what:
                continue
            name = next((name for name in names if re.search(rf"(?<![\w-]){re.escape(name)}(?![\w-])", what)), None)
            if name:
                end = next((end for end in ENDS if end in what), "other words")
                if not any((name, end, round(second) + off) in out for off in (-2, -1, 0, 1, 2)):
                    out.add((name, end, round(second)))
    return out


def runs(files, since, until):
    """{(skill, status, why, whether it had begun): how many} of the ends of its own skill runs."""
    seen, out = set(), collections.Counter()
    for name in files:
        for at, _, body in real_talk.rows(name):
            if since <= at < until and body.get("kind") == "skill" and body.get("status") in ("done", "stopped", "failed") and "-fits-" in str(body.get("id")) and body["id"] not in seen:
                seen.add(body["id"])
                out[body.get("what"), body["status"], body.get("why"), bool(body.get("began"))] += 1
    return out


def show(found, ended=None):
    by = collections.Counter((name, end) for name, end, _ in found)
    print("| the skill | what the thinking was told of it | times |\n|---|---|---:|")
    for (name, end), n in sorted(by.items(), key=lambda one: (one[0][0], -one[1])):
        print(f"| {name} | {end} | {n} |")
    if ended is None:
        return None
    print("\n| a run it had picked | ended | why | it had begun | times |\n|---|---|---|---|---:|")
    for (name, status, why, began), n in ended.most_common():
        print(f"| {name} | {status} | {why or '-'} | {'yes' if began else 'no'} | {n} |")
    held = [(began, n) for (_, _, why, began), n in ended.items() if why in ("others_are_talking", "on_a_call")]
    whole, begun = sum(n for _, n in held), sum(n for began, n in held if began)
    gone = collections.Counter({end: n for end in ENDS if (n := sum(count for (_, one), count in by.items() if one == end)) and end.startswith("let go")})
    if not whole:
        said = "none was held"
    elif 2 * begun > whole:
        said = "NEVER KEPT: it had begun"
    elif 2 * sum(gone.values()) > whole:
        said = f"KEPT AND LET GO: {gone.most_common(1)[0][0]}"
    else:
        said = "NEITHER explains it"
    print(f"\nheld as others were talking or on the phone: {whole}, of these begun {begun}, let go afterwards {sum(gone.values())}. {said}")
    return said


def test():
    import json, tempfile  # noqa: E401
    system = "- stuffy-air: a hint\n- sip-of-water: a hint"
    moment = lambda *lines: "Now:\nJust now, oldest first:\n" + "".join(f"  - {line}\n" for line in lines)
    talk = 'said to somebody else: "stuffy-air is let go, it is no longer so"'
    asks = [(100_000, moment("5 s ago, skill stuffy-air: not said: they are talking with each other", f"4 s ago, {talk}")),
            (103_000, moment("8 s ago, skill stuffy-air: not said: they are talking with each other", "1 s ago, stuffy-air: let go, it is no longer so, by some secret name"))]
    day = [{"by": "stream", "id": f"r-{n}-fits", "what": "asked", "at_ms": at, "facts": {"cause": "skills"}, "words": {"messages": [{"content": system}, {"content": text}]}} for n, (at, text) in enumerate(asks)]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = entries(folder, 0, 200_000)
        end = lambda n, began, **more: {"t": "act/progress", "at": 1_000 + n, "b": {"id": f"r-{n}-fits-0", "kind": "skill", "what": "stuffy-air", "status": "stopped", "why": "others_are_talking", "began": began, **more}}
        bus = pathlib.Path(folder, "bus.jsonl")
        bus.write_text("\n".join(map(json.dumps, [end(1, False), end(1, False), end(2, False), end(3, True, status="started")])))
        ended = runs([str(bus)], 0, 200_000)
    # Told twice, it's one; what somebody said is none.
    assert sorted((name, end) for name, end, _ in found) == [("stuffy-air", "let go, it is no longer so"), ("stuffy-air", "not said: they are talking with each other")], found
    assert ended == {("stuffy-air", "stopped", "others_are_talking", False): 2}, ended
    held = lambda no, yes: collections.Counter({("a", "stopped", "others_are_talking", False): no, ("a", "stopped", "others_are_talking", True): yes})
    gone = lambda n: {("a", "let go, it is no longer so", at * 10) for at in range(n)}
    assert show(gone(6), held(10, 0)) == "KEPT AND LET GO: let go, it is no longer so"
    assert show(gone(1), held(4, 6)) == "NEVER KEPT: it had begun" and show(gone(1), held(10, 0)) == "NEITHER explains it"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--bus", nargs="*")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    since, until = ms(given.begin), ms(given.to)
    show(entries(given.record, since, until), runs(given.bus, since, until) if given.bus else None)


if __name__ == "__main__":
    main()
