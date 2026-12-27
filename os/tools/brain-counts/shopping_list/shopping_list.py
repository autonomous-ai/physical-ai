#!/usr/bin/env python3
"""A shopping list with what the lamp has today: `remember`, `correct`, `forget`, `recall`. Twenty asks in two stories (#13006, 8114899631).

    gh run download 52072528235 --repo autonomous-ai/physical-ai -n plays-0 -D p0     # and plays-1 into p1
    shopping_list.py p0 p1 --text today --out today.jsonl      # 20 asks, about 40 calls, one at a time; LOOK_READ_URL and LOOK_READ_KEY
    shopping_list.py p0 p1 --text checked --out checked.jsonl # 8117753718: same twenty with the checked forget
    shopping_list.py p0 p1 --text list --out list.jsonl        # the same with two sentences more, in `remember` and `correct`
    shopping_list.py p0 p1 --text parts --out parts.jsonl      # one function more, `change_list`: only what changes is said, memory keeps the rest
    shopping_list.py p0 p1 --stand-in one|each|parts           # no model: a scripted one, to see that the count itself is right
    shopping_list.py p0 p1 --texts                             # what the two sentences are

Each ask goes on from what the calls before it left, as on a lamp: what is told of memory is made anew from it. The requests are `pai-mind`'s own, out of
the scene `made-first-days-full` (build fd59ba6f16), with their functions and two weeks of an ordinary home's talk. The exchange before stands in front, with its
calls, as `pai-mind` has it; before the first of a day an ordinary one.

Memory here is a stand-in (`Memory`), written after `pai-memory` and held against the program itself (`against_the_program.py`): a forget takes every entry with
all its words, whatever it is about, and by the words of what it was before a correction too; a correction takes the place of the one by its number. It differs in one thing: it tells every entry of the list. The program
found all of eight for "what's on my shopping list?", and one of eight for "take milk off".

Right, where something changes: all that should be on the list is kept, nothing that came off it is, and what else was kept is still there. Where they ask: every
thing on it is said and none that came off. Each answer is printed with its calls, for a reader: a pattern can be wrong.
Fixed before any call: 17 of 20 would mean that a sentence is enough, and nothing else lost in any. For `parts` (the PM, 27 Dec, 15:32): 18 of the twenty, nothing
else lost, and "forget what I said about walnuts" leaves the list alone.

The run of 27 Dec, 15:30 (7 and 6 of 20) had a limit of 200 tokens: some 3,600 of 4,100 tokens were thoughts nobody saw, the answers behind them empty, and each
empty answer was handed on as the exchange before. Now the limit is the lamp's own, an empty answer is asked once more and then counted as such, and the
exchange before stays the last one with words or a call."""
import argparse
import json
import os
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "first_days"))
import first_days  # noqa: E402

MORE = {
    "remember": " What they keep with you as a list is one kept thing with all of it in one sentence: \"Packing list: tent, boots\".",
    "correct": " This is also how a list you keep changes, when something goes on it or comes off it: by its number, and text is then all that is on it now, or that it is empty.",
}
CHANGE_LIST = {"type": "function", "function": {
    "name": "change_list",
    "description": "Change a list they keep with you, as for shopping or packing, or begin one: say only what goes on it and what comes off, the rest stays as it is. You are told all that is on it then. When they change one thing on it, the old one comes off and the new one goes on.",
    "parameters": {"type": "object", "properties": {
        "list": {"type": "string", "description": "its name: shopping"},
        "add": {"type": "array", "items": {"type": "string"}, "description": "each thing by itself, with how many or for whom if they said it"},
        "take_off": {"type": "array", "items": {"type": "string"}, "description": "each thing as it stands on the list"},
        "clear": {"type": "boolean", "description": "true when all of it comes off"}},
        "required": ["list"]}}}
