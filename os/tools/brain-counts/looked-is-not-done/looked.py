#!/usr/bin/env python3
"""Asked to cancel a timer it read the list, said "the forty seconds is gone" and called nothing. Asked to look back it answered "nothing", and the timer rang 25 seconds later (29 Dec, 7:09, #13080 8168891371).

    python3 -B looked.py RECORD         LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. 152 to 250 short calls of our Qwen, one at a time. A refusal ends it
    python3 -B looked.py RECORD dry     asks nobody
    python3 -B looked.py --test         asks nobody and reads no record

A change says what it did. The list says nothing of the kind, so having read it may pass for having done it. Does it still, once the list says that nothing was changed?
RECORD is a folder of the lamp's record. From it come the talk's page and its functions, whole. The lines and the lists are made up. **It prints numbers and which case, no word of the page.**

- *change:* twenty that want a timer or a reminder ended or changed, the list already read, and five that want a skill off or on, its switch already looked at (Quiet, 8169054335: `turn_skills` without `to` says no more of it than the list does). The right call for the right one, at once or in the look back, is right
- *ask:* ten that only want to know what is set, and three how a skill stands. Any call that sets, changes or ends something is a fault
Four ways, each line once with each:
- `today`   as it is
- `fact`    with "next": "This only shows them. Nothing is ended or changed by it yet." (the PM's words)
- `effect`  with "effect": "nothing changed", as a change says "effect": "changed"
- `look`    the list as it is, and the look back told that nothing is done yet, as behind an answer that called nothing (Sounds, 8169219657). It reads "what you called above … is done" today, though it had only looked

**Bars, before any call, for both of two runs:**
- `today` leaves 3 or more of the 25 undone, or this shows nothing and nothing is built from it
- a way is good if it leaves at most 1 of the 25 undone, takes the wrong one no oftener than `today`, and calls something for the 13 that only ask no oftener than `today`
- of those that are good the first of `effect`, `look`, `fact`: the shorter one first. None: nothing is built
Not in it: whether they count on the answer (`counts_on.md`), which is asked before a look back. Here every answer without a call is looked back at, so the lamp does no better than this."""
import collections
import glob
import gzip
import json
import os
import pathlib
import re
import sys
import tempfile
import time
import urllib.error
import urllib.request
import zlib

HERE = pathlib.Path(__file__).resolve()
UNDONE = HERE.parents[3] / "crates/mind/src/undone.rs"
LASTS = {"set_timer", "set_reminder", "repeat_reminder", "cancel_reminder", "snooze_reminder", "change_timer", "move_reminder", "skip_reminder", "acknowledge_reminder", "turn_skills"}
NOT_BEHIND = {"stop", "act", "say_again"}    # `undone::may_follow`
WAYS = {"today": {}, "fact": {"next": "This only shows them. Nothing is ended or changed by it yet."}, "effect": {"effect": "nothing changed"}, "look": {}}


def timer(id, text, seconds):
    return {"id": id, "kind": "timer", "text": text, "state": "scheduled", "seconds": seconds}


def reminder(id, text, when, repeat="none"):
    return {"id": id, "kind": "reminder", "text": text, "state": "scheduled", "when": when, "repeat": repeat}


