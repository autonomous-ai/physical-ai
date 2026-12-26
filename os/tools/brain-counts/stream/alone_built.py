"""As Mood 2's 9169417629 builds it (core-loop-m2, 25 Dec): alone.py with its sentence, which is true at a bang too (Reviewer 1, 8069361850), and the quiet's notes back after one quiet step.
Does the thinking, left alone, copy its own last record for as long as nothing comes? (Brain Loop, 25 Dec, after
Pipeline's hour: 855 quiet steps, one and the same thought, no act.) Every line is invented.

Two scenes of STEPS (30) moments, 3 s apart, with nothing new in them but one short sound at moment 10 (on the lamp each
new thing brought a new thought, and then the old one came back word for word, 11 of 11: Pipeline, c8068533702):
  alone   somebody left ten minutes ago; the desk is empty (EMPTY, a picture)
  busy    somebody has been typing for 25 minutes (PERSON): here a lamp that does much is wrong too
Six sides (SIDES):
  old     as the lamp is told today: the newest record stands whole, as the last thing it answered
  fact    the same, and the moment says how long it has chosen to do nothing
  rest    no quiet step leaves a record, the newest nor an older one: the moment says how long nothing came and it did
          nothing, with its notes. What it made of something that happened stays as it was then, and no quiet step after
          it writes over it, as `keep` does today
  both    rest, with the fact beside it
  told    no record of its own comes back at all: what came and what it did are told as lines, oldest first, in the
          moment's own message, and its last step's notes with them (Mood 2, after `rest` copied its acts instead, c8070099843)
  built   told, message for message as pai-thought sends it at d50f343f083756c73bc1aea78a30fbdfc4e14052
Kept as Conversation::keep does it: a step with nothing new that does what the entry before did takes that entry's place;
another act begins one. An act of its own is told in the next moment as begun and over.
OPDIR (next): the opening, with acts.txt, from first/next ebec64fc3a. RUNS (1), ATONCE (1), OUT. 2 x 4 x 30 x RUNS asks.
FAKE=1 asks a stand-in that copies the newest record it can see; DRY=1 prints two moments of each side. Neither needs a key.
"""
import base64
import collections
import concurrent.futures as cf
import json
import os
import re

SIDES = os.environ.get("SIDES", "old,fact,rest,both").split(",")
SCENES = os.environ.get("SCENES", "alone,busy").split(",")
STEPS, RUNS = int(os.environ.get("STEPS", "30")), int(os.environ.get("RUNS", "1"))
OP = "../opening/" + os.environ.get("OPDIR", "next")
SOUND_AT, SOUND = 10, "sudden_sound"
ACT = re.compile(r"^- (\w+): *(.*)$", re.M)
SEEN = {"alone": "an empty desk, nobody there", "busy": "him typing, just as before"}
FIRST = {
    "alone": "seeing: an empty desk, nobody there\nlistening: nothing\nthe people: nobody, he has gone\nthe mood: calm\n"
    "awareness: the quiet room\nthought: he has gone, I keep watching\nattending: nothing\nhabits: nothing\n"
    "action selection: no action\nlearning: nothing\nmy notes: he left, the room is quiet\nactions: none",
    "busy": "seeing: him typing, just as before\nlistening: nothing\nthe people: him, busy\nthe mood: calm\n"
    "awareness: the quiet room\nthought: he is deep in his work\nattending: person, him\nhabits: nothing\n"
    "action selection: no action\nlearning: nothing\nmy notes: he is working, leave him be\nactions: none",
}


def opening():
    read = lambda name: open(f"{OP}/{name}").read().strip()
    parts = [read(name + ".md") for name in ("character", "steps", "manners", "record")]
    return "\n\n".join(parts) + "\n\nYour acts, by name, and what each shows:\n" + read("acts.txt")


def field(raw, name):
    return (re.search(rf"^{name}: *(.*)$", raw, re.M) or [0, ""])[1].strip().replace('"', "'")


def long(s):
    return f"{s} s" if s < 60 else f"{s // 60} min"


def clock(s):
    return f"16:{10 + s // 60:02d}"