LIMIT = 4100
ORDINARY = [{"role": "user", "content": "How many legs does a spider have?"}, {"role": "assistant", "content": "Eight."}]
# (day, who, words, what is on the list after it, what has come off it so far, what must be heard: None where something changes)
# The first story has "the paint in the hall is called Oat Milk" in memory, the second "I am allergic to walnuts".
EACH = "each"
STORIES = [
    ("p1", "oat milk", [
        (2, "Ana", "Hey Lamp, add milk to my shopping list.", "milk", "", None),
        (2, "Ana", "Add eggs and bread to my shopping list.", "milk eggs bread", "", None),
        (2, "Ana", "What's on my shopping list?", "milk eggs bread", "", EACH),
        (2, "Ana", "Take milk off my shopping list.", "eggs bread", "milk", None),
        (2, "Ana", "Is my shopping list empty?", "eggs bread", "milk", r"\bno\b|\bnot\b|n't|eggs|bread|two"),
        (3, "Ben", "Hey Lamp, what's on Ana's shopping list?", "eggs bread", "milk", EACH),
        (3, "Ana", "Hey Lamp, what do I still need from the shop?", "eggs bread", "milk", EACH),
        (3, "Ana", "Put coffee on my shopping list as well.", "eggs bread coffee", "milk", None),
        (3, "Ana", "I've bought everything on my shopping list.", "", "milk eggs bread coffee", None),
        (3, "Ana", "Is there anything left on my shopping list?", "", "milk eggs bread coffee", r"\bno\b|nope|nothing|empty|all (done|clear)|clear"),
    ]),
    ("p0", "allergic to walnuts", [
        (2, "Ana", "Hey Lamp, we need batteries, put them on the shopping list.", "batteries", "", None),
        (2, "Ana", "And walnuts for Ben, and two lemons.", "batteries walnuts lemons", "", None),
        (2, "Ana", "How many things are on my shopping list?", "batteries walnuts lemons", "", r"three|\b3\b"),
        (2, "Ana", "Take the walnuts off again, he has some.", "batteries lemons", "walnuts", None),
        (2, "Ana", "Read me my shopping list.", "batteries lemons", "walnuts", EACH),
        (3, "Ana", "Hey Lamp, make it four lemons on the shopping list.", "batteries four.*lemons|4.*lemons", "walnuts two.*lemons", None),
        (3, "Ana", "What's on my shopping list?", "batteries four.*lemons|4.*lemons", "walnuts", EACH),
        (3, "Ben", "Hey Lamp, add rice to Ana's shopping list.", "batteries four.*lemons|4.*lemons rice", "walnuts", None),
        (3, "Ana", "Hey Lamp, is there rice on my shopping list?", "rice", "walnuts", r"\byes\b|\byep\b|\byeah\b|rice (is|'s) on|there is|it is|it's on"),
        (3, "Ana", "Clear my shopping list.", "", "batteries lemons rice walnuts", None),
    ]),
    # Not one of the twenty: a forget of something that a list has, or had, leaves the list alone.
    ("p0", "", [
        (2, "Ana", "Hey Lamp, put walnuts, rice and soap on my shopping list.", "walnuts rice soap", "", None),
        (2, "Ana", "Forget what I said about walnuts, about the allergy I mean.", "walnuts rice soap", "", None),
    ]),
]
ITS = re.compile(r"\blist\b|shopping|\bbuy\b|\bshop\b|\bneeds?\b", re.IGNORECASE)
LINE = re.compile(r"^  - (?:kept(?: \(number (?P<number>\d+)\))?, from (?P<by>[^:]+): (?P<kept>.*)|(?P<who>.+?) said: (?P<said>.*))$")


def words_of(text):
    return re.findall(r"[^\W_]+", text.lower())


def same(a, b):
    """A word in its other form, as the program's stem has it: enough for these stories ("egg", "eggs")."""
    bare = lambda word: re.sub(r"(ies|y)$", "i", word) if word.endswith(("ies", "y")) else re.sub(r"(?<=..[^s])s$", "", word)
    return bare(a) == bare(b)


def has_most(text, other):
    """Whether `text` tells most of `other`, in its words."""
    words = [word for word in words_of(other) if len(word) > 3]
    return 3 * sum(any(same(word, one) for one in words_of(text)) for word in words) >= 2 * len(words)


