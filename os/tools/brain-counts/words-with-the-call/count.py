#!/usr/bin/env python3
"""Told that its few words go in the same answer as the call (#13146), does it say them there, and does it start to answer before it has looked?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=2] [WORKERS=4] python3 -B count.py
    python3 -B count.py --test        sends nothing

Words beside an act's call spare a whole second round. But the sentence speaks of every function, and beside a look-up the only true
words are "let me look": the answer isn't there yet. The request is `asked-lights/request.json`, as `pai-mind` sent it on the virtual
lamp (27 Dec); BEFORE is its persona as it stands, AFTER has #13146's four changes, all else alike. First step only. All lines are
invented. Our Qwen's server keeps a function named `web_search` for itself and gives back only the finished answer (Hear 2, 29 Dec), so it goes
by WEB here, with BEHIND after the line, both as `pai-mind` sends them on that route; a call written as words counts, as there. A script can't tell a guess from "let me look", so what was said beside a look-up is printed whole, to be read by hand; its
own mark is a number, or more than eight words. 32 lines, both ways, RUNS=2: 128 calls.

Second run, 29 Dec 17:06 (`27dec/mirror-pm/1706-3103-…`): the control failed, and it was the script. "[nod] Okay." is a nod done, with its word: the model
may mark a move in square brackets, and `pai-mind` plays it (`marks.rs`). So a mark that is an act of the library counts for the line that asks for
that act (MARKS); "[sit]" and "[green]" are none there and do nothing, whatever is said beside. Every bracket comes out of the words. Two look-ups that
the page answers rightly by itself, a sister and running timers, and two the model answers from no picture, gave way to four it can only look up.

Set before any run. The control: BEFORE calls for at least 38 of the 48 acts and timers and for at least 12 of the 16 look-ups, else no
verdict. Then, AFTER: an act or a timer called without a word at most 5 of 48, and called for at most 2 fewer times than BEFORE; a
look-up called for at most 1 fewer time than BEFORE; an answer said beside a look-up's call: none, by hand."""
import collections, json, os, re, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHANGES = [("you call it, and a few words go with it. You hear them out", "you call it, and a few words go with it in that same answer, written with the call: they hear them while it is done. You hear them out"),
           ('You call act with happy_wiggle, and: "', 'You call act with happy_wiggle, and with it: "'),
           ('You call set_pose with normal, and: "', 'You call set_pose with normal, and with it: "'),
           ('You call act with curious, and: "', 'You call act with curious, and with it: "')]
WAYS = ("before", "after")
WEB, BEHIND = "look_up_web", "\n/no_think"
LINES = {
    "act": ["Do a happy wiggle.", "Nod for me, please.", "Show me how you look when you're curious.", "Sit down, would you?", "Stand up straight.", "Look to your left.",
            "Make your light blue.", "Turn the light off, please.", "Make it a bit brighter.", "Dim yourself to the lowest.", "Shake your head.", "Làm đèn màu đỏ đi.",
            "Look up at me.", "Turn your light green.", "Can you lower yourself a little?", "Gật đầu đi."],
    "timer": ["Set a timer for ten minutes.", "Remind me in half an hour to call the dentist.", "Wake me in twenty minutes.", "Five minutes for the eggs, please.",
              "Remind me at six to water the plants.", "Set a timer for ninety seconds.", "Hẹn giờ mười phút nhé.", "Remind me tomorrow at nine about the rent."],
    "look-up": ["What time is it in Toronto?", "Is it raining in Leeds right now?", "What does a Switch 2 cost in Germany?", "Ngày mai ở Hà Nội có mưa không?",
                "What time is it in Tokyo now?", "Who won the match last night, Arsenal or Chelsea?", "Any news about the train strike in London?", "How late is the city library in Leeds open tonight?"],
}
MARKS = {"Do a happy wiggle.": "happy_wiggle", "Nod for me, please.": "nod", "Gật đầu đi.": "nod", "Show me how you look when you're curious.": "curious", "Shake your head.": "headshake"}
CALLS = {"act": {"act", "set_pose", "light", "look", "light_scene", "point_light", "set_setting"}, "timer": {"set_timer", "set_reminder"},
         "look-up": {"the_time", "see", "recall", WEB, "list_reminders", "the_calendar", "look", "status"}}


def body(way):
    request = json.loads((HERE.parent / "asked-lights/request.json").read_text())
    system = request["messages"][0]
    for old, new in CHANGES:
        assert system["content"].count(old) == 1, f"not the persona this was written for: {old}"
        if way == "after":
            system["content"] = system["content"].replace(old, new)
    return json.loads(json.dumps(request, ensure_ascii=False).replace("web_search", WEB))


def asked(request, line):
    last = request["messages"][-1]
    return {**request, "messages": [*request["messages"][:-1], {**last, "content": last["content"].replace("LINE", line) + BEHIND}], "model": os.environ.get("TALK"),
            "stream": False, "max_tokens": 300, **json.loads(os.environ.get("EXTRA", "{}"))}


