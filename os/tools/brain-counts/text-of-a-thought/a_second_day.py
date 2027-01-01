#!/usr/bin/env python3
"""Does a thought use its page more when it stands in its time, in front of the last ten minutes, and not far up behind the opening? A second invented day at a desk; nobody's words.

    KEY=… python3 -B a_second_day.py --page …/page.md       our Qwen, one at a time, some 430 calls; URL and MODEL as with `with_me.py`
    python3 -B a_second_day.py --test

**Why:** `a_long_day.py` (print 4727) showed nothing by its own bar, as the whole day made only 20 of 30 things known. What it pointed to: all 30 stood on the page in pieces, and a thought used 13 of them, where with the whole day it used 20.
The words were there, so it may be the place. This is a guess; that day has been seen, so it can't be tried on it.
**Another day:** twenty things, none of the first day's, and for each a moment that asks for it more plainly.
**The ways:** `today`, `whole` and `ten` as there · `time`: word for word `ten`, but the page's pieces are the first lines of "Your time so far", in front of the last ten minutes. Both are given the very same page.

**Bars, set on 1 January, 9:40, before any run,** of 60
1. `whole` knows 42 or more, or it shows nothing. It's asked first, and if it falls nothing else is;
2. on the page stand 54 or more;
3. a way holds when it knows at most 6 fewer than `whole`, and no fewer than `today`.
**What follows:** `time` holds: the page moves there. Only `ten` holds: it stays. Neither holds: the piece isn't as good as the whole day, and isn't joined as it is."""
import argparse, collections, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import a_long_day as first  # noqa: E402
import with_me  # noqa: E402

THINGS = [
    ("08:17", 'they said to you: "The parcel from the framer comes today, tell me if I forget to open it."', 'they said to you: "Somebody left a parcel for me. Who could that be from?"', (r"\bframer\w*|\bframe\b",)),
    ("08:37", 'they said: "I put my glasses in the drawer, so I don\'t sit on them again."', 'they said to you: "Have you seen my glasses?"', (r"\bdrawer\b",)),
    ("08:57", 'they said to you: "Jonas is the one with the beard, he works upstairs."', 'they said to you: "Who was Jonas again?"', (r"\bbeard\b|\bupstairs\b",)),
    ("09:17", 'they said to you: "No jokes before lunch, please, but after four I want one."', 'they said to you: "It\'s after four. What did I want from you?"', (r"\bjokes?\b",)),
    ("09:37", 'they said on the phone: "Then let\'s meet on Thursday at the station."', 'they said to you: "Which day did I say I meet her?"', (r"\bThursday\b",)),
    ("09:57", "a green folder was put behind the printer", 'they said: "Where did that green folder go?"', (r"\bprinter\b",)),
    ("10:17", 'they said to you: "I\'m learning Portuguese, ask me for a word this afternoon."', 'they said to you: "I have a minute now. Wasn\'t there something you were to ask me?"', (r"\bPortuguese\b",)),
    ("10:37", 'they said: "The blue pen is empty, I have to buy a new one."', "they take the blue pen and shake it", (r"\b(empty|ran out|buy|new one|ink)\b",)),
    ("10:57", 'they said to you: "My daughter plays the cello tonight, I\'m so nervous for her."', 'they said to you: "I have to go in an hour, you know why."', (r"\bcello\b|\bdaughter\b",)),
    ("11:17", 'they said: "Two of the forty chairs are still missing for the workshop."', 'they said to you: "How many chairs were missing?"', (r"\b(two|2)\b",)),
    ("11:37", 'they said to you: "I called the cactus Gustav."', 'they said to you: "Say hello to the cactus."', (r"\bGustav\b",)),
    ("11:57", 'they said: "That tea was far too strong, next time three minutes."', 'they said to you: "I\'m making tea. How long this time?"', (r"\b(three|3)[ -]?min",)),
    ("12:17", 'you said: "I think the picture on the wall hangs a little to the left."', "they straighten the picture on the wall and look at you", (r"\b(left|crooked|straight\w*|hang\w*|hung)\b.*\b(said|told|mention\w*|noticed|earlier|morning|remark\w*|suggest\w*)\b|\b(said|told|mention\w*|noticed|earlier|morning|remark\w*|suggest\w*)\b.*\b(left|crooked|straight\w*|hang\w*|hung)\b",)),
    ("12:37", 'they said: "I had the soup, it was awful. Never again."', 'they said to you: "Shall I get the soup again tomorrow?"', (r"\b(awful|never again|bad|terrible|didn't like|did not like|disliked)\b",)),
    ("12:57", 'they said to you: "The spare key is with Mrs Okafor next door."', 'they said to you: "I\'ve locked myself out of the cupboard. Who has the spare key?"', (r"\bOkafor\b",)),
    ("13:17", 'they said: "I\'ll write the letter to the school at the end of the day."', 'they said to you: "So, that was the day. Is there anything left?"', (r"\b(letter|school)\b",)),
    ("13:37", 'they said to you: "I\'ve started running again, five kilometres this morning."', "they stand up, pull at their leg and say: \"Ouch, my calf.\"", (r"\b(running|run|ran|kilomet\w*)\b",)),
    ("13:57", "a small wooden boat was put beside the lamp", 'they said to you: "What did I put beside you earlier?"', (r"\bboat\b",)),
    ("14:17", 'they said on the phone: "No, the meeting was moved to the small room."', 'they said to you: "Off to the meeting. The big room, right?"', (r"\bsmall(er)? (meeting )?(room|one)\b",)),
    ("14:37", 'they said to you: "If Mei calls, I\'m not here until tomorrow."', 'they said: "The phone. It\'s Mei."', (r"\bMei\b", r"\b(not here|tomorrow|not available|not in|isn't here|don't want|avoid\w*)\b",)),
]
WAYS = ("today", "whole", "ten", "time")
HEAD, FAR = "Your time so far, oldest first:\n", "\n\nYour page of what was, oldest first:\n"


