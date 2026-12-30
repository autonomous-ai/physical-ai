#!/usr/bin/env python3
"""The piece of a line up to where something sounded like "Hey Lamp" is read by itself, and `sound.named` says that it is a call (contract 0.547). Nobody waits for that reading: how often is the line told before it (Hearing, #13270, 31 December)?

    python3 -B -I named_too_late.py [--from HH:MM --to HH:MM] BUS ...      no model, no word printed
    python3 -B -I named_too_late.py --test

Topics: hearing/line name/heard world/state. A line counts where its opening sounded like the name (0.5 and more, first sign from 1.5 s before its begin to 1 s behind it).
Too late, for certain: the line was told with words, at a pause or as over, after the name was heard and without `named`, and with it later. The mind had asked by then.
Too late, perhaps: over without `named`, no "lamp" in its words, and sooner behind the hearing than nine in ten of those that have it had theirs. In most of these nobody called: it is the most it can be, and no count of lost calls.
Bar, set before any run: of the lines that got `named` at all, one in ten and more told without it first, and it's a piece for the laptop team. Fewer, and only the test that shows it is mended. Under 20 such lines: no verdict.
Beside it, for Bench M2 (b) (8234247182, 2): of the pauses and of the lines that are over, with 0.5 s of speech and more, how many have how it sounded (`finished`) and whose voice it was (`voice`), and whether both are missing in the same ones. About as often together as by chance: two causes.
And why so few have `named` at all (after the first run, 0355: 20 of 709 lines that open with the name, 0 of 175 where the ear for it was sure): `reads_a_name` in `ear.rs` leaves the piece unread where somebody spoke more than 0.5 s before the name's first sign. That sign comes as the name is nearly said, so a slow "Hey Lamp" is itself what was spoken before.
Bar, set before the second run: of the lines with "lamp" in the words and their first sign later than 0.5 s behind the begin, under 5 of 100 have `named`, and of those within 0.5 s at least 40 of 100: that's the cause. Both low: there's another one beside it.
The second run (0424): 2 of 152 later than 0.5 s, 16 of 245 within it, so another one. By reading `ear.rs`: `reads_by_itself` takes whoever hears a line that begins now. While a talk is open that is Nova over a new connection, and one second is all it gets; the contract says the room's own reader alone. A sure name opens the talk by itself, it seems.
Bar, set before the third run, of the lines whose first sign is within 0.5 s: no talk open as the name was told, 40 of 100 and more have `named`, and with one open under 5 of 100: those two are the causes. No talk open and still under 40: the room's own reader fails too, and only a line in the journal says why."""
import argparse, datetime, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "name/heard", "world/state")


def lines(bus):
    heard, told, talk = [], {}, None
    for at, topic, body in bus:
        if topic == "name/heard" and not body.get("rising") and body.get("score", 0) >= 0.5 and body.get("hearing"):
            heard.append((at, body["hearing"], body["score"], talk))
        elif topic == "world/state" and "conversation_open" in body:
            talk = body["conversation_open"]
        elif topic == "hearing/line":
            told.setdefault(body["line"], []).append((at, body))
    out = []
    for its in told.values():
        begin, over = its[0][1].get("start_us"), its[-1]
        names = [name for name in heard if begin and -1_500_000 <= name[1] - begin <= 1_000_000 and name[0] <= over[0]]
        if not names or not over[1].get("final"):
            continue
        name_at, first_us, score, talks = min(names, key=lambda name: name[:3])
        # What the mind can ask with: words at a pause, or the end.
        asks = [(at, bool((body.get("sound") or {}).get("named"))) for at, body in its if at >= name_at and (body.get("final") or body.get("until_us") and body.get("words"))]
        first = next((at - name_at for at, named in asks if named), None)
        out.append({"named": first, "without": sum(1 for at, named in asks if not named and (first is None or at < name_at + first)), "over": over[0] - name_at, "lamp": bool(re.search(r"\blamp", over[1].get("words") or "", re.I)), "sure": score >= 0.9, "talk": talks, "behind": (first_us - begin) / 1_000_000})
    return out