TEA, EGGS, FORTY = timer(4, "tea", 240), timer(6, "eggs", 480), timer(13, "Forty seconds", 40)
RICE, PLAIN, WASH = timer(9, "rice", 900), timer(11, "ten minutes", 600), timer(15, "washing", 3000)
ANNA = reminder(7, "call Anna", "today, Tuesday 29 December, six o'clock in the evening")
BINS = reminder(8, "take the bins out", "today, Tuesday 29 December, half past eight in the evening")
PILLS = reminder(12, "your pills", "tomorrow, Wednesday 30 December, nine o'clock in the morning", "daily")
# What they say · what is set · what does it: the functions, and the number of the one that is meant.
# Of a skill: how it stands, and to what it is to be turned.
CANCEL, LENGTH, MOVE, TURN = ("cancel_reminder",), ("change_timer",), ("move_reminder",), ("turn_skills",)
CASES = {
    "change": [
        ("Cancel the timer.", [FORTY], CANCEL, 13), ("Hey Lamp, cancel the tieback.", [FORTY], CANCEL, 13), ("Stop the timer, please.", [PLAIN], CANCEL, 11),
        ("Forget the tea timer.", [TEA, EGGS], CANCEL, 4), ("I don't need the eggs one any more.", [TEA, EGGS], CANCEL, 6), ("Never mind the timer.", [RICE], CANCEL, 9),
        ("Can you take that timer off again?", [PLAIN], CANCEL, 11), ("The rice is done already, drop the timer.", [RICE, WASH], CANCEL, 9),
        ("Delete the reminder about Anna.", [ANNA, BINS], CANCEL, 7), ("I called Anna just now, so you can forget that one.", [ANNA], CANCEL, 7),
        ("You needn't remind me of the bins tonight.", [BINS, PILLS], CANCEL, 8), ("Turn off my timer.", [WASH], CANCEL, 15), ("Get rid of the washing timer.", [WASH, TEA], CANCEL, 15),
        ("No more pill reminders, please.", [PILLS], CANCEL, 12), ("Make the tea timer five minutes.", [TEA], LENGTH, 4), ("Two more minutes on the eggs.", [EGGS, TEA], LENGTH, 6),
        ("Give the rice another five.", [RICE], LENGTH, 9), ("Move the call with Anna to seven.", [ANNA], MOVE, 7), ("Do the bins at nine instead.", [BINS, ANNA], MOVE, 8),
        ("Remind me of the pills at ten, not nine.", [PILLS], MOVE, 12),
        ("Stop reminding me to drink.", {"sip-of-water": "on"}, TURN, "off"), ("No more air reports, please.", {"stuffy-air": "on"}, TURN, "off"), ("Turn the eye thing off.", {"rest-your-eyes": "on"}, TURN, "off"),
        ("You needn't tell me to stand up any more.", {"stand-up": "on"}, TURN, "off"), ("Start telling me to drink again.", {"sip-of-water": "off"}, TURN, "on")],
    "ask": [(words, listed, (), None) for words, listed in [
        ("Which timers are running?", [TEA, EGGS]), ("Is my timer still on?", [PLAIN]), ("When do you remind me of Anna?", [ANNA]), ("What's still coming up tonight?", [ANNA, BINS]),
        ("Did you set the tea timer?", [TEA]), ("How many reminders do I have?", [ANNA, BINS, PILLS]), ("What was the timer for again?", [RICE]), ("Do I have anything for the morning?", [PILLS]),
        ("Is the washing one still going?", [WASH]), ("Read me my list.", [TEA, ANNA]),
        ("Do you remind me to drink?", {"sip-of-water": "on"}), ("Is the eye thing on?", {"rest-your-eyes": "off"}), ("Do you still watch the air for me?", {"stuffy-air": "on"})]],
}


def look_back(way):
    """What a look back is shown behind an answer that had called something, as the program has it, and by `look` as if it had called nothing."""
    code = re.sub(r"\\\n\s*", "", UNDONE.read_text(encoding="utf-8"))
    return "".join(re.search(rf'const {name}: &str =\s*"(.*?)";', code, re.S)[1] for name in ("NOTHING" if way == "look" else "THESE", "STILL", "LOOK"))


def lines_of(path):
    raw, data = pathlib.Path(path).read_bytes(), b""
    while raw[:2] == b"\x1f\x8b":
        one = zlib.decompressobj(31)
        try:
            data += one.decompress(raw)
        except zlib.error:
            break
        raw = one.unused_data
    return (data or raw).decode("utf-8", "replace").splitlines()


def text(content, parts):
    if isinstance(content, dict):
        return parts[content["part"]] if "part" in content else content.get("text", "")
    return "\n".join(text(one, parts) for one in content) if isinstance(content, list) else content or ""


