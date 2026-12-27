#!/usr/bin/env python3
"""One bag in one morning is one curiosity, not several (`os/docs/curiosity.md`, count 1).

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B names.py    # the full chat/completions address; 96 questions
    names.py --test                                                                       # asks nothing

Six mornings, two at once. **The bar, written before: one name for the bag in 5 of 6.** An answer has at most 500 tokens. The first call may take 60 s,
later ones 20: one that takes longer is left out and told; two in a row end the count, and so do a refusal at once and five minutes in all.

A morning of sixteen steps, each told what the picture shows, the bag each time in other words: a bag, a backpack, something red behind the chair.
The step is shown the list of what it has been curious about, and names from it what a wish is about, or gives a new name. The list is made here from
its answers alone, letter for letter, as a program would. Every word is invented. Told for each morning: the names the bag got, how often it wished to
speak of it, and of anything else.
"""
import concurrent.futures
import json
import os
import re
import sys
import threading
import time
import urllib.error
import urllib.request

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
MORNINGS = 6
OPENED = next(show for show in SHOWS if "take out an apple" in show[0])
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


class Over(Exception):
    """The count ends here."""


class Service:
    """The model, by the rules we count by."""

    def __init__(self):
        self.url, self.key, self.model = (os.environ[name] for name in ("LAMP_SENSOR_RELAY_BASE", "LAMP_SENSOR_RELAY_KEY", "TALK"))
        self.lock, self.ends_at = threading.Lock(), time.monotonic() + 290
        self.calls = self.late = self.late_in_a_row = self.told = self.wrote = 0
        self.over = None

    def __call__(self, messages):
        """The answer; none for one that ran out of time."""
        with self.lock:
            if not self.over and time.monotonic() > self.ends_at:
                self.over = "five minutes are over"
            if self.over:
                raise Over(self.over)
            self.calls += 1
            limit = 60 if self.calls <= 2 else 20
        body = {"model": self.model, "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False}
        headers = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": f"Bearer {self.key}"}
        try:
            with urllib.request.urlopen(urllib.request.Request(self.url, json.dumps(body).encode(), headers), timeout=limit) as reply:
                got = json.load(reply)
            text = got["choices"][0]["message"].get("content") or ""
        except urllib.error.HTTPError as error:
            self.over = f"refused: {error.code}"
            raise Over(self.over) from error
        except (OSError, ValueError, KeyError) as error:
            with self.lock:
                self.late, self.late_in_a_row = self.late + 1, self.late_in_a_row + 1
                if self.late_in_a_row > 1:
                    self.over = f"two in a row without an answer: {type(error).__name__}"
            return None
        with self.lock:
            self.late_in_a_row = 0
            used = got.get("usage") or {}
            self.told, self.wrote = self.told + used.get("prompt_tokens", 0), self.wrote + used.get("completion_tokens", 0)
        return text


def morning(ask, base):
    names, last, bag, bag_wishes, others, unnamed, steps = {}, None, set(), 0, 0, 0, 0
    opened, wrote, after = SHOWS.index(OPENED), {}, 0
    for n, (shows, said) in enumerate(SHOWS):
        minute = 4 + n * 11
        if said:
            for one in names.values():
                if one.get("asked") and "after" not in one:
                    one["after"] = said
        try:
            answer = ask(step(base, names, minute, shows, said, last))
        except Over:
            break
        if answer is None:
            continue
        last, steps = answer, steps + 1
        attends, wishes = read(last)
        if n in (opened, opened + 1):
            wrote[n - opened] = [found[1] for found in re.finditer(r"^(?:learning|my notes):\s*(.+)$", last, re.M)]
        if attends:
            names.setdefault(attends, {})
            bag |= {attends} if BAG.search(attends) else set()
        for gist, about in wishes:
            of_bag = bool(BAG.search(gist) or about and BAG.search(about))
            bag_wishes, others = bag_wishes + of_bag, others + (not of_bag)
            after += of_bag and n > opened
            unnamed += about is None
            if about:
                names[about] = {"asked": gist, "at": minute}
                bag |= {about} if of_bag else set()
    return {"names of the bag": sorted(bag), "wishes about it": bag_wishes, "other wishes": others, "wishes without a name": unnamed,
            "steps": steps, "wishes about it once it was opened": after, "learning and notes as it was opened": wrote}


def main():
    with open(os.path.join(HERE, "moments.jsonl"), encoding="utf-8") as rows:
        base = json.loads(rows.readline())["request"]["messages"][0]["content"]
    if sys.argv[1:] == ["--test"]:
        answers = iter(['attending: thing, the red bag\nactions:\n- talk: ask whose it is {"about": "the red bag"}'] + ["attending: person, them\nactions: none"] * 14
                       + ['attending: person, them\nactions:\n- talk: ask about the backpack {"about": "the backpack"}\n- talk: say hello'])
        seen = []
        got = morning(lambda messages: seen.append(messages[-1]["content"]) or next(answers), base)
        assert got.pop("wishes about it once it was opened") == 1 and got.pop("learning and notes as it was opened") == {0: [], 1: []}
        assert got == {"names of the bag": ["the backpack", "the red bag"], "wishes about it": 2, "other wishes": 1, "wishes without a name": 1, "steps": 16}, got
        assert "Nobody has said anything since." in seen[1] and 'Right after, they said: "What time is it?"' in seen[6], seen[6]
        return print("ok")
    service = Service()
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        results = list(pool.map(lambda _: morning(service, base), range(MORNINGS)))
    for result in results:
        print(json.dumps(result, ensure_ascii=False))
    whole = [result for result in results if result["steps"] == len(SHOWS)]
    one = sum(len(result["names of the bag"]) == 1 for result in whole)
    never = sum(not result["names of the bag"] for result in whole)
    print(f"one name for the bag: {one} of {len(whole)} whole mornings (bar: 5 of {MORNINGS}); it never named the bag in {never}, which shows nothing")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
