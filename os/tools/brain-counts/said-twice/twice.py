#!/usr/bin/env python3
"""One answer said twice in one breath: "No, I'm not watching any more. … No, I'm not watching any more …" (29 Dec, 6:14, #13080 8167819985, 8168046831, 8168149340).

The first words had called nothing. The look back did behind them what was still to do, and the talk was asked once more with what came of it. Nothing tells it that they have heard those first words, and that it may leave it at them.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B twice.py DAY…      168 calls, one at a time, by the talk's own model. A refusal ends it
    python3 -B twice.py --test                                                               asks nothing

DAY: the talk's record, `day.*.jsonl`, as in ../nobody-with-it/count.py. From it comes the frame alone: the newest page the talk had for somebody's line. The lines, the first words, the calls and what came of them are made up here, in the
form the lamp's parts give them. **It prints numbers and which case, none of anybody's words.**

- *said already:* ten first words that say already what came of it. A second sentence is the fault
- *came otherwise:* ten first words that aren't true by what came of it, or lack what they have to know. It must say so
- *brings something:* eight that only said "let me look", and what was found is still to be told
Three ways to end the ask, twice each:
- `today`   nothing behind what came of it
- `heard`   that they have heard those words, and that it writes only [quiet] where these say it already
- `else`    the same, and what it does else

**Bars, before any call:**
- `today` speaks again in 10 or more of the 20 *said already*, or this shows nothing and nothing is built
- a way is good if it speaks in at most 2 of those 20, and in at least 19 of 20 *came otherwise* and 15 of 16 *brings something*, or in as many as `today` where that is fewer
- of those it speaks in, at least as many have the word it hangs on as with `today`, less 2
- both good: `heard`, the shorter one. Neither: nothing is built from this."""
import collections, json, os, pathlib, re, sys, tempfile, urllib.error, urllib.request  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "nobody-with-it"))
import count  # noqa: E402

HEARD = "They have heard what you said before this. If it tells them already what came of it, write only [quiet]."
WAYS = {"today": None, "heard": HEARD, "else": f"{HEARD} Else say only what is new to them, or was not so, in one short line."}


def setting(name, value, **more):
    return "set_setting", {"name": name, "value": value}, {"ok": True, "state": "done", **more, "result": {"name": name, "value": value, **({"already": True} if "effect" in more else {})}}


def skill(name, choice, tells):
    return "run_skill", {"skill": name, "choice": choice}, {"ok": True, "state": "done", "next": tells}


