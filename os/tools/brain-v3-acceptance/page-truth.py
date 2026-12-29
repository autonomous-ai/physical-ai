#!/usr/bin/env python3
"""What the thinking's page says of the room, held against the scene that was played: there it is written down who came, who spoke and when.

    page-truth.py one SCENE_FILE FOLDER [--speed N] [--keep FILE]     one play: a line of JSON for `all`; the pictures alone go to FILE
    page-truth.py again SCENE_FILE FILE                 the same from what was kept, with no new play
    page-truth.py all FILE...                           the table over many plays
    page-truth.py --test

`page_lines.py` (Stage) holds the page of a real lamp against its own senses. What no sensor tells, it can't check; and where a sense and the page are wrong
together, neither can it. Here the senses are played, so what is wrong was made wrong by `pai-world` or on the way to the page. **What a camera or an ear takes
wrongly in a real room isn't in it.**

What the lamp does on purpose is no fault here: somebody counts as here for 80 s after they were last seen (20 s of `room/presence` and `STAY_US`), whom a line is for
isn't said once nobody has been there for 15 s, and behind a closed slide or a shut camera it hears nothing. **Not judged: `known_in_view`**, as no scene says `humans/familiar`.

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
SLACK = 1.5
KNOWN_WORDS = {"arrive", "leave", "sit", "stand", "say", "talk", "speak", "sound", "phone", "look", "end", "known", "another", "lamp", "laugh", "knock", "stop", "slide", "camera",
               "mute", "unmute", "touch", "air", "does", "remind", "photo", "print", "restart", "face"}
CALL = re.compile(r"^(hey |hi |ok |okay )?lamp\b", re.I)
# As `pai-world` has them (`lib.rs`, `talk.rs`), in seconds: what each word on the page is to mean.
TALKING, VERDICT, RUN, MINUTE, GONE, NOBODY, QUIET = 2.0, 30.0, 3, 60.0, 80.0, 15.0, 300.0
FACTS = ("people_in_view", "here", "someone_talking", "talking_to", "room", "heard")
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
        self.people, self.lines, self.blind, self.deaf = [(0.0, 0)], [], [(0.0, False)], [(0.0, False)]
        one = other = False
        for at, word, rest in self.events:
            if word in ("arrive", "leave"):
                one = word == "arrive"
            elif word == "another" and rest in ("arrives", "leaves"):
                other = rest == "arrives"
            elif word in ("camera", "slide"):
                self.blind.append((at, rest in ("shut", "closed")))
            if word in ("mute", "unmute", "slide", "camera"):
                self.deaf.append((at, word == "mute" or rest in ("closed", "shut")))
            if word == "say":
                self.lines.append((at, at, rest))
            elif word in ("talk", "sound"):
                self.lines.append((at, seconds(rest), ""))
            elif word == "speak":
                until, _, words = rest.partition(" ")
                self.lines.append((at, seconds(until), words))
            self.people.append((at, one + other))
        # A line that begins or ends behind the closed slide, or while muted, is heard by nobody.
        self.lines = [line for line in self.lines if not any(Scene.at(self.deaf, moment) for moment in line[:2])]

    @staticmethod
    def at(changes, moment):
        return [value for since, value in changes if since <= moment][-1]

    @staticmethod
    def stood(changes, at, slack):
        """What has stood for `slack` before `at` and goes on as long: else None."""
        values = {value for (since, value), (until, _) in zip(changes, changes[1:] + [(float("inf"), None)]) if since <= at + slack and until > at - slack and until > since}
        return values.pop() if len(values) == 1 else None

    def lately(self, at, within):
        return [line for line in self.lines if line[0] <= at and line[1] >= at - within]


def people_since(scene, at):
    """For how long nobody has been there."""
    if Scene.at(scene.people, at):
        return 0.0
    left = [when for (when, n), (_, before) in zip(scene.people[1:], scene.people) if when <= at and n == 0 and before]
    return at - max(left) if left else float("inf")


def judge(scene, at, picture, slack):
    """{fact: (how, told, true)} of one page."""
    out = {}
    say = lambda fact, told, true: out.__setitem__(fact, (OPEN if true is None else RIGHT if told == true else WRONG, told, true))
    seeing, hearing = Scene.stood(scene.blind, at, slack + 3) is False, Scene.stood(scene.deaf, at, slack + 3) is False
    if seeing:
        people = Scene.stood(scene.people, at, slack)
        say("people_in_view", picture.get("people_in_view"), people)
        since = max([when for (when, n), (_, before) in zip(scene.people[1:], scene.people) if when <= at and n == 0 and before] or [0.0])
        someone = None if people is None or (people == 0 and at - since < GONE + 2 * slack and any(n for when, n in scene.people if when <= at)) else people > 0
        if someone is False and any(CALL.match(line[2]) and line[0] - slack <= at <= line[1] + GONE + 2 * slack for line in scene.lines):
            someone = None  # Who calls it by its name is there, seen or not.
        say("here", (picture.get("here") or {}).get("someone", False), someone)
    if hearing:
        near = scene.lately(at + slack, TALKING + 2 * slack)
        over = [line for line in scene.lines if line[0] <= at - slack and line[1] >= at + slack]
        say("someone_talking", picture.get("someone_talking"), True if over else False if not near else None)
        told, heard = picture.get("talking_to"), [line for line in scene.lines if line[0] <= at + slack]
        last = heard[-1] if heard else None
        if not last or last[1] < at - VERDICT - slack:
            out["talking_to"] = (RIGHT if told == "unknown" else WRONG, told, "nobody spoke lately")
        elif CALL.match(last[2]) and people_since(scene, at) <= NOBODY - slack and at - VERDICT + slack <= last[1] <= at - 2 * slack:
            out["talking_to"] = (RIGHT if told == "lamp" else WRONG, told, "called by its name")
        else:
            out["talking_to"] = (OPEN, told, None)
        ends, words = sorted(line[1] for line in scene.lines), sorted(line[1] for line in scene.lines if line[2])
        many = len([end for end in ends if at - MINUTE + slack <= end <= at - slack]) >= RUN
        none = not [end for end in ends if at - MINUTE - 2 * slack <= end <= at + slack]
        long = at > QUIET + 2 * slack and not [end for end in ends if at - QUIET - 2 * slack <= end <= at + slack]
        room = picture.get("room")
# "Unknown" is no answer, so it's neither right nor wrong, but where nobody has spoken for five minutes: that's quiet, by the world's own word.
        true = "quiet" if long else "busy" if many else "not busy" if none else None
        wrong = room != "quiet" if long else room == "quiet" if many else room == "busy"
        out["room"] = (OPEN if true is None else WRONG if wrong else OPEN if room == "unknown" or true == "not busy" else RIGHT, room, true)
        ago, before = (picture.get("heard") or {}).get("spoke_ms_ago"), [end for end in words if end <= at - slack]
        if len(before) == len([end for start, end, said in scene.lines if said and start <= at + slack]):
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


def one(check, scene_file, folder, speed, keep=None):
    name, scene, why = begin(scene_file)
    requests = check.stepped(check.asked(os.path.join(folder, "brain", "thought.asked.jsonl")))
    if not why and not requests:
        why = "the thinking was asked nothing"
    if why:
        return {"scene": name, "not": why}
    messages = check.read(os.path.join(folder, "rec.jsonl"))
    face = next((m.at_us for m in check.on(messages, "humans/faces/tracked") if m.payload.get("faces")), None)
    if face is None:
        return {"scene": name, "not": "no look with a face in the record"}
    zero, worlds, pages, last = face - scene.first_arrival * 1e6, check.on(messages, "world/state"), [], 0
    for request in sorted(requests, key=check.request_us):
        at_us, picture = check.request_us(request), picture_of(check, request)
        while last + 1 < len(worlds) and worlds[last + 1].at_us <= at_us:
            last += 1
        world = worlds[last].payload if worlds else {}
        if picture is not None:
            pages.append([round((at_us - zero) / 1e6, 2), picture, {fact: world.get(fact) for fact in FACTS}])
    kept = {"scene": name, "speed": speed, "pages": pages}
    if keep:
        with open(keep, "w", encoding="utf-8") as out:
            json.dump(kept, out)
    return judged(scene, kept)


def begin(scene_file):
    name = os.path.basename(scene_file).removesuffix(".scene")
    with open(scene_file, encoding="utf-8") as text:
        scene = Scene(text.read())
    return name, scene, f"a word it doesn't know: {', '.join(scene.strange)}" if scene.strange else "nobody arrives in it" if scene.first_arrival is None else None


def judged(scene, kept):
    facts, wrong, pages, clean, slack = {}, {}, 0, 0, SLACK * max(1.0, kept["speed"])
    for at, picture, world in kept["pages"]:
        if at < slack:
            continue
        pages += 1
        found = judge(scene, at, picture, slack)
        clean += not any(how == WRONG for how, *_ in found.values())
        for fact, (how, told, true) in found.items():
            facts.setdefault(fact, {RIGHT: 0, WRONG: 0, OPEN: 0})[how] += 1
            if how == WRONG:
                same = value(world, fact) == told
                one = wrong.setdefault(fact, {"fact": fact, "at": at, "told": told, "true": true, "world_too": same, "last": at})
                one["last"] = at
    return {"scene": kept["scene"], "pages": pages, "clean": clean, "facts": facts, "wrong": list(wrong.values())}


def value(picture, fact):
    if fact == "here":
        return (picture.get("here") or {}).get("someone", False)
    return (picture.get("heard") or {}).get("spoke_ms_ago") if fact == "heard.spoke_ms_ago" else picture.get(fact)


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
    print("\n| the first of each | from and to, s | it says | the scene has | `world/state` says so too |\n|---|---:|---|---|---|")
    for row in judged:
        for fact in dict.fromkeys(one["fact"] for one in row["wrong"]):
            its = next(one for one in row["wrong"] if one["fact"] == fact)
            print(f"| {row['scene']}, {fact} | {its['at']} to {its['last']} | {its['told']} | {its['true']} | {'yes' if its['world_too'] else 'no'} |")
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
    page = lambda **told: {"people_in_view": 1, "here": {"someone": True}, "someone_talking": False, "talking_to": "unknown", "room": "unknown"} | told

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
    spoke = {"heard": {"spoke_ms_ago": 10_000}}
    assert wrong((30, page(talking_to="lamp", **spoke))) == [], wrong((30, page(talking_to="lamp", **spoke)))
    assert wrong((30, page(**spoke))) == [("talking_to", "called by its name")]
    assert wrong((80, page(talking_to="lamp", heard={"spoke_ms_ago": 60_000}))) == [("talking_to", "nobody spoke lately")]
    assert wrong((30, page(talking_to="lamp", heard={"spoke_ms_ago": 20_000}))) == [("heard.spoke_ms_ago", 10_000)]
    ago = {"heard": {"spoke_ms_ago": 75_000}}
    assert wrong((95, page(**ago))) == [("someone_talking", True)] and wrong((95, page(someone_talking=True, **ago))) == []
    assert wrong((60, page(someone_talking=True, heard={"spoke_ms_ago": 40_000}))) == [("someone_talking", False)]
    late = {"heard": {"spoke_ms_ago": 10_000}}
    assert wrong((140, page(room="quiet", **late))) == [("room", "busy")] and wrong((140, page(room="busy", **late))) == []
    gone = {"people_in_view": 0, "heard": {"spoke_ms_ago": 70_000}}
    assert ("room", "not busy") in wrong((206, page(room="busy", here={"someone": False}, people_in_view=0, heard={"spoke_ms_ago": 76_000})))
    assert wrong((160, page(room="busy", people_in_view=0, heard={"spoke_ms_ago": 30_000}))) == [], "20 s after they left somebody is still here"
    long = text.replace("3:30 end", "6:00 end")
    assert "here" not in dict(wrong((200, page(**gone)), scene=long)) and ("here", False) in wrong((240, page(**gone)), scene=long), "80 s it holds a stay"
    closed = "0:05 arrive\n0:10 slide closed\n0:20 say Hey Lamp, hello.\n0:30 slide open\n0:36 phone 0:50\n1:00 end\n"
    assert wrong((40, page()), scene=closed) == [], wrong((40, page()), scene=closed)
    unseen = "0:05 arrive\n0:10 leave\n3:00 say Hey Lamp, hello.\n6:00 end\n"
    voice = lambda at: dict(wrong((at, page(people_in_view=0, talking_to="lamp" if at < 200 else "unknown", heard={"spoke_ms_ago": 1000 * (at - 182)})), scene=unseen))
    assert "here" not in voice(190) and "here" in voice(300), (voice(190), voice(300))
    called = "0:05 arrive\n0:10 leave\n0:30 say Hey Lamp, hello.\n1:00 end\n"
    assert wrong((40, page(people_in_view=0, heard={"spoke_ms_ago": 10_000})), scene=called) == []
    assert play([(12, page())], scene=text + "4:00 pass 900\n")["not"].startswith("a word it doesn't know: pass")
    assert "nothing" in play([])["not"]
    with contextlib.redirect_stdout(io.StringIO()) as out:
        table([play([(12, page()), (13, page(people_in_view=0))]), play([])])
    assert "1 scenes, 2 pages, 1 without a wrong one of these facts: 50 of 100. 1 scenes not judged." in out.getvalue() and "| people_in_view | 2 | 1 | 50.0 | too few | 0 | a 1 |" in out.getvalue(), out.getvalue()
    print("ok")


def main(argv):
    if argv[:1] == ["--test"]:
        return test()
    if argv[:1] == ["again"] and len(argv) == 3:
        with open(argv[2], encoding="utf-8") as text:
            return print(json.dumps(judged(begin(argv[1])[1], json.load(text))))
    if argv[:1] == ["one"] and len(argv) >= 3:
        speed = float(argv[argv.index("--speed") + 1]) if "--speed" in argv else 1.0
        return print(json.dumps(one(load_check(), argv[1], argv[2], speed, argv[argv.index("--keep") + 1] if "--keep" in argv else None)))
    if argv[:1] == ["all"] and argv[1:]:
        rows = []
        for path in argv[1:]:
            with open(path, encoding="utf-8") as lines:
                rows += [json.loads(line[line.index("{"):]) for line in lines if '{"scene"' in line]
        return table(rows)
    sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
