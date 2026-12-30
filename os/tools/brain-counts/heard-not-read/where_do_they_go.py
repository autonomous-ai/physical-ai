#!/usr/bin/env python3
"""Somebody speaks for two seconds, and the line comes out without a word. Where did the words go (PM, #13270, 8227457984, 3; hear-m2, 8227335901)?

    python3 -B -I where_do_they_go.py [--from HH:MM --to HH:MM] [--played PLAY ...] BUS ...      each BUS by itself; no model, no word printed
    python3 -B -I where_do_they_go.py --test

BUS: a day's folder with a file for each topic, or a play's. Topics: hearing/line, hearing/turn, call/verdict. --played: folders of lists that were played in that time; a line that sounded with one of their clips is told apart.
Counted are the finished lines of LONG ms of speech and more, by `sound.for_ms`. By the program (`line.rs`, `reading.rs`, `asleep.rs` at b7896042ca) one is without words for one of these, and for nothing else:
  held back asleep    the lamp slept and its name wasn't in the line. The turn says `words: true` and the line has none. On purpose
  not read            nobody could: no connection, no answer in time, not all of the sound arrived (`words_unknown`)
  had some, then none a message of the same line had words, and the last reading has none. In a talk that's the better reader's one piece against its pieces; out of the room `again: none`, the better reader's of the whole line
  never any           every reading came back, and empty
The room's reader and the better one are both asked for English; what either makes of another language isn't told apart here, and nothing in the record says so.
Of those that never had any, held against the lines that have words:
  a person            how sure the ears are, by the sound alone, that a person speaks (`person_sure`, of 100)
  over the room       the loudest 100 ms over the room's own quiet, dB
  over its own voice  the verdict says the lamp was speaking
Set on 30 December before any run: a cause with one in ten and more of the wordless lines is worth a piece. "Never any" with a person under 50 of 100 in half of them and more: they're mostly no sentences at all. With a person as sure as in the lines with
words, and as loud: then somebody spoke and the reader wrote nothing, and only the sound can say why, on the Mac where it lies."""
import argparse, collections, datetime, os, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, second_lines, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "hearing/turn", "call/verdict")
LONG = 1_900
ASLEEP, UNREAD, GONE, NEVER, WORDS = "held back asleep", "not read", "had some, then none", "never any", "has words"


def lines_of(bus):
    lines = {}
    for at, topic, body in bus:
        name = body.get("line")
        if not name:
            continue
        one = lines.setdefault(name, {"from": at, "to": at, "over": False, "words": False, "had": False, "unread": False, "none": False, "turn": None, "sure": None, "sound": {}, "speaking": False})
        if topic == "hearing/line":
            has = bool((body.get("words") or "").strip())
            if body.get("final"):
                one["to"] = one["to"] if one["over"] else at
                one["over"], one["words"], one["unread"] = True, has, bool(body.get("words_unknown"))
                one["none"] = body.get("again") == "none"
                one["sound"], one["sure"] = body.get("sound") or one["sound"], body.get("person_sure") if body.get("person_sure") is not None else one["sure"]
            one["had"] |= has
        elif topic == "hearing/turn":
            one["turn"] = body.get("words") if body.get("words") is not None else one["turn"]
        else:
            one["speaking"] |= "words" in (body.get("over") or [])
    return lines


def why(one):
    return WORDS if one["words"] else UNREAD if one["unread"] else GONE if one["had"] else ASLEEP if one["turn"] else NEVER


def counted(bus, clips):
    out = []
    for one in lines_of(bus).values():
        if one["over"] and (one["sound"].get("for_ms") or 0) >= LONG:
            out.append({**one, "why": why(one), "ours": any(one["from"] < to and one["to"] > since for since, to in clips)})
    return out


