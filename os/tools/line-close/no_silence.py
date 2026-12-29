#!/usr/bin/env python3
"""no_silence.py RUN... : "nobody has said a word for 36 seconds". In how many of such silences did somebody speak whom no reader could read?

RUN: as unread.py takes it, with `hearing/turn` beside `hearing/line`. For the lamp the time since somebody last spoke goes by lines *with* words alone (Reviewer 5 on #13122, 29 Dec).
A silence here: from the end of one such line to the beginning of the next. In it, by the lines without a word that began there, the first that holds:
  a person     the ears were surer of a person than not (`person_sure`), and no reader had a word
  not read     speech to text failed (`words_unknown`), or nobody said how sure they were
  a noise      only lines the ears had for a noise
  nothing      no line at all
The lamp's own voice sounds like a person to the ears, and it is asked about too. So a line without a word in which the lamp was speaking (`voice/state`) by itself says nothing of a person:
  the lamp     it spoke in that line, by a tenth of it or more
Counts and times, no word that was said. Bar of Reviewer 5: 1 in 3 and more, and the time is mended; fewer than 1 in 10, and it's out."""
import base64, collections, json, os, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from closing import opened
from unread import files_of

SPANS = ((10, 30), (30, 60), (60, 300))
KINDS = ("a person", "the lamp", "not read", "a noise", "nothing")


def spoke_in(spells, began, over):
    """The share of that time in which the lamp spoke."""
    return sum(max(0, min(over, end) - max(began, start)) for start, end in spells) / max(1, over - began)


def lines_of(runs):
    """Every line that was over: (when it began, when it ended, whether it has words, what it was else), in s of the wall clock."""
    lines, states = {}, []
    for path in (path for run in runs for path in files_of(run)):
        with opened(path) as rows:
            for text in rows:
                if not any(topic in text for topic in ("hearing/line", "hearing/turn", "voice/state")):
                    continue
                row = json.loads(text)
                head = row.get("header") or {}
                topic, at = head.get("topic", row.get("t")), head.get("at_unix_ms", row.get("at", row.get("at_unix_ms")))
                body = row.get("b", row.get("payload"))
                if body is None and row.get("payload_b64"):
                    body = json.loads(base64.b64decode(row["payload_b64"]))
                if topic == "voice/state" and at is not None and isinstance(body, dict):
                    states.append((at, body.get("state") == "speaking"))
                if topic not in ("hearing/line", "hearing/turn") or at is None or not isinstance(body, dict) or not body.get("line") or body.get("opened") == "typed":
                    continue
                one = lines.setdefault(body["line"], {"began": at, "over": None, "last": None})
                one["began"] = min(one["began"], at)
                if topic == "hearing/turn" and body.get("state") == "ended" or topic == "hearing/line" and body.get("final"):
                    one["over"] = one["over"] or at
                if topic == "hearing/line" and body.get("final"):
                    one["last"] = body
    spells, since = [], None
    for at, speaks in sorted(states):
        if speaks and since is None:
            since = at
        elif not speaks and since is not None:
            spells.append((since, at))
            since = None
    if not states:
        sys.exit("no voice/state in there: whether it was the lamp itself can't be told, so nothing is")
    out = []
    for one in lines.values():
        if not one["over"] or not one["last"]:
            continue
        last, sure = one["last"], one["last"].get("person_sure")
        words = bool(last.get("words")) and last.get("again") != "none"
        what = "the lamp" if spoke_in(spells, one["began"], one["over"]) >= 0.1 else "not read" if last.get("words_unknown") or sure is None else "a person" if sure > 50 else "a noise"
        out.append((one["began"] / 1000, one["over"] / 1000, words, what))
    return sorted(out)


def silences(lines):
    """(how long, what was in it, when the first unread person began in it)."""
    until, inside = None, []
    for began, over, words, what in lines:
        if not words:
            inside.append((began, what))
            continue
        if until is not None and began - until >= SPANS[0][0]:
            within = [(at, what) for at, what in inside if until <= at < began]
            kind = next((kind for kind in KINDS[:4] if any(what == kind for _, what in within)), "nothing")
            yield began - until, kind, next((at - until for at, what in within if what == "a person"), None)
        until, inside = max(until or over, over), []


def main(runs):
    lines = lines_of(runs)
    found = list(silences(lines))
    if not found:
        sys.exit("no silence between two lines with words in there")
    print(f"{len(lines)} lines, {sum(words for *_, words, _ in lines)} with words; without a word: " + ", ".join(f"{kind} {sum(what == kind and not words for *_, words, what in lines)}" for kind in KINDS[:4]) + "\n")
    print("| a silence of | how many | " + " | ".join(KINDS) + " | a person, of 100 |\n|---|---:|" + "---:|" * (len(KINDS) + 1))
    for low, high in (*SPANS, (SPANS[0][0], SPANS[-1][1])):
        of = collections.Counter(kind for long, kind, _ in found if low <= long < high)
        many = sum(of.values())
        print(f"| {low} to {high} s | {many} | " + " | ".join(str(of[kind]) for kind in KINDS) + f" | {100 * of['a person'] / many if many else 0:.0f} |")
    first = [at for long, _, at in found if at is not None and long < SPANS[-1][1]]
    if first:
        print(f"\nWhere a person spoke in it, the first of them began {statistics.median(first):.0f} s after the last word that could be read, in the middle")
    print(f"Longer than {SPANS[-1][1]} s, left out: {sum(long >= SPANS[-1][1] for long, *_ in found)}")


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