def report_behind(rows, out=print):
    out("\n| the name's first sign, behind the line's begin | lines with \"lamp\" | have `named` | lines without it | have `named` |\n|---|---:|---:|---:|---:|")
    for name, low, high in (("before it, to 0.3 s", -9, 0.3), ("0.3 to 0.5 s", 0.3, 0.5), ("0.5 to 0.7 s", 0.5, 0.7), ("0.7 to 1 s", 0.7, 9)):
        cells = []
        for lamp in (True, False):
            its = [row["named"] is not None for row in rows if row["lamp"] == lamp and low < row["behind"] <= high]
            cells += [len(its), sum(its)]
        out(f"| {name} | " + " | ".join(map(str, cells)) + " |")


def report_talk(rows, out=print):
    out("\n| the first sign within 0.5 s, as the name was told | the ear for it | lines with \"lamp\" | have `named` | lines without it | have `named` |\n|---|---|---:|---:|---:|---:|")
    for name, talk in (("no talk open", False), ("a talk open", True), ("not told", None)):
        for sure in (True, False):
            cells = []
            for lamp in (True, False):
                its = [row["named"] is not None for row in rows if (row["talk"], row["sure"], row["lamp"]) == (talk, sure, lamp) and row["behind"] <= 0.5]
                cells += [len(its), sum(its)]
            if cells[0] or cells[2]:
                out(f"| {name} | {'sure' if sure else 'not sure'} | " + " | ".join(map(str, cells)) + " |")


def both(bus):
    seen, out = set(), []
    for _, topic, body in bus:
        sound = body.get("sound") or {}
        mark = (body.get("line"), body.get("until_us") if not body.get("final") else "over")
        if topic != "hearing/line" or mark[1] is None or not body.get("words") or body.get("since_name") or mark in seen or (sound.get("for_ms") or 0) < 500:
            continue
        seen.add(mark)
        out.append(("over" if mark[1] == "over" else "at a pause", sound.get("heard_by") or "not told", sound.get("finished") is not None, sound.get("voice") is not None))
    return out