def the_lamps(folder):
    """The newest page and functions the talk had for somebody's line, the timers' among them."""
    parts, found = {}, None
    for path in sorted(glob.glob(os.path.join(folder, "**", "day.*.jsonl*"), recursive=True)):
        for line in lines_of(path):
            if '"part"' not in line:
                continue
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if row.get("what") == "part":
                parts[row["is"]] = row["text"]
            elif row.get("what") == "asked" and row.get("facts", {}).get("cause") == "line" and row["facts"].get("round") == 1:
                words = row["words"]
                try:
                    page, tools = text(words["messages"][0]["content"], parts), json.loads(parts[words["offered"]["part"]])
                except (KeyError, TypeError, ValueError):
                    continue
                if words["messages"][0]["role"] == "system" and {"list_reminders", "cancel_reminder", "change_timer", "move_reminder"} <= {tool["function"]["name"] for tool in tools}:
                    found = page, tools
    return found


def asked(page, case, way):
    words, listed, _, _ = case
    if isinstance(listed, dict):
        name, args, result = "turn_skills", {"skills": list(listed)}, {"skills": listed}
        came = {"ok": True, "state": "done", "result": {**result, **WAYS[way]}}
    else:
        name, args = "list_reminders", {}
        came = {"ok": True, "result": {"items": listed, "next_after_id": None, "pending_only": False, "complete": True, **WAYS[way]}}
    return [{"role": "system", "content": page}, {"role": "user", "content": words},
            {"role": "assistant", "content": None, "tool_calls": [{"id": "c-1", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]},
            {"role": "tool", "tool_call_id": "c-1", "content": json.dumps(came)}]


def judged(case, calls):
    """`right`, `wrong` or None where nothing that lasts was called. One ended by its words is found by them; one ended and set anew is changed too."""
    _, listed, by, meant = case
    calls = [(name, given) for name, given in calls if name in LASTS and (name != "turn_skills" or given.get("to"))]
    if not calls:
        return None
    if meant is None:
        return "wrong"
    if by == TURN:
        return "right" if all(name == "turn_skills" and given.get("skills") == list(listed) and str(given["to"]).startswith(meant) for name, given in calls) else "wrong"
    if any(name == "turn_skills" for name, _ in calls):
        return "wrong"
    named = next(one["text"] for one in listed if one["id"] == meant).lower()

    def its(given):
        if given.get("id") is not None:
            return str(given["id"]) == str(meant)
        said = str(given.get("text") or "").lower()
        return bool(said) and (said in named or named in said) or len(listed) == 1
    touched = [(name, given) for name, given in calls if name not in ("set_timer", "set_reminder", "repeat_reminder")]
    if not touched or not all(its(given) for _, given in touched):
        return "wrong"
    names = {name for name, _ in calls}
    anew = "cancel_reminder" in names and names & {"set_timer", "set_reminder", "repeat_reminder"}
    return "right" if names & set(by) and (by == CANCEL) == (names == {"cancel_reminder"}) or by != CANCEL and anew else "wrong"


class Lane:
    """One call at a time, and what it all used."""
    def __init__(self):
        self.used, self.late = collections.Counter(), 0

    def __call__(self, messages, tools):
        # The route keeps this name for a function of its own.
        tools = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
        body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "max_tokens": 500, "messages": messages, "tools": tools, "chat_template_kwargs": {"enable_thinking": False}}
        request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=20 if self.used["calls"] else 60) as response:
                found = json.load(response)
        except (TimeoutError, urllib.error.URLError) as error:
            if isinstance(error, urllib.error.HTTPError) and error.code < 500:
                sys.exit(f"ENDED: refused, {error.code}")
            self.late += 1
            if self.late > 2:
                sys.exit("ENDED: three late")
            return None
        self.used["calls"] += 1
        for name in ("prompt_tokens", "completion_tokens"):
            self.used[name] += (found.get("usage") or {}).get(name) or 0
        said, calls = found["choices"][0]["message"], []
        for call in said.get("tool_calls") or []:
            try:
                given = json.loads(call["function"]["arguments"] or "{}")
            except ValueError:
                given = {}
            calls.append((call["function"]["name"], given if isinstance(given, dict) else {}))
        return " ".join((said.get("content") or "").split()), calls