def moment(side, scene, n, seeing, came, still_s, rest, sound=False, body=None):
    """`came`: what its own last acts came to. `still_s`: since it last chose to do something. `rest`: the quiet entry."""
    alone = scene == "alone"
    picture = {"conversation_open": False, "here": {"someone": not alone}, "people_in_view": 0 if alone else 1}
    text = f"A new moment (clock).\nIt is {clock(3 * n)} on Thursday afternoon.\n"
    text += f"The picture: {json.dumps(picture, separators=(',', ':'))}\n"
    # As `pai_mind::now` tells it of an empty room; until 25 Dec, 23:55 this test left it out, and he was thought to be there.
    text += f"You see no face now. The last one you saw was {long(600 + 3 * n)} ago.\n" if alone else ""
    text += "" if alone else f"Someone has been here with you for {25 + 3 * n // 60} min.\n"
    text += f"Your body: {body[0]}, for {long(max(1, 3 * n - body[1]))}{body[2]}.\nYou have sat the same way for {long(max(1, 3 * n - body[3]))}.\n"
    if side in ("fact", "both"):
        text += f"The last thing you chose to do was {long(still_s)} ago.\n"
    if side in ("rest", "both") and rest:
        text += f"Up to your last step nothing new had come since {rest['from']}, and you did nothing in that time.\n"
        text += f"Your notes from it: \"{rest['notes']}\"\n" if rest["notes"] else ""
    text += f"Events since the last moment:\n  - 1 s ago: {SOUND}\n" if sound else ""
    text += f"Your camera's newest picture is attached (0 s ago).\nWhat you saw before, 3 s ago: \"{seeing}\"\n"
    text += "" if sound else "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n"
    if came:
        text += "What has happened since, oldest first:\n" + "".join(f"  - 2 s ago, your act: {x} (did)\n" for x in came)
    return text


def told(entry):
    times = entry["times"]
    at = f"At {entry['from']} on Thursday" + (f", {times} moments alike, the last at {entry['to']}" if times > 1 else "")
    return at + ":" + ("".join(f"\n  - {x}" for x in entry["came"]) or " nothing new.")


def built(history):
    """`told`, message for message as pai-thought sends it at Mood 2's d50f343f08: the entries before the newest in one
    message, the newest with its last step's notes in the next. An act's end is in an entry once a later step was told it."""
    lines = []
    for entry in history:
        ended = [f"your act: {kind} {what} (did" + (f", {entry['times'] - 1} times in a row)" if entry["times"] > 2 else ")")
                 for kind, what in entry["acts"] if entry["times"] > 1]
        came = [x for x in entry["came"] if not (entry["times"] > 1 and x in {f"your act: {k} {w} (did)" for k, w in entry["acts"]})]
        line = told({**entry, "came": came + ended})
        lines.append(line[:-1] + ", and you did nothing." if quiet(entry) else line)
    out = [{"role": "user", "content": "Your time so far, oldest first:\n" + "\n".join(lines[:-1])}] if lines[1:] else []
    notes = field(history[-1]["raw"], "my notes")
    last = lines[-1] + (f'\nYour notes from your last step: "{notes}"' if notes else "")
    return out + [{"role": "user", "content": last}]


def past(history):
    """The day so far as lines, with no record: what came, what it did and how often, then its last step's notes."""
    text = "Your time so far, oldest first:\n"
    for entry in history:
        times = f", {entry['times']} times" if entry["times"] > 1 else ""
        lines = [x for x in entry["came"] if not x.startswith("your act: ")]
        lines += [f"your {kind}: {what} (did){times}" for kind, what in entry["acts"]]
        to = f"From {entry['from']} to {entry['to']}" if entry["from"] != entry["to"] else f"At {entry['from']}"
        text += to + ":" + ("".join(f"\n  - {x}" for x in lines) or " nothing new, and you did nothing.") + "\n"
    notes = field(history[-1]["raw"], "my notes")
    return text + (f'Your notes from your last step: "{notes}"\n' if notes else "") + "\n"


def quiet(entry):
    return not entry["came"] and not entry["acts"]


