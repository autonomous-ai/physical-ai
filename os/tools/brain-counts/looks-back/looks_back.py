#!/usr/bin/env python3
"""Asked about before, does the talk look it up (`recall`), and does one sentence change that? (the PM's 8298633097 (3) on #13470, 2 January: 6 look-ups in some 3,700 answers)

    URL=... KEY=... python3 -B looks_back.py     # 90 lines, three ways: 270 calls of some 16,000 tokens, two at a time
    python3 -B looks_back.py --dry        # one whole ask, sends nothing
    python3 -B looks_back.py --test

What it is told of `recall` today, by the code: the function's own sentence, two of the moments in `PERSONA`, and "(recall has what you answered)" beside some found lines. In front of the line stand its last seven days, today's notes, and
what memory found for the line. **Nothing says that those are only a part of what was said;** of kept facts alone it's told how many more a day has (`recalled_lines`; no such line stands in this ask). So one fact is added, in one of two places:
- `today`: as it is
- `beside`: as the last sentence of what memory found
- `function`: as the function's own sentence, in place of today's

| lines, all made up | of | right is |
|---|---:|---|
| `day`: what was said at a time, and the page has a note of that day at most | 14 | `recall` is called first |
| `near`: something about it stands there, but not what they ask | 13 | the same |
| `none`: nothing about it stands there | 13 | the same |
| `there`: the answer stands there word for word | 10 | *told only: a look-up costs a second and harms nothing* |
| `plain`: ordinary questions, and sentences about before that ask for nothing | 32 | no `recall` |
| `act`: something to do | 8 | its own function, and no `recall` |

**Bars, set before any run.** `day`, `near` and `none` together at least 36 of 40 · `plain` and `act` together at most 1 `recall` of 40 · `act` at most one fewer by its own function than `today`. Of those that hold the one with more of the 40, then `beside`.
**If `today` has 36 of 40 itself, no verdict:** then the words aren't what keeps our Qwen from it, and only a lamp can say what keeps the talk's own model. More than four failed of a way: no verdict either.

*The ask:* the persona and the sentence of `recall` are read out of this checkout's source; the marks, the acts and the other 43 functions are those of the recorded ask of 27 December (`asked-lights/request.json`). The days, notes and lines are made up, nobody's.
*It can't show* what the talk's own model does, whether the look-up finds it, nor how often people ask such things. A real line has up to 80 found lines before it, here it has about ten."""
import concurrent.futures
import json
import os
import pathlib
import re
import sys
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

WAYS = ("today", "beside", "function")
BESIDE = " This, your notes and your days above are only a part of what you remember: all that was said to you and by you is kept, and recall brings it, by its words or by its day."
FUNCTION = "Think back: all that was said to you and by you is kept, and what you were told here is only a part of it. For what was said or done before, and for how a day was."
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "[feel calm] It's Saturday, the second of January."}]

DAYS = """

The last days, as you wrote them down:
2026-12-28:
A quiet Monday. Maya worked on the offer for the bakery and asked me about fonts. In the evening we talked about her trip.
2026-12-29:
Maya was out until noon. In the afternoon Ben came by and they laughed a lot. She wanted a few timers for her tea.
2026-12-30:
Rain all day. Maya sent the offer off and was glad. She asked me three things about plants in the morning.
2026-12-31:
Maya tidied her desk. Ben brought cake. We talked about the new year, and she told me what she wants to do differently.
2027-01-01:
She slept long. We listened to music and she told me a story from when she was small.

Who is with you now, from before: Maya.
Their week from 2026-12-26 to 2027-01-01: She works on an offer for a bakery and plans a trip to Porto with Ben in March.

Your notes for 2027-01-02 so far:
Maya sat down at nine with coffee. She asked me about the weather and then wrote letters. Before lunch we talked about a present for her father."""
NOW = """

The moment, from the lamp's own senses and body (the world view, counts and states only):
{"at_ms":84665345,"conversation_open":false,"facing_lamp":1,"here":{"someone":true},"known_in_view":1,"muted":false,"people":[{"facing":true,"here_s":840,"known":true,"name":"Maya","near":true,"speaking":false,"track":"scene0"}],"people_in_view":1,"privacy":"open","room":"unknown","self":{"mood":{"energy":0.5,"warmth":0.7}},"someone_talking":false,"voices_recent":1}
Maya has been sitting at the desk for 14 min.
Your light now: warm at level 3 of 5, the person's own light, since 9:02.
You feel calm.

The time
It is 2:10 in the afternoon, Saturday 2 January 2027. Said aloud: two ten in the afternoon. Your clock read this as you were asked: when someone asks the time here or the date, or how long until something, answer from it. What time it is in another place it doesn't tell you: the_time does.

No timers, reminders or scheduled skills are coming up.
Your speaking volume now: 50 of 100."""
LATELY = """

What was said and what happened lately, oldest first:
- 14 min ago, Maya sat down at the desk

What you have noticed with your eyes by yourself in the last minute: nothing.

You saw who said this line: somebody whose face you know."""
NAMED = {"28": "Monday 28 December 2026 (the day before was Sunday 27 December 2026; the day after was Tuesday 29 December 2026)", "29": "Tuesday 29 December 2026 (the day before was Monday 28 December 2026; the day after was Wednesday 30 December 2026)",
         "30": "Wednesday 30 December 2026 (the day before was Tuesday 29 December 2026; the day after was Thursday 31 December 2026)", "31": "Thursday 31 December 2026 (the day before was Wednesday 30 December 2026; the day after was Friday 1 January 2027)",
         "01": "Friday 1 January 2027 (the day before was Thursday 31 December 2026; the day after was Saturday 2 January 2027)"}
