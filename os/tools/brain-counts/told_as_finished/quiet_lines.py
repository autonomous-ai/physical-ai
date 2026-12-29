"""Case evidence for print 3536. Run with --said CASES BUS, once per controlled list.

Each row is a final line with words. * below 99, ? no number, . other line
in the same case. Case.part in playback order (skipping unplayed cases as in
second_lines). Times in ms from part start, never wall times. R links directly
by answers, ! cut, * no text. No words, identifiers, filenames or grades.
"""
import argparse
from collections import defaultdict
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed
import second_lines
import sure_of_nobody as original

TOPICS = (*original.TOPICS, "voice/line", "voice/state", "speaker/played")


def evidence(cases, bus):
    bus = sorted(bus, key=lambda row: row[0])
    finals, replies, states, sounds = {}, defaultdict(list), [], []
    for at, topic, b in bus:
        if topic == "hearing/line" and b.get("line") and b.get("start_us") and b.get("final"):
            # Same insertion order as lines_of, even if the first final has no words.
            key = b["line"]
            finals[key] = finals.get(key, False) or bool((b.get("words") or "").split())
        elif topic == "voice/line" and b.get("answers"):
            flags = ("R" if b.get("source") == "reply" else "X")
            replies[b["answers"]].append((at, flags + ("!" if b.get("cut") else "") + ("" if b.get("text") else "*")))
        elif topic == "voice/state":
            states.append((at, b.get("state") == "speaking"))
        elif topic == "speaker/played" and b.get("start_us") and b.get("end_us"):
            sounds.append((b["start_us"]/1000, b["end_us"]/1000, b.get("level") or 0))

    lines = original.lines_of(bus)
    names = [name for name, words in finals.items() if words]
    if len(names) != len(lines):
        raise ValueError("final line alignment")
    lag = min((at - b["start_us"]/1000 for at, t, b in bus
               if t == "hearing/line" and b.get("line") and b.get("start_us")), default=0)
    parts = [(i, j, p) for i, case in enumerate(cases, 1) for j, p in enumerate(case, 1)]
    kept, show = [], set()
    for key, line in zip(names, lines):
        hits = [(i, j, p) for i, j, p in parts if p["from"] - 300 <= line["at"] < p["to"]]
        if hits:
            kept.append((key, line, hits))
            if line["sure"] is None or line["sure"] < 99:
                show.update(i for i, _, _ in hits)
    if [line for _, line, _ in kept] != original.said_of(cases, bus):
        raise ValueError("selection differs from print 3536")
    scores = [line["sure"] for _, line, _ in kept if line["sure"] is not None]
    yield (f"said {len(kept)} under96 {sum(s < 96 for s in scores)} under99 {sum(s < 99 for s in scores)} "
           f"missing {len(kept)-len(scores)} voice {len(states)} speaker {len(sounds)}")
    for n, (key, line, hits) in enumerate(kept, 1):
        if not any(i in show for i, _, _ in hits):
            continue
        tag = "?" if line["sure"] is None else "*" if line["sure"] < 99 else "."
        codes = ",".join(f"{i:02}.{j}" for i, j, _ in hits)
        p = hits[0][2]
        start = line["at"]
        v = next(("+" if yes else "-" for at, yes in reversed(states) if at <= start), "?")
        sound = "?"
        if line["ms"]:
            samples = [level for a, b, level in sounds if a < start-lag+line["ms"] and b > start-lag]
            if samples:
                sound = "+" if max(samples) > second_lines.SOUNDS else "-"
        reply = ",".join(f"{flag}@{round(at-p['from'])}" for at, flag in replies[key]) or "-"
        to = line["to"] if line["to"] in (*original.SOMEBODY, "lamp", "nobody", "never settled") else "?"
        yield (f"{tag}{n} {codes} P{p['to']-p['from']} H{round(start-p['from'])} "
               f"sure={line['sure']} ms={line['ms']} dB={line['db']} words={line['words']} "
               f"voice={v} sound={sound} to={to} {reply}")


def test():
    cases = [[{"from": 1000, "to": 2000}, {"from": 2200, "to": 3400}], [{"from": 5000, "to": 6000}]]
    def heard(ms, key, score, text="private"):
        return ms, "hearing/line", dict(line=key, start_us=ms*1000, final=True, words=text,
                                        person_sure=score, sound=dict(for_ms=150, over_room_db=4))
    bus = [heard(699, "before", 91), heard(700, "private", 95, ""), heard(1100, "other", 99),
           heard(700, "private", 95), heard(2000, "gap", 98), heard(2200, "third", None),
           heard(5000, "last", 100), (600, "voice/state", dict(state="speaking")),
           (800, "speaker/played", dict(start_us=790000, end_us=840000, level=0.3)),
           (1200, "call/verdict", dict(line="private", settled=True, called=dict(open=True))),
           (6100, "voice/line", dict(answers="private", source="reply", cut=True, text="private"))]
    rows = list(evidence(cases, bus[::-1]))
    assert rows[0].startswith("said 5 under96 1 under99 2 missing 1"), rows
    assert rows[1].startswith("*1 01.1 P1000 H-300") and "voice=+ sound=+ to=lamp R!@5100" in rows[1]
    assert rows[2].startswith(".2 ") and rows[3].startswith("*3 01.2") and rows[4].startswith("?4 ")
    assert len(rows) == 5 and "private" not in str(rows)
    assert list(evidence([], []))[0].startswith("said 0 ")
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--said", nargs=2, action="append", metavar=("CASES", "BUS"))
    args = parser.parse_args()
    if args.test:
        test()
    elif not args.said:
        parser.error("supply --said CASES BUS")
    else:
        changed.WANTED = TOPICS
        for index, (cases, bus) in enumerate(args.said, 1):
            print("list", index)
            for row in evidence(second_lines.cases_of(cases), changed.rows(bus)):
                print(row)