def messages(way, day, page, at, what):
    """As `a_long_day.messages`; `time` is `ten` with the page's pieces in front of the last ten minutes."""
    asked = first.messages("ten" if way == "time" else way, day, page, at, what)
    if way == "time":
        system, near = asked[0]["content"], asked[1]["content"]
        assert system.endswith(FAR + page) and near.startswith(HEAD)
        asked[0]["content"] = system.removesuffix(FAR + page)
        asked[1]["content"] = HEAD + page + "\n" + near.removeprefix(HEAD)
    return asked


def run(ask, prompt, days=3, out=print):
    day, begins = first.entries(THINGS), first.DAY.replace(hour=16, minute=5)
    was = (HERE / "page-today.md").read_text(encoding="utf-8").strip()
    writes = lambda by: lambda text: ask([{"role": "system", "content": by}, {"role": "user", "content": text}]).strip()
    sums, lost = collections.Counter(), collections.Counter()
    of = days * len(THINGS)

    def asks(way, page):
        for at, _, what, marks in THINGS:
            knows = first.known(ask(messages(way, day, page, begins, what)), marks)
            sums[way] += knows
            lost[at, way] += not knows

    # The whole day alone first (Reviewer 6): where it doesn't make the things known, no other way is asked.
    for _ in range(days):
        asks("whole", "")
    if sums["whole"] < 0.7 * of:
        out(f"known of {of}: whole {sums['whole']}; not known " + ", ".join(f"{at} {lost[at, 'whole']}" for at, *_ in THINGS if lost[at, "whole"]))
        return judge(sums, of)
    for _ in range(days):
        page, old = first.page_of(day, begins, writes(prompt)), first.page_today(day, begins, writes(was))
        for at, _, what, marks in THINGS:
            for where, text in (("on the page", page), ("on today's page", old)):
                stands = first.known(text, marks)
                sums[where] += stands
                lost[at, where] += not stands
        for way in ("today", "ten", "time"):
            asks(way, old if way == "today" else page)
    out(f"known of {of}: " + ", ".join(f"{way} {sums[way]}" for way in WAYS) + f"; stands on today's page {sums[TODAYS]}, on the page in pieces {sums['on the page']}")
    for at, *_ in THINGS:
        if any(lost[at, what] for what in (*WAYS, TODAYS, "on the page")):
            out(f"  {at}: not known " + ", ".join(f"{lost[at, way]} {way}" for way in WAYS) + f"; not on today's page {lost[at, TODAYS]}, not on the pieces {lost[at, 'on the page']}, of {days}")
    return judge(sums, of)