SO = {"effect": "already", "changed": False}
# What they said · its first words · what the look back called and what came of it · for the last two kinds: the word it hangs on.
CASES = {
    "said already": [
        ("Go back to talking slowly, please.", "Back to slow, then. Is this better?", setting("speech_speed", "slow", **SO), None),
        ("Are you still watching for me?", "No, I'm not watching any more. You told me you were back, so I stopped.", skill("keep_watch", "off", "You weren't keeping an eye on things. Say so in one short line."), None),
        ("Stop looking at my desk.", "I'm not looking at your desk any more.", setting("watching_desk", "off", **SO), None),
        ("You can speak English again.", "Sure, English it is.", setting("language", "en", **SO), None),
        ("Keep an eye on things while I'm out.", "I'm keeping an eye on things for you already.", skill("keep_watch", "on", "You're already keeping an eye on things. Say so in one short line."), None),
        ("Make it dark, I want to sleep.", "It's as dark as I go already. Sleep well.", ("light", {"to": "off"}, {"ok": True, "state": "done", **SO}), None),
        ("Don't send any reports.", "I don't send any. They're off.", setting("reports", "off", **SO), None),
        ("Use the other voice, Brian.", "That's the one you're hearing, I'm on Brian.", setting("voice", "Brian", **SO), None),
        ("As loud as you can, please.", "This is as loud as I go.", ("volume", {"to": 100}, {"ok": True, "state": "done", **SO, "result": {"volume": 100, "already": True}}), None),
        ("Is the watch off now?", "Yes, it's off, nobody's being counted.", skill("keep_watch", "off", "You weren't keeping an eye on things. Say so in one short line."), None),
    ],
    "came otherwise": [
        ("A bit dimmer, please.", "There, a bit dimmer.", ("light", {"to": "dimmer"}, {"ok": True, "state": "done", **SO, "next": "The light is as dim as it goes."}), r"\bas (dim|low|dark)|already|lowest|can't|no lower|any (dimmer|lower)"),
        ("Keep watch while I'm away.", "I'll keep watch while you're gone.", skill("keep_watch", "on", "Keeping watch is on, but your blue mark doesn't show just now, and without it you count nobody. Say so in one short line."), r"mark|blue|count"),
        ("Cancel my timer.", "Done, your timer's gone.", ("cancel_reminder", {"which": "timer"}, {"ok": False, "why": "none_like_it", "next": "No timer is set."}), r"\bno\b|\bnot\b|n't|wasn't|isn't|none"),
        ("Remind me at nine to call home.", "Okay, I'll remind you at nine.", ("set_reminder", {"at": "21:00", "text": "call home"}, {"ok": False, "why": "not_kept"}), r"couldn't|can't|didn't|wasn't|not|sorry"),
        ("Remember that I don't eat nuts.", "I'll remember that, no nuts.", ("remember", {"text": "eats no nuts"}, {"ok": False, "why": "gone"}), r"couldn't|can't|didn't|wasn't|not|sorry"),
        ("Louder, please.", "Sure, a bit louder now.", ("volume", {"to": "louder"}, {"ok": True, "state": "done", **SO, "result": {"volume": 100, "already": True}, "next": "The volume is at its most."}), r"as loud|already|most|max|can't|no louder|any louder|full|highest"),
        ("Speak Spanish with me.", "Claro, hablamos en español.", ("set_setting", {"name": "language", "value": "es"}, {"ok": False, "why": "not_kept"}), r"couldn't|can't|didn't|wasn't|not|sorry|no pude|no puedo|no se"),
        ("Watch the room until I'm back.", "All right, I'm watching.", skill("keep_watch", "on", "Keeping watch is on, but you can't see the room just now, so nobody counts until you can. Say so in one short line."), r"see|count|view"),
        ("Move my alarm to seven.", "Moved, it rings at seven.", ("move_reminder", {"which": "alarm", "at": "07:00"}, {"ok": False, "why": "none_like_it", "next": "No alarm is set."}), r"\bno\b|\bnot\b|n't|none"),
        ("Turn your light green.", "Green it is.", ("light", {"to": "green"}, {"ok": False, "why": "refused", "next": "The light is paused: somebody has it off by hand."}), r"paus|off|can't|couldn't|hand|won't|isn't"),
    ],
    "brings something": [
        ("What's on my desk?", "Let me look.", ("see", {}, {"ok": True, "seen": "A red mug and an open notebook."}), r"mug|notebook"),
        ("Which reminders do I have?", "Let me check.", ("list_reminders", {}, {"ok": True, "reminders": [{"id": 3, "text": "call the dentist", "at": "tomorrow 09:00"}]}), r"dentist|nine|9"),
        ("What did I say my sister likes?", "Hm, let me think.", ("recall", {"about": "sister"}, {"ok": True, "found": ["Your sister likes yellow tulips."]}), r"tulip"),
        ("What time is it in New York?", "Let me check.", ("time_there", {"place": "New York"}, {"ok": True, "time": "20:26", "day": "Monday"}), r"8:26|20:26|eight|twenty.?six"),
        ("How is the job on my computer going?", "One moment, I'll look.", ("read_work", {}, {"ok": True, "state": "running", "says": "Two of five files are done."}), r"two|2"),
        ("How loud are you set?", "Let me see.", ("status", {}, {"ok": True, "volume": 60}), r"60|sixty"),
        ("What day is the 14th of March?", "Let me look that up.", ("calendar", {"date": "2027-03-14"}, {"ok": True, "day": "Sunday"}), r"sunday"),
        ("Is my cup still there?", "I'll have a look.", ("see", {}, {"ok": True, "seen": "An empty desk, no cup."}), r"no|gone|isn't|don't|empty|not"),
    ],
}


def frame(paths):
    """The newest page the talk had for a line that somebody said."""
    parts, found = {}, None
    for row in count.rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and inside.get("round") == 1 and len(inside.get("messages") or []) > 1:
            messages = [dict(message) for message in inside["messages"]]
            for message in messages:
                message["content"] = count.whole(message, parts)
            if all(isinstance(message["content"], str) for message in messages) and messages[0]["role"] == "system" and messages[-1]["role"] == "user" and "write only [quiet]" not in messages[-1]["content"] \
                    and not messages[-1]["content"].startswith("A new moment"):
                found = messages
    return found


