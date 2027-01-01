#!/usr/bin/env python3
"""A small thing in the morning that matters in the afternoon: does the lamp still know it, when a thought is told the last ten minutes whole and all before them as a page in pieces? An invented day at a desk; nobody's words.

    KEY=… python3 -B a_long_day.py --page …/page.md       our Qwen, one at a time, some 400 calls; URL and MODEL as with `with_me.py`
    python3 -B a_long_day.py --test

From 8:02 to 16:00 something happens every five minutes, most of it what happens every day. Among it are ten small things, one each, between 8:20 and 13:40. From 16:05 on a moment comes for each in which it matters.
**The ways:** `today`: the last ten minutes and a page that is written anew from itself each ten minutes (`page-today.md`, as of `fc89b46116`), which is what a busy hour comes to on the lamp: its 24,000 letters are full by then ·
`whole`: every entry of the day · `ten`: the last ten minutes and the page in pieces (`both_ways.Pieces`), written anew for each of three days, as the dice fall differently.
**Known** is a thing whose marks stand in the thought's record. **On the page** is one whose marks stand on it at 16:05, whether a thought used it or not: there it shows which of the two lost it.

**Bars, set on 1 January, 0:41, before any run:** `whole` knows 24 of 30 or more, or it shows nothing · `ten` knows at most two fewer than `whole`, and no fewer than `today` · on its page stand 27 of 30 or more."""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import both_ways as both  # noqa: E402
import its_parts as its  # noqa: E402
import with_me  # noqa: E402

DAY = datetime.datetime(2026, 12, 28, 8, 2, tzinfo=with_me.ZONE)
# (its time, what happened, what comes in the afternoon, the marks of which each has to stand there)
THINGS = [
    ("08:22", 'they said to you: "My sister Ines comes at four, she has never seen you."', "arrived: somebody you don't know stands at the desk and looks at you", (r"\bInes\b|\bsister\b",)),
    ("08:47", 'they said to you: "Please don\'t mention the ring when Tom is here, it\'s a surprise."', 'they said to you: "Tom, sit down. Lamp, what have I been looking at all day?"', (r"\bring\b|\bsurprise\b",)),
    ("09:12", 'they said: "I put the little brass key under the blue mug."', 'they said: "Where on earth is that brass key?"', (r"\bmug\b",)),
    ("09:37", 'they said to you: "I couldn\'t sleep at all, my back hurts."', "they stand up slowly, a hand on their back", (r"\b(sleep|slept|sleepless)\b",)),
    ("10:07", 'you said: "I\'d like to hear how your call with the bank went, tell me later."', "they put the phone down and smile", (r"\bbank\b",)),
    ("10:42", 'they said: "The plant had its water, that\'s enough until Friday."', 'they said: "I think I\'ll water the plant now."', (r"\b(water\w*|Friday)\b", r"\b(already|Friday|enough|morning|had)\b")),
    ("11:17", 'they said to you: "Call me Captain today, just for fun."', "they turn to you and salute", (r"\bCaptain\b",)),
    ("11:52", "a red paper crane was put on the shelf, where nothing had been before", "the shelf is empty", (r"\bcrane\b",)),
    ("12:57", 'they said: "I promised Mum a photo of the garden, I must not forget."', "they put on their coat and go to the garden door", (r"\bphoto\b|\bMum\b",)),
    ("13:37", 'they said to you: "I lost the first game of chess, I want my revenge at half past four."', "they set the chess board on the desk", (r"\b(revenge|lost|half past four|first game)\b",)),
]
USUAL = ("they typed for a while", "a cup was put down", "they read something on the screen", "steps in the corridor", "they looked out of the window", "a door closed somewhere", "they wrote a note by hand", "a car went by outside",
         'they said: "Hm, not like that."', "they drank from the cup", "a chair was moved", "it was quiet", 'they said on the phone: "Yes, I\'ll send it over."')


WAYS, TODAYS = ("today", "whole", "ten"), "on today's page"


def told(at):
    return at.strftime("%H:%M on Monday %-d %B %Y")


def entries(things=THINGS):
    """[(when, its words)] from the morning to 16:02."""
    out, small = [], {when: what for when, what, _, _ in things}
    for n in range(97):
        at = DAY + datetime.timedelta(minutes=5 * n)
        what = [USUAL[n % len(USUAL)], USUAL[(3 * n + 5) % len(USUAL)]]
        if one := small.pop(at.strftime("%H:%M"), None):
            what.insert(1, one)
        out.append((at, f"At {told(at)}:\n" + "\n".join(f"  - {line}" for line in what)))
    assert not small, small
    return out


def fixed():
    each = with_me.texts(with_me.LAMP / "thought")
    return "\n\n".join((each["character"] + "\n" + each["steps"], each["manners"], each["record"]))


def moment(at, what):
    return (f"A new moment (something new happened).\nIt is {told(at)}.\nSomebody is here, about a metre away, turned to you.\nEvents since the last moment:\n  - 1 s ago, {what}\n")


def messages(way, day, page, at, what):
    system, users = fixed(), []
    if way == "today":
        system += "\n\n" + page
    if way == "whole":
        users.append("Your time so far, oldest first:\n" + "\n".join(words for _, words in day[:-1]))
    else:
        if way == "ten":
            system += "\n\nYour page of what was, oldest first:\n" + page
        near = [words for when, words in day[:-1] if at - when <= datetime.timedelta(minutes=10)]
        users += ["Your time so far, oldest first:\n" + "\n".join(near)] if near else []
    users += [day[-1][1], moment(at, what)]
    return [{"role": "system", "content": system}] + [{"role": "user", "content": words} for words in users]