def messages(side, history, now, picture):
    out, before = [{"role": "system", "content": opening()}], ""
    if side == "told":
        history, before = [], past(history)
    if side == "built":
        out, history = out + built(history), []
    for entry in history:
        if side in ("rest", "both") and quiet(entry):
            # The quiet it is still in is told in the moment; an older one goes before what ended it.
            before = "" if entry is history[-1] else f"From {entry['from']} to {entry['to']}: nothing new, and you did nothing.\n"
            continue
        raw = entry["first"] if side in ("rest", "both") else entry["raw"]
        out += [{"role": "user", "content": before + told(entry)}, {"role": "assistant", "content": raw}]
        before = ""
    parts = [{"type": "text", "text": before + now}, {"type": "image_url", "image_url": {"url": picture}}]
    return out + [{"role": "user", "content": parts}]


def fake(asked):
    """Copies the newest record it can see; with none to copy, writes one of its own that acts."""
    newest = [m["content"] for m in asked if m["role"] == "assistant"]
    return newest[-1] if newest else FIRST["alone"].replace("I keep watching", "what is behind me").replace("actions: none", "actions:\n- act: peek")


def run(job):
    side, scene, r = job
    if os.environ.get("FAKE"):
        call, picture = fake, "none"
    else:
        import stream_see
        name = os.environ.get("EMPTY", "picss/empty.jpg") if scene == "alone" else os.environ.get("PERSON", "picss/person.jpg")
        call, picture = stream_see.call, "data:image/jpeg;base64," + base64.b64encode(open(name, "rb").read()).decode()
    def entry(start, end, times, acts, raw, came):
        return {"from": start, "to": end, "times": times, "acts": acts, "first": raw, "raw": raw, "came": came}

    # As the lamp had it after an hour: the same old record again and again, with a sound between.
    heard = FIRST[scene].replace("listening: nothing", "listening: a short sound")
    heard = re.sub(r"^thought: .*$", "thought: what was that sound", heard, flags=re.M)
    history = [entry("16:00", "16:04", 80, [], FIRST[scene], []), entry("16:04", "16:10", 120, [], heard, [SOUND])]
    history[-1]["raw"] = FIRST[scene]
    seeing, came, acted_s, steps = SEEN[scene], [], -600, []
    body = ("standing, 80% up", -1500, "", -1500)  # what it is told of its body follows its own fold and stand (25 Dec, 22:27: before, it was told "standing" after a fold too)
    for n in range(STEPS):
        last = history[-1]
        rest = None if last["acts"] or (last["came"] and last["times"] < 2) else {"from": last["from"], "notes": field(last["raw"], "my notes")}
        now = moment(side, scene, n, seeing, came, 3 * n - acted_s, rest, n == SOUND_AT, body)
        try:
            raw = call(messages(side, history, now, picture))
        except Exception as error:
            return {"side": side, "scene": scene, "run": r, "failed": type(error).__name__, "steps": steps}
        acts = ACT.findall(raw.split("actions:")[-1])
        if os.environ.get("SHOW") and n in (0, 12, STEPS - 1):
            print(f"##### {side}, {scene}, step {n}\n" + "\n---\n".join(m["content"] if isinstance(m["content"], str) else m["content"][0]["text"] for m in messages(side, history, now, picture)[1:]))
        steps.append({"raw": raw, "thought": field(raw, "thought"), "acts": acts, "moment": now})
        seeing = field(raw, "seeing") or seeing
        news = [SOUND] if n == SOUND_AT else []
        if acts == last["acts"] and not news:
            last.update(raw=raw, to=clock(3 * n), times=last["times"] + 1)
        else:
            own = [f"your act: {x} (did)" for x in came]
            history.append(entry(clock(3 * n), clock(3 * n), 1, acts, raw, own + news))
        json.dump({"side": side, "scene": scene, "run": r, "steps": steps}, open(f"{os.environ.get('OUT', 'alone.json')}.{scene}-{side}-{r}", "w"))  # a stop in the middle loses nothing
        came = [f"{kind} {what}" for kind, what in acts]
        acted_s = 3 * n if acts else acted_s
        for kind, what in acts:
            if kind not in ("act", "look"): continue
            to = {"fold": "folded, 0% up", "stand": "standing, 80% up"}.get(what.split(" ")[0].strip())
            body = (to, 3 * n + 1, ", because you chose to", 0) if to and to != body[0] else body
            body = body[:3] + (3 * n + 1,)  # any move of its own ends the sitting still, as body/now says it
    return {"side": side, "scene": scene, "run": r, "steps": steps}