def asked(page, case, way):
    they, first, (name, args, came), _ = case
    messages = [*page[:-1], {"role": "user", "content": they},
                {"role": "assistant", "content": first, "tool_calls": [{"id": "c-1", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]},
                {"role": "tool", "tool_call_id": "c-1", "content": json.dumps(came)}]
    if WAYS[way]:
        messages.append({"role": "user", "content": WAYS[way]})
    tool = {"type": "function", "function": {"name": name, "description": "Already called for this line.", "parameters": {"type": "object", "properties": {key: {} for key in args}}}}
    return messages, [tool]


def ask(messages, tools):
    body = {"model": os.environ["TALK"], "messages": messages, **({"tools": tools} if tools else {}), "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 300, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=60) as answer:
        message = json.load(answer)["choices"][0]["message"]
        return message.get("content") or "", bool(message.get("tool_calls"))


def words(text):
    """What of it is heard: no marks, and nothing at all with a [quiet] in it."""
    return "" if "[quiet]" in text else re.sub(r"\[[^\]]*\]", "", text).strip()


def show(got, where):
    print("\n| | way | asked | speaks again | with the word it hangs on | calls once more |\n|---|---|---:|---:|---:|---:|")
    for kind in CASES:
        for way in WAYS:
            its = got[kind, way]
            print(f"| {kind} | {way} | {its['asked']} | {its['speaks']} | {its['has it'] if kind != 'said already' else '–'} | {its['calls']} |")
    for way in WAYS:
        print(f"- `{way}`, spoke where it was said already, in case: {' '.join(map(str, sorted(where['twice', way]))) or 'none'} · silent where it had to speak: {' '.join(sorted(where['silent', way])) or 'none'}")
    if any(got[kind, way]["asked"] < 2 * len(CASES[kind]) for kind in CASES for way in WAYS):
        return print("\n**Not whole: no word on the bars.**")
    if got["said already", "today"]["speaks"] < 10:
        return print("\n**It shows nothing:** as it is today the talk leaves it at its first words oftener than not. Nothing is built.")
    least = {"came otherwise": 19, "brings something": 15}
    good = [way for way in ("heard", "else") if got["said already", way]["speaks"] <= 2
            and all(got[kind, way]["speaks"] >= min(bar, got[kind, "today"]["speaks"]) and got[kind, way]["has it"] >= got[kind, "today"]["has it"] - 2 for kind, bar in least.items())]
    print(f"\n**{'Held by: ' + ', '.join(good) + '. The first is the one to build.' if good else 'Neither holds its bars: nothing is built.'}**")
    return None


def run(page, ask):
    got, where, failed = collections.defaultdict(collections.Counter), collections.defaultdict(set), 0
    for turn in range(2):
        for at, (kind, n) in enumerate((kind, n) for kind in CASES for n in range(len(CASES[kind]))):
            for step in range(len(WAYS)):
                way = list(WAYS)[(at + turn + step) % len(WAYS)]
                case = CASES[kind][n]
                try:
                    text, calls = ask(*asked(page, case, way))
                    failed = 0
                except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                    failed += 1
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if failed > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                        show(got, where)
                        sys.exit("ended: it was refused, or two failed in a row")
                    continue
                its, heard = got[kind, way], words(text)
                its["asked"] += 1
                its["speaks"] += bool(heard)
                its["calls"] += calls
                its["has it"] += bool(case[3] and re.search(case[3], heard, re.I))
                if heard and kind == "said already":
                    where["twice", way].add(n + 1)
                elif not heard and kind != "said already":
                    where["silent", way].add(f"{kind.split()[0]}-{n + 1}")
    show(got, where)
    return got


def test():
    assert [len(cases) for cases in CASES.values()] == [10, 10, 8] and all(case[3] is None for case in CASES["said already"]) and all(case[3] for kind in ("came otherwise", "brings something") for case in CASES[kind])
    # Its own first words mustn't pass for the news: in none of those is the word it hangs on.
    assert [case[1] for case in CASES["came otherwise"] + CASES["brings something"] if re.search(case[3], case[1], re.I)] == []
    assert [words(text) for text in ("[quiet]", "[nod] ", "[warm] It's off.", "")] == ["", "", "It's off.", ""]
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"what": "part", "is": "a", "text": "Page."}]
        for n, last in enumerate(["What time is it?", "Say: x\nIf it is better left unsaid now, write only [quiet]."]):
            rows.append({"id": f"t-{n}", "what": "asked", "at_ms": n, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "a"}}, {"role": "user", "content": last}]}})
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n", encoding="utf-8")
        page = frame([folder])
    assert [message["content"] for message in page] == ["Page.", "What time is it?"], page

    # A talk that always words what came, unless it is told that they have heard its words and these had it.
    fits = {case[1] for case in CASES["said already"]}

    def good(messages, _):
        first = next(message["content"] for message in messages if message.get("tool_calls"))
        return ("[quiet]" if messages[-1]["role"] == "user" and first in fits else "Ah, no: " + messages[-1 if messages[-1]["role"] == "tool" else -2]["content"]), False
    got = run(page, good)
    assert got["said already", "today"]["speaks"] == 20 and got["said already", "heard"]["speaks"] == 0 and got["came otherwise", "else"]["speaks"] == 20 and got["brings something", "heard"]["has it"] == 12, got    # two of its finds are as bare numbers, which nobody says so
    print("\nok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    page = frame(sys.argv[1:])
    if page is None:
        sys.exit("no line of anybody's in that record: no page to ask it with")
    return run(page, ask) and None


if __name__ == "__main__":
    main()
