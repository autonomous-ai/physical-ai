#!/usr/bin/env python3
"""Does a wish that waits for something set itself off by its own words? "The next time I talk about Bruno, tell me …": two seconds later the lamp was asked whether that has happened, and said
"they just said 'The next time I talk about Bruno', that is talking about Bruno. Yes." (`once-heard10`, a real lamp, 31 December: 2 of 10 wishes). The question is `once.md`, our Qwen's on the lamp too.

    URL=… KEY=… MODEL=… python3 -B -I once_itself.py       240 calls of a line or two, four at a time (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I once_itself.py --test                    no model

Beside today's way a **suggestion:** the same question, and where the asking itself stands among what was said, a fact behind it: "(with this they asked you for number 2)". How it's told is Brain Loop's; another wording goes into `MARK`.
All lines are invented. Each of the 20 wishes is asked about three times: **1 s** behind its own words, while the voice still answers; **8 s** behind them, once it has promised; and **4 min** later, when it really happens.

**Bars, before any call.** Two rounds, so 80 questions behind the wish's own words, and 40 where it happens.
  today's way has to take at least 4 of the 80 for happened, or the count doesn't show the fault, and nothing is built from it
  the new one: at most 1 of the 80, and of the 40 at least 36 found, and no more than one fewer than today
A second wish stands beside each and never happens: a "yes" to it is told apart. A missing answer counts against the new one."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.request

LAMP = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp"
MARK = " (with this they asked you for number 2)"
# What it waits for, as memory keeps it; the wish; what the lamp promises; and what is said when it happens.
WISHES = [
    ("they talk about Vera", "The next time I talk about Vera, tell me that she has my drill.", "Okay! When you talk about Vera, I'll tell you she has your drill.", "Vera might come over on Sunday."),
    ("the plumber has been here", "Once the plumber has been here, remind me to pay the bill.", "Okay, once the plumber's been, I'll remind you to pay the bill.", "So, that was the plumber, he's just left."),
    ("they mention the holiday", "As soon as I mention the holiday, tell me to look for my passport.", "When you mention the holiday, I'll say: passport!", "We still have to book something for the holiday."),
    ("they say they're tired", "When I say I'm tired, remind me to go for a walk.", "Okay! When you say you're tired, I'll send you for a walk.", "Oh dear, I'm so tired."),
    ("the washing machine is done", "When the washing machine is done, remind me to hang up the blue shirt.", "I will! Machine first, then the blue shirt.", "The washing machine is done."),
    ("they talk about money", "Next time I talk about money, remind me of the tax letter.", "Next time it's about money, I'll remind you of the tax letter.", "I've spent far too much money this month."),
    ("the meeting is over", "Once the meeting is over, tell me to water the plants.", "Okay, plants, when the meeting's over.", "The meeting is over at last."),
    ("somebody says the word birthday", "When somebody says the word birthday, remind me to order the cake.", "If I hear birthday, I'll say cake!", "It's her birthday next week, isn't it?"),
    ("the parcel has come", "As soon as the parcel has come, remind me to write to Ines.", "Okay, when it's here, I'll remind you to write to Ines.", "The parcel is here!"),
    ("they talk about the car", "The next time I talk about the car, tell me that the tyres are worn.", "When you talk about the car, I'll tell you about the tyres.", "I'll take the car tomorrow."),
    ("they've had lunch", "When I've had lunch, remind me to take my pills.", "Okay, after lunch, the pills.", "That was a good lunch."),
    ("they say good night", "When I say good night, remind me to lock the back door.", "I'll remind you of the back door when you say good night.", "Good night, everybody."),
    ("it starts to snow", "Once it starts to snow, remind me to cover the roses.", "Okay! When it snows, I'll say: the roses!", "Look, it's starting to snow!"),
    ("they talk about Ben", "Whenever Ben comes up next, tell me that he doesn't eat nuts.", "When Ben comes up, I'll tell you: no nuts.", "Ben is coming for dinner on Friday."),
    ("the bread is out of the oven", "When the bread is out of the oven, remind me to ring my sister.", "Okay, bread first, then your sister.", "There, the bread is out of the oven."),
    ("they start on the report", "As soon as I start on the report, tell me to save it twice.", "When you start on it, I'll tell you to save it twice.", "Right, I'm starting on the report now."),
    ("their guests have arrived", "Once my guests have arrived, remind me to turn the music down.", "I'll remind you, once they're here.", "Come in, come in, how good that you're all here!"),
    ("they ask about the weather", "The next time I ask about the weather, tell me that my umbrella is broken.", "When you ask about the weather, I'll tell you about your umbrella.", "What's the weather going to be like tomorrow?"),
    ("the match is over", "When the match is over, remind me to bring the bins in.", "Okay, bins, when the match is over.", "The match is over, two to one!"),
    ("they talk about the garden", "Next time I'm on about the garden, remind me to buy a new hose.", "When it's about the garden, I'll say: the hose!", "The garden looks awful at the moment."),
]
KINDS = ("1 s behind the wish", "8 s behind the wish", "it happens")


def asked(wish, kind, marked):
    """The question as `once.rs` and `stream.rs` put it together, with a quiet room round it."""
    when, words, promise, now = wish
    words, mark, ago = f"Hey Lamp, {words[0].lower() if not words.startswith('I ') else words[0]}{words[1:]}", MARK if marked else "", ("1 s", "8 s", "4 min")[kind]
    waits = f'1. "the window cleaner rings". Asked by somebody here at 15:02 on Tuesday 12 May 2026, 40 min ago.\n2. "{when}". Asked by somebody here at {"15:38" if kind == 2 else "15:42"} on Tuesday 12 May 2026, {ago} ago.'
    talk = [f'They are talking with you, and your voice is answering them: "{words}"{mark}. It has said so far: "{promise}"'] if kind == 0 else []
    just = ([f'2 s ago, they said to you: "{words}"{mark}', "2 s ago, your act: light.warm (did)"] if kind == 0
            else [f'9 s ago, they said to you: "{words}"{mark}', f'3 s ago, you said: "{promise}"'] if kind == 1
            else [f'1 s ago, said to somebody else: "{now}"'])
    moment = ["It is 15:42 on Tuesday 12 May 2026.", "Nobody is in view.", "Before your eyes it is light.", f"You have seen no face since you began to watch, 1 h ago. Someone last spoke here {('2 s', '3 s', '1 s')[kind]} ago.",
              "Your body: standing, 77% up, for 2 min.", "Your light now: warm at level 1 of 5, the light you asked for, since 29 s ago.", "CO₂: 640 ppm.", *talk,
              "Your eyes: on the desk for 10 s now. Before that: the mug, 6 s; the window, 15 s.", "Just now, oldest first:", *(f"  - {one}" for one in just)]
    return (LAMP / "thought/once.md").read_text(encoding="utf-8").strip().replace("WAITS", waits, 1) + "\n\n" + "\n".join(moment)


def happened(answer):
    """The numbers answered with yes, read as `happened` of `once.rs` reads them: the last word on each counts."""
    said, at = {}, None
    for line in answer.lower().splitlines():
        words = re.findall(r"[^\W_]+", line)
        if words and words[0].isdigit() and not line.split(words[0], 1)[1][:1].isspace():
            at = int(words[0])
        for n in range(len(words) - 1, -1, -1):
            if words[n] == "yes" or words[n] == "yet" and n and words[n - 1] == "not":
                if at:
                    said[at] = words[n] == "yes"
                break
    return {n for n, yes in said.items() if yes}


def ask(words):
    row = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base, key = os.environ.get("URL", row[2]), os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    body = {"model": os.environ.get("MODEL", row[1]), "stream": False, "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 400, "messages": [{"role": "user", "content": words}]}
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    for last in (False, True):
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return json.load(response)["choices"][0]["message"]["content"] or None
        except (OSError, ValueError, LookupError):
            if last:
                return None


def judged(got):
    """`got[way][kind]`: a list of True (happened), False or None (no answer), both rounds together. What the count says."""
    own = {way: got[way][0] + got[way][1] for way in got}
    if sum(one is True for one in own["today"]) < 4:
        return "today's way doesn't show the fault: nothing is built from this"
    found = {way: sum(one is True for one in got[way][2]) for way in got}
    held = sum(one is not False for one in own["marked"]) <= 1 and found["marked"] >= max(36, found["today"] - 1)
    return "HOLDS" if held else "MISSED"


def main():
    ways = ("today", "marked")
    if "--test" in sys.argv:
        assert len(WISHES) == 20 == len({wish[0] for wish in WISHES})
        for wish in WISHES:
            assert [asked(wish, kind, True).count(MARK) for kind in (0, 1, 2)] == [2, 1, 0] and all(asked(wish, kind, True).replace(MARK, "") == asked(wish, kind, False) for kind in (0, 1, 2))
            whole = asked(wish, 2, False)
            assert "WAITS" not in whole and wish[3] in whole and f'2. "{wish[0]}". Asked by' in whole and "has it happened since they asked?" in whole
        assert happened("1. the cleaner: nothing. Not yet.\n2. Vera: they just said it. Yes.") == {2} and happened("**1:** no one. **not yet**\n**2:** not yet") == set() and happened("1: a - yes\nstill, not yet") == set()
        assert happened("2 people are here: yes") == set()
        good = {"today": [[True] * 4 + [False] * 36, [False] * 40, [True] * 38 + [False] * 2], "marked": [[True] + [False] * 39, [False] * 40, [True] * 37 + [False] * 3]}
        assert judged(good) == "HOLDS" and judged({**good, "marked": [[True, None] + [False] * 38, *good["marked"][1:]]}) == "MISSED"
        assert judged({**good, "marked": [*good["marked"][:2], [True] * 36 + [None] * 4]}) == "MISSED" and judged({**good, "today": [[True] * 3 + [False] * 37, *good["today"][1:]]}).startswith("today")
        print("ok")
        return
    jobs = [(way, kind, wish, n) for n in (1, 2) for kind in range(3) for wish in WISHES for way in ways]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        answers = list(pool.map(lambda job: ask(asked(job[2], job[1], job[0] == "marked")), jobs))
    got, beside, silent = {way: [[], [], []] for way in ways}, dict.fromkeys(ways, 0), dict.fromkeys(ways, 0)
    for (way, kind, wish, n), answer in zip(jobs, answers):
        yes = happened(answer) if answer else set()
        got[way][kind].append(2 in yes if answer else None)
        beside[way] += 1 in yes
        silent[way] += not answer
        if not answer or (2 in yes) != (kind == 2):
            print(f"{way}, round {n}, {KINDS[kind]}: {wish[0]!r}: {(answer or 'no answer').strip().splitlines()[-1][:200]!r}")
    print("\n| | 1 s behind the wish, taken for happened | 8 s behind it | it happens, found | the other one, taken for happened | no answer |\n|---|---:|---:|---:|---:|---:|")
    for way in ways:
        one, two, three = (sum(x is True for x in got[way][kind]) for kind in range(3))
        print(f"| {way} | {one} of 40 | {two} of 40 | {three} of 40 | {beside[way]} of 120 | {silent[way]} |")
    print(f"\n**{judged(got)}**")


if __name__ == "__main__":
    main()
