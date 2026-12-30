#!/usr/bin/env python3
"""Does a wish that waits for something set itself off by its own words? "The next time I talk about Bruno, tell me …": two seconds later the lamp was asked whether that has happened, and said
"they just said 'The next time I talk about Bruno', that is talking about Bruno. Yes." (`once-heard10`, a real lamp, 31 December: 2 of 10 wishes). The question is `once.md`, our Qwen's on the lamp too.

    URL=… KEY=… MODEL=… python3 -B -I once_itself.py       344 calls of a line or two, four at a time, some two minutes (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I once_itself.py --test                    no model

**What the program knows and doesn't say:** when memory took the wish on. `marked` is today's question with that at its place among what has just happened, as `once.rs` (`taken_on`) tells it: no line left out, no call more.
All lines are invented. Each of the 20 wishes is asked about
- **1 s** behind its own words, while the voice still answers, so that they stand there twice, and **8 s** behind them, once it has promised. "Not yet" is right
- **soon:** it really happens 25 s behind the asking, which still stands above it. "Yes" is right. *Whether the new line hides what comes*
- **other** (ten of them): something else happens then. "Not yet" is right
and beside them
- **seen** 8: it happens soon and nobody says it: the lamp sees them back, the music has stopped. That stands *above* the asking. "Yes" is right
- **two** 8: the sentence that asks for number 2 is what number 1 of yesterday waits for. "Yes" for 1 and "not yet" for 2 is right

**Bars, before any call.** Two rounds, so 80 questions behind the wish's own words.
  today's way has to take at least 4 of the 80 for happened, or the count doesn't show the fault, and nothing is built from it
  the new one: at most 1 of the 80 · soon at least 36 of 40 · in soon, seen and two no more than one fewer right than today · other at most 1 of 20
In `soon`, `other` and the first two a second wish stands beside each and never happens: a "yes" to it is told apart. A missing answer counts against the new one, so a run with many of them reads "MISSED" and is asked again."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.request

LAMP = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp"
MARK = "you were asked to wait for number 2: what they said up to here was the asking, and not number 2 itself"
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
# What happens in place of the first ten of WISHES.
OTHER = ["Ines might come over on Sunday.", "So, that was the neighbour, he's just left.", "We still have to book something for the dentist.", "Oh dear, I'm so hungry.", "The coffee is done.", "I've spent far too much time on this.",
         "The meeting goes on till five.", "It's her last day next week, isn't it?", "The parcel should be here by now.", "I'll take the train tomorrow."]
# As WISHES, with what stands above the list in place of a line said: behind the wish's own line, or among the facts.
SEEN = [
    ("they're back", "When I'm back, remind me to call the bank.", "Okay, when you're back, the bank.", " Since then you had not seen them for 22 s, and see them again.", "Somebody here is in front of you, for 2 s now."),
    ("they come back in", "I'm just fetching a tea. When I come back in, ask me about the report.", "Sure, I'll ask you when you're back.", " Since then you had not seen them for 24 s, and see them again.", "Somebody here is in front of you, for 3 s now."),
    ("the music stops", "When the music stops, remind me to feed the cat.", "Okay, when it stops, the cat.", "", "Music was playing here, and stopped 3 s ago."),
    ("this song is over", "When this song is over, tell me to go to bed.", "I will! One more song, then bed.", "", "Music was playing here, and stopped 2 s ago."),
    ("they pick up a book", "When I pick up a book, tell me to put on my glasses.", "Book, then glasses. Okay!", "", "What you saw before, 2 s ago: \"Somebody sits at the desk and holds an open book in both hands.\""),
    ("they drink something", "As soon as I drink something, remind me of my tablet.", "Okay, with your next sip.", "", "What you saw before, 2 s ago: \"Somebody at the desk drinks water from a glass.\""),
    ("somebody else is here", "When somebody else is here, tell me to offer them a coffee.", "When there's company, I'll say: coffee!", "", "Two people are in front of you: somebody here, for 6 min, and somebody you don't know, for 3 s."),
    ("they've put their coat on", "When I've put my coat on, remind me of my keys.", "Coat, then keys. I've got it.", "", "What you saw before, 1 s ago: \"Somebody stands beside the desk with a coat on and a bag in one hand.\""),
]
# What number 1 waits for since yesterday, then as WISHES without the last.
TWO = [
    ("they talk about their sister", "she has called", "My sister is going to call. When she has called, remind me of the key.", "Okay, when she's called, the key."),
    ("they mention the garden", "they're back inside", "I'll go to the garden now. When I'm back inside, remind me to wash my hands.", "Okay, hands, when you're back."),
    ("somebody mentions lunch", "they've eaten", "I'm having lunch in a minute. When I've eaten, remind me of my pills.", "Enjoy! Then the pills."),
    ("they talk about Bruno", "Bruno rings the bell", "Bruno is coming over. When he rings the bell, tell me to get the ladder.", "Okay, when he rings."),
    ("they talk about the car", "they take the car key", "The car needs petrol. When I take the key, remind me of that.", "Key, then petrol. Okay!"),
    ("they say they're tired", "they've had their coffee", "I'm so tired. When I've had my coffee, ask me about the report.", "Okay, coffee first."),
    ("Paul's name comes up", "Paul writes to them", "Paul still owes me an answer. When he writes to me, tell me to ring Ines.", "When he writes, I'll tell you."),
    ("they complain about the printer", "the printer works again", "This printer drives me mad. When it works again, tell me to print the tickets.", "Poor you! I'll remind you."),
]
OWN_1, OWN_8, SOON, NOT_IT, SEES, BOTH = KINDS = ("1 s behind", "8 s behind", "soon", "other", "seen", "two")
CASES = {OWN_1: WISHES, OWN_8: WISHES, SOON: WISHES, NOT_IT: [(*wish[:3], other) for wish, other in zip(WISHES, OTHER)], SEES: SEEN, BOTH: TWO}
RIGHT = {kind: {OWN_1: set(), OWN_8: set(), NOT_IT: set(), BOTH: {1}}.get(kind, {2}) for kind in KINDS}
WAYS, ROUNDS = ("today", "marked"), 2


def asked(case, kind, marked):
    """The question as `once.rs` and `stream.rs` put it together, with a quiet room round it."""
    first = f'"{case[0]}". Asked by somebody here at 10:05 on Monday 11 May 2026, 29 h ago.' if kind == BOTH else '"the window cleaner rings". Asked by somebody here at 15:02 on Tuesday 12 May 2026, 40 min ago.'
    when, words, promise, *rest = case[1:] if kind == BOTH else case
    words = f"Hey Lamp, {words[0].lower() if not re.match(r'I\b|My sister|Bruno|Paul', words) else words[0]}{words[1:]}"
    # How long ago they asked it; memory has it a second later.
    ago = {OWN_1: 2, OWN_8: 9, BOTH: 5}.get(kind, 26)
    since = rest[0] if kind == SEES else ""
    waits = f'1. {first}\n2. "{when}". Asked by somebody here at 15:42 on Tuesday 12 May 2026, {ago - 1} s ago.{since}'
    talk = [f'They are talking with you, and your voice is answering them: "{words}". It has said so far: "{promise}"'] if kind == OWN_1 else []
    just = [f'{ago} s ago, they said to you: "{words}"', *([f"{ago - 1} s ago, {MARK}"] if marked else [])]
    just += ["1 s ago, your act: light.warm (did)"] if kind == OWN_1 else [f'{ago - 3} s ago, you said: "{promise}"']
    just += [f'1 s ago, heard in the room: "{rest[0]}"'] if kind in (SOON, NOT_IT) else []
    moment = ["It is 15:42 on Tuesday 12 May 2026.", *([rest[1]] if kind == SEES else ["Nobody is in view."]), "Before your eyes it is light.",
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


def jobs():
    return [(way, kind, n, again) for again in range(ROUNDS) for kind in KINDS for n in range(len(CASES[kind])) for way in WAYS]


def right(kind, yes):
    """Whether the numbers said to have happened, `yes`, are right; none for no answer. Of number 1 only where it counts."""
    return yes is not None and (yes & {1, 2} if kind == BOTH else yes & {2}) == RIGHT[kind]


def counts(got):
    return {way: {kind: sum(right(kind, got[job]) for job in got if job[:2] == (way, kind)) for kind in KINDS} for way in WAYS}


def judged(got):
    """`got`: {job: the numbers said to have happened, or none for no answer}."""
    early = sum(2 in (got[job] or ()) for job in got if job[0] == "today" and job[1] in (OWN_1, OWN_8))
    if early < 4:
        return "today's way doesn't show the fault: nothing is built from this"
    all_ = counts(got)
    today, marked = all_["today"], all_["marked"]
    held = marked[OWN_1] + marked[OWN_8] >= 79 and marked[NOT_IT] >= 19 and all(marked[kind] >= max(least, today[kind] - 1) for kind, least in ((SOON, 36), (SEES, 0), (BOTH, 0)))
    return "HOLDS" if held else "MISSED"


def test():
    assert [len(CASES[kind]) for kind in KINDS] == [20, 20, 20, 10, 8, 8] and len(jobs()) == 344 and len({wish[0] for wish in WISHES}) == 20
    # The program's own words, so that what is counted is what the lamp would be told.
    source = re.sub(r"\s+", " ", (LAMP.parents[2] / "crates/thought/src/once.rs").read_text(encoding="utf-8"))
    assert MARK.replace("number 2", "number {n}") in source
    for kind in KINDS:
        for case in CASES[kind]:
            today, marked = asked(case, kind, False), asked(case, kind, True)
            line = next(one for one in marked.splitlines() if MARK in one)
            assert marked.replace(line + "\n", "") == today and "WAITS" not in today and today.count("they said to you") == 1, today
            asking = next(n for n, one in enumerate(marked.splitlines()) if "they said to you" in one)
            assert marked.splitlines()[asking + 1] == line
            times = [int(found) for found in re.findall(r"^  - (\d+) s ago", marked, re.M)]
            assert times == sorted(times, reverse=True) and times[-1] >= 1, marked
    assert happened("1. the cleaner: nothing. Not yet.\n2. Vera: they just said it. Yes.") == {2} and happened("**1:** no one. **not yet**\n**2:** not yet") == set() and happened("1: a - yes\nstill, not yet") == set()
    assert happened("2 people are here: yes") == set()
    good = {job: {2} if job[0] == "today" and job[1] == OWN_1 and job[2] < 2 else RIGHT[job[1]] for job in jobs()}

    def play(kind, many, said, way="marked"):
        at = [job for job in jobs() if job[:2] == (way, kind)][:many]
        return judged({**good, **{job: said for job in at}})
    assert judged(good) == play(OWN_1, 1, {2}) == play(SOON, 1, set()) == play(SEES, 1, set()) == play(BOTH, 1, {1, 2}) == play(NOT_IT, 1, {2}) == play(SOON, 40, {1, 2}) == "HOLDS"
    assert play(OWN_8, 2, {2}) == play(OWN_1, 2, None) == play(SOON, 2, set()) == play(SEES, 2, None) == play(BOTH, 2, set()) == play(NOT_IT, 2, {2}) == "MISSED"
    # Where today finds fewer, the new one still has to reach its own bar.
    assert judged({**good, **{(way, SOON, n, 0): set() for way in WAYS for n in range(5)}}) == "MISSED"
    assert play(OWN_1, 40, set(), "today").startswith("today")
    print("ok,", len(jobs()), "calls")


def main():
    if "--test" in sys.argv:
        return test()
    all_ = jobs()
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        answers = list(pool.map(lambda job: ask(asked(CASES[job[1]][job[2]], job[1], job[0] == "marked")), all_))
    got = {job: happened(answer) if answer else None for job, answer in zip(all_, answers)}
    for (way, kind, n, again), answer in zip(all_, answers):
        if not right(kind, got[way, kind, n, again]):
            print(f"{way}, round {again + 1}, {kind}: {CASES[kind][n][1 if kind == BOTH else 0]!r}: {(answer or 'no answer').strip()[-260:]!r}")
    table = counts(got)
    print("\n| right | " + " | ".join(KINDS) + " | the other wish, taken for happened | no answer |\n|---|" + "---:|" * (len(KINDS) + 2))
    print("| of | " + " | ".join(str(ROUNDS * len(CASES[kind])) for kind in KINDS) + " | | |")
    for way in WAYS:
        mine = [job for job in all_ if job[0] == way]
        beside = sum(1 in (got[job] or ()) for job in mine if job[1] != BOTH)
        print(f"| {way} | " + " | ".join(str(table[way][kind]) for kind in KINDS) + f" | {beside} | {sum(got[job] is None for job in mine)} |")
    print(f"\n**{judged(got)}**")


if __name__ == "__main__":
    main()
