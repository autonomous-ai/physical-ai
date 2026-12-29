#!/usr/bin/env python3
"""faced_what.py RUN... : lines that were over while a face was turned to the lamp. What were they, a person or a chair, and what did the judge say?

RUN: as unread.py takes it, with `hearing/line`, `world/events`, `call/verdict` and `voice/state`. A line is one of these by `world/events`' `faced_line`, which names it. Of each, by its last `hearing/line`:
  words        somebody said something that could be read
  a person     no word, by the ears a person sooner than a noise, and the lamp itself wasn't speaking in it
  the lamp     no word, and it spoke in that line itself
  a noise      no word, and a noise sooner than a person, or nobody said how sure they were
And by the last settled verdict: for the lamp, for somebody or nobody, or nobody could tell (`said_to: not_known`, or none). Counts, no word. Quiet 2 asked on #13122, 29 Dec: a sound without a word asks the lamp what it
wants to do, as "nobody could tell", while a face is turned to it. Set before any run: a noise in half and more of those that nobody could tell, and a line without a word that the ears had for a noise can be left out there."""
import base64, collections, json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from closing import opened
from no_silence import spoke_in
from unread import files_of

TOPICS = ("hearing/line", "hearing/turn", "world/events", "call/verdict", "voice/state")
KINDS, VERDICTS = ("words", "a person", "the lamp", "a noise"), ("for the lamp", "for somebody or nobody", "nobody could tell")


def rows(runs):
    for path in (path for run in runs for path in files_of(run)):
        with opened(path) as stream:
            for text in stream:
                if not any(topic in text for topic in TOPICS):
                    continue
                row = json.loads(text)
                head, body = row.get("header") or {}, row.get("b", row.get("payload"))
                if body is None and row.get("payload_b64"):
                    body = json.loads(base64.b64decode(row["payload_b64"]))
                topic, at = head.get("topic", row.get("t")), head.get("at_unix_ms", row.get("at", row.get("at_unix_ms")))
                if topic in TOPICS and at is not None and isinstance(body, dict):
                    yield at, topic, body


def main(runs):
    faced, last, spans, verdicts, states = set(), {}, {}, {}, []
    for at, topic, body in rows(runs):
        line = body.get("line")
        if topic == "world/events" and body.get("kind") == "faced_line" and body.get("ref"):
            faced.add(body["ref"])
        elif topic == "voice/state":
            states.append((at, body.get("state") == "speaking"))
        elif topic == "call/verdict" and body.get("settled"):
            verdicts[line] = body
        elif topic in ("hearing/line", "hearing/turn") and line:
            began, over = spans.get(line, (at, at))
            spans[line] = (min(began, at), over if line in last else max(over, at))
            if topic == "hearing/line" and body.get("final"):
                last[line] = body
    if not faced:
        sys.exit("no faced_line in there")
    spells, since = [], None
    for at, speaks in sorted(states):
        if speaks and since is None:
            since = at
        elif not speaks and since is not None:
            spells.append((since, at))
            since = None
    table = collections.Counter()
    for line in faced & last.keys():
        body, sure = last[line], last[line].get("person_sure")
        words = body.get("words") and body.get("again") != "none"
        kind = "words" if words else "the lamp" if spoke_in(spells, *spans[line]) >= 0.1 else "a person" if sure is not None and sure > 50 else "a noise"
        verdict = verdicts.get(line) or {}
        open_ = (verdict.get("called") or {}).get("open")
        table[kind, VERDICTS[0] if open_ else VERDICTS[1] if verdict.get("said_to") not in (None, "not_known") else VERDICTS[2]] += 1
    print(f"{len(faced)} lines with a face turned to the lamp, {len(faced - last.keys())} of them not over in there\n")
    print("| | " + " | ".join(VERDICTS) + " |\n|---|" + "---:|" * len(VERDICTS))
    for kind in KINDS:
        print(f"| {kind} | " + " | ".join(str(table[kind, verdict]) for verdict in VERDICTS) + " |")
    untold = sum(table[kind, VERDICTS[2]] for kind in KINDS)
    noise = table["a noise", VERDICTS[2]]
    print(f"\n- of those that nobody could tell, a noise: {noise} of {untold}" + (": under 10, says nothing" if untold < 10 else ": HALF AND MORE" if noise * 2 >= untold else ": less than half"))


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
