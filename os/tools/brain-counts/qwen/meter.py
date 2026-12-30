#!/usr/bin/env python3
"""How much goes to our Qwen in an hour, today's build beside the new one? Asks, tokens read, tokens written and pictures, by question. "Nothing changed, nothing sent" (the product owner, 30 Dec).

    meter.py --old SHA 2026-12-30T18:00 2026-12-30T19:00 RECORD JOURNAL... --new SHA 2026-12-30T19:20 2026-12-30T20:20 RECORD JOURNAL...
    meter.py --old SHA FROM TO RECORD JOURNAL...        one build alone
    meter.py --test

RECORD: the folder of the thinking's day.*.jsonl of that build's memory. JOURNAL: `journalctl -o short-unix` of pai-thought and of pai-mind, also .gz. No model, no network, no word printed.
- *begun*: by the record, which has a step, a skill's question and "is it so" as they are asked, also those let go and a second asking (dev.sh's `picture_meter.py`). The other questions are in the journal alone, as they end or are given up: such a row has a *. A build from before `fourth/pictures-weighed` is silent of some that are given up
- *tokens read*: the service's own count for each answered one; one that was let go is reckoned as the mean of the answered ones of its question. An upper bound. One that is only given up on the new build is reckoned with today's mean
- *of them anew*: with a picture all of it (Cloud, 8170617501 on #12192). Without one, a question in the record is held against the one of its kind asked before it within five minutes, and what it begins like that one with is taken as known: if the server still has it. The others, all of it: they are short
- *no new thought step in N of M minutes*: only a thought is meant. A look or a search may have been asked in such a minute (dev.sh)
- "–" is not known, and a sum with something unknown in it has a ≥; no saving is said of either
- *pictures*: as they were sent. By the record for the steps; for the others by the journal's own number where the build writes it, else "–"
- which questions go to our Qwen: all of pai-thought's by their names, and of pai-mind's those whose answer doesn't tell how much was known from before: the talk's service always tells it. The table names them all, so a wrong one can be seen
- *in good time*: a thought that fails is followed by a wait, and nothing sent in it is no saving (Reviewer 1, 8217051637: 19.8 of 59.7 minutes). So the last table leaves out all the time from a failed thought's start to the next one's start, with what was sent in it, on both sides alike. **This is the one to go by**
**No verdict in it.** It says "not whole" where a journal or a record doesn't cover the window, or all journals together have a hole of over two minutes, and then no saving is said."""
import argparse, collections, gzip, hashlib, pathlib, re, sys, tempfile  # noqa: E401

import picture_meter
import where_it_changes as changes
import the_way_or_the_service as way

THOUGHTS = ("a step", "whether a skill fits", "where a thing is", "what it sees", "the day so far", "a moment kept", "whether what they wait for is so")
SENT = re.compile(r", pictures (\d+) bytes\s*$")
GIVEN_UP = re.compile(r"an ask was given up(?: at (?P<ms>\d+) ms)?(?:, without a word yet|, and its answer didn't end)?: (?:(?P<what>.+?), )?told \d+ bytes")
# A question with no name, "do they count on the answer?", has 3 s on our Qwen and then goes to the talk's service (Builder 4, 8211778642).
NAMELESS_MS = 2_900
QUIET, MINUTE = "new in the last minute: nothing", "new in the last minute: "
WITH_PICTURES = ("where a thing is", "what it sees", "a moment kept")
RECORDED = tuple(picture_meter.QUESTIONS.values())
HOLE = 120_000
KEYS = ("begun", "answered", "read", "anew", "wrote", "pictures")