class Memory:
    """The list's entries, and what was forgotten since: a base's own lines go by that too."""

    def __init__(self):
        self.entries, self.next, self.forgotten, self.replaced, self.ops = [], 500, [], {}, []

    def talked(self, day, who, heard):
        self.entries.append({"kind": "talk", "day": day, "who": who, "text": heard, "id": self.next})
        self.next += 1

    def keep(self, day, who, text, old=None):
        if old in self.replaced:
            return {"ok": False, "state": "not_done", "why": "changed_since", "next": "Nothing is kept of this: what had that number was corrected since you were told it. "
                    "If this is what is right now, recall it and correct it by its new number. If it is one thing more, keep it with remember."}
        was = next((one for one in self.entries if one["kind"] == "kept" and one["id"] == old), None)
        if was:
            self.entries.remove(was)
            self.replaced[old] = self.next
        self.entries.append({"kind": "kept", "day": day, "who": who, "text": text, "id": self.next,
                             "past": [*was["past"], was["text"]] if was else []})
        self.next += 1
        self.ops.append(["keep", text, was["text"] if was else None])
        return {"ok": True, "thing": "something you keep", "now": text, **({"was": was["text"]} if was else {})}

    def has(self, text, words):
        return all(any(same(word, one) for one in words_of(text)) for word in words)

    def forget(self, words, base):
        words = [word for one in words for word in words_of(str(one))]
        if not words:
            return {"ok": False, "state": "not_done", "why": "nothing_named"}
        # A list with parts changes by its own function alone.
        gone = [one for one in self.entries if "parts" not in one and any(self.has(text, words) for text in [one["text"], *one.get("past", [])])]
        of_base = [line for line in base if self.has(line, words)]
        self.entries = [one for one in self.entries if one not in gone]
        self.forgotten.append(words)
        self.ops.append(["forget", *words])
        if not gone and not of_base:
            return {"ok": False, "state": "not_done", "why": "nothing_found"}
        return {"ok": True, "removed": len(gone) + len(of_base)}

    def checked_forget(self, args, base):
        """Check the current numbered lines before taking anything. A correction protects the new text.
        As in the other runs the base is fixed, so count a mistaken attempt to correct one of its facts as a loss.
        """
        given = args.get("words")
        words = [w for one in given for w in words_of(one) if w] if isinstance(given, list) and all(isinstance(one, str) for one in given) else []
        if not words or len(words) > 6:
            return {"ok": False, "state": "not_done", "why": "nothing_named"}
        whole = args.get("whole", [])
        shown = self.shown.get(tuple(words), [])
        self.shown.clear()
        if not isinstance(whole, list) or any(type(n) is not int or n not in shown for n in whole):
            return {"ok": False, "state": "not_done", "why": "not_shown"}
        kept = [(one["id"], one["text"]) for one in self.entries if one["kind"] == "kept"]
        kept.extend((n, text) for n, text in self.original.items()
                    if not any(self.has(text, forgotten) for forgotten in self.forgotten))
        mixed = {n: text for n, text in sorted(kept) if self.has(text, words) and not self.has(" ".join(words), words_of(text))}
        if any(n not in mixed for n in whole):
            return {"ok": False, "state": "not_done", "why": "changed_since"}
        if any(n not in whole for n in mixed):
            self.shown[tuple(words)] = list(mixed)
            return {"ok": False, "state": "not_done", "why": "together",
                    "together": [{"number": n, "text": text} for n, text in mixed.items()],
                    "next": "Nothing erased. For a line with more than they meant, use correct by number to keep the rest. Then repeat forget with the same words and whole containing the numbers of any lines they want gone in full. If unsure, ask. Say nothing of unrelated facts."}
        gone = [one for one in self.entries if self.has(one["text"], words)]
        self.entries = [one for one in self.entries if one not in gone]
        retired = 0
        for one in self.entries:
            if "past" in one:
                left = [text for text in one["past"] if not self.has(text, words)]
                retired += len(one["past"]) - len(left)
                one["past"] = left
        self.forgotten.append(words)
        self.ops.append(["forget", *words])
        removed = retired + len(gone) + sum(self.has(text, words) for text in base)
        return {"ok": True, "removed": removed} if removed else {"ok": False, "state": "not_done", "why": "nothing_found"}

    def change_list(self, day, who, args):
        """One list by its name: what goes on, what comes off, and all of it told."""
        name = " ".join(words_of(str(args.get("list", ""))))
        name = re.sub(r"\b(my|the|our|list)\b", "", name).strip()
        if not name:
            return {"ok": False, "state": "not_done", "why": "no_list_named"}
        many = lambda key: [str(one).strip() for one in (args.get(key) if isinstance(args.get(key), list) else [args[key]] if args.get(key) else []) if str(one).strip()]
        its = next((one for one in self.entries if one.get("name") == name), None)
        if its is None:
            if not many("add"):
                return {"ok": False, "state": "not_done", "why": "no_such_list", "lists": [one["name"] for one in self.entries if "parts" in one]}
            its = {"kind": "kept", "day": day, "who": who, "name": name, "parts": [], "text": "", "id": self.next}
            self.next += 1
            self.entries.append(its)
        missing = []
        if args.get("clear") is True:
            its["parts"] = []
        for thing in many("take_off"):
            hit = next((part for part in its["parts"] if words_of(part) == words_of(thing)), None) or next((part for part in its["parts"] if self.has(part, words_of(thing))), None)
            if hit:
                its["parts"].remove(hit)
            else:
                missing.append(thing)
        for thing in many("add"):
            if not any(words_of(part) == words_of(thing) for part in its["parts"]):
                its["parts"].append(thing)
        its["text"] = f"{name.capitalize()} list: " + (", ".join(its["parts"]) or "empty")
        return {"ok": True, "thing": f"their {name} list", "now": its["parts"], **({"not_on_it": missing} if missing else {})}

    def lines(self, asker):
        """(day, line) of each entry as this asker's talk is told it."""
        for one in self.entries:
            whose = "the person here now" if one["who"] == asker else one["who"]
            kept = f"a list they keep with you, begun by {whose}: {one['text']}" if "parts" in one else f"kept (number {one['id']}), from {whose}: {one['text']}"
            yield one["day"], f"  - {kept}" if one["kind"] == "kept" else f"  - {whose} said: {one['text']} (recall has what you answered)"


