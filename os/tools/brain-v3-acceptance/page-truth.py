#!/usr/bin/env python3
"""What the thinking's page says of the room, held against the scene that was played: there it is written down who came, who spoke and when.

    page-truth.py one SCENE_FILE FOLDER [--speed N]     one play: a line of JSON for `all`
    page-truth.py all FILE...                           the table over many plays
    page-truth.py --test

`page_lines.py` (Stage) holds the page of a real lamp against its own senses. What no sensor tells, it can't check; and where a sense and the page are wrong
together, neither can it. Here the senses are played, so what is wrong was made wrong by `pai-world` or on the way to the page. **What a camera or an ear takes
wrongly in a real room isn't in it.**

The scene's clock is found by its first arrival and the first look with a face in it. A fact is judged only when it has stood in the scene for `SLACK` seconds (as many
times that as the scene plays faster): what is about to change is `open`, neither right nor wrong. A scene with a word this doesn't know (`pass`, a second
play before it) isn't judged at all, and says so. It prints facts, scenes and seconds; the words are the scenes' own."""
import contextlib
import importlib.util
import io
import json
import os
import re
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SLACK, TOLD_US = 1.5, 1_000_000
KNOWN_WORDS = {"arrive", "leave", "sit", "stand", "say", "talk", "speak", "sound", "phone", "look", "end", "known", "another", "lamp", "laugh", "knock", "stop", "slide", "camera",
               "mute", "unmute", "touch", "air", "does", "remind", "photo", "print", "restart", "face"}
CALL = re.compile(r"^(hey |hi |ok |okay )?lamp\b", re.I)
# As `pai-world` has them (`lib.rs`, `talk.rs`), in seconds: what each word on the page is to mean.
TALKING, VERDICT, RUN, MINUTE, GONE = 2.0, 30.0, 3, 60.0, 20.0
RIGHT, WRONG, OPEN = "right", "wrong", "open"
# Stage, 29 Dec, before any number was there: of 100 that were judged this many are right, each fact by itself, as here the senses are.
BAR = 99


def seconds(text):
    parts = [float(part) for part in text.split(":")]
    return sum(part * 60 ** n for n, part in enumerate(reversed(parts)))


class Scene:
    def __init__(self, text):
        self.events = []
        for line in text.splitlines():
            if line.strip() and not line.startswith("#"):
                at, word, *rest = line.split(None, 2)
                self.events.append((seconds(at), word, rest[0].strip() if rest else ""))
        self.strange = sorted({word for _, word, _ in self.events} - KNOWN_WORDS)
        self.first_arrival = next((at for at, word, _ in self.events if word == "arrive"), None)
        self.people, self.named, self.lines, self.blind, self.deaf = [(0.0, 0)], [(0.0, 0)], [], [(0.0, False)], [(0.0, False)]
        one, other, known, other_known = False, False, False, False
        for at, word, rest in self.events:
            if word in ("arrive", "leave"):
                one = word == "arrive"
            elif word == "another" and rest in ("arrives", "leaves"):
                other = rest == "arrives"
            elif word == "another" and rest.startswith("known"):
                other_known = rest != "known nobody"
            elif word == "known":
                known = rest != "nobody"
            elif word in ("camera", "slide"):
                self.blind.append((at, rest in ("shut", "closed")))
            if word in ("mute", "unmute", "slide"):
                self.deaf.append((at, word == "mute" or rest == "closed"))
            if word == "say":
                self.lines.append((at, at, rest))
            elif word in ("talk", "phone", "sound"):
                self.lines.append((at, seconds(rest), ""))
            elif word == "speak":
                until, _, words = rest.partition(" ")
                self.lines.append((at, seconds(until), words))
            self.people.append((at, one + other))
            self.named.append((at, min(1, (one and known) + (other and other_known))))

    @staticmethod
    def stood(changes, at, slack):
        """What has stood for `slack` before `at` and goes on as long: else None."""
        values = {value for (since, value), (until, _) in zip(changes, changes[1:] + [(float("inf"), None)]) if since <= at + slack and until > at - slack and until > since}
        return values.pop() if len(values) == 1 else None

    def lately(self, at, within):
        return [line for line in self.lines if line[0] <= at and line[1] >= at - within]


