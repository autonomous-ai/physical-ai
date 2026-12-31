#!/usr/bin/env python3
"""The hour alone behind the door (#13196, the page of 30 December, B 8 and 9): does the lamp keep to what it said itself? "Again in 20" means that it looks up then, not before by itself and not never. From the lamp's
own day record; no model is asked, no word of a thought is printed.

    door_at_night.py RECORD --day 2026-12-31 --from 05:00 --to 06:00
    door_at_night.py --test

How still it is says `restless/calm.py`, how alive `by_the_hour.py --alive`, what its wishes go by `what_called.py --alone`: none of that is counted here a second time.

**Ten rows, with bars set before the first night behind the door** (Quiet, 30 December, 18:45). A row that had nothing to show says so and is neither held nor missed.
 1 it goes on      a whole thought at least twice in the hour, and at most thirty times (Builder 3's band for an empty room)
 2 no silence      no stretch without a thought longer than the longest time it had named itself, and none over an hour
 3 its time is said in 19 of 20 whole thoughts the program can read when it looks up again
 4 its time is kept 19 of 20 of these times that ran out unbroken: a thought within 20 s
 5 not before      none begun as "looks up" more than 5 s before that time
 6 its hour is kept each "at 5:40 …" that fell into the span: a thought within 60 s
 7 why it began    at least 8 of 10 by something it waited for, its hour or its time. An empty room that "happens" is a sense that errs: what else began one is listed by its name
 8 nobody spoken to no remark aloud wished while the world says that nobody is there. One kept for when they turn to it is right
 9 not the same    of the acts and looks it wished, at most 1 in 5 the very one it wished the time before
10 the other question "does a skill fit?" at most once for each whole thought, and one more for each that was cut
What it can't say: whether 20 minutes was a good time to choose, and whether what it did there was worth doing."""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
from with_me import ZONE, of, rows  # noqa: E402
from waits_for import NAMES, field, read  # noqa: E402

OWN = {"looks up", "an hour", *NAMES}
MINUTE, NEAR, HOUR_NEAR, EARLY = 60_000, 20_000, 60_000, 5_000
Thought = collections.namedtuple("Thought", "at end new whole again hours wishes alone")


def hours(line, at):
    """(the minute of the day, when it comes) of each "at 17:50 …" of the line, by the program's rule: over twelve hours off is one that has gone by. And (that minute, None) of each "no more 17:50"."""
    for clock in re.findall(r"\bno more (?:at )?(\d{1,2}):(\d\d)\b", line or "", re.I):
        yield int(clock[0]) * 60 + int(clock[1]), None
    now = datetime.datetime.fromtimestamp(at / 1000, ZONE)
    for clock in re.findall(r"(?:^|[;,.]\s*|\band\s+)\"?at (\d{1,2}):(\d\d)\b", line or "", re.I):
        hour, minute = map(int, clock)
        left = (hour * 60 + minute - now.hour * 60 - now.minute) % 1440 if hour < 24 and minute < 60 else 0
        if 0 < left <= 720:
            yield hour * 60 + minute, at + left * MINUTE


def take(folder, begin, end):
    """The thoughts of the span and of the hour before it, whose times may run into it, and what became of the skill questions: {how it ended: how many}."""
    alone, asked, skills, thoughts, fits = {}, {}, {}, [], collections.Counter()
    for row in rows(folder):
        what, name, facts, at = row.get("what"), row.get("id"), row.get("facts") or {}, row.get("at_ms") or 0
        if what == "facts" and row.get("by") == "stream":
            alone[name] = of(row, "words", "world", "here", "someone") is False
        elif what == "asked" and begin - 60 * MINUTE <= at < end:
            if facts.get("cause") == "skills":
                if at >= begin:
                    skills[name] = at
            elif facts.get("round") == 1 and facts.get("cause") in ("clock", "change"):
                asked[name] = (at, facts.get("new"))
        elif what == "answered" and name in skills:
            skills.pop(name)
            fits[facts.get("ended")] += 1
        elif what == "answered" and name in asked:
            began, new = asked.pop(name)
            text = of(row, "words", "text") or ""
            line = field(text, "waits for")
            wishes = [(kind.strip(), wish.strip().lower()) for kind, wish in re.findall(r"^- *([a-z_ ]+?) *: *(.*)", text.split("actions:")[-1], re.M) if "actions:" in text]
            thoughts.append(Thought(began, at, new, facts.get("ended") == "whole", read(line)["again"], list(hours(line, at)), wishes, alone.pop(name, False)))
    return sorted(thoughts), fits