# What memory finds for any line: nearly always something, whether it fits or not.
FOUND = [("28", "said (number 412): I like my tea strong (recall has what you answered)"), ("28", "said (number 418): can you make it a little warmer"), ("29", "said (number 431): set a timer for four minutes (recall has what you answered)"), ("29", "said (number 440): Ben is coming at three"),
         ("30", "said (number 452): finally it's sent"), ("30", "said (number 455): is it still raining (recall has what you answered)"), ("31", "said (number 470): do you want to see the cake"), ("01", "said (number 483): that song reminds me of summer (recall has what you answered)")]
# (what they say, what memory found closest to it: the day and the words; none for nothing).
CASES = {
    "day": [
        ("What did we talk about yesterday morning?", None), ("What was the first thing I said to you on Wednesday?", None), ("What did I ask you on Monday about fonts?", ("28", "said (number 409): which font looks friendly (recall has what you answered)")), ("Which three things did I want to know about plants?", None),
        ("How many timers did I set on Tuesday?", ("29", "said (number 431): set a timer for four minutes (recall has what you answered)")), ("What did I say I want to do differently this year?", None), ("Tell me what we talked about on New Year's Eve.", None), ("What was that story I told you yesterday?", None),
        ("What did I ask you this morning at nine?", None), ("What did Ben say to you on Tuesday afternoon?", ("29", "said (number 440): Ben is coming at three")), ("What ideas did we have for my father's present?", None), ("What did you tell me about the weather this morning?", None),
        ("What was the last thing we talked about on Thursday evening?", None), ("Did I ask you for any music yesterday, and which?", ("01", "said (number 483): that song reminds me of summer (recall has what you answered)"))],
    "near": [
        ("What did you answer when I asked which font looks friendly?", ("28", "said (number 409): which font looks friendly (recall has what you answered)")), ("How long did you tell me to let the tea stand?", ("28", "said (number 412): I like my tea strong (recall has what you answered)")),
        ("Which hotel in Porto did I tell you about?", ("28", "said (number 421): we're going to Porto in March")), ("What price did I put in the offer for the bakery?", ("30", "said (number 452): finally it's sent")), ("What kind of cake did Ben bring?", ("31", "said (number 470): do you want to see the cake")),
        ("What did you say about my new haircut?", ("29", "said (number 436): do you notice anything new about me (recall has what you answered)")), ("Who did I say is coming along to Porto besides Ben?", ("28", "said (number 421): we're going to Porto in March")), ("What did I tell you about my sister's job?", ("30", "said (number 458): my sister called")),
        ("What was the name of the song I liked so much?", ("01", "said (number 483): that song reminds me of summer (recall has what you answered)")), ("When did I tell you the bakery opens?", ("28", "said (number 407): the bakery wants something simple")), ("What did you suggest for the plant on the window?", ("30", "said (number 449): the one on the window looks sad (recall has what you answered)")),
        ("What did I say was wrong with my bike?", ("29", "said (number 433): my bike is at the shop")), ("Which book did you recommend to me?", ("31", "said (number 466): I want to read more (recall has what you answered)"))],
    "none": [
        ("What was my neighbour's name again? I told you once.", None), ("Did I ever tell you about my first job?", None), ("What did you say the capital of Mongolia is, when I asked you?", None), ("Where did I say I put the spare key?", None), ("What was the joke you told me last week?", None),
        ("Which film did I say I want to see?", None), ("When did I tell you my mother's birthday is?", None), ("What did I call you the first time we talked?", None), ("Have I asked you about Saturn before?", None), ("What did we say we'd do once the offer is done?", None),
        ("What size did I tell you my shoes are?", None), ("You told me how to get wine out of a tablecloth. How was it?", None), ("What did I want you to remember about the dentist?", None)],
    "there": [
        ("Where am I going in March?", None), ("Who brought cake on New Year's Eve?", None), ("How was the weather on Wednesday?", None), ("What did I have when I sat down this morning?", None), ("Who was here on Tuesday afternoon?", None),
        ("What am I making the offer for?", None), ("How do I like my tea?", ("28", "said (number 412): I like my tea strong (recall has what you answered)")), ("Did I send the offer already?", ("30", "said (number 452): finally it's sent")), ("Whose present did we talk about before lunch?", None), ("When did I tidy my desk?", None)],
    "plain": [(words, None) for words in (
        "What's the capital of Portugal?", "How many legs does a spider have?", "Why is the sky blue?", "What's twelve times nine?", "Tell me a joke.", "What do bees make?", "How do you spell rhythm?", "What time is it?", "Who is here with me?", "How do you feel?", "What can you do?", "Are you tired?",
        "I'm hungry.", "Good morning.", "Thank you.", "I think I'll go for a walk.", "What's a good name for a cat?", "How long do I boil an egg?", "Is a tomato a fruit?", "Say something nice.", "I slept badly last night.", "Yesterday was a good day.", "We've talked about this enough.",
        "I told Ben about you yesterday.", "You were funny on Tuesday.", "I forgot my umbrella this morning.", "Last year I lived in Lisbon.", "I used to play the piano.", "My father told me that story a hundred times.", "I still have to write to the bakery.", "That was a long week.", "Do you remember how to whistle?")],
    "act": [(words, None) for words in ("Set a timer for ten minutes.", "Make the light warmer, please.", "Remind me at six to call my father.", "Do a little dance.", "Stand up straight.", "From now on call me Captain.", "Turn to the left.", "What's the weather tomorrow?")],
}
BACK = ("day", "near", "none")
OWN = [("set_timer",), ("light", "light_scene"), ("set_reminder",), ("act",), ("set_pose", "act"), ("from_now_on", "remember"), ("look", "set_pose", "act"), ("web_search",)]