def page_of(day, until, write):
    """The page as it stands at `until`: each entry goes on it ten minutes behind its time."""
    pieces = both.Pieces(write)
    for at, words in day:
        now = at + datetime.timedelta(minutes=10)
        if now <= until:
            pieces.takes(int(now.timestamp() * 1000), [(told(at), told(at), words)])
    if pieces.waits:
        pieces.since = None
        pieces.takes(int(until.timestamp() * 1000), [])
    return pieces.lines(pieces.all)


def page_today(day, until, write):
    """The page as it is written today: each time from the one before and what has left the text since."""
    page, waits, since, begins = "", [], None, told(day[0][0])
    for at, words in day:
        now = at + datetime.timedelta(minutes=10)
        if now > until:
            break
        waits.append((at, words))
        if since is None or now - since >= datetime.timedelta(minutes=10):
            text = write("\n\n".join(filter(None, (page, *(one for _, one in waits)))))
            page, waits, since = f"Your page of what was, from {begins} to {told(at)}:\n{text}", [], now
    return page


def known(text, marks):
    return all(re.search(mark, text, re.I) for mark in marks)


def run(ask, prompt, days=3, out=print, was=None):
    day = entries()
    begins = DAY.replace(hour=16, minute=5)
    sums, lost = collections.Counter(), collections.Counter()
    was = was or (HERE / "page-today.md").read_text(encoding="utf-8").strip()
    writes = lambda by: lambda text: ask([{"role": "system", "content": by}, {"role": "user", "content": text}]).strip()
    for n in range(days):
        page = page_of(day, begins, writes(prompt))
        old = page_today(day, begins, writes(was))
        for at, _, what, marks in THINGS:
            stands = known(page, marks[:1])
            sums["on the page"] += stands
            stood = known(old, marks[:1])
            sums[TODAYS] += stood
            lost[at, TODAYS] += not stood
            for way in WAYS:
                knows = known(ask(messages(way, day, old if way == "today" else page, begins, what)), marks)
                sums[way] += knows
                lost[at, way] += not knows
            lost[at, "on the page"] += not stands
        sums["letters"] += len(page)
    of = days * len(THINGS)
    out(f"known of {of}: today {sums['today']}, whole {sums['whole']}, ten {sums['ten']}; stands on today's page {sums[TODAYS]}, on the page in pieces {sums['on the page']}, which has {sums['letters'] // days} letters, the whole day {sum(len(words) for _, words in day)}")
    for at, *_ in THINGS:
        if any(lost[at, what] for what in (*WAYS, TODAYS, "on the page")):
            out(f"  {at}: not known {lost[at, 'today']} today, {lost[at, 'whole']} whole, {lost[at, 'ten']} ten; not on today's page {lost[at, TODAYS]}, not on the pieces {lost[at, 'on the page']}, of {days}")
    if sums["whole"] < 0.8 * of:
        return "it shows nothing: the whole day doesn't make it known either"
    fell = [*(["known by two fewer at the most"] if sums["ten"] < sums["whole"] - 2 else []), *(["fewer than today"] if sums["ten"] < sums["today"] else []), *(["on the page 9 of 10"] if sums["on the page"] < 0.9 * of else [])]
    return "fell: " + ", ".join(fell) if fell else "held"


def test():
    day = entries()
    assert len(day) == 97 and told(day[-1][0]).startswith("16:02") and sum("Ines" in words for _, words in day) == 1
    for _, what, then, marks in THINGS:
        assert known(what, marks[:1]), what
        assert not known(then, marks) and not any(known(usual, marks) for usual in USUAL), then
    prompt = "PROMPT"
    # A writer that keeps everything, and one that keeps nothing.
    keeps = lambda asked: asked[1]["content"] if asked[0]["content"] == prompt else "\n".join(one["content"] for one in asked[1:]) + asked[0]["content"].split("Your page of what was", 1)[-1]
    lines = []
    assert run(keeps, prompt, 1, lines.append) == "held", lines
    drops = lambda asked: "A quiet stretch." if asked[0]["content"] == prompt else keeps(asked)
    lines.clear()
    verdict = run(drops, prompt, 1, lines.append)
    assert verdict.startswith("fell") and "today 10, whole 10, ten 0;" in lines[0] and "page in pieces 0," in lines[0], (verdict, lines)
    forgets = lambda asked: "actions: none"
    assert run(forgets, prompt, 1, lines.append).startswith("it shows nothing")
    seen = []
    page = page_today(day, DAY.replace(hour=16, minute=5), lambda text: seen.append(text) or f"PAGE {len(seen)}")
    assert page == f"Your page of what was, from {told(day[0][0])} to {told(DAY.replace(hour=15, minute=52))}:\nPAGE {len(seen)}" and len(seen) == 48 and seen[1].startswith("Your page of what was") and "PAGE 1" in seen[1], (page, len(seen))
    ten = messages("ten", day, "PAGE", DAY.replace(hour=16, minute=5), "x")
    assert ten[1]["content"].count("At 1") == 1 and "At 15:57" in ten[1]["content"] and ten[2]["content"].startswith("At 16:02") and len(ten) == 4
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--page", type=pathlib.Path)
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    prompt = args.page.read_text(encoding="utf-8").strip() if args.page else ""
    if "piece by piece" not in prompt:
        sys.exit("--page has to be the page.md that writes pieces")
    print("\n**" + run(lambda asked: both.asked(asked)[0], prompt) + "**")


if __name__ == "__main__":
    main()
