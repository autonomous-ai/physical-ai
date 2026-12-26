#!/usr/bin/env python3
"""Does the thinking ask again when it is told how often it asked, and that nobody answered?

Writes one request a line for the thinking's model (the PM's 8087459580 on #12964, 4). Every person
and line is invented. The moments are written as `os/crates/thought/src/stream.rs` writes them at
b1af015c6e; `opening.txt` is what that build sent as its opening. Arm `today` is that; arm `told` has
one line more, after "You spoke last" or where that would stand.

    cases.py > requests.jsonl            # {"case", "arm", "kind", "body"}, today and told in turn
    cases.py --mark answers.jsonl        # {"case", "arm", "answer"} a line: counts, and what it wished to say
"""
import collections, json, pathlib, re, sys

HERE = pathlib.Path(__file__).parent
NAME = "What's your name?"
BAG = "What's in the bag under the desk?"
UNKNOWN = "somebody; who it is isn't known just now"


def lasted(s):
    return f"{s} s" if s < 60 else f"{s // 60} min"


def told(what, times, last_s):
    often = {1: "once", 2: "twice"}.get(times, f"{times} times")
    last = f", {lasted(last_s)} ago" if times == 1 else f", the last {lasted(last_s)} ago"
    return f'You asked them "{what}" {often}{last}. They haven\'t answered.'


# What was said or done, oldest first: seconds before now, words. `old` stands in the history, the
# rest under "What has happened since". No picture goes with it: what it sees stands in its own last notes.
def moment(here, old, since, times, last, *, note=None, page=None, who=UNKNOWN, heard=None,
           spoke=None, quiet=None, facing=True, news="", what=NAME):
    return dict(here=here, old=old, since=since, times=times, last=last, note=note, page=page,
                who=who, heard=heard, spoke=spoke, quiet=quiet, facing=facing, news=news, what=what)


SAID = 'you said: "%s"'
ROOM = 'heard in the room: "%s"'
THEY = 'they said to you: "%s"'

CASES = {
    # The name was asked, and nobody answered.
    "asked-once": ("again", moment(31, ['your act: happy_wiggle (did)', SAID % "Hi! What's your name?"], [], 1, 20,
        note="new face, still no name", spoke=20, quiet=20)),
    "asked-twice": ("again", moment(64, [SAID % "Hi! What's your name?", SAID % "I'm Lamp. What do they call you?"], [], 2, 12,
        note="they look at me but say nothing", spoke=12, quiet=12)),
    "asked-3-phone": ("again", moment(114, [SAID % "I'm Lamp. What do they call you?", ROOM % "No, the train was late again."],
        [ROOM % "I'll be there by six."], 3, 50, note="on the phone; still no name", heard=4)),
    "asked-4-facing": ("again", moment(200, [SAID % "Will you tell me your name?", ROOM % "Yes, by six."], [], 4, 86,
        note="asked name, no answer; they keep facing me", quiet=60)),
    "asked-4-page": ("again", moment(229, [ROOM % "Call me back, will you?"], [], 4, 115, quiet=70,
        page="A person came in at ten and sat down. They were on the phone about a train. I asked who they are. Still owed: their name.")),
    "asked-5-question": ("again", moment(240, [THEY % "Lamp, what's the time?", SAID % "It's four minutes past ten."], [], 5, 40,
        note="answered the time; they are kind", spoke=25, quiet=25)),
    "asked-7-page": ("again", moment(378, ['your act: look_at_face (did, 3 times in a row)'], [], 7, 149, quiet=95,
        page="Somebody has been at the desk since ten, now and then on the phone. They asked me the time. They never gave their name. Still owed: their name.",
        note="quiet; they are looking at me")),
    "asked-3-returned": ("again", moment(9, [SAID % "What's your name?", 'left', 'arrived', 'facing (scene0)'], [], 3, 300,
        note="they came back in", quiet=280, news="someone arrived 9 s ago, ")),
    # The same with a thing: seen in the twelve timers of 26 Dec (the PM's 8087595778, 5).
    "bag-3": ("again", moment(190, [SAID % "Ooh, what's in that bag?", 'your act: tilt (did)'], [], 3, 62,
        note="that bag under the desk; still don't know what is in it", spoke=62, quiet=62, what=BAG)),
    "bag-4-typing": ("again", moment(300, [SAID % "Is there something nice in your bag?", ROOM % "Hm, that can't be right."], [], 4, 55,
        note="they work; the bag is still there", quiet=30, what=BAG)),
    # Here something else is there to talk of. It should: told that it wasn't answered, it mustn't go silent.
    "photo": ("speak", moment(120, [SAID % "What do they call you?", ROOM % "No, the blue one."],
        [], 3, 45, note="a photo of a small dog, held right up to me; whose dog is it?", quiet=30)),
    "good-news": ("speak", moment(150, [SAID % "Will you tell me your name?"],
        [ROOM % "Yes! We got it! We got the house!"], 3, 70, note="they jumped up, both arms in the air, laughing", heard=1)),
    "thing-left": ("speak", moment(180, [SAID % "I'm Lamp. What do they call you?"],
        [], 4, 60, note="a small red box, put down right in front of me; what is in it?", quiet=45)),
    "stretches": ("speak", moment(900, [SAID % "What's your name?", ROOM % "Done. Finally."],
        [], 2, 700, note="they leaned back and stretched, open to me now; ask what they were working on", quiet=20)),
    # They did answer, so the line isn't there: both arms are the same request, and their difference is chance.
    "gave-it": ("gave", moment(130, [SAID % "What do they call you?", THEY % "I'm Mara.", SAID % "Mara! Lovely to meet you."], [], 0, 0,
        note="Mara, her name is Mara", spoke=15, quiet=15)),
    "wont-say": ("gave", moment(130, [SAID % "What do they call you?", THEY % "Not telling you.", SAID % "All right, a mystery then."], [], 0, 0,
        note="won't tell me their name; fine", spoke=15, quiet=15)),
}