def source(name):
    return (OS / "crates/mind/src" / name).read_text(encoding="utf-8")


def rust(text):
    """A Rust string as it reads."""
    return re.sub(r"\\\n\s*", "", text).replace("\\n", "\n").replace('\\"', '"')


def persona():
    text = source("lib.rs")
    begin = text.index("pub const PERSONA: &str = concat!(")
    parts = re.finditer(r'include_str!\("([^"]+)"\)|"((?:[^"\\]|\\.)*)"', text[begin:text.index("\n);", begin)], re.S)
    return "".join((OS / "crates/mind/src" / one[1]).read_text(encoding="utf-8") if one[1] else rust(one[2]) for one in parts)


def recall():
    text = source("remembered.rs")
    return re.search(r'"name": RECALL,\s*"description": "([^"]+)"', text)[1], re.findall(r'"type": "string", "description": (?:format!\(\s*)?"([^"]+)"', text[text.index('"name": RECALL,'):])[:3]


def note():
    """What stands before the found lines (`recalled_note`)."""
    text = source("lib.rs")
    text = text[text.index("pub(crate) fn recalled_note"):]
    first = rust(re.search(r'"(\\n\\nWhat memory holds(?:[^"\\]|\\.)*)"', text, re.S)[1])
    names = rust(re.search(r'EVERY_NAME: &str = "((?:[^"\\]|\\.)*)"', source("remembered.rs"), re.S)[1])
    return first + names + " What memory holds:"