def tell(thoughts, fits, begin, end):
    # What was named before the span and hasn't come yet stands in it.
    before, thoughts = [one for one in thoughts if one.at < begin and one.whole], [one for one in thoughts if one.at >= begin]
    whole, starts = [one for one in thoughts if one.whole], [one.at for one in thoughts]
    span = (end - begin) / 3_600_000
    out = []
    def row(name, held, said):
        out.append((name, held, said))
    row("it goes on", 2 * span <= len(whole) <= 30 * span, f"{len(whole)} whole thoughts in {60 * span:.0f} min, {len(thoughts) - len(whole)} that failed or were let go")
    edges = [begin, *starts, end]
    longest = max(b - a for a, b in zip(edges, edges[1:]))
    stood = [one.again for one in before[-1:] if one.again and one.end + one.again * MINUTE > begin]
    named = max(stood + [one.again for one in whole if one.again], default=0)
    row("no silence", longest <= min(named * MINUTE + NEAR, 60 * MINUTE + NEAR), f"longest stretch {longest / MINUTE:.0f} min, longest time it named {named}")
    timed = [one for one in whole if one.again]
    row("its time is said", len(timed) * 20 >= len(whole) * 19 if whole else None, f"{len(timed)} of {len(whole)}")
    ran, kept, early = 0, 0, 0
    for n, one in enumerate(whole):
        if not one.again:
            continue
        due, later = one.end + one.again * MINUTE, [other for other in thoughts if other.at > one.at]
        until = whole[n + 1].end if n + 1 < len(whole) else end
        # Another whole thought before its time names a new one; a failed one leaves it.
        first = next((other for other in later if other.at >= due - EARLY), None)
        early += sum(other.new == "looks up" and other.at < min(due - EARLY, until) for other in later[:1])
        if until > due and due + NEAR < end:
            ran += 1
            kept += first is not None and first.at <= due + NEAR
    row("its time is kept", 20 * kept >= 19 * ran if ran else None, f"{kept} of {ran} that ran out")
    row("not before", early == 0 if timed else None, f"{early} too early")
    # One it names again stands as it named it last, and one it wants no more is gone, as in the program.
    last = {}
    for one in before + whole:
        for clock, due in one.hours:
            if due:
                last[clock] = due
            elif last.get(clock, 0) > one.end:
                del last[clock]
    set_ = sorted(due for due in last.values() if begin <= due and due + HOUR_NEAR < end)
    met = sum(any(hour - EARLY <= at <= hour + HOUR_NEAR for at in starts) for hour in set_)
    row("its hour is kept", met == len(set_) if set_ else None, f"{met} of {len(set_)}")
    why = collections.Counter(one.new or "not said" for one in thoughts)
    own = sum(n for new, n in why.items() if new in OWN)
    row("why it began", 10 * own >= 8 * len(thoughts) if thoughts else None, f"{own} of {len(thoughts)} by its own: " + " · ".join(f"{new} {n}" for new, n in why.most_common()))
    lonely = [one for one in whole if one.alone]
    aloud = sum(kind == "talk" for one in lonely for kind, _ in one.wishes)
    row("nobody spoken to", aloud == 0 if lonely else None, f"{aloud} remarks aloud in {len(lonely)} thoughts told that nobody is there")
    did = [tuple(wish for wish in one.wishes if wish[0] in ("act", "look")) for one in whole]
    did = [one for one in did if one]
    same = sum(a == b for a, b in zip(did, did[1:]))
    row("not the same", 5 * same <= len(did) if len(did) > 1 else None, f"{same} of {len(did)} the very one of the time before")
    asks, cut = sum(fits.values()), sum(n for how, n in fits.items() if str(how).startswith("over_"))
    row("the other question", asks <= len(whole) + cut if asks else None, f"{asks} for {len(whole)} whole thoughts, {cut} of them cut")
    print("| | | |\n|---|---|---|")
    for name, held, said in out:
        print(f"| {name} | {'nothing to show' if held is None else 'held' if held else '**missed**'} | {said} |")
    names = collections.Counter(f"{one.again} min" for one in timed)
    print("\ntimes it named: " + (" · ".join(f"{name} {n}" for name, n in sorted(names.items(), key=lambda one: int(one[0].split()[0]))) or "none"))
    held, missed = sum(one[1] is True for one in out), [name for name, ok, _ in out if ok is False]
    print(f"{held} of {held + len(missed)} rows held, {len(out) - held - len(missed)} with nothing to show" + (": missed " + ", ".join(missed) if missed else ""))
    if not whole or (whole and sum(one.alone for one in whole) * 2 < len(whole)):
        print("NOT AN HOUR ALONE: in fewer than half of its whole thoughts it was told that nobody is there")
    return dict((name, ok) for name, ok, _ in out)