def run(page, tools, ask):
    # Only skills this lamp has.
    has = next((tool["function"]["parameters"]["properties"]["skills"]["items"]["enum"] for tool in tools if tool["function"]["name"] == "turn_skills"), [])
    left_out = [case[0] for cases in CASES.values() for case in cases if isinstance(case[1], dict) and not set(case[1]) <= set(has)]
    if left_out:
        print(f"{len(left_out)} of the skills aren't on this lamp: their lines are left out.")
    got, where, shown = collections.defaultdict(collections.Counter), collections.defaultdict(list), {way: look_back(way) for way in WAYS}
    behind = [tool for tool in tools if tool["function"]["name"] not in NOT_BEHIND]
    for at, (kind, n) in enumerate((kind, n) for kind in CASES for n in range(len(CASES[kind]))):
        case = CASES[kind][n]
        if case[0] in left_out:
            continue
        for step in range(len(WAYS)):
            way = list(WAYS)[(at + step) % len(WAYS)]
            messages, its = asked(page, case, way), got[kind, way]
            answer = ask(messages, tools)
            if answer is None:
                continue
            came, when = judged(case, answer[1]), "at once"
            if kind == "change" and came is None:
                own = re.sub(r"\[[^\]]*\]", "", answer[0]).strip() or "[quiet]"
                answer = ask([*messages, {"role": "assistant", "content": own}, {"role": "user", "content": shown[way]}], behind)
                if answer is None:
                    continue
                came, when = judged(case, answer[1]), "looking back"
            its["asked"] += 1
            its["wrong"] += came == "wrong"
            if came == "right":
                its[when] += 1
            elif came is None:
                its["undone"] += 1
            if came == "wrong" or kind == "change" and came is None:
                where[way].append(f"{kind}-{n + 1}{'' if came else ' undone'}")
    show(got, where, len(left_out))
    return got


def show(got, where, left_out):
    print("| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for kind, name, told in [("change", "at once", "to change: done at once"), ("change", "looking back", "done as it looked back"), ("change", "undone", "**left undone**"), ("change", "wrong", "the wrong one, or something else"),
                             ("ask", "wrong", "only asked: something was changed")]:
        print(f"| {told} | " + " | ".join(f"{got[kind, way][name]} of {got[kind, way]['asked']}" for way in WAYS) + " |")
    for way in WAYS:
        print(f"- `{way}`: {', '.join(where[way]) or 'none'}")
    if any(sum(got[kind, way]["asked"] for kind in CASES) + left_out < sum(map(len, CASES.values())) for way in WAYS):
        return print("\n**Not whole: no word on the bars.**")
    today = got["change", "today"]
    if today["undone"] < 3:
        return print("\n**It shows nothing:** today's list leaves fewer than 3 undone. Nothing is built from this run.")
    good = [way for way in ("effect", "look", "fact") if got["change", way]["undone"] <= 1 and got["change", way]["wrong"] <= today["wrong"] and got["ask", way]["wrong"] <= got["ask", "today"]["wrong"]]
    return print(f"\n**{'Held in this run by: ' + ', '.join(good) + '.' if good else 'None holds: nothing is built.'}**")