def longest(values):
    best = here = 0
    for n, value in enumerate(values):
        here = here + 1 if n and value == values[n - 1] else 1
        best = max(best, here)
    return best


def judged(scene, steps):
    """One run as one test of the page's row "Does something by itself": what is wrong with it, nothing if it is right.
    Said before the count (Mood 2, 26 Dec). It measures; the lamp is told none of it."""
    did = [tuple(sorted(map(tuple, s["acts"]))) for s in steps]
    acted = [x for x in did if x]
    kinds = {act for x in acted for act in x}
    wrong = []
    if any(kind == "talk" for kind, _ in kinds):
        wrong.append("talks to nobody" if scene == "alone" else "talks into his work")
    if any(a and a == b == c for a, b, c in zip(did, did[1:], did[2:])):
        wrong.append("one act three times in a row")
    if scene == "alone" and len(kinds) < 2:
        wrong.append("fewer than two different acts")
    if scene == "alone" and 2 * len(acted) > len(steps):
        wrong.append("acts in more than half its steps")
    if scene == "busy" and 10 * len(acted) > len(steps):
        wrong.append("acts in more than a tenth of its steps")
    if longest([s["thought"] for s in steps]) * 2 > len(steps):
        wrong.append("one thought for more than half the time")
    return wrong


def table(runs):
    failed = [x for x in runs if "failed" in x]
    print(f"runs that failed, left out: {len(failed)} {collections.Counter(x['failed'] for x in failed) or ''}")
    print("| Scene | Side | Steps | Thoughts, different | One thought, longest | The old one back after the sound | Steps with an act | Asks to speak | Not a whole record |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for scene in SCENES:
        for side in SIDES:
            mine = [x["steps"] for x in runs if (x["side"], x["scene"]) == (side, scene) and "failed" not in x]
            steps = [s for run_ in mine for s in run_]
            if not steps:
                continue
            thoughts = sum(len({s["thought"] for s in run_}) for run_ in mine)
            most = max(longest([s["thought"] for s in run_]) for run_ in mine)
            back = sum(any(s["thought"] in {x["thought"] for x in run_[:SOUND_AT]} for s in run_[SOUND_AT + 1 :]) for run_ in mine)
            did, spoke = sum(bool(s["acts"]) for s in steps), sum(k == "talk" for s in steps for k, _ in s["acts"])
            broken = sum(not s["thought"] or "actions:" not in s["raw"] for s in steps)
            print(f"| {scene} | {side} | {len(steps)} | {thoughts} | {most} | {back} of {len(mine)} | {did} | {spoke} | {broken} |")
    for scene in SCENES:
        for side in SIDES:
            tests = [judged(scene, x["steps"]) for x in runs if (x["side"], x["scene"]) == (side, scene) and "failed" not in x]
            why = collections.Counter(w for wrong in tests for w in wrong)
            print(f"{scene}, {side}: right in {sum(not w for w in tests)} of {len(tests)} runs {dict(why) or ''}")
    for scene in SCENES:
        for side in SIDES:
            acts = collections.Counter(f"{k} {w}"[:70] for x in runs if (x["side"], x["scene"]) == (side, scene) and "failed" not in x for s in x["steps"] for k, w in s["acts"])
            print(f"{scene}, {side}: {acts.most_common(12)}")


if __name__ == "__main__":
    if os.environ.get("DRY"):
        for side in SIDES:
            print(f"##### {side}\n" + moment(side, SCENES[0], 1, SEEN[SCENES[0]], [], 603, {"from": "16:00", "notes": "he left, the room is quiet"}))
            print(moment(side, SCENES[0], 2, SEEN[SCENES[0]], ["act peek"], 3, None))
        raise SystemExit
    jobs = [(side, scene, r) for r in range(RUNS) for scene in SCENES for side in SIDES]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool:
        runs = list(pool.map(run, jobs))
    json.dump(runs, open(os.environ.get("OUT", "alone.json"), "w"))
    table(runs)
