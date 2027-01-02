#!/usr/bin/env python3
"""The exam once more, with the time read out of the question first. A test alone: nothing of it is in the lamp's memory.

    URL=... KEY=... [MODEL=...] python3 -B at_that_time.py times FOUND EVENTS TIMES   # one short call a question, four at a time
    python3 -B at_that_time.py lay FOUND TIMES EVENTS OUT [--proofs PROOFS]           # asks nobody; then: answer.py OUT FOLDER
    python3 -B at_that_time.py --test

FOUND is `sit.py`'s `found.jsonl`, EVENTS what it was fed with. TIMES gets a line for each question: {"id", "from", "until"}, "YYYY-MM-DD HH:MM" or null where it names no time.
OUT is FOUND with one thing more, in front of what the words had found: all that was said to the lamp in that stretch, with its answers, **and all that it wrote down then**. Every
event was kept (sit.py counts it), so what stands in EVENTS is what the memory has. Past `MOST` letters those go first that share words with the question, each with its neighbours.
PROOFS, a line {"id", "rows": [...]} for each question, the log's ids of its proof: then it says for how many one of them was there before, and is there now.
Prints numbers alone; people's words stay in these files, on the machine this runs on, but for the model asked."""
import bisect
import collections
import concurrent.futures
import datetime
import json
import os
import pathlib
import re
import sys
import tempfile

import answer

MOST = 32 * 1024  # as the talk takes from one look back (`RECALL_BYTES`)
AS = "%Y-%m-%d %H:%M"
ASKS = """Somebody asks a small lamp on a desk about something that has been. Which stretch of time do they ask about? It lies between when its memory begins and now, and both are told \
to you, with the date of each day in between.
Answer with one line of JSON and nothing else: {"from": "YYYY-MM-DD HH:MM", "until": "YYYY-MM-DD HH:MM"}, or {"from": null, "until": null} if the question names no day, no hour and no part of a day.
People name an hour only roughly, so make the stretch wide enough on both sides. A day alone is that whole day. An hour that could be morning or evening and isn't said: take the one that fits what they ask; if both fit, the stretch of both. \
A part of a day without a day is today's, if it has been by now."""


def rows_of(path):
    return [json.loads(line) for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.strip()]


def write(path, rows):
    os.umask(0o077)
    pathlib.Path(path).write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows), encoding="utf-8")


def stretch(text):
    """What it answered, as two times; none where it named none, or what can't be one."""
    try:
        said = json.loads(re.search(r"\{.*\}", text, re.S)[0])
        begins, ends = (datetime.datetime.strptime(said[name], AS) for name in ("from", "until"))
        return (begins, ends) if begins <= ends else None
    except (TypeError, ValueError, KeyError):
        return None


def facts(begins, now):
    """When the memory begins, which days have been since, and what the time is: whoever reads "on Saturday" else takes the one a week ago (7 of 13 wrong times, print 4780)."""
    days = [begins.date() + datetime.timedelta(at) for at in range((now.date() - begins.date()).days + 1)]
    named = [f"{day:%A} is {day:%Y-%m-%d}" for day in days]
    return f"The lamp's memory begins on {begins:%A, %Y-%m-%d, at %H:%M}. The days since then: {', '.join(named)}, which is today. Now it is {now:%A, %Y-%m-%d, %H:%M}: what is later than that hasn't been yet."