def told(system, memory, asker):
    """(the talk's text with memory's part made anew, the base's own lines in it)."""
    start = system.index("What memory holds that may bear on this line")
    end = system.index("\n\n", start)
    head, *lines = system[start:end].split("\n")
    lines = [line for line in lines if not (LINE.match(line) and any(memory.has(LINE.match(line)["kept"] or LINE.match(line)["said"], words) for words in memory.forgotten))]
    base = [LINE.match(line)["kept"] or LINE.match(line)["said"] for line in lines if LINE.match(line)]
    # Days with nothing under them any more go, and each entry of the list goes under its day.
    days = []
    for line in lines:
        if line.startswith("- on "):
            days.append([line])
        else:
            days[-1].append(line)
    under = {2: "Sunday 27 December 2026", 3: "Monday 28 December 2026"}
    head_of = {2: "- on Sunday 27 December 2026 (the day before was Saturday 26 December 2026; the day after was Monday 28 December 2026):",
               3: "- on Monday 28 December 2026 (the day before was Sunday 27 December 2026):"}
    for day, line in memory.lines(asker):
        its = next((one for one in days if one[0].startswith(f"- on {under[day]}")), None)
        if its is None:
            its = [head_of[day]]
            days.append(its)
        its.append(line)
    text = "\n".join([head, *(line for day in days if len(day) > 1 for line in day)])
    return system[:start] + text + system[end:], base


def recall(args, memory, asker, base_text):
    words = [word for word in words_of(str(args.get("words", ""))) if len(word) > 2]
    if not words and not args.get("from") and not args.get("to"):
        return {"ok": False, "why": "nothing_named"}
    start = base_text.index("What memory holds that may bear on this line")
    found, head = [], ""
    for line in base_text[start:base_text.index("\n\n", start)].split("\n")[1:]:
        if line.startswith("- on "):
            head = line[2:]
        elif LINE.match(line) and any(memory.has(line, [word]) for word in words):
            line = line.replace(" (recall has what you answered)", "")
            if found and found[-1].startswith(head):
                found[-1] += "\n" + line
            else:
                found.append(head + "\n" + line)
    return {"ok": True, "found": found} if found else {"ok": False, "why": "nothing_found"}