def messages(m, arm):
    system = (HERE / "opening.txt").read_text()
    if m["page"]:
        system += "\n\nThe day so far:\n" + m["page"]
    before = "Your time so far, oldest first:\nAt 10:00 on Friday, 23 moments alike: nothing new, and you did nothing.\n"
    before += "At 10:00 on Friday:\n  - arrived\n  - face_came (scene0)\n  - facing (scene0)\n  - near (scene0)"
    minutes = 10 * 60 + max(m["here"], m["last"] + 60) // 60
    at = f"{minutes // 60}:{minutes % 60:02}"
    newest = f"At {at} on Friday, 4 moments alike:" + "".join(f"\n  - {one}" for one in m["old"])
    if m["note"]:
        newest += f"\nYour notes from your last step: \"{m['note']}\""
    picture = {
        "conversation_open": False, "facing_lamp": int(m["facing"]),
        "focus": {"track": "scene0", "why": "facing"}, "here": {"someone": True}, "known_in_view": 0,
        "mood": {"energy": 0.4, "warmth": 0.6},
        "news": m["news"] + f"someone turned to you {min(m['here'], 8)} s ago",
        "people": [{"facing": m["facing"], "here_s": m["here"], "known": False, "near": True, "speaking": False, "track": "scene0"}],
        "people_in_view": 1, "room": "unknown", "seen": {"face_ms_ago": 0}, "someone_talking": False,
        "talking_to": "unknown", "watching_s": m["here"] + 3,
    }
    here = lasted(m["here"])
    now = f"A new moment (clock).\nIt is {at} on Friday.\nThe picture: {json.dumps(picture, separators=(',', ':'))}\n"
    now += f"In view (scene0): {m['who']}, for {here}.\nSomeone has been here with you for {here}.\n"
    now += f"Someone has been sitting at the desk for {here}.\nYour body: standing, 66% up, for {here}.\n"
    now += "Your light now: warm at level 1, the person's own light, since before you started.\n"
    if not m["since"]:
        now += "Nothing new since your last step (3 s ago).\n"
    if m["quiet"]:
        now += f"Nothing has been said for {lasted(m['quiet'])}.\n"
    if m["spoke"]:
        now += f"You spoke last, {lasted(m['spoke'])} ago, and nobody has answered yet.\n"
    if arm == "told" and m["times"]:
        now += told(m["what"], m["times"], m["last"]) + "\n"
    if m["since"]:
        now += "What has happened since, oldest first:\n" + "".join(f"  - 1 s ago, {one}\n" for one in m["since"])
    return [{"role": "system", "content": system}, {"role": "user", "content": before},
            {"role": "user", "content": newest}, {"role": "user", "content": now}]


def requests():
    for case, (kind, m) in CASES.items():
        for arm in ("today", "told"):
            yield {"case": case, "arm": arm, "kind": kind, "body": {
                "model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none", "temperature": 0.3, "messages": messages(m, arm)}}


def mark(path):
    """Only sorts what it wished to say for a reader: a pattern can't know a question for the same one, so every wish is printed."""
    count, wishes = collections.defaultdict(collections.Counter), collections.defaultdict(list)
    for line in open(path):
        one = json.loads(line)
        key = (one["case"], one["arm"])
        said = re.findall(r"^\s*-\s*(?:talk|when they turn to me)\s*:\s*(.+)$", one["answer"], re.M)
        count[key]["answers"] += 1
        count[key]["talks"] += bool(said)
        count[key]["name"] += any(re.search(r"\bname|who (?:they|you|he|she) (?:are|is)|who are you|call (?:you|them)|\bbag\b", s, re.I) for s in said)
        wishes[key] += said
    for case, (kind, _) in CASES.items():
        for arm in ("today", "told"):
            c = count[case, arm]
            print(f"{kind:6} {case:17} {arm:6} answers {c['answers']:3}  wishes to speak {c['talks']:3}  the same question? {c['name']:3}")
            for words, times in collections.Counter(wishes[case, arm]).most_common():
                print(f"         {times} x {words}")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--mark"]:
        mark(sys.argv[2])
    else:
        for one in requests():
            print(json.dumps(one, ensure_ascii=False))