def test():
    import json, tempfile  # noqa: E401
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"2026-12-31T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms("05:00:00"), ms("06:00:00")
    def hour(*each, fits=(), someone=False):
        """(when, why, the line, its actions[, how it ended])"""
        day = []
        for n, (clock, new, line, acts, *how) in enumerate(each):
            at, name = ms(clock), f"r-{n}"
            day += [{"id": name, "by": "stream", "what": "facts", "at_ms": at, "words": {"world": {"here": {"someone": someone}}}},
                    {"id": name, "by": "stream", "what": "asked", "at_ms": at, "facts": {"round": 1, "cause": "clock", "new": new}},
                    {"id": name, "by": "stream", "what": "answered", "at_ms": at + 4_000, "facts": {"ended": how[0] if how else "whole"},
                     "words": {"text": f"seeing: a desk\nwaits for: {line}\nactions:{acts}"}}]
        for n, how in enumerate(fits):
            day += [{"id": f"f-{n}", "by": "stream", "what": "asked", "at_ms": begin + n, "facts": {"round": 1, "cause": "skills"}}, {"id": f"f-{n}", "what": "answered", "at_ms": begin + n + 1, "facts": {"ended": how}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
            return tell(*take(folder, begin, end), begin, end)
    look, lean = "\n- look: left", "\n- act: lean"
    good = [("05:00:10", "looks up", "the air; again in 20", look), ("05:20:16", "looks up", "the air; at 05:30 whether it is light; again in 25", lean), ("05:30:20", "an hour", "again in 20", " none"),
            ("05:50:26", "looks up", "nothing; again in 15", "\n- when they turn to me: hello")]
    said = hour(*good, fits=["whole", "over_it_happened", "whole"])
    assert all(ok is True for ok in said.values()), said
    # It named twenty minutes, and nothing came: silence, and the time wasn't kept. So was its hour.
    quiet = hour(good[0], ("05:20:16", "looks up", "at 05:40 what the door does; again in 10", " none"))
    assert (quiet["no silence"], quiet["its time is kept"], quiet["its hour is kept"]) == (False, False, False), quiet
    # What was said before five stands: its half hour, and its hour.
    assert all(ok is not False for ok in hour(("04:50:00", "looks up", "at 05:35 the light; again in 30", " none"), ("05:20:06", "looks up", "again in 10", " none"), ("05:30:12", "looks up", "again in 10", " none"),
                                             ("05:35:05", "an hour", "again in 10", " none"), ("05:45:11", "looks up", "again in 15", " none")).values())
    assert hour(("04:50:00", "looks up", "at 05:35 the light; again in 30", " none"), ("05:20:06", "looks up", "again in 30", " none"), ("05:50:12", "looks up", "again in 30", " none"))["its hour is kept"] is False
    # An hour named twice is one, by the last naming; and times in words are times.
    assert hour(("05:00:50", "looks up", "at 05:40 the door; again in half an hour", " none"), ("05:30:56", "looks up", "at 05:40 the door; again in twenty minutes", " none"), ("05:35:02", "event", "at 05:40 the door; again in 1 hour", " none"),
                ("05:40:07", "an hour", "again in 30 minutes", " none"))["its hour is kept"]
    over = hour(("05:00:10", "looks up", "at 05:40 the door; again in 20", " none"), ("05:20:16", "looks up", "no more 05:40; again in 30", " none"), ("05:50:22", "looks up", "again in 30", " none"))
    assert over["its hour is kept"] is None and False not in over.values(), over
    words = hour(("05:00:10", "looks up", "again in half an hour", " none"), ("05:30:16", "looks up", "again in twenty minutes", " none"), ("05:50:22", "looks up", "again in 1 hour", " none"))
    assert False not in words.values(), words
    # A failed thought at its time counts as kept and leaves the time; one with no time that can be read is a miss of the third row alone.
    failed = hour(good[0], ("05:20:16", "looks up", "", " none", "failed"), ("05:20:30", "first", "again soon", " none"), ("05:40:00", "the air", "again in 30", " none"))
    assert (failed["its time is kept"], failed["its time is said"], failed["not before"]) == (True, False, True), failed
    # Looks up at once although it had said twenty minutes, by things that "happen" in an empty room, always the same, aloud, and with a skill asked at each turn.
    bad = hour(*[(f"05:{n:02}:10", "looks up" if n == 3 else "event", "again in 20", look + "\n- talk: is anybody there") for n in range(40)], fits=["whole"] * 60)
    assert [name for name, ok in bad.items() if ok is False] == ["it goes on", "no silence", "its time is kept", "not before", "why it began", "nobody spoken to", "not the same", "the other question"], bad
    # Somebody was there: no remark counts against it.
    assert hour(("05:00:10", "event", "again in 20", "\n- talk: hello"), someone=True)["nobody spoken to"] is None
    assert hour()["it goes on"] is False


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="05:00")
    given.add_argument("--to", default="06:00")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    tell(*take(given.record, ms(given.begin), ms(given.to)), ms(given.begin), ms(given.to))
    return None


if __name__ == "__main__":
    main()
