#!/usr/bin/env python3
"""At a pause the mind is told the words without how they sounded: why? By the bus alone.

    python3 -B -I no_sound.py [--from HH:MM] [--to HH:MM] BUS...      BUS as changed.py, with hearing/line, hearing/turn, call/pause, call/verdict
    python3 -B -I no_sound.py --test

By `turn.rs` the ear asks how it sounded after 0.2 s of quiet, and only of a line with 0.2 s of speech in it; and it tells the answer only while that pause lasts. So the first message with a
pause's words (`until_us`) can lack it for four reasons, looked for in this order:
  they had gone on     by `hearing/turn` the line was speaking again, or at another pause, before those words were told: there is an answer, and it is no longer said
  hardly any speech    the line had sounded for less than 0.2 s (`for_ms`): nobody was asked
  overtaken            a later message about the same pause has it: the words were there before the answer
  never told           none of these. *Overtaken with nothing said later, or it couldn't judge: these two the bus can't tell apart; how long the pause had lasted by then is told, and an
                       answer that was only late lies among the short ones*
Below it, of the pauses with speech enough: how often it was there, by how long after their last word the words were told. Are the early ones without it and the late ones with it, then the
words overtook the answer; is a part missing however late they come, then it couldn't judge those. *Nobody goes on before a pause's words are told: `pai-hear` drops them then, so that row is 0.*
Counts and times, no word."""
import argparse, bisect, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
STEPS = (0, 300, 350, 375, 400, 425, 450, 500, 600, 800, 1_200, 1_000_000)
WHY = ("it was there", "they had gone on", "hardly any speech", "overtaken", "never told")