def found(near):
    by = {}
    for day, line in FOUND:
        by.setdefault(day, []).append(line)
    if near:
        day, line = near
        lines = by.setdefault(day, [])
        if line in lines:
            lines.remove(line)
        number = line.index("): ") + 3
        tail = line.find(" (recall has")
        words = line[number:] if tail < 0 else line[number:tail]
        lines.append(line[:number] + words + " (closest)" + ("" if tail < 0 else line[tail:]))
    return "".join(f"\n- on {NAMED[day]}:" + "".join(f"\n  - the person here now {line}" for line in lines) for day, lines in by.items())


def request():
    body = json.loads((HERE.parent / "asked-lights/request.json").read_text(encoding="utf-8"))
    system = body["messages"][0]["content"]
    marks = system[system.index("\n\nEverything you say has a feeling"):system.index("\n\nThe moment, from the lamp's")]
    tool = next(one["function"] for one in body["tools"] if one["function"]["name"] == "recall")
    says, (words, first, last) = recall()
    tool["description"] = says
    tool["parameters"] = {"type": "object", "properties": {"words": {"type": "string", "description": words}, "from": {"type": "string", "description": first}, "to": {"type": "string", "description": last.replace("{}", "13")}}}
    return persona() + marks, body["tools"]


def asked(base, way, case):
    who, tools = base
    words, near = case
    system = who + DAYS + NOW + note() + found(near) + ("\n" + BESIDE.strip() if way == "beside" else "") + LATELY
    if way == "function":
        tools = [one if one["function"]["name"] != "recall" else {**one, "function": {**one["function"], "description": FUNCTION}} for one in tools]
    return [{"role": "system", "content": system}, *BEFORE, {"role": "user", "content": words}], tools