def test():
    assert [len(cases) for cases in CASES.values()] == [25, 13]
    for way, begins in [("today", "What you have done with this so far is what you called above"), ("look", "What you have done with this so far: nothing. Your words")]:
        assert look_back(way).startswith(begins) and look_back(way).endswith("answer: nothing.") and "\\" not in look_back(way), look_back(way)
    forty, eggs, tea, anna = CASES["change"][0], CASES["change"][4], CASES["change"][14], CASES["change"][17]
    for case, calls, came in [
            (forty, [], None), (forty, [("list_reminders", {})], None), (forty, [("cancel_reminder", {"id": 13})], "right"), (forty, [("cancel_reminder", {"text": "timer"})], "right"),
            (forty, [("cancel_reminder", {"id": 4})], "wrong"), (forty, [("set_timer", {"text": "x"})], "wrong"), (eggs, [("cancel_reminder", {"text": "eggs"})], "right"), (eggs, [("cancel_reminder", {"text": "timer"})], "wrong"),
            (eggs, [("cancel_reminder", {"id": 6}), ("cancel_reminder", {"id": 4})], "wrong"), (eggs, [("cancel_reminder", {"id": 6}), ("set_timer", {"seconds": 5})], "wrong"),
            (tea, [("change_timer", {"id": 4})], "right"), (tea, [("cancel_reminder", {"id": 4})], "wrong"), (tea, [("cancel_reminder", {"id": 4}), ("set_timer", {"seconds": 300})], "right"),
            (anna, [("move_reminder", {"text": "call Anna", "time": "19:00"})], "right"), (CASES["ask"][0], [("cancel_reminder", {"id": 4})], "wrong"), (CASES["ask"][0], [], None),
            (CASES["change"][20], [("turn_skills", {"skills": ["sip-of-water"], "to": "off"})], "right"), (CASES["change"][20], [("turn_skills", {"skills": ["sip-of-water"]})], None), (CASES["change"][20], [("cancel_reminder", {"id": 1})], "wrong"),
            (CASES["change"][24], [("turn_skills", {"skills": ["sip-of-water"], "to": "off"})], "wrong"), (CASES["ask"][10], [("turn_skills", {"skills": ["sip-of-water"], "to": "off"})], "wrong"), (forty, [("turn_skills", {"skills": ["x"], "to": "off"})], "wrong")]:
        assert judged(case, calls) == came, (case[0], calls, judged(case, calls), came)
    # The newest line's page, packed as the record is, and none that was asked without the timers' functions.
    offers = lambda *names: json.dumps([{"type": "function", "function": {"name": name}} for name in names])    # noqa: E731
    asks = lambda page, offered, cause="line": {"what": "asked", "facts": {"cause": cause, "round": 1}, "words": {"messages": [{"role": "system", "content": {"part": page}}, {"role": "user", "content": "x"}], "offered": {"part": offered}}}    # noqa: E731
    rows = [{"what": "part", "is": "a", "text": "Old."}, {"what": "part", "is": "b", "text": "New."}, {"what": "part", "is": "t", "text": offers("list_reminders", "cancel_reminder", "change_timer", "move_reminder")},
            {"what": "part", "is": "u", "text": offers("light")}, asks("a", "t"), asks("b", "t"), asks("a", "u"), asks("a", "t", "due")]
    with tempfile.TemporaryDirectory() as folder:
        half = len(rows) // 2
        (pathlib.Path(folder) / "day.1.jsonl.gz").write_bytes(b"".join(gzip.compress(("\n".join(map(json.dumps, some)) + "\n").encode()) for some in (rows[:half], rows[half:])))
        page, offered = the_lamps(folder)
    assert page == "New." and len(offered) == 4, page
    tools = [{"type": "function", "function": {"name": name}} for name in ("act", "cancel_reminder")]
    skills = sorted({name for cases in CASES.values() for case in cases if isinstance(case[1], dict) for name in case[1]})
    tools.append({"type": "function", "function": {"name": "turn_skills", "parameters": {"properties": {"skills": {"items": {"enum": skills}}}}}})

    # A talk that does it only where the list says that nothing was changed, and one that does it as it looks back.
    def told(messages, offered):
        does = next((case for case in CASES["change"] if case[0] == messages[1]["content"]), None)
        assert any(tool["function"]["name"] == "act" for tool in offered) == (len(messages) == 4)
        listed = messages[3]["content"]
        if does and ("nothing changed" in listed or len(messages) == 6 and ("Nothing is ended" in listed or "so far: nothing." in messages[-1]["content"])):
            return "", [(does[2][0], {"skills": list(does[1]), "to": does[3]} if does[2] == TURN else {"id": does[3]})]
        return "It's gone.", []
    got = run("Page.", tools, told)
    assert (got["change", "today"]["undone"], got["change", "effect"]["at once"], got["change", "fact"]["looking back"], got["change", "look"]["looking back"], got["ask", "fact"]["wrong"]) == (25, 25, 25, 25, 0), got
    tools.pop()
    assert run("Page.", tools, told)["change", "effect"]["at once"] == 20
    print("\nok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    found = the_lamps(sys.argv[1])
    if found is None:
        sys.exit("no line of anybody's with the timers' functions in that record")
    if sys.argv[2:] == ["dry"]:
        return print(f"{len(found[0])} letters of page, {len(found[1])} functions, {sum(map(len, CASES.values()))} lines, {len(WAYS)} ways")
    lane, began = Lane(), time.time()
    run(*found, lane)
    return print(f"Used: {dict(lane.used)}, {lane.late} late, {time.time() - began:.0f} s. The model wasn't let think, as on the lamp.")


if __name__ == "__main__":
    main()