def lay_out(told):
    told = sorted(told, key=lambda one: one[0])
    # How far the recorder's clock is before the programs', by what is stamped as it is sent: the middle of the nearest.
    stamps = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/pause", "call/verdict") and body.get("at_us")]
    times = [at for at, _ in stamps]

    def own(at):
        near = bisect.bisect(times, at)
        some = sorted(off for _, off in stamps[max(0, near - 5):near + 6])
        return at * 1000 - some[len(some) // 2] if some else None
    turn, pauses, called = {}, {}, set()
    for at, topic, body in told:
        name = body.get("line")
        if topic == "hearing/turn":
            turn[name] = (body.get("state"), body.get("since_us"))
        elif topic == "call/verdict" and (body.get("called") or {}).get("open"):
            called.add(name)
        elif topic == "hearing/line" and body.get("until_us") and not body.get("since_name") and not body.get("final"):
            sound, key = body.get("sound") or {}, (name, body["until_us"])
            has = sound.get("finished") is not None
            if key in pauses:
                pauses[key]["later"] |= has
                continue
            state, since = turn.get(name, (None, None))
            on = state in ("speaking", "resumed", "goes_on") or state == "pausing" and since is not None and since > body["until_us"]
            now = own(at)
            pauses[key] = {"line": name, "has": has, "on": on, "for_ms": sound.get("for_ms"), "later": False, "by": sound.get("heard_by") or "not said", "after": None if now is None else (now - body["until_us"]) / 1000}
    out = []
    for one in pauses.values():
        why = WHY[0] if one["has"] else WHY[1] if one["on"] else WHY[2] if one["for_ms"] is not None and one["for_ms"] < 200 else WHY[3] if one["later"] else WHY[4]
        out.append({**one, "why": why, "called": one["line"] in called})
    return out


def tell(some):
    out = []
    for name, its in (("every line", some), ("lines for the lamp", [one for one in some if one["called"]])):
        out += [f"## {name}: {len(its)} pauses", "", "| how it sounded | pauses | of 100 | words told after, ms: middle · nine in ten | within 300 ms | by whom it was read |", "|---|---:|---:|---:|---:|---|"]
        for why in WHY:
            one = [pause for pause in its if pause["why"] == why]
            after = [pause["after"] for pause in one if pause["after"] is not None]
            by = collections.Counter(pause["by"] for pause in one)
            out.append(f"| {why} | {len(one)} | {100 * len(one) / max(len(its), 1):.0f} | " + (f"{finished.at(after, .5):.0f} · {finished.at(after, .9):.0f}" if after else "-") + f" | {sum(ms <= 300 for ms in after)} | "
                       + ", ".join(f"{who} {n}" for who, n in by.most_common()) + " |")
        out += ["", "| words told after, ms | pauses | it was there | of 100 |", "|---|---:|---:|---:|"]
        for low, high in zip(STEPS, STEPS[1:]):
            some_ = [pause for pause in its if pause["why"] != WHY[2] and pause["after"] is not None and low <= pause["after"] < high]
            if some_:
                there = sum(pause["has"] for pause in some_)
                out.append(f"| {low} to {high} | {len(some_)} | {there} | {100 * there / len(some_):.0f} |")
        out.append("")
    return "\n".join(out)


def test():
    base, us = 1_798_000_000_000, lambda ms: 5_000_000_000 + ms * 1000
    told = []
    row = lambda ms, topic, **body: told.append((base + ms, topic, body))
    said = lambda ms, line, until, sure=None, long=900, **more: row(ms, "hearing/line", line=line, until_us=us(until), words="secret", sound={"for_ms": long, "heard_by": "nova", **({} if sure is None else {"finished": sure})}, **more)
    pausing = lambda ms, line, since: row(ms, "hearing/turn", line=line, state="pausing", since_us=us(since))
    for n in range(6):
        row(n * 10_000 + 5_000, "call/pause", line="x", until_us=1, finished="asked", at_us=us(n * 10_000 + 5_000))
    pausing(210, "there", 0); said(500, "there", 0, 80)
    pausing(10_210, "on", 10_000); row(10_400, "hearing/turn", line="on", state="resumed", since_us=us(10_390)); said(10_600, "on", 10_000)
    pausing(20_210, "short", 20_000); said(20_400, "short", 20_000, long=150)
    pausing(30_210, "over", 30_000); said(30_250, "over", 30_000); said(30_500, "over", 30_000, 40, again="better")
    pausing(40_210, "never", 40_000); said(40_900, "never", 40_000)
    pausing(50_210, "next", 50_000); pausing(50_900, "next", 50_700); said(51_000, "next", 50_000); said(51_001, "next", 50_700, 60)
    row(52_000, "call/verdict", line="on", called={"open": True}, at_us=us(52_000))
    some = lay_out(told)
    assert [(one["line"], one["why"]) for one in some] == [("there", WHY[0]), ("on", WHY[1]), ("short", WHY[2]), ("over", WHY[3]), ("never", WHY[4]), ("next", WHY[1]), ("next", WHY[0])], some
    assert [round(one["after"]) for one in some] == [500, 600, 400, 250, 900, 1000, 301], some
    text = tell(some)
    assert "every line: 7 pauses" in text and "| overtaken | 1 | 14 | 250 · 250 | 1 | nova 1 |" in text and "lines for the lamp: 1 pauses" in text and "secret" not in text, text
    assert "| 500 to 600 | 1 | 1 | 100 |" in text and "| 800 to 1200 | 2 | 0 | 0 |" in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.runs:
        asks.error("a bus")
    changed.WANTED = ("hearing/line", "hearing/turn", "call/pause", "call/verdict")
    inside = lambda row: args.begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < args.ends
    rows = [row for run in args.runs for row in changed.rows(run) if inside(row)]
    topics = collections.Counter(topic for _, topic, _ in rows)
    print(f"{dict(topics)}\n" + ("" if topics["hearing/line"] and topics["hearing/turn"] else "**NO RESULT for \"they had gone on\": hearing/turn or hearing/line isn't in these files**\n"))
    print(tell(lay_out(rows)))


if __name__ == "__main__":
    main()