def report(rows, out=print):
    def middle(values):
        values = [value for value in values if value is not None]
        return f"{statistics.median(values):.0f} ({len(values)})" if values else "–"

    for ours in (False, True):
        its = [row for row in rows if row["ours"] == ours]
        if not its:
            continue
        none = [row for row in its if row["why"] != WORDS]
        out(f"\n**{'with a clip of ours' if ours else 'no clip of ours'}: {len(none)} of {len(its)} lines of {LONG / 1000} s and more have no word**")
        out("| why | lines | read by the room's reader · the better one | seconds, the middle | a person, of 100: the middle (known) | under 50 | dB over the room: the middle (known) | the lamp was speaking |\n|---|---:|---:|---:|---:|---:|---:|---:|")
        for name in (ASLEEP, UNREAD, GONE, NEVER, WORDS):
            some = [row for row in its if row["why"] == name]
            if some:
                by = collections.Counter(row["sound"].get("heard_by") for row in some)
                sure = [row["sure"] for row in some if row["sure"] is not None]
                out(f"| {name}{' *(by the whole second reading ' + str(sum(row['none'] for row in some)) + ')*' if name == GONE else ''} | {len(some)} | {by['parakeet']} · {by['nova']} | {middle([row['sound']['for_ms'] / 1000 for row in some])} | {middle(sure)} | {sum(n < 50 for n in sure)} of {len(sure)} | "
                    f"{middle([row['sound'].get('over_room_db') for row in some])} | {sum(row['speaking'] for row in some)} |")
        never, words = ([row for row in its if row["why"] == name] for name in (NEVER, WORDS))
        if never and words:
            out("\nof those that never had any, against those with words, by how loud and how sure\n| | never any | has words | of 100 lines, without |\n|---|---:|---:|---:|")
            for name, fits in (("a person 50 and more, 15 dB and more", lambda row: (row["sure"] or 0) >= 50 and (row["sound"].get("over_room_db") or 0) >= 15), ("a person 50 and more, softer", lambda row: (row["sure"] or 0) >= 50 and (row["sound"].get("over_room_db") or 0) < 15),
                               ("a person under 50", lambda row: row["sure"] is not None and row["sure"] < 50), ("not known", lambda row: row["sure"] is None)):
                a, b = sum(map(fits, never)), sum(map(fits, words))
                out(f"| {name} | {a} | {b} | {100 * a / (a + b):.0f} |" if a + b else f"| {name} | 0 | 0 | |")
            hours = collections.Counter(), collections.Counter()
            for some, count in zip((never, words), hours):
                count.update(datetime.datetime.fromtimestamp(row["from"] / 1000, ZONE).hour for row in some)
            out("\nby the hour, never any · has words: " + ", ".join(f"{hour}: {hours[0][hour]} · {hours[1][hour]}" for hour in sorted(set(hours[0]) | set(hours[1]))))


def test():
    base = 1_798_600_000_000
    def line(n, words, *, before=None, unknown=False, turn=None, sure=80, loud=20, ms=2_500, again=None, by="parakeet", over=None):
        at, name = base + n * 10_000, f"l{n}"
        rows = [(at, "hearing/line", {"line": name, "final": False, "words": before}), (at + 3_000, "hearing/line", {"line": name, "final": True, "words": words, "words_unknown": unknown, "person_sure": sure, "sound": {"for_ms": ms, "over_room_db": loud, "heard_by": by}})]
        rows += [(at + 3_001, "hearing/turn", {"line": name, "state": "ended", "words": bool(words) if turn is None else turn})]
        rows += [(at + 3_500, "hearing/line", {**rows[1][2], "words": None, "again": again})] if again else []
        return rows + [(at + 3_600, "call/verdict", {"line": name, "settled": True, "over": over or []})]
    bus = line(0, "a secret") + line(1, None) + line(2, None, unknown=True) + line(3, None, turn=True) + line(4, None, before="secret", by="nova") + line(5, "secret", again="none") + line(6, None, ms=400) + line(7, None, sure=10, over=["words"]) + line(8, None, before="secret", unknown=True)
    found = counted(sorted(bus, key=lambda row: row[0]), [(base + 10_500, base + 11_000)])
    assert [row["why"] for row in found] == [WORDS, NEVER, UNREAD, ASLEEP, GONE, GONE, NEVER, UNREAD], [row["why"] for row in found]
    assert [row["ours"] for row in found] == [False, True] + [False] * 6 and found[5]["none"] and found[6]["speaking"]
    said = []
    report(found, said.append)
    text = "\n".join(said)
    assert "6 of 7 lines" in text and "1 of 1 lines" in text and "secret" not in text and "(by the whole second reading 1)" in text and "| a person under 50 | 1 | 0 | 100 |" in text, text
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--played", nargs="*", default=[]), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records? (behind --played put -- before them)")
    changed.WANTED, clips = TOPICS, []
    for play in given.played:
        path = next((os.path.join(play, one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.isfile(os.path.join(play, one))), None)
        clips += [(part["from"], part["to"]) for case in (second_lines.cases_of(path) if path else []) for part in case]
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    for name in given.bus:
        bus = sorted((row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)), key=lambda row: row[0])
        missing = [topic for topic in TOPICS if not any(row[1] == topic for row in bus)]
        print(f"\n## {os.path.basename(name.rstrip('/'))}, {len(clips)} clips of ours" + (f"\nnot in this record: {', '.join(missing)}" if missing else ""))
        if TOPICS[0] not in missing:
            report(counted(bus, clips))


if __name__ == "__main__":
    main()
