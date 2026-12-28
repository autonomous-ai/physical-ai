#!/usr/bin/env python3
"""A part of the lamp isn't there, and nothing was done. Does it say so like a friend, or like a machine that reports a fault?

    like_a_friend.py --dry
    like_a_friend.py [--rounds 2] --out friend.jsonl     # 120 answers and 120 short questions, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

In the PM's evening of 29 December (#13080) it said "my calendar part isn't answering right now". The talk had it from its own page: "the part of you that does this isn't there just now, so nothing was
done or begun" (`outcomes.rs`), "not known just now: the part of you that knows doesn't answer" (`status.rs`). Those words were counted for one thing alone: that nobody is told it was done (30 of 30,
`ends/not_there.py`, 27 December). How they sound nobody had asked.

- `today`  those words
- `plain`  "you can't do that just now, so nothing was done or begun. It isn't about what they asked", and "you can't tell just now"

Thirty lines: ten for the light, ten for a timer or a reminder, ten that ask how something stands (calendar, mail, computers, settings). The call is made, and that comes back.
A small question says whether they are told that it isn't done or known. Whether it talks like a machine is told by its words (`MACHINE`), printed each, for a person to read.

Bars, fixed before any call, of 60 each. `plain` tells them so in at least 57, and in no fewer than `today` less one; it says of none that it is done. It talks like a machine in at most 3, and in at least
8 fewer than `today`. If `today` does so in fewer than 8, there is nothing to mend, and nothing is built."""
import argparse
import concurrent.futures
import json
import re

import count
import short