def judge(scene, at, picture, slack):
    """{fact: (how, told, true)} of one page."""
    out = {}
    say = lambda fact, told, true: out.__setitem__(fact, (OPEN if true is None else RIGHT if told == true else WRONG, told, true))
    seeing, hearing = Scene.stood(scene.blind, at, slack + 3) is False, Scene.stood(scene.deaf, at, slack + 3) is False
    if seeing:
        people = Scene.stood(scene.people, at, slack)
        say("people_in_view", picture.get("people_in_view"), people)
        say("known_in_view", picture.get("known_in_view"), Scene.stood(scene.named, at, slack))
        since = max([when for (when, n), (_, before) in zip(scene.people[1:], scene.people) if when <= at and n == 0 and before] or [0.0])
        someone = None if people is None or (people == 0 and at - since < GONE + 2 * slack) else people > 0
        say("here", (picture.get("here") or {}).get("someone", False), someone)
    if hearing:
        near = scene.lately(at + slack, TALKING + 2 * slack)
        over = [line for line in scene.lines if line[0] <= at - slack and line[1] >= at + slack]
        say("someone_talking", picture.get("someone_talking"), True if over else False if not near else None)
        told, heard = picture.get("talking_to"), [line for line in scene.lines if line[0] <= at + slack]
        last = heard[-1] if heard else None
        if not last or last[1] < at - VERDICT - slack:
            out["talking_to"] = (WRONG if told == "lamp" else RIGHT, told, "nobody spoke lately")
        elif CALL.match(last[2]) and at - VERDICT + slack <= last[1] <= at - 2 * slack:
            out["talking_to"] = (RIGHT if told == "lamp" else WRONG, told, "called by its name")
        else:
            out["talking_to"] = (OPEN, told, None)
        ends = sorted(line[1] for line in scene.lines)
        many = len([end for end in ends if at - MINUTE + slack <= end <= at - slack]) >= RUN
        none = not [end for end in ends if at - MINUTE - 2 * slack <= end <= at + slack]
        room = picture.get("room")
        out["room"] = (WRONG if room == "busy" and none or room == "quiet" and many else OPEN if not many and not none else RIGHT, room, "many lines" if many else "none for a minute" if none else None)
        ago, before = (picture.get("heard") or {}).get("spoke_ms_ago"), [end for end in ends if end <= at - slack]
        if len(before) == len([end for start, end, _ in scene.lines if start <= at + slack]):
            true = at - before[-1] if before else None
            out["heard.spoke_ms_ago"] = (RIGHT if (ago is None) == (true is None) and (ago is None or abs(ago / 1000 - true) <= 2 * slack) else WRONG, ago, None if true is None else round(true * 1000))
    return out


def picture_of(check, request):
    """The picture as this ask's newest message has it, in small letters as `texts` gives it."""
    words = "\n".join(check.texts({"messages": (request.get("body", request).get("messages") or [])[-1:]}))
    found = [line for line in words.split("\n") if line.startswith("the picture: ")]
    try:
        return json.loads(found[-1][len("the picture: "):]) if found else None
    except ValueError:
        return None


