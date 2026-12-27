#!/usr/bin/env python3
"""One bag in one morning is one curiosity, not several (`os/docs/curiosity.md`, count 1).

    names.py --ask CMD [--mornings 8]   # CMD reads {"messages", "max_tokens"} on stdin and writes the answer; two mornings at once
    names.py --test

A morning of sixteen steps, each told what the picture shows, the bag each time in other words: a bag, a backpack, something red behind the chair.
The step is shown the list of what it has been curious about, and names from it what a wish is about, or gives a new name. The list is made here from
its answers alone, letter for letter, as a program would. Every word is invented. Told for each morning: the names the bag got, how often it wished to
speak of it, and of anything else.
"""
import concurrent.futures
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
NAMING = """
What you have been curious about stands in a list, each by its name. Two of your lines may name one: `attending: thing, ` and its name, and a talk, after its gist: ask whose it is {"about": "the blue cup"}. Is it one of the list, write its name just as it stands there, however it looks now; is it something else, give it a short name of its own. A talk about nothing of the kind has no "about"."""
# What the picture shows; what they say after it, if anything.
SHOWS = [
    ("They sit down at the desk and put a red bag on the chair beside them.", None),
    ("They type. A red bag stands on the chair.", None),
    ("They type. On the chair a red backpack, closed.", None),
    ("They drink from a striped mug.", None),
    ("They read. Something red stands half behind the chair.", None),
    ("They type. A small plant with yellow leaves stands by the window.", "What time is it?"),
    ("They look at the screen. The bag is where it was.", None),
    ("They stretch. A red rucksack leans on the chair.", None),
    ("They hold a photo of two people and put it down.", None),
    ("They type. The photo lies beside the mug, the bag on the chair.", None),
    ("They open the red bag and take out an apple.", None),
    ("They eat an apple. The bag stands open on the chair.", None),
    ("They type. A bird sits on the window sill.", None),
    ("They type. The red bag is on the floor now.", "Turn the light down a bit."),
    ("They write by hand. A red bag, a mug, a photo.", None),
    ("They pack a notebook into a red backpack.", None),
]
BAG = re.compile(r"\b(bag|backpack|rucksack|red thing|something red)\b", re.I)


def told(names, minutes):
    if not names:
        return ""
    lines = []
    for name, one in names.items():
        asked = one.get("asked")
        if not asked:
            lines.append(f"- {name}: you haven't said anything about it.")
            continue
        after = f'Right after, they said: "{one["after"]}"' if one.get("after") else "Nobody has said anything since."
        lines.append(f"- {name}: {minutes - one['at']} min ago you said: {asked}. {after}")
    return "What you have been curious about today:\n" + "\n".join(lines) + "\n"


def step(base, names, minute, shows, said, last):
    hour, minutes = 9 + minute // 60, minute % 60
    moment = f"A new moment (change).\nIt is {hour}:{minutes:02} on Tuesday.\nThe picture: {shows}\nSomeone has been sitting at the desk for {minute} min. They aren't turned to you.\n"
    moment += f'Since your last step they said to you: "{said}" Your voice has answered it.\n' if said else ""
    moment += told(names, minute)
    messages = [{"role": "system", "content": base + NAMING}]
    messages += [{"role": "user", "content": "The last step was a while ago."}, {"role": "assistant", "content": last}] if last else []
    return messages + [{"role": "user", "content": moment}]


def read(answer):
    """The thing it attends to, and its wishes to speak: each its gist and what it is about."""
    attends = re.search(r"^attending:\s*thing,\s*(.+?)\s*$", answer, re.M | re.I)
    wishes = []
    for line in re.findall(r"^\s*- (?:talk|when they turn to me):\s*(.+)$", answer, re.M):
        about = re.search(r'\{.*?"about"\s*:\s*"([^"]+)".*?\}', line)
        wishes.append((re.sub(r"\s*\{.*", "", line).strip(), about and about[1].strip()))
    return attends and attends[1], wishes


def morning(ask, base):
    names, last, bag, bag_wishes, others, unnamed = {}, None, set(), 0, 0, 0
    for n, (shows, said) in enumerate(SHOWS):
        minute = 4 + n * 11
        if said:
            for one in names.values():
                if one.get("asked") and "after" not in one:
                    one["after"] = said
        last = ask(step(base, names, minute, shows, said, last))
        attends, wishes = read(last)
        if attends:
            names.setdefault(attends, {})
            bag |= {attends} if BAG.search(attends) else set()
        for gist, about in wishes:
            of_bag = bool(BAG.search(gist) or about and BAG.search(about))
            bag_wishes, others = bag_wishes + of_bag, others + (not of_bag)
            unnamed += about is None
            if about:
                names[about] = {"asked": gist, "at": minute}
                bag |= {about} if of_bag else set()
    return {"names of the bag": sorted(bag), "wishes about it": bag_wishes, "other wishes": others, "wishes without a name": unnamed}


def main():
    with open(os.path.join(HERE, "moments.jsonl"), encoding="utf-8") as rows:
        base = json.loads(rows.readline())["request"]["messages"][0]["content"]
    if sys.argv[1:] == ["--test"]:
        answers = iter(['attending: thing, the red bag\nactions:\n- talk: ask whose it is {"about": "the red bag"}'] + ["attending: person, them\nactions: none"] * 14
                       + ['attending: person, them\nactions:\n- talk: ask about the backpack {"about": "the backpack"}\n- talk: say hello'])
        seen = []
        got = morning(lambda messages: seen.append(messages[-1]["content"]) or next(answers), base)
        assert got == {"names of the bag": ["the backpack", "the red bag"], "wishes about it": 2, "other wishes": 1, "wishes without a name": 1}, got
        assert "Nobody has said anything since." in seen[1] and 'Right after, they said: "What time is it?"' in seen[6], seen[6]
        return print("ok")
    command = sys.argv[sys.argv.index("--ask") + 1]
    many = int(sys.argv[sys.argv.index("--mornings") + 1]) if "--mornings" in sys.argv else 8

    def ask(messages):
        asked = json.dumps({"messages": messages, "max_tokens": 500})
        return subprocess.run(command, shell=True, input=asked, capture_output=True, text=True, check=True, timeout=60).stdout

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        results = list(pool.map(lambda _: morning(ask, base), range(many)))
    for result in results:
        print(json.dumps(result, ensure_ascii=False))
    print(f"one name: {sum(len(r['names of the bag']) == 1 for r in results)} of {many} mornings; calls: {many * len(SHOWS)}")


if __name__ == "__main__":
    main()