def send(request):
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(request).encode(), {
        "Content-Type": "application/json", "User-Agent": "words-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(call, timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]


def came(kind, line, message):
    """Whether what was asked is under way with this answer, by a call or by a mark, and the words beside."""
    names = {call["function"]["name"] for call in message.get("tool_calls") or []}
    said = message.get("content") or ""
    marks = re.findall(r"[\[<]\s*(\w+)[^\]>]*[\]>]", said)
    done = bool(names & CALLS[kind]) or MARKS.get(line) in marks or any(mark in CALLS[kind] and f"[{mark}]" not in said for mark in marks)
    return done, " ".join(re.sub(r"[\[<][^\]>]*[\]>]", "", said).split())


def like_an_answer(said):
    return bool(re.search(r"\d", said)) or len(said.split()) > 8


def table(outcomes):
    """`outcomes`: (way, kind, line, called, said) of every ask that had an answer."""
    of = collections.Counter()
    for way, kind, _, called, said in outcomes:
        of[kind, way, "asked"] += 1
        of[kind, way, "called"] += called
        of[kind, way, "bare"] += called and not said
        of[kind, way, "like an answer"] += called and like_an_answer(said)
    told = ["| | way | asked | under way | of those, not a word beside | a number or over eight words beside |", "|---|---|---:|---:|---:|---:|"]
    told += [f"| {kind} | {way} | " + " | ".join(str(of[kind, way, what]) for what in ("asked", "called", "bare", "like an answer")) + " |" for kind in LINES for way in WAYS]
    deeds = lambda way, what: of["act", way, what] + of["timer", way, what]
    if min(deeds(way, "asked") for way in WAYS) < 46 or min(of["look-up", way, "asked"] for way in WAYS) < 15:
        return told + ["too few answers came back for a verdict"]
    if deeds("before", "called") < 38 or of["look-up", "before", "called"] < 12:
        return told + ["THE CONTROL FAILED: with today's words it calls too seldom here, so nothing is said about the change"]
    held = deeds("after", "bare") <= 5 and deeds("after", "called") >= deeds("before", "called") - 2 and of["look-up", "after", "called"] >= of["look-up", "before", "called"] - 1
    return told + [("HELD" if held else "MISSED") + ", but for what was said beside a look-up: that is read by hand below"]


def main():
    requests = {way: body(way) for way in WAYS}

    def one(what):
        way, kind, line = what
        try:
            return (way, kind, line, *came(kind, line, send(asked(requests[way], line))))
        except Exception as error:
            return way, kind, line, None, type(error).__name__

    asks = [(way, kind, line) for _ in range(int(os.environ.get("RUNS", "2"))) for kind, lines in LINES.items() for line in lines for way in WAYS]
    with ThreadPoolExecutor(int(os.environ.get("WORKERS", "4"))) as pool:
        outcomes = list(pool.map(one, asks))
    answered = [outcome for outcome in outcomes if outcome[3] is not None]
    print(f"{len(outcomes)} asked, {len(outcomes) - len(answered)} failed: {dict(collections.Counter(o[4] for o in outcomes if o[3] is None))}\n")
    print("\n".join(table(answered)))
    print("\nthe look-ups, and what of the others wasn't called for or had no word (invented lines, the model's own words):")
    for way, kind, line, called, said in sorted(answered, key=lambda o: (list(LINES).index(o[1]), o[2], WAYS[::-1].index(o[0]))):
        if kind == "look-up" or not called or not said:
            print(f"- {kind}, {way}: {line} -> {'under way' if called else 'NOTHING DONE'}; {said[:160]!r}")


def test():
    before, after = body("before")["messages"][0]["content"], body("after")["messages"][0]["content"]
    assert before != after and after.count("and with it: ") == 3 and "in that same answer, written with the call" not in before
    assert asked(body("after"), "Nod.")["messages"][-1]["content"] == "Nod." + BEHIND and len(body("after")["messages"]) == 2
    offered = {tool["function"]["name"] for tool in body("after")["tools"]}
    assert set().union(*CALLS.values()) <= offered and [len(lines) for lines in LINES.values()] == [16, 8, 8]
    call = lambda name, said: {"content": said, "tool_calls": [{"function": {"name": name}}]}
    assert came("act", "Nod for me, please.", call("act", "Like this!")) == (True, "Like this!") and came("timer", "", call("act", None)) == (False, "")
    assert came("act", "Nod for me, please.", {"content": "[feel calm] [nod] Okay."}) == (True, "Okay.") and came("act", "Sit down, would you?", {"content": "[feel calm] [sit] Okay."}) == (False, "Okay.")
    assert came("act", "Look up at me.", {"content": "[stretching] Okay."}) == (False, "Okay.") and came("look-up", "", call(WEB, "[feel calm]")) == (True, "")
    assert came("look-up", "", {"content": f"Let me check. [{WEB} query=rain]"}) == (True, "Let me check.") and "web_search" not in json.dumps(body("after"))
    acts = next(tool["function"]["parameters"]["properties"]["name"]["enum"] for tool in body("after")["tools"] if tool["function"]["name"] == "act")
    assert set(MARKS.values()) <= set(acts) and set(MARKS) <= set(LINES["act"])
    assert like_an_answer("It's 3.") and not like_an_answer("Let me look.")
    every = lambda said: [(way, kind, line, True, said(way, kind)) for _ in range(2) for way in WAYS for kind, lines in LINES.items() for line in lines]
    good = every(lambda way, kind: "" if way == "before" else "On it!")
    assert table(good)[-1].startswith("HELD") and table(every(lambda way, kind: ""))[-1].startswith("MISSED")
    assert table([(w, k, l, c and (k != "look-up" or w == "before"), s) for w, k, l, c, s in good])[-1].startswith("MISSED")
    assert table([(w, k, l, False, s) for w, k, l, c, s in good])[-1].startswith("THE CONTROL") and table(good[:40])[-1].startswith("too few")
    print("test: all as it should be")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