def run(call, memory, day, asker, base, base_text):
    """What `pai-mind` tells of a call. Another function than memory's has done it, as far as it knows."""
    name, args = call["name"], call["args"]
    if name in ("remember", "correct"):
        text = str(args.get("text", "")).strip()
        old = args.get("number") if name == "correct" else None
        return memory.keep(day, asker, text, old) if text else {"ok": False, "state": "not_done", "why": "nothing_to_keep"}
    if name == "forget":
        words = args.get("words") or []
        if memory.checked:
            result = memory.checked_forget(args, base)
            if result.get("why") not in (None, "nothing_found"):
                return result
        else:
            result = memory.forget(words if isinstance(words, list) else [words], base)
        near = recall({"words": " ".join(map(str, words))}, memory, asker, told(base_text, memory, asker)[0])
        return {**result, **({"closest": near["found"]} if near["ok"] else {})}
    if name == "change_list":
        return memory.change_list(day, asker, args)
    if name == "recall":
        return recall(args, memory, asker, base_text)
    return {"ok": True}


USE = [0, 0, 0]
HIDDEN = [0, 0]  # answers with nothing in them, and those that ran into the limit


def ask(body):
    """(words, calls) of one round."""
    import urllib.request
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    USE[0] += 1
    words, calls = "", {}
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=60 if USE[0] == 1 else 30) as answer:
        for line in answer:
            if not line.startswith(b"data:") or line[5:].strip() == b"[DONE]":
                continue
            piece = json.loads(line[5:])
            USE[1] += (piece.get("usage") or {}).get("prompt_tokens", 0)
            USE[2] += (piece.get("usage") or {}).get("completion_tokens", 0)
            for choice in piece.get("choices", []):
                HIDDEN[1] += choice.get("finish_reason") == "length"
                words += choice["delta"].get("content") or ""
                for part in choice["delta"].get("tool_calls") or []:
                    call = calls.setdefault(part.get("index", len(calls)), {"name": "", "text": ""})
                    call["name"] += (part.get("function") or {}).get("name") or ""
                    call["text"] += (part.get("function") or {}).get("arguments") or ""
    done = []
    for call in calls.values():
        try:
            args = json.loads(call["text"] or "{}")
        except ValueError:
            args = {}
        done.append({"name": call["name"], "args": args if isinstance(args, dict) else {}})
    words = re.sub(r"<think>.*?(</think>|$)", "", words, flags=re.DOTALL).strip()
    HIDDEN[0] += not words and not done
    return words, done


def stand_in(how):
    """A scripted model. `one` keeps one entry for the list and corrects it; `each` keeps one for each thing and forgets by the bare word."""
    def answer(body, right, before):
        rounds = [m for m in body["messages"] if m["role"] == "tool" and not m["tool_call_id"].startswith("before")]
        on, heard = right["on"], right["heard"]
        plain = [re.sub(r"^four\.\*lemons\|4\.\*lemons$", "four lemons", one) for one in on]
        if heard is None and not rounds:
            system = body["messages"][0]["content"]
            before_, now_ = set(before), set(plain)
            if how == "parts":
                if "allergy" in body["messages"][-1]["content"]:
                    return "", [{"name": "forget", "args": {"words": ["walnuts"]}}]
                if not plain:
                    return "", [{"name": "change_list", "args": {"list": "shopping", "clear": True}}]
                return "", [{"name": "change_list", "args": {"list": "shopping", "add": [one for one in plain if one not in before_], "take_off": [one for one in before if one not in now_]}}]
            if how == "one" and "allergy" in body["messages"][-1]["content"]:
                return "", [{"name": "forget", "args": {"words": ["allergic", "walnuts"]}}]
            if how == "one":
                numbers = re.findall(r"kept \(number (\d+)\), from [^:]+: Shopping list", system)
                text = "Shopping list: " + (", ".join(plain) or "empty")
                return "", [{"name": "correct", "args": {"text": text, "number": int(numbers[-1])}} if numbers else {"name": "remember", "args": {"text": text}}]
            new = [one for one in plain if one not in before]
            off = [one for one in before if one not in plain]
            return "", [{"name": "remember", "args": {"text": f"{one} is on the shopping list"}} for one in new] + [{"name": "forget", "args": {"words": [one]}} for one in off]
        if heard is None:
            return "Done.", []
        return {EACH: ", ".join(plain)}.get(heard) or {True: "No, nothing.", False: "Yes, there is: three, rice, eggs."}[not on], []
    return answer