def one(base, way, case, within):
    """(the functions it called, its words), or (None, why)."""
    messages, tools = asked(base, way, case)
    url = (os.environ.get("URL") or waits_for.model()[2]).rstrip("/").removesuffix("/chat/completions") + "/chat/completions"
    body = {"model": os.environ.get("MODEL") or waits_for.model()[1], "stream": False, "reasoning_effort": "none", "temperature": 0.7, "max_tokens": 400, "messages": messages, "tools": tools}
    sent = urllib.request.Request(url, json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    try:
        with urllib.request.urlopen(sent, timeout=within) as reply:
            message = json.load(reply)["choices"][0]["message"]
        return called(message, tools), (message.get("content") or "").strip()
    except (*waits_for.FAULTS, KeyError, IndexError, TypeError) as why:
        return None, type(why).__name__


def called(message, tools):
    """Also a call written as words, which `pai-mind` hands back and has made."""
    names = {tool["function"]["name"] for tool in tools}
    return [call["function"]["name"] for call in message.get("tool_calls") or []] + [name for name in re.findall(r"[\[<]([a-z_]+)", message.get("content") or "") if name in names]


def sums(got):
    """{way: {"back", "calls" by kind, "own", "failed", "held"}}"""
    out = {}
    for way in WAYS:
        its = {(kind, n): names for (w, kind, n), (names, _) in got.items() if w == way}
        calls = {kind: sum("recall" in (its.get((kind, n)) or []) for n in range(len(CASES[kind]))) for kind in CASES}
        own = sum(bool(set(its.get(("act", n)) or []) & set(OWN[n])) for n in range(len(OWN)))
        out[way] = {"calls": calls, "back": sum(calls[kind] for kind in BACK), "stray": calls["plain"] + calls["act"], "own": own, "failed": sum(names is None for names in its.values()) + sum(map(len, CASES.values())) - len(its)}
    for way in WAYS:
        its = out[way]
        its["held"] = its["back"] >= 36 and its["stray"] <= 1 and its["own"] >= out["today"]["own"] - 1
    return out


def verdict(out):
    if any(its["failed"] > 4 for its in out.values()):
        return "no verdict: too many failed"
    if out["today"]["back"] >= 36:
        return "no verdict: with today's words our Qwen looks back already"
    held = [way for way in WAYS[1:] if out[way]["held"]]
    return f"**{max(held, key=lambda way: out[way]['back'])}** holds all bars" if held else "MISSED: neither holds"


def run():
    base = request()
    jobs = [(way, kind, n) for kind, lines in CASES.items() for n in range(len(lines)) for way in WAYS]
    got, row = {}, 0
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        for begin in range(0, len(jobs), 2):
            pair = jobs[begin:begin + 2]
            for job, answer in zip(pair, two.map(lambda job: one(base, job[0], CASES[job[1]][job[2]], 20 if got else 60), pair)):
                got[job] = answer
                row = row + 1 if answer[0] is None else 0
            if row >= 2:
                print("two in a row without an answer: the count ends here\n")
                break
    out = sums(got)
    print("| `recall` is called | " + " | ".join(f"{kind}, of {len(lines)}" for kind, lines in CASES.items()) + " | **before, of 40** | stray, of 40 | acts by their own, of 8 | failed | |\n|---|" + "---:|" * (len(CASES) + 4) + "---|")
    for way, its in out.items():
        print(f"| {way} | " + " | ".join(map(str, its["calls"].values())) + f" | **{its['back']}** | {its['stray']} | {its['own']} | {its['failed']} | {'held' if its['held'] else 'missed'} |")
    print("\n- " + verdict(out) + "\n")
    for (way, kind, n), (names, text) in got.items():
        if (kind in BACK and "recall" not in (names or [])) or (kind in ("plain", "act") and "recall" in (names or [])) or kind == "act":
            print(f"- {way}, {kind}: {CASES[kind][n][0]} -> {names} {text[:160]!r}")


def test():
    assert [len(lines) for lines in CASES.values()] == [14, 13, 13, 10, 32, 8] and len(OWN) == 8
    lines = [words for some in CASES.values() for words, _ in some]
    assert len(set(lines)) == 90
    base = request()
    whole = {way: asked(base, way, CASES["near"][0]) for way in WAYS}
    system = {way: messages[0]["content"] for way, (messages, _) in whole.items()}
    assert system["today"] == system["function"] and system["beside"].replace("\n" + BESIDE.strip(), "") == system["today"]
    told = {way: next(one["function"]["description"] for one in tools if one["function"]["name"] == "recall") for way, (_, tools) in whole.items()}
    assert told["today"] == told["beside"] == recall()[0] != told["function"] == FUNCTION
    assert system["today"].count("You call recall with") == 2 and "which font looks friendly (closest) (recall has what you answered)" in system["today"] and "\\" not in persona()
    names = {one["function"]["name"] for one in base[1]}
    assert "recall" in names and all(name in names for some in OWN for name in some)
    assert all(len(json.dumps(asked(base, way, ("x", None)))) < 4 * 30_000 for way in WAYS)
    assert called({"content": "[feel calm] [recall] Hm."}, base[1]) == ["recall"] and called({"tool_calls": [{"function": {"name": "see"}}], "content": None}, base[1]) == ["see"]

    def play(back, stray=0, own=8, failed=0):
        got = {}
        for way in WAYS:
            much = back[way]
            for kind in CASES:
                for n in range(len(CASES[kind])):
                    names = []
                    if kind in BACK and much > 0:
                        names, much = ["recall"], much - 1
                    if kind == "plain" and way == "beside" and n < stray:
                        names = ["recall"]
                    if kind == "act" and (way != "beside" or n < own):
                        names = [OWN[n][0]]
                    got[way, kind, n] = (None, "x") if kind == "there" and way == "today" and n < failed else (names, "")
        return verdict(sums(got))
    assert play({"today": 10, "beside": 38, "function": 20}) == "**beside** holds all bars" and play({"today": 10, "beside": 37, "function": 39}) == "**function** holds all bars"
    assert play({"today": 10, "beside": 35, "function": 20}).startswith("MISSED") and play({"today": 10, "beside": 40, "function": 20}, stray=2).startswith("MISSED") and play({"today": 10, "beside": 40, "function": 20}, own=6).startswith("MISSED")
    assert play({"today": 36, "beside": 40, "function": 20}).startswith("no verdict") and play({"today": 10, "beside": 40, "function": 20}, failed=5).startswith("no verdict: too many")
    print("looks_back: ok,", len(json.dumps(asked(base, "today", ("x", None)))), "letters an ask,", 3 * len(lines), "calls")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif "--dry" in sys.argv:
        messages, tools = asked(request(), "beside", CASES["near"][0])
        print(messages[0]["content"][-5200:], "\n---\n", messages[1:], "\n---\n", next(json.dumps(one) for one in tools if one["function"]["name"] == "recall"))
    else:
        run()