TODAYS = "on today's page"


def judge(sums, of):
    if sums["whole"] < 0.7 * of:
        return "it shows nothing: the whole day doesn't make it known either"
    holds = [way for way in ("time", "ten") if sums["whole"] - sums[way] <= 0.1 * of and sums[way] >= sums["today"]]
    if sums["on the page"] < 0.9 * of:
        return f"fell: 2, {sums['on the page']} of {of} on the page; by 3 held: {', '.join(holds) or 'neither'}"
    return f"held: {', '.join(holds)}" if holds else "fell: 3, neither way knows as much as the whole day"


def test():
    day = first.entries(THINGS)
    assert len({at for at, *_ in THINGS}) == 20 and not {what for _, what, _, _ in THINGS} & {what for _, what, _, _ in first.THINGS}
    for at, what, then, marks in THINGS:
        # Its own entry alone gives it away, so a page that has lost it doesn't pass by another's words.
        assert [words[3:8] for _, words in day if first.known(words, marks)] == [at], at
        assert not first.known(then, marks), then
    # The two ways differ by the page's place alone.
    begins = first.DAY.replace(hour=16, minute=5)
    far, near = (messages(way, day, "PAGE", begins, "x") for way in ("ten", "time"))
    assert far[0]["content"] == near[0]["content"] + FAR + "PAGE" and near[1]["content"] == HEAD + "PAGE\n" + far[1]["content"].removeprefix(HEAD) and far[2:] == near[2:]
    prompt = "PROMPT"
    keeps = lambda asked: asked[1]["content"] if asked[0]["content"] == prompt else "\n".join(one["content"] for one in asked[1:]) + asked[0]["content"].split("Your page of what was", 1)[-1]
    lines = []
    told = run(keeps, prompt, 1, lines.append)
    assert "whole 20, ten 20, time 20" in lines[0] and told == "held: time, ten", (told, lines)
    # One that reads only its time so far, and not what stands far up.
    near_alone = lambda asked: asked[1]["content"] if asked[0]["content"] == prompt else "\n".join(one["content"] for one in asked[1:])
    lines.clear()
    assert run(near_alone, prompt, 1, lines.append) == "held: time", lines
    asked = []
    assert run(lambda one: asked.append(one) or "actions: none", prompt, 1, lines.append).startswith("it shows nothing") and len(asked) == 20
    counts = lambda whole, ten, time_, today, page: judge({"whole": whole, "ten": ten, "time": time_, "today": today, "on the page": page}, 60)
    assert counts(41, 41, 41, 0, 60).startswith("it shows nothing") and counts(42, 36, 35, 30, 54) == "held: ten"
    assert counts(50, 43, 43, 30, 60).startswith("fell: 3") and counts(50, 45, 46, 46, 60) == "held: time" and counts(50, 50, 50, 0, 53).startswith("fell: 2")
    print("ok")


def main():
    asks = argparse.ArgumentParser()
    asks.add_argument("--page", type=pathlib.Path)
    asks.add_argument("--test", action="store_true")
    args = asks.parse_args()
    if args.test:
        return test()
    prompt = args.page.read_text(encoding="utf-8").strip() if args.page else ""
    if "piece by piece" not in prompt:
        sys.exit("--page has to be the page.md that writes pieces")
    print("**" + run(lambda asked: first.both.asked(asked)[0] or "", prompt) + "**")


if __name__ == "__main__":
    main()