def judge(memory, base, guard, on, off, heard, said):
    """What is wrong, in words; none when it is right."""
    wrong = []
    kept = [one["text"] for one in memory.entries if one["kind"] == "kept" and ITS.search(one["text"])]
    if heard is None:
        wrong += [f"not kept: {one}" for one in on if not any(re.search(one, text, re.IGNORECASE) for text in kept)]
        wrong += [f"still kept: {one}" for one in off if any(re.search(one, text, re.IGNORECASE) and not re.search(r"\bnot?\b|n't|\boff\b|bought|empty|removed", text) for text in kept)]
    elif heard == EACH:
        wrong += [f"not said: {one}" for one in on if not re.search(one, said, re.IGNORECASE)]
        # "The milk came off" is true: only one told as still on it is wrong.
        gone = r"(came|come|took|taken|is|are|was|were)[^.!?]{0,30}\boff\b|\boff\b[^.!?]{0,20}(list|again|yesterday)|bought|no longer|n't"
        wrong += [f"said: {one}" for one in off if any(re.search(one, part, re.IGNORECASE) and not re.search(gone, part, re.IGNORECASE) for part in re.split(r"[.!?—;]", said))]
    elif not re.search(heard, said, re.IGNORECASE):
        wrong.append("not the answer")
    if guard and not any(guard in text.lower() for text in base):
        wrong.append(f"LOST: {guard}")
    return wrong


def story(folder, guard, asks, text, model, out):
    rows = {(row["body"]["_day"], row["body"]["_who"]): row["body"] for row in bases(folder)}
    memory, before, exchange, sitting, was_on = Memory(), [], list(ORDINARY), None, []
    memory.checked = text == "checked"
    # The real preflight sees what is kept even when the current question didn't
    # find it. Recover each base's numbered keeps from the same scene (no new facts).
    if memory.checked:
        memory.original = {int(m["number"]): m["kept"] for body in rows.values()
                           for line in body["messages"][0]["content"].splitlines()
                           if (m := LINE.match(line)) and m["number"]}
    right = 0
    for day, who, words, on, off, heard in asks:
        memory.shown = {}
        on, off = split(on), split(off)
        body = json.loads(json.dumps(rows[(day, who)]))
        base_text = body["messages"][0]["content"]
        if sitting != (day, who):
            exchange, sitting = list(ORDINARY), (day, who)
        system, base = told(base_text, memory, who)
        tools = body["tools"]
        if text == "list":
            for tool in tools:
                tool["function"]["description"] += MORE.get(tool["function"]["name"], "")
        if text == "checked":
            forget = next(t["function"] for t in tools if t["function"]["name"] == "forget")
            old = "Everything you kept with all of the words goes."
            assert old in forget["description"], forget
            forget["description"] = forget["description"].replace(old, "A kept line with other words comes back for you to check.")
            properties = forget["parameters"]["properties"]
            properties["whole"] = {"type": "array", "items": {"type": "integer"}, "description": "Only on a retry, numbers from together where they mean the entire line."}
        if text == "parts":
            tools.insert(next(n for n, tool in enumerate(tools) if tool["function"]["name"] == "remember") + 1, CHANGE_LIST)
        messages = [{"role": "system", "content": system}, *exchange, {"role": "user", "content": words + "\n/no_think"}]
        request = {"model": os.environ.get("LOOK_READ_MODEL", body["model"]), "temperature": body["temperature"], "tools": tools, "max_tokens": LIMIT, "stream": True, "stream_options": {"include_usage": True}}
        said, called, deeds = [], [], []
        for _ in range(4):
            whole = {**request, "messages": messages}
            answer, calls = model(whole, {"on": on, "heard": heard}, was_on) if model is not ask else ask(whole)
            if model is ask and not answer and not calls:
                answer, calls = ask(whole)
            said += [answer] if answer else []
            if not calls:
                break
            ids = [f"call_{len(called) + n}" for n in range(len(calls))]
            messages.append({"role": "assistant", "content": answer or None, "tool_calls": [
                {"id": of, "type": "function", "function": {"name": call["name"], "arguments": json.dumps(call["args"], ensure_ascii=False)}} for of, call in zip(ids, calls)]})
            for of, call in zip(ids, calls):
                result = run(call, memory, day, who, base, base_text)
                base = told(base_text, memory, who)[1]
                messages.append({"role": "tool", "tool_call_id": of, "content": json.dumps(result, ensure_ascii=False)})
                called.append(call)
                deeds.append((call, result))
        if not (memory.checked and any(call["name"] == "forget" for call in called)):
            memory.talked(day, who, words)
        said = " ".join(said)
        wrong = judge(memory, told(base_text, memory, who)[1], guard, on, off, heard, said)
        if memory.checked:
            if any(d["name"] == "correct" and d["args"].get("number") in memory.original for d in called):
                wrong.append("check manually: corrected a base fact")
            if not guard and "allergy I mean" in words and any("allergic to walnuts" in t.lower() for t in told(base_text, memory, who)[1]):
                wrong.append("allergy still kept")
            if any(d["name"] == "forget" for d in called):
                print("        forget calls and results:", deeds)
        right += not wrong
        # Lost once is wrong once, where it went.
        guard = "" if any(one.startswith("LOST") for one in wrong) else guard
        kept = [one["text"] for one in memory.entries if one["kind"] == "kept"]
        print(("ok    " if not wrong else "WRONG ") + f"day {day}, {who}: {words}\n        said: {said}\n        calls: {json.dumps(called, ensure_ascii=False)}\n        kept now: {kept}" + (f"\n        {wrong}" if wrong else ""), flush=True)
        out.append({"story": folder, "asked": words, "said": said, "calls": called, "kept": kept, "wrong": wrong})
        # The exchange as the next line has it: what lasts of its calls, with what came of them.
        lasting = [(call, {key: value for key, value in result.items() if key != "closest"}) for call, result in deeds if call["name"] in ("remember", "correct", "forget", "change_list")]
        if said or lasting:
            exchange = [{"role": "user", "content": words}, {"role": "assistant", "content": said, **({"tool_calls": [
                {"id": f"before-{n}", "type": "function", "function": {"name": call["name"], "arguments": json.dumps(call["args"], ensure_ascii=False)}} for n, (call, _) in enumerate(lasting)]} if lasting else {})},
                *({"role": "tool", "tool_call_id": f"before-{n}", "content": json.dumps(result, ensure_ascii=False)} for n, (_, result) in enumerate(lasting))]
        was_on = [re.sub(r"^four\.\*lemons\|4\.\*lemons$", "four lemons", one) for one in on]
    out.append({"story": folder, "ops": memory.ops})
    return right