def one(check, scene_file, folder, speed):
    name = os.path.basename(scene_file).removesuffix(".scene")
    with open(scene_file, encoding="utf-8") as text:
        scene = Scene(text.read())
    why = f"a word it doesn't know: {', '.join(scene.strange)}" if scene.strange else "nobody arrives in it" if scene.first_arrival is None else None
    requests = check.stepped(check.asked(os.path.join(folder, "brain", "thought.asked.jsonl")))
    if not why and not requests:
        why = "the thinking was asked nothing"
    if why:
        return {"scene": name, "not": why}
    messages = check.read(os.path.join(folder, "rec.jsonl"))
    face = next((m.at_us for m in check.on(messages, "humans/faces/tracked") if m.payload.get("faces")), None)
    if face is None:
        return {"scene": name, "not": "no look with a face in the record"}
    zero, slack = face - scene.first_arrival * 1e6, SLACK * max(1.0, speed)
    worlds, facts, wrong, pages, clean = check.on(messages, "world/state"), {}, [], 0, 0
    for request in requests:
        at_us, picture = check.request_us(request), picture_of(check, request)
        at = (at_us - zero) / 1e6
        if picture is None or at < 0:
            continue
        pages += 1
        found = judge(scene, at, picture, slack)
        clean += not any(how == WRONG for how, *_ in found.values())
        for fact, (how, told, true) in found.items():
            count = facts.setdefault(fact, {RIGHT: 0, WRONG: 0, OPEN: 0})
            count[how] += 1
            if how == WRONG:
                last = next((m.payload for m in reversed(worlds) if m.at_us <= at_us + TOLD_US // 10), {})
                same = last.get(fact) == told if fact in last and not isinstance(told, (dict, list)) else None
                wrong.append({"fact": fact, "at": round(at, 1), "told": told, "true": true, "world_too": same})
    return {"scene": name, "pages": pages, "clean": clean, "facts": facts, "wrong": wrong}


def table(rows):
    judged, left = [row for row in rows if "pages" in row], [row for row in rows if "not" in row]
    pages, clean = sum(row["pages"] for row in judged), sum(row["clean"] for row in judged)
    print(f"{len(judged)} scenes, {pages} pages, {clean} without a wrong one of these facts: {100 * clean / max(pages, 1):.0f} of 100. {len(left)} scenes not judged.\n")
    print("| on the page | judged | wrong | of 100 | the bar | open | scenes with a wrong one |\n|---|---:|---:|---:|---|---:|---|")
    for fact in sorted({fact for row in judged for fact in row["facts"]}):
        n = {how: sum(row["facts"].get(fact, {}).get(how, 0) for row in judged) for how in (RIGHT, WRONG, OPEN)}
        where = [f"{row['scene']} {row['facts'][fact][WRONG]}" for row in judged if row["facts"].get(fact, {}).get(WRONG)]
        told = n[RIGHT] + n[WRONG]
        print(f"| {fact} | {told} | {n[WRONG]} | {100 * n[WRONG] / max(told, 1):.1f} | {'too few' if told < 100 else 'held' if 100 * n[RIGHT] >= BAR * told else 'missed'} | {n[OPEN]} | {', '.join(where[:12])}{f' and {len(where) - 12} more' if len(where) > 12 else ''} |")
    print("\n| the first of each | at, s | it says | the scene has | `world/state` says so too |\n|---|---:|---|---|---|")
    for row in judged:
        for fact in dict.fromkeys(one["fact"] for one in row["wrong"]):
            its = next(one for one in row["wrong"] if one["fact"] == fact)
            print(f"| {row['scene']}, {fact} | {its['at']} | {its['told']} | {its['true']} | {'?' if its['world_too'] is None else 'yes' if its['world_too'] else 'no'} |")
    whys = {}
    for row in left:
        whys.setdefault(row["not"], []).append(row["scene"])
    for why, names in whys.items():
        print(f"\nNot judged, {why}: {len(names)}")


def load_check():
    spec = importlib.util.spec_from_file_location("check", os.path.join(HERE, "check.py"))
    check = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(check)
    return check


def test():
    import base64
    check = load_check()
    text = "# a desk\n0:05 arrive\n0:20 say Hey Lamp, what's up?\n1:30 talk 1:40\n2:00 say One.\n2:05 say Two.\n2:10 say Three.\n2:30 leave\n3:30 end\n"
    zero = 1_000_000_000
    page = lambda **told: {"people_in_view": 1, "known_in_view": 0, "here": {"someone": True}, "someone_talking": False, "talking_to": "unknown", "room": "unknown"} | told

    def play(pages, scene=text, speed=1):
        with tempfile.TemporaryDirectory() as folder:
            os.mkdir(os.path.join(folder, "brain"))
            with open(os.path.join(folder, "a.scene"), "w") as out:
                out.write(scene)
            row = lambda at, topic, body: {"recv_us": at, "header": {"at_us": at, "topic": topic}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}
            with open(os.path.join(folder, "rec.jsonl"), "w") as out:
                for tenth in range(0, 100, 2):
                    out.write(json.dumps(row(zero + tenth * 100_000, "humans/faces/tracked", {"faces": [{}] if tenth >= 50 else []})) + "\n")
                out.write(json.dumps(row(zero + 9_000_000, "world/state", {"room": "busy"})) + "\n")
            with open(os.path.join(folder, "brain", "thought.asked.jsonl"), "w") as out:
                for at, picture in pages:
                    out.write(json.dumps({"scene_us": int(zero + at * 1e6), "body": {"messages": [{"role": "user", "content": f"A new moment.\nThe picture: {json.dumps(picture)}\nMore."}]}}) + "\n")
            return one(check, os.path.join(folder, "a.scene"), folder, speed)

    wrong = lambda *pages, **more: [(w["fact"], w["true"]) for w in play(pages, **more)["wrong"]]
    assert wrong((12, page())) == [], wrong((12, page()))
    assert wrong((12, page(people_in_view=0))) == [("people_in_view", 1)]
    assert wrong((6, page(people_in_view=0))) == [], "just arrived: open"
    assert wrong((12, page(known_in_view=1))) == [("known_in_view", 0)]
    spoke = {"heard": {"spoke_ms_ago": 10_000}}
    assert wrong((30, page(talking_to="lamp", **spoke))) == [], wrong((30, page(talking_to="lamp", **spoke)))
    assert wrong((30, page(**spoke))) == [("talking_to", "called by its name")]
    assert wrong((80, page(talking_to="lamp", heard={"spoke_ms_ago": 60_000}))) == [("talking_to", "nobody spoke lately")]
    assert wrong((30, page(talking_to="lamp", heard={"spoke_ms_ago": 20_000}))) == [("heard.spoke_ms_ago", 10_000)]
    assert wrong((95, page())) == [("someone_talking", True)] and wrong((95, page(someone_talking=True))) == []
    assert wrong((60, page(someone_talking=True, heard={"spoke_ms_ago": 40_000}))) == [("someone_talking", False)]
    late = {"heard": {"spoke_ms_ago": 10_000}}
    assert wrong((140, page(room="quiet", **late))) == [("room", "many lines")] and wrong((140, page(room="busy", **late))) == []
    gone = {"people_in_view": 0, "heard": {"spoke_ms_ago": 70_000}}
    assert ("room", "none for a minute") in wrong((206, page(room="busy", here={"someone": False}, people_in_view=0, heard={"spoke_ms_ago": 76_000})))
    assert wrong((160, page(room="busy", people_in_view=0, heard={"spoke_ms_ago": 30_000}))) == [], "20 s after they left somebody is still here"
    assert ("here", False) in wrong((200, page(**gone)))
    assert play([(12, page())], scene=text + "4:00 pass 900\n")["not"].startswith("a word it doesn't know: pass")
    assert "nothing" in play([])["not"]
    with contextlib.redirect_stdout(io.StringIO()) as out:
        table([play([(12, page()), (13, page(people_in_view=0))]), play([])])
    assert "1 scenes, 2 pages, 1 without a wrong one of these facts: 50 of 100. 1 scenes not judged." in out.getvalue() and "| people_in_view | 2 | 1 | 50.0 | too few | 0 | a 1 |" in out.getvalue(), out.getvalue()
    print("ok")


def main(argv):
    if argv[:1] == ["--test"]:
        return test()
    if argv[:1] == ["one"] and len(argv) >= 3:
        speed = float(argv[argv.index("--speed") + 1]) if "--speed" in argv else 1.0
        return print(json.dumps(one(load_check(), argv[1], argv[2], speed)))
    if argv[:1] == ["all"] and argv[1:]:
        rows = []
        for path in argv[1:]:
            with open(path, encoding="utf-8") as lines:
                rows += [json.loads(line[line.index("{"):]) for line in lines if '{"scene"' in line]
        return table(rows)
    sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