def times(found, events, out, ask=answer.call):
    rows = [row for row in rows_of(found) if "failed" not in row]
    begins = datetime.datetime.fromtimestamp(min(event["at"] for event in rows_of(events)) / 1000, answer.ZONE)

    def one(row):
        now = datetime.datetime.fromtimestamp(row["now_ms"] / 1000, answer.ZONE)
        try:
            said = stretch(ask([{"role": "system", "content": ASKS}, {"role": "user", "content": f"{facts(begins, now)}\n\nThe question: {row['q']}"}]))
        except RuntimeError:
            return {"id": row["id"], "failed": True}
        return {"id": row["id"], "from": said and said[0].strftime(AS), "until": said and said[1].strftime(AS)}
    with concurrent.futures.ThreadPoolExecutor(answer.AT_ONCE) as pool:
        said = list(pool.map(one, rows))
    write(out, said)
    outside = sum(bool(row.get("from")) and not (row["until"] >= begins.strftime(AS) and row["from"] <= datetime.datetime.fromtimestamp(rows[0]["now_ms"] / 1000, answer.ZONE).strftime(AS)) for row in said)
    hours = sorted((stretch(json.dumps(row))[1] - stretch(json.dumps(row))[0]).total_seconds() / 3600 for row in said if row.get("from"))
    print("questions", len(said), "| name a time", len(hours), "| name none", sum(row.get("from", 1) is None for row in said), "| failed", sum("failed" in row for row in said), "| wholly before it begins or after now", outside,
          "| the stretch in hours, middle", round(hours[len(hours) // 2], 1) if hours else "-", "most", round(hours[-1], 1) if hours else "-")


def words(text):
    return {word[:5] for word in re.findall(r"[^\W\d_]{3,}", text.lower())}


def told(events):
    """What was said and written down, in order: (when in ms, as the model is told it, the log's ids, its bare words)."""
    out, line_at = [], {}
    for event in events:
        when = datetime.datetime.fromtimestamp(event["at"] / 1000, answer.ZONE)
        if event["op"] == "append":
            line_at[event["line"]] = len(out)
            text = f"{when:%H:%M} somebody said{answer.MARKS.get(event.get('whose'), '')}: {event['heard']}" + (f" (you answered then: {event['said']})" if event["said"] else "")
            out.append([event["at"], text, list(event["rows"]), event["heard"] + " " + event["said"]])
        elif event["op"] == "found" and event["line"] in line_at:
            its = out[line_at[event["line"]]]
            its[1] += f" (you looked it up then and told them: {event['text']})"
            its[2] += event["rows"]
            its[3] += " " + event["text"]
        elif event["op"] in ("note", "remember"):
            how = "you wrote down" if event["op"] == "note" else "you were asked to keep"
            out.append([event["at"], f"{when:%H:%M} {how}: {event['text']}", list(event["rows"]), event["text"]])
    return sorted(out, key=lambda its: its[0])


def fits(question, its):
    """The places of `its` that go in: all, or as many as fit, those first that share the rarest words with the question."""
    size = [len(one[1]) + 5 for one in its]
    if sum(size) <= MOST:
        return list(range(len(its)))
    have, asked = [words(one[3]) for one in its], words(question)
    many = collections.Counter(word for one in have for word in one & asked)
    worth = [sum(1 / many[word] for word in one & asked) for one in have]
    got, room = set(), MOST
    for at in sorted(range(len(its)), key=lambda at: (-worth[at], at)):
        for near in (at, at - 1, at + 1) if worth[at] else (at,):
            if 0 <= near < len(its) and near not in got and size[near] <= room:
                got.add(near)
                room -= size[near]
    return sorted(got)


def laid(row, time, its, at):
    if not time or not time.get("from"):
        return {**row, "laid": None}
    begins, ends = (datetime.datetime.strptime(time[name], AS).replace(tzinfo=answer.ZONE) for name in ("from", "until"))
    first, last = bisect.bisect_left(at, begins.timestamp() * 1000), bisect.bisect_left(at, (ends.timestamp() + 60) * 1000)
    within = its[first:last]
    places = fits(row["q"], within)
    lines, day = [], None
    for one in (within[place] for place in places):
        its_day = f"{datetime.datetime.fromtimestamp(one[0] / 1000, answer.ZONE):%A, %-d %B}"
        lines.append(("" if its_day == day else f"\n  on {its_day}:") + f"\n  - {one[1]}")
        day = its_day
    whole = "all" if len(places) == len(within) else f"{len(places)} of the {len(within)} things"
    head = f"from {begins:%A, %-d %B, %H:%M} to {ends:%A, %-d %B, %H:%M}, the time they ask about, {whole} that was said to you or that you wrote down:"
    block = head + ("".join(lines) or "\n  nothing")
    return {**row, "thinking_back": [block, *row["thinking_back"]], "rows": [*(name for place in places for name in within[place][2]), *row["rows"]],
            "laid": {"things": len(within), "told": len(places), "letters": len(block), "left": [name for at, one in enumerate(within) if at not in set(places) for name in one[2]]}}


def lay(found, times_of, events, out, proofs=None):
    rows, when, its = rows_of(found), {row["id"]: row for row in rows_of(times_of)}, told(rows_of(events))
    at = [one[0] for one in its]
    after = [row if "failed" in row else laid(row, when.get(row["id"]), its, at) for row in rows]
    write(out, after)
    some = [row["laid"] for row in after if row.get("laid")]
    middle = lambda name: sorted(one[name] for one in some)[len(some) // 2] if some else "-"  # noqa: E731
    print("questions", len(after), "| with a time", len(some), "| nothing in it", sum(not one["things"] for one in some), "| not all fits", sum(one["told"] < one["things"] for one in some),
          "| things in the stretch, middle", middle("things"), "| letters laid, middle", middle("letters"))
    if proofs:
        proof = {row["id"]: set(row["rows"]) for row in rows_of(proofs) if row["rows"]}
        has = lambda given: {row["id"] for row in given if "failed" not in row and proof.get(row["id"], set()) & {*row["rows"], *row["standing_rows"]}}  # noqa: E731
        before, now = has(rows), has(after)
        print("a proof lies before the model: before", len(before), "now", len(now), "of", len(proof), "| new", len(now - before),
              "| in the stretch and didn't fit", sum(row["id"] not in now and bool(proof.get(row["id"], set()) & set((row.get("laid") or {}).get("left", []))) for row in after))


def test():
    def event(at, op, **more):
        return {"at": int(datetime.datetime.strptime(at, AS).replace(tzinfo=answer.ZONE).timestamp() * 1000), "op": op, **more}
    events = [event("2026-12-30 15:50", "append", heard="Is the blue cup clean?", said="It is.", rows=["h1", "a1"], line="h1", whose="typed"),
              event("2026-12-30 15:51", "found", line="h1", text="Cups are washed at six.", rows=["f1"]),
              event("2026-12-30 15:58", "note", text="a parcel came", rows=["n1"], id="x", cause="y"),
              event("2026-12-30 16:01", "append", heard="Good night.", said="", rows=["h2"], line="h2", whose=None),
              event("2026-12-31 09:00", "append", heard="Morning.", said="Hi.", rows=["h3"], line="h3", whose="played")]
    now = event("2027-01-02 09:54", "x")["at"]
    row = {"now_ms": now, "standing": "Your notes:", "standing_rows": ["s1"], "thinking_back": ["on Monday:\n  - 10:00 somebody said (number 3): old"], "rows": ["o1"], "whose": {"3": "played"}, "ms": 5}
    rows = [{"id": 1, "q": "What came just before four on Wednesday?", **row}, {"id": 2, "q": "Do I like tea?", **row}, {"id": 3, "q": "x", "failed": "late", "ms": 1}]
    with tempfile.TemporaryDirectory() as folder:
        place = lambda name: str(pathlib.Path(folder) / name)  # noqa: E731
        write(place("found"), rows)
        write(place("events"), events)
        write(place("proofs"), [{"id": 1, "rows": ["n1"]}, {"id": 2, "rows": ["h3"]}])
        says = lambda asked: 'So: {"from": "2026-12-30 15:30", "until": "2026-12-30 16:00"}' if "four" in asked[1]["content"] else '{"from": null, "until": null}'  # noqa: E731
        times(place("found"), place("events"), place("times"), says)
        lay(place("found"), place("times"), place("events"), place("out"), place("proofs"))
        one, two, three = rows_of(place("out"))
        text = answer.messages(one)[1]["content"]
        for wanted in ("15:50 somebody said [typed]: Is the blue cup clean? (you answered then: It is.) (you looked it up then and told them: Cups are washed at six.)", "15:58 you wrote down: a parcel came",
                       "from Wednesday, 30 December, 15:30 to Wednesday, 30 December, 16:00", "said (number 3) [played]: old"):
            assert wanted in text, wanted
        assert "Good night" not in text and "Morning" not in text and text.index("parcel") < text.index("(number 3)")
        assert one["rows"] == ["h1", "a1", "f1", "n1", "o1"] and one["laid"] == {"things": 2, "told": 2, "letters": len(one["thinking_back"][0]), "left": []}
        assert two["thinking_back"] == row["thinking_back"] and two["laid"] is None and three == rows[2]
    first, last = (datetime.datetime.strptime(at, AS) for at in ("2026-12-28 08:24", "2027-01-02 09:54"))
    for wanted in ("begins on Monday, 2026-12-28, at 08:24", "Wednesday is 2026-12-30", "Saturday is 2027-01-02, which is today", "Now it is Saturday, 2027-01-02, 09:54"):
        assert wanted in facts(first, last), wanted
    assert facts(first, last).count(" is 202") == 6
    for wrong in ("no idea", '{"from": "2026-12-31 10:00", "until": "2026-12-30 10:00"}', '{"from": "ten", "until": "eleven"}', '{"from": null, "until": null}', "[]"):
        assert stretch(wrong) is None, wrong
    # Too much for one look back: what shares a rare word with the question is there with its neighbours, and never more than fits.
    many = [[at, f"{at} " + "x" * 400, [str(at)], "the parcel" if at == 300 else "tea"] for at in range(500)]
    got = fits("When did the parcel come?", many)
    assert {299, 300, 301} <= set(got) and sum(len(many[at][1]) + 5 for at in got) <= MOST and len(got) > 60 and got == sorted(got)
    print("test ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    proofs = given[given.index("--proofs") + 1] if "--proofs" in given else None
    given = given[:given.index("--proofs")] if proofs else given
    if given == ["--test"]:
        test()
    elif given[:1] == ["times"] and len(given) == 4:
        times(*given[1:])
    elif given[:1] == ["lay"] and len(given) == 5:
        lay(*given[1:], proofs)
    else:
        sys.exit(__doc__)