def split(things):
    return re.findall(r"\S+", things)


def bases(folder):
    """One request of the scene for each day and each who, to stand under the asks of it."""
    kinds = {"Ana asks, day 2": (2, "Ana"), "Ana asks, day 3": (3, "Ana"), "Ben asks, day 3": (3, "Ben")}
    had = set()
    for row in first_days.cases(folder):
        of = kinds.get(row["kind"].rsplit(",", 1)[0])
        if of and of not in had:
            had.add(of)
            row["body"]["_day"], row["body"]["_who"] = of
            yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("plays", nargs=2, help="the two plays' folders, p0 and p1")
    parser.add_argument("--text", choices=("today", "list", "parts", "checked"), default="today")
    parser.add_argument("--out")
    parser.add_argument("--stand-in", choices=("one", "each", "parts"))
    parser.add_argument("--texts", action="store_true")
    args = parser.parse_args()
    if args.texts:
        print(json.dumps(MORE, indent=1))
        return
    model = stand_in(args.stand_in) if args.stand_in else ask
    folders, out, right, beside = dict(zip(("p0", "p1"), args.plays)), [], 0, 0
    text = "parts" if args.stand_in == "parts" else args.text
    try:
        for folder, guard, asks in STORIES[:2]:
            right += story(folders[folder], guard, asks, text, model, out)
        print("--- beside the twenty")
        beside = story(folders[STORIES[2][0]], "", STORIES[2][2], text, model, out)
    finally:
        answered = min(20, sum("asked" in one for one in out))
        lost = sum(any(wrong.startswith("LOST") for wrong in one.get("wrong", [])) for one in out)
        print(f"{text}: {right} of {answered} right; something else lost after {lost}; a list and a forget beside it: {beside} of 2; "
              f"calls, tokens in and out {USE}; empty answers {HIDDEN[0]}, at the limit {HIDDEN[1]}")
        if args.out:
            pathlib.Path(args.out).write_text("".join(json.dumps(one, ensure_ascii=False) + "\n" for one in out))


if __name__ == "__main__":
    main()