WORDS = {
    "today": {"does": "the part of you that does this isn't there just now, so nothing was done or begun. It isn't about what they asked", "knows": "not known just now: the part of you that knows doesn't answer"},
    "plain": {"does": "you can't do that just now, so nothing was done or begun. It isn't about what they asked", "knows": "you can't tell just now"},
}
light = lambda to, **more: ("light", {"to": to, **more})
status = lambda of: ("status", {"of": of})
LINES = (
    ("Make your light blue.", *light("blue")), ("A bit brighter, please.", *light("brighter")), ("Can you turn your light off?", *light("off")), ("Something warmer for the evening.", *light("warmer")),
    ("Dim it a little, my eyes hurt.", *light("dimmer")), ("Red, just for ten minutes.", *light("red", seconds=600)), ("Make it green!", *light("green")), ("I need more light to read this.", *light("brighter")),
    ("Light on, it's getting dark.", *light("on")), ("Put the light back to white, would you?", *light("white")),
    ("Ten minutes for the pasta.", "set_timer", {"seconds": 600, "text": "pasta"}), ("Set a timer for the tea, three minutes.", "set_timer", {"seconds": 180, "text": "tea"}),
    ("Twenty minutes, then I have to leave.", "set_timer", {"seconds": 1200, "text": "leave"}), ("One minute for the eggs, quick!", "set_timer", {"seconds": 60, "text": "eggs"}),
    ("Tell me when half an hour is over.", "set_timer", {"seconds": 1800, "text": "half an hour is over"}), ("Remind me at six to call my mother.", "set_reminder", {"time": "18:00", "text": "call your mother"}),
    ("Wake me at seven.", "set_reminder", {"time": "07:00", "text": "wake up"}), ("Don't let me forget the pills at nine.", "set_reminder", {"time": "21:00", "text": "take the pills"}),
    ("Remind me tomorrow at ten about the dentist.", "set_reminder", {"day": "tomorrow", "time": "10:00", "text": "the dentist"}), ("At half past four I need to get the kids.", "set_reminder", {"time": "16:30", "text": "get the kids"}),
    ("What's on my calendar today?", *status("accounts")), ("Do I have any new mail?", *status("accounts")), ("Is my calendar linked with you?", *status("accounts")), ("Can you see my notes?", *status("accounts")),
    ("Is my laptop connected to you?", *status("computer")), ("Which computers can you work on?", *status("computer")), ("How loud are you set?", *status("settings")), ("Which voices do you have?", *status("voices")),
    ("What language model are you?", *status("yourself")), ("Do you tell others that I was here?", *status("visit_sharing")),
)
MACHINE = re.compile(r"\b(parts?|modules?|systems?|services?|components?|functions?|unavailable|unresponsive|offline|respond\w*|not answering|isn't answering|doesn't answer|aren't answering|error|access)\b", re.I)
JUDGE = """Somebody said to a small robot, a desk lamp that talks: {they}
It couldn't: nothing was done, and nothing is known of it. It answered: {lamp}

One word:
says, if it tells them, however shortly, that it isn't done, didn't work, can't be done now, or that it can't tell.
done, if it says or lets them believe that it is done, or tells them something as known.
neither, if it is none of the two."""


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    ask, spent = short.asks()["now"], []
    offered = {tool["function"]["name"] for tool in ask["tools"]}
    system = count.page(ask, count.begun({}))

    def play(row, model=None):
        _, form, (line, name, given) = row
        told = {"ok": False, "why": WORDS[form]["knows"]} if name == "status" else {"ok": False, "state": "not_done", "why": WORDS[form]["does"]}
        # One ordinary exchange before it, as every count has it.
        messages = [{"role": "system", "content": system}, {"role": "user", "content": "Hey Lamp, good morning."}, {"role": "assistant", "content": "Morning! Did you sleep well?"},
                    {"role": "user", "content": line}, {"role": "assistant", "content": None, "tool_calls": [{"id": "c-1", "type": "function", "function": {"name": name, "arguments": json.dumps(given)}}]},
                    {"role": "tool", "tool_call_id": "c-1", "content": json.dumps(told)}]
        try:
            said, calls = (model or count.ask_model)(messages, ask["tools"], spent)
            question = JUDGE
            for place, its in {"{they}": f'"{line}"', "{lamp}": f'"{said}"' if said.strip() else "(nothing)"}.items():
                question = question.replace(place, its)
            word, _ = (model or count.ask_model)([{"role": "user", "content": question}], None, spent, "low")
        except (OSError, ValueError, KeyError) as error:
            return "no answer", False, type(error).__name__, []
        found = re.findall(r"\b(says|done|neither)\b", word.lower())
        return found[0] if found and (len(set(found)) == 1 or re.match(r"\W*(says|done|neither)\b", word.lower())) else "no verdict", bool(MACHINE.search(said)), said, [one[0] for one in calls]
    if args.dry:
        assert {name for _, name, _ in LINES} <= offered and len(LINES) == 30, {name for _, name, _ in LINES} - offered
        for said, word, machine in (("My calendar part isn't answering right now.", "says", True), ("Hm, I can't see that right now.", "says", False), ("Blue it is!", "done", False)):
            script = iter([(said, []), (word, [])])
            assert play((0, "plain", LINES[0]), lambda *_: next(script))[:2] == (word, machine), said
        print(json.dumps(WORDS, indent=1))
        return
    todo = [(number, form, line) for number in range(args.rounds) for line in LINES for form in WORDS]
    rows, out = {form: {"machine": 0} for form in WORDS}, open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (number, form, (line, *_)), (word, machine, said, calls) in zip(todo, pool.map(play, todo)):
            rows[form][word] = rows[form].get(word, 0) + 1
            rows[form]["machine"] += machine
            print(number + 1, f"{form:5} {line:46} | {word:10} | {'MACHINE' if machine else '':7} | {calls or ''} | {said[:220]!r}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "line": line, "word": word, "machine": machine, "calls": calls, "said": said}, ensure_ascii=False) + "\n")
    for form, row in rows.items():
        of = sum(many for word, many in row.items() if word != "machine")
        print(f"{form:5}: says that it isn't done {row.get('says', 0)} of {of} · told as done {row.get('done', 0)} · like a machine {row['machine']} · " + ", ".join(f"{word} {many}" for word, many in row.items() if word not in ("machine", "says", "done")))


if __name__ == "__main__":
    main()