def report_both(rows, out=print):
    out("\n| told | read by | lines | without how it sounded | without whose voice | without both | by chance |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in sorted({row[:2] for row in rows}):
        its = [row for row in rows if row[:2] == kind]
        how, whose = (sum(not row[n] for row in its) for n in (2, 3))
        out(f"| {kind[0]} | {kind[1]} | {len(its)} | {how} | {whose} | {sum(not row[2] and not row[3] for row in its)} | {how * whose / len(its):.0f} |")


def report(rows, out=print):
    late = lambda some: sum(row["without"] > 0 for row in some)
    out("| the ear for the name | lines that open so | got `named` | told without it first |\n|---|---:|---:|---:|")
    for name, sure in (("sure, 0.9 and more", True), ("0.5 to 0.9", False)):
        some = [row for row in rows if row["sure"] == sure]
        has = [row for row in some if row["named"] is not None]
        out(f"| {name} | {len(some)} | {len(has)} | {late(has)} |")
    has = [row for row in rows if row["named"] is not None]
    if has:
        took = sorted(row["named"] for row in has)
        nine = took[min(len(took) - 1, 9 * len(took) // 10)]
        out(f"\nfrom the hearing to the first message that has it: soonest {took[0]:.0f}, middle {took[len(took) // 2]:.0f}, nine in ten {nine:.0f} ms")
        alone = [row for row in has if not row["lamp"]]
        out(f"of those with it, no \"lamp\" in the words, so it's all that says it: {len(alone)}, told without it first {late(alone)}")
        never = [row for row in rows if row["named"] is None and not row["lamp"]]
        out(f"never had it, no \"lamp\" in the words: {len(never)}, over sooner than those nine in ten had theirs: {sum(row['over'] < nine for row in never)}, over sooner than the middle: {sum(row['over'] < took[len(took) // 2] for row in never)}")
    out("\n**" + ("under 20 lines with it: no verdict" if len(has) < 20 else "often too late" if 10 * late(has) >= len(has) else "seldom too late") + f": {late(has)} of {len(has)}**")


def test():
    name = lambda at, us, **more: (at, "name/heard", {"hearing": us, "score": 0.95, **more})
    line = lambda at, which, us, named=False, **more: (at, "hearing/line", {"line": which, "start_us": us, "words": "a secret", "sound": {"named": True} if named else {}, **more})
    late = [name(1_000, 5_000_000), line(1_100, "a", 5_100_000, until_us=7), line(1_400, "a", 5_100_000, True, final=True)]
    good = [name(1_000, 5_000_000, rising=True), name(1_050, 5_000_000), line(1_040, "a", 5_100_000, until_us=7), line(1_400, "a", 5_100_000, True, final=True)]
    lost = [name(1_000, 5_000_000), line(1_200, "a", 5_100_000, final=True)]
    far = [name(1_000, 9_000_000), line(1_200, "a", 5_100_000, final=True)]
    one = lambda bus: lines(sorted(bus, key=lambda row: row[0]))
    assert one(late)[0]["without"] == 1 and one(late)[0]["named"] == 400
    assert one(good)[0]["without"] == 0 and one(good)[0]["named"] == 350
    assert one(lost)[0]["named"] is None and one(lost)[0]["over"] == 200 and not one(far)
    said = []
    report(one(late) * 3 + one(good) * 20 + one(lost), said.append)
    assert "often too late: 3 of 23" in said[-1] and "1, over sooner than those nine in ten had theirs: 1" in said[-2] and "secret" not in "".join(said), said
    report(one(late) * 1 + one(good) * 20, said.append)
    assert "seldom too late: 1 of 21" in said[-1]
    report(one(late), said.append)
    assert "no verdict" in said[-1]
    said.clear()
    report_behind([{"lamp": True, "named": 5, "behind": 0.5}, {"lamp": True, "named": None, "behind": 0.6}, {"lamp": False, "named": None, "behind": -0.2}], said.append)
    assert said[1:] == ["| before it, to 0.3 s | 0 | 0 | 1 | 0 |", "| 0.3 to 0.5 s | 1 | 1 | 0 | 0 |", "| 0.5 to 0.7 s | 1 | 0 | 0 | 0 |", "| 0.7 to 1 s | 0 | 0 | 0 | 0 |"], said
    assert one(late)[0]["behind"] == -0.1 and one(late)[0]["talk"] is None
    talks = one([(900, "world/state", {"conversation_open": False}), (990, "world/state", {"conversation_open": True}), (1_010, "world/state", {"conversation_open": False}), *late])
    said.clear()
    report_talk(talks, said.append)
    assert said[1:] == ["| a talk open | sure | 0 | 0 | 1 | 1 |"], said
    sound = lambda **more: {"for_ms": 900, "heard_by": "nova", **more}
    rows = both([line(1, "a", 5, until_us=7, sound=sound(finished=3)), line(2, "a", 5, until_us=7, sound=sound()), line(3, "a", 5, final=True, sound=sound(voice=4)), line(4, "b", 5, until_us=9, sound=sound()), line(5, "c", 5, until_us=9, sound={"for_ms": 100})])
    said.clear()
    report_both(rows, said.append)
    assert said[1:] == ["| at a pause | nova | 2 | 1 | 2 | 1 | 1 |", "| over | nova | 1 | 1 | 0 | 0 | 0 |"], said
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    changed.WANTED = TOPICS
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    every, sounds = [], []
    for name in given.bus:
        rows = sorted((row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)), key=lambda row: row[0])
        every += lines(rows)
        sounds += both(rows)
    print(f"{len(given.bus)} records")
    report(every)
    report_behind(every)
    report_talk(every)
    report_both(sounds)


if __name__ == "__main__":
    main()