def journal(names, since, until):
    """[(what, tokens read or None, written or None, bytes of pictures or None, on our Qwen)], and what is wrong with the journals"""
    out, given_up, wrong, seen = [], [], [], []
    previous = collections.Counter()
    for name in names:
        times, copies = [], collections.Counter()
        with (gzip.open(name, "rt", errors="replace") if str(name).endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                try:
                    at = float(text.split(" ", 1)[0]) * 1000
                except ValueError:
                    continue
                times.append(at)
                if not since <= at < until:
                    continue
                if "an ask" not in text:
                    continue
                # Keep identical lines within an export, but not copies in overlapping exports.
                fingerprint = hashlib.sha256(text.encode()).digest()
                copies[fingerprint] += 1
                if copies[fingerprint] <= previous[fingerprint]:
                    continue
                found, sent = way.ASK.search(text), SENT.search(text)
                if not found:
                    gone = GIVEN_UP.search(text)
                    if gone:
                        given_up.append((gone["what"] or "no name", int(sent[1]) if sent else None, gone["what"] is None and int(gone["ms"] or 0) >= NAMELESS_MS, at))
                    continue
                one = found.groupdict()
                what = one["what"] or "no name"
                ours = what in THOUGHTS or one["read"] is not None and one["known"] is None
                out.append((what, one["read"] and int(one["read"]), one["wrote"] and int(one["wrote"]), int(sent[1]) if sent else None, ours, at))
        previous |= copies
        seen.append([at for at in times if since <= at < until])
    # They are fetched together, so what is missing is missing in all of them. One alone may be still for long: that is what a lamp that asks less does.
    inside = [since] + sorted(at for times in seen for at in times) + [until]
    hole, after = max((b - a, a) for a, b in zip(inside, inside[1:]))
    if hole > HOLE:
        wrong.append(f"the journals: {hole / 1000:.0f} s without a line in any, from {picture_meter.show_time(int(after))[11:19]}")
    wrong += [f"{pathlib.Path(name).name}: not a line in the window" for name, times in zip(names, seen) if not times]
    return out, given_up, wrong


def anew(record, since, until):
    """{question: the share of its letters that the ask of its kind before it, within five minutes, didn't begin with}, for the record's questions; one with a picture is read whole."""
    parts, last, shares = {}, {}, collections.defaultdict(list)

    def text(content):
        if isinstance(content, dict):
            return parts[content["part"]] if "part" in content else content.get("text") or ""
        return content or "" if isinstance(content, str) or not content else "\n".join(map(text, content))
    asked, ids = [], set()
    for row in changes.with_me.rows(record):
        facts = row.get("facts") or {}
        if row.get("what") == "part":
            parts[row["is"]] = row.get("text") or ""
        elif row.get("by") == "stream" and row.get("what") == "asked" and facts.get("round", 1) == 1 and facts.get("cause") in picture_meter.QUESTIONS and since - changes.LATELY <= row["at_ms"] < until:
            # Use the same first-round Qwen requests as picture_meter.read_record.
            key = row.get("id")
            if not key or key in ids or "qwen" not in str(facts.get("model") or "").lower():
                continue
            ids.add(key)
            asked.append((row["at_ms"], picture_meter.QUESTIONS[facts["cause"]], bool(facts.get("pictures_kb") or facts.get("pictures")), changes.with_me.of(row, "words", "messages") or []))
    for at, what, seen, messages in sorted(asked, key=lambda one: one[0]):
        if seen:
            if at >= since:
                shares[what].append(1.0)
            continue
        try:
            page = [text(one.get("content")) for one in messages]
        except KeyError:
            continue
        before, size = last.get(what), sum(map(len, page))
        if at >= since and size:
            known = changes.same([*page, ""], before[1])[0] if before and at - before[0] <= changes.LATELY else 0
            shares[what].append(1 - known / size)
        last[what] = (at, page)
    return {what: sum(its) / len(its) for what, its in shares.items()}


def news(record, since, until):
    """What was new as each step began, by the record's own word for it. A build that still thinks by the clock has none: "clock" stands on the new one too, and means nothing there (dev.sh, 8211723455)."""
    seen, out = set(), collections.Counter()
    for row in changes.with_me.rows(record):
        facts = row.get("facts") or {}
        if row.get("by") == "stream" and row.get("what") == "asked" and facts.get("round", 1) == 1 and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until and row.get("id") not in seen:
            seen.add(row.get("id"))
            out[facts.get("new")] += 1
    return out


def minutes(names, since, until):
    """(minutes in which no thought was begun; another question may have been, of how many that the journal tells of)"""
    told = {}
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if str(name).endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if MINUTE in text:
                    try:
                        at = float(text.split(" ", 1)[0]) * 1000
                    except ValueError:
                        continue
                    if since <= at < until:
                        told[at] = QUIET in text
    return sum(told.values()), len(told)


def behind_failed(record, since, until):
    """([(from, to)] of the time behind a thought that failed, till the next one began; {question of the record: [when it was asked]}; how many thoughts failed, of how many)"""
    steps, failed, asked, ids = {}, set(), collections.defaultdict(list), set()
    for row in changes.with_me.rows(record):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("by") != "stream" or not name:
            continue
        if row.get("what") == "answered" and facts.get("ended") == "failed" and facts.get("round", 1) == 1:
            failed.add(name)
        elif row.get("what") == "asked" and (name, facts.get("round", 1)) not in ids:
            ids.add((name, facts.get("round", 1)))
            if facts.get("cause") in ("clock", "change") and facts.get("round", 1) == 1:
                steps[name] = row["at_ms"]
            what = picture_meter.QUESTIONS.get(facts.get("cause")) or (picture_meter.QUESTIONS["skills"] if facts.get("round") == 2 else None)
            if what and "qwen" in str(facts.get("model") or "qwen").lower() and since <= row["at_ms"] < until:
                asked[what].append(row["at_ms"])
    order = sorted((at, name) for name, at in steps.items())
    spans = [(max(at, since), min(after, until)) for (at, name), (after, _) in zip(order, [*order[1:], (until, None)]) if name in failed and at < until and after > since]
    return spans, asked, sum(name in failed and since <= at < until for at, name in order), sum(since <= at < until for at, _ in order)


def side(sha, since, until, record, names, other=None):
    begun = picture_meter.read_record(record, since, until)
    asks, given_up, wrong = journal(names, since, until)
    if not begun.usable():
        wrong.append("the record: " + (", ".join(f"{name} {n}" for name, n in begun.audit.items() if name not in ("duplicates", "other rounds")) or "it doesn't reach over the window"))
    if not asks:
        wrong.append("the journals have not one ask")
    exact = any(one[3] is not None for one in asks) or any(one[1] is not None for one in given_up)
    shares, rows, elsewhere = anew(record, since, until), {}, collections.Counter()
    kinds, gone, when = collections.defaultdict(list), collections.defaultdict(list), collections.defaultdict(list)
    for one in asks:
        if one[4]:
            kinds[one[0]].append(one)
            when[one[0]].append(one[5])
        else:
            elsewhere[one[0]] += 1
    for what, sent, waited, at in given_up:
        if waited if what == "no name" else what in THOUGHTS or what in kinds:
            gone[what].append(sent)
            when[what].append(at)
        else:
            elsewhere[what] += 1
    for what in set(kinds) | set(gone) | set(begun.asks) | set(begun.retries):
        its = kinds.get(what, [])
        told = [one[1] for one in its if one[1] is not None]
        many = begun.asks[what] + begun.retries[what] if what in RECORDED else len(its) + len(gone[what])

        # Journal answers can come from before the window. Never add them to starts.
        # Only given up here, and answered on the other build: that one's mean. Answered without its tokens told stays not known.
        mean = sum(told) / len(told) if told else None if its or not other else (other["rows"].get(what) or {}).get("mean")
        wrote = None if its and any(one[2] is None for one in its) else sum(one[2] for one in its)
        if what in RECORDED:
            pictures = None if begun.missing[what] else begun.sizes[what]
        elif what in WITH_PICTURES:
            pictures = sum(one[3] or 0 for one in its) / 1024 + sum(sent or 0 for sent in gone[what]) / 1024 if exact else None
        else:
            pictures = 0
        read = None if mean is None else begun.rate(mean * many)
        rows[what] = {"mean": mean, "begun": begun.rate(many), "answered": begun.rate(len(its)), "read": read, "anew": None if read is None else read * shares.get(what, 1.0), "wrote": None if wrote is None else begun.rate(wrote), "pictures": None if pictures is None else begun.rate(pictures)}
    spans, asked, failed, steps = behind_failed(record, since, until)
    good = (until - since - sum(b - a for a, b in spans)) / 3_600_000
    outside = {what: sum(not any(a <= at < b for a, b in spans) for at in (asked.get(what, []) if what in RECORDED else when[what])) for what in rows}
    fair = {"hours": good, "failed": failed, "steps": steps, "begun": {what: n / good if good else 0 for what, n in outside.items()}}
    every = {key: sum(row[key] or 0 for row in rows.values()) for key in KEYS}
    unknown = {key for key in KEYS if any(row[key] is None for row in rows.values())}
    return {"sha": sha, "rows": rows, "all": every, "unknown": unknown, "wrong": wrong, "fair": fair, "elsewhere": elsewhere, "news": news(record, since, until), "minutes": minutes(names, since, until), "clock": begun.causes["clock"], "change": begun.causes["change"], "hours": (until - since) / 3_600_000, "record": begun}


def tell(sides):
    for one in sides:
        steps, told = one["clock"] + one["change"], {what: n for what, n in one["news"].items() if what}
        if told:
            begun = f"; of {steps} steps, what was new: " + ", ".join(f"{what} {n}" for what, n in sorted(told.items(), key=lambda of: -of[1])) + (f", not said {one['news'][None]}" if one["news"][None] else "")
        else:
            begun = f"; of {steps} steps {one['clock']} labelled clock and {one['change']} change" if steps else ""
        print(f"- `{one['sha']}`, {one['hours']:.2f} h: " + ("whole" if not one["wrong"] else "**NOT WHOLE**: " + "; ".join(one["wrong"])) + begun + (f"; no new thought step in {one['minutes'][0]} of {one['minutes'][1]} minutes" if one["minutes"][1] else ""))
    print("Recorded starts and journal answers use their own times. An answer can cross the boundary.")
    whole = not any(one["wrong"] for one in sides)
    show = lambda value: "–" if value is None else f"{value:,.0f}"  # noqa: E731
    print("\n| our Qwen, an hour | build | begun | answered | tokens read | of them anew | written | pictures, KiB | tokens read, less by | anew, less by |\n|---|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    first = sides[0]
    order = sorted({what for one in sides for what in one["rows"]}, key=lambda what: -max((one["rows"].get(what) or {}).get("read") or 0 for one in sides))
    said = {}

    def less(was, row, key, unknown):
        return None if not whole or unknown or not was or not was[key] or row[key] is None else 1 - row[key] / was[key]
    for what in [*order, None]:
        for n, one in enumerate(sides):
            row = one["all"] if what is None else one["rows"].get(what) or dict.fromkeys(KEYS, 0)
            was = first["all"] if what is None else first["rows"].get(what)
            cells = [("≥ " if what is None and key in one["unknown"] else "") + show(row[key]) for key in KEYS]
            saved = {key: less(was, row, key, what is None and key in first["unknown"] | one["unknown"]) for key in ("read", "anew")}
            name = "**all**" if what is None else what + ("" if what in RECORDED else " *")
            print(f"| {name} | {one['sha'][:10]} | " + " | ".join(cells) + " | " + " | ".join("" if not n else "–" if saved[key] is None else f"{100 * saved[key]:.0f} of 100" for key in saved) + " |")
            if n:
                said[what] = saved["read"]
    print("\n**In good time, without what lies behind a failed thought:** " + " · ".join(f"{one['sha'][:10]} {60 * one['fair']['hours']:.1f} of {60 * one['hours']:.1f} min, {one['fair']['failed']} of {one['fair']['steps']} thoughts failed" for one in sides))
    print("\n| our Qwen, a good hour | build | begun | less by | tokens read | less by |\n|---|---|---:|---:|---:|---:|")
    for what in [*order, None]:
        was = None
        for one in sides:
            of = [what] if what is not None else [name for name in one["rows"]]
            sent = sum(one["fair"]["begun"].get(name, 0) for name in of)
            read = None if any(one["fair"]["begun"].get(name) and one["rows"][name]["mean"] is None for name in of) else sum(one["fair"]["begun"][name] * one["rows"][name]["mean"] for name in of if one["fair"]["begun"].get(name))
            saved = lambda now, then: "" if was is None else "–" if not whole or now is None or not then else f"{100 * (1 - now / then):.0f} of 100"  # noqa: B023,E731
            if what is None or max(side["fair"]["begun"].get(what, 0) for side in sides) >= 100:
                print(f"| {'**all**' if what is None else what} | {one['sha'][:10]} | {show(sent)} | {saved(sent, was and was[0])} | {show(read)} | {saved(read, was and was[1])} |")
            was = was or (sent, read)
            one["fair"].setdefault("all", {})[what] = (sent, read)
    print("\nOn the talk's service, not counted: " + " · ".join(f"{one['sha'][:10]} {sum(one['elsewhere'].values()) / one['hours']:.0f} an hour" for one in sides))
    print("\n## What became of those in the record (dev.sh)\n")
    picture_meter.compare([(one["sha"], one["record"]) for one in sides])
    return said


def test():
    import json, os  # noqa: E401
    base = 1_798_000_200_000 // 3_600_000 * 3_600_000

    def play(folder, every, dropped=0, weigh=False, hole=False, told=True):
        """An hour: a step each `every` s, `dropped` in ten of a skill's questions let go, and a look; the talk's beside it."""
        rows, lines, k = [], [], 0
        for s in range(0, 3_600, 5):
            at = base + s * 1000
            if s % every == 0:
                rows.append({"by": "stream", "what": "asked", "id": f"s{s}", "at_ms": at, "facts": {"round": 1, "cause": "clock", "model": "qwen", "pictures_kb": 100}})
                lines.append((at + 3_000, "a step, told 1 bytes, functions 0, lines 1; 10000 tokens, 0 known from before, 100 in the answer; headers at 1900 ms, begun at 1900 ms" + (", pictures 102400 bytes" if weigh else "")))
                k += 1
                page = [{"role": "system", "content": "a" * 900}, {"role": "user", "content": "b" * 50 + f"{s:050d}"}]
                rows.append({"by": "stream", "what": "asked", "id": f"f{s}", "at_ms": at + 1, "facts": {"round": 1, "cause": "skills", "model": "qwen", "pictures_kb": 0}, "words": {"messages": page}})
                if k % 10 >= dropped:
                    lines.append((at + 2_000, "whether a skill fits, told 1 bytes, functions 0, lines 1; " + ("4000 tokens, 200 in the answer" if told else "tokens not told") + "; headers at 900 ms, begun at 2000 ms"))
            if s % 60 == 0:
                lines.append((at + 100, "what it sees, told 1 bytes, functions 0, lines 1; 500 tokens, 0 known from before, 50 in the answer; headers at 900 ms, begun at 900 ms" + (", pictures 51200 bytes" if weigh else "")))
                lines.append((at + 200, "who a line is for, told 1 bytes, functions 0, lines 1; 600 tokens, 256 known from before, 1 in the answer; headers at 300 ms, begun at 300 ms"))
                lines.append((at + 300, "whose words they are, told 1 bytes, functions 0, lines 1; 260 tokens, 15 in the answer; headers at 900 ms, begun at 900 ms"))
        rows += [{"by": "world", "at_ms": base - 1}, {"by": "world", "at_ms": base + 3_600_000}]
        folder = pathlib.Path(folder)
        folder.mkdir()
        (folder / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        lines = [one for one in sorted(lines) if not (hole and 600_000 < one[0] - base < 1_200_000)]
        gone = f"{base / 1000 + 9:.6f} lamp x[1]: pai-mind: an ask was given up at 410 ms: what it sees, told 1 bytes, functions 0, lines 1" + (", pictures 1024 bytes" if weigh else "") + "\n"
        gone += f"{base / 1000 + 9:.6f} lamp x[1]: pai-mind: an ask was given up at 41 ms, without a word yet: who a line is for, told 1 bytes, functions 0, lines 1\n"
        (folder / "j.txt").write_text(gone + "".join(f"{at / 1000:.6f} lamp x[1]: pai-mind: an ask: {text}\n" for at, text in lines))
        return folder, folder / "j.txt"

    def measured(sha, folder, name):
        return side(sha, base, base + 3_600_000, folder, [name])
    with tempfile.TemporaryDirectory() as top:
        old = measured("old", *play(os.path.join(top, "a"), 5, dropped=6))
        new = measured("new", *play(os.path.join(top, "b"), 20, dropped=0, weigh=True))
        # A second export of the same requests must change neither starts nor usage.
        b = pathlib.Path(top) / "b"
        repeated = side("repeat", base, base + 3_600_000, b, [b / "j.txt", b / "j.txt"])
        assert repeated["rows"] == new["rows"] and repeated["elsewhere"] == new["elsewhere"]
        overlap = pathlib.Path(top) / "overlap"
        overlap.mkdir()
        one = {"by": "stream", "what": "asked", "id": "x", "at_ms": base,
               "facts": {"round": 1, "model": "qwen", "cause": "skills"},
               "words": {"messages": [{"content": "same page"}]}}
        for n in (1, 2):
            (overlap / f"day.{n}.jsonl").write_text(json.dumps(one))
            assert anew(overlap, base, base + 5000) == {"whether a skill fits": 1.0}
        said = tell([old, new])
        assert (round(old["rows"]["a step"]["begun"]), round(old["rows"]["a step"]["read"]), round(old["rows"]["a step"]["pictures"])) == (720, 7_200_000, 72_000), old["rows"]["a step"]
        fits = old["rows"]["whether a skill fits"]
        assert (round(fits["begun"]), round(fits["answered"]), round(fits["read"])) == (720, 288, 2_880_000), fits
        assert round(said["a step"], 2) == 0.75 and round(said["whether a skill fits"], 2) == 0.75 and said["what it sees"] == 0 and round(old["rows"]["what it sees"]["begun"]) == 61 and 0.7 < said[None] < 0.76
        assert old["rows"]["what it sees"]["pictures"] is None and round(new["rows"]["what it sees"]["pictures"]) == 3_001 and "pictures" in old["unknown"] and not new["unknown"]
        # 950 letters and the digits' first ones are as in the ask before; a step has a picture, so all of it is read.
        assert 0.0 < fits["anew"] / fits["read"] < 0.06 and old["rows"]["a step"]["anew"] == old["rows"]["a step"]["read"]
        dumb = measured("dumb", *play(os.path.join(top, "d"), 20, told=False))
        said = tell([old, dumb])
        assert said["whether a skill fits"] is None and said[None] is None and dumb["rows"]["whether a skill fits"]["read"] is None, "tokens not told are not tokens saved (dev.sh)"
        assert "whose words they are" in old["rows"] and old["elsewhere"] == {"who a line is for": 61}
        folder, name = play(os.path.join(top, "e"), 20)
        with open(name) as file:
            lines = [line for line in file if ": what it sees, " not in line or "given up" in line]
        with open(name, "w") as file:
            file.writelines(lines)
        only = side("only", base, base + 3_600_000, folder, [name], old)
        assert only["rows"]["what it sees"]["read"] == 500 and "read" not in only["unknown"], only["rows"]["what it sees"]
        assert "read" in side("only", base, base + 3_600_000, folder, [name])["unknown"]
        # The new build's own words, and a question with no name that waited its 3 s.
        folder, name = play(os.path.join(top, "f"), 20)
        kept = [json.loads(line) for line in (folder / "day.1.jsonl").read_text().splitlines()]
        for n, row in enumerate(row for row in kept if (row.get("facts") or {}).get("cause") == "clock"):
            row["facts"]["new"] = "picture" if n % 3 else "line"
        (folder / "day.1.jsonl").write_text("\n".join(map(json.dumps, kept)))
        with open(name, "a") as file:
            for ms in (3_001, 200):
                file.write(f"{base / 1000 + 20 + ms / 1e6:.6f} lamp x[1]: pai-mind: an ask was given up at {ms} ms, without a word yet: told 1 bytes, functions 0, lines 1\n")
            for n in range(4):
                file.write(f"{base / 1000 + 60 * n + 1:.6f} lamp y[1]: pai-thought: new in the last minute: {'nothing, so nothing was asked' if n else 'picture 3'}\n")
        said = measured("words", folder, name)
        assert said["news"] == {"picture": 120, "line": 60} and said["minutes"] == (3, 4) and round(said["rows"]["no name"]["begun"]) == 1 and said["elsewhere"]["no name"] == 1, (said["news"], said["minutes"], said["elsewhere"])
        tell([old, said])
        # Every fourth thought fails, and nothing at all is sent till the next: in good time as many as before.
        folder, name = play(os.path.join(top, "g"), 20)
        kept = [json.loads(line) for line in (folder / "day.1.jsonl").read_text().splitlines()]
        lost = {f"s{s}" for s in range(0, 3_600, 80)}
        gone = [(base + s * 1000 + 20_000, base + s * 1000 + 40_000) for s in range(0, 3_600, 80)]
        kept = [row for row in kept if not any(a <= row["at_ms"] < b for a, b in gone)]
        kept += [{"by": "stream", "what": "answered", "id": row["id"], "at_ms": row["at_ms"] + 10_000, "facts": {"round": 1, "ended": "failed" if row["id"] in lost else "whole"}} for row in kept if (row.get("facts") or {}).get("cause") == "clock"]
        (folder / "day.1.jsonl").write_text("\n".join(map(json.dumps, kept)))
        failing = measured("failing", folder, name)
        assert failing["fair"]["failed"] == 45 and failing["fair"]["steps"] == 135 and round(60 * failing["fair"]["hours"]) == 30, failing["fair"]
        whole = measured("whole", *play(os.path.join(top, "h"), 20))
        tell([whole, failing])
        assert round(whole["fair"]["begun"]["a step"]) == round(failing["fair"]["begun"]["a step"]) == 180 and round(failing["rows"]["a step"]["begun"]) == 135
        assert whole["fair"]["hours"] == 1 and round(whole["fair"]["all"]["a step"][1]) == round(whole["rows"]["a step"]["read"])
        broken = measured("hole", *play(os.path.join(top, "c"), 20, hole=True))
        assert broken["wrong"] and tell([old, broken])[None] is None
        still = os.path.join(top, "still.txt")
        with open(still, "w") as file:
            file.write(f"{base / 1000 + 5:.6f} lamp y[1]: pai-mind: up\n")
        assert not side("two", base, base + 3_600_000, os.path.join(top, "b"), [os.path.join(top, "b", "j.txt"), still])["wrong"], "one journal is still, the other isn't"
        assert side("late", base - 3_600_000, base + 3_600_000, os.path.join(top, "a"), [os.path.join(top, "a", "j.txt")])["wrong"]
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("old", "new"):
        parser.add_argument("--" + name, nargs="+", required=name == "old", metavar="SHA FROM TO RECORD JOURNAL...")
    args = parser.parse_args()
    sides = []
    for given in filter(None, (args.old, args.new)):
        if len(given) < 5:
            parser.error("each side is SHA FROM TO RECORD JOURNAL...")
        sha, since, until, record, *names = given
        sides.append(side(sha, picture_meter.time_ms(since), picture_meter.time_ms(until), record, names, sides[0] if sides else None))
    tell(sides)


if __name__ == "__main__":
    main()
