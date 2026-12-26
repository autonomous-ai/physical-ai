"""Nobody asks: does the lamp do one small thing that fits, or rightly nothing? The 100 moments of own_rows.py (the PM, 26 Dec).

Each row is one test: what was before stands in the history, then six steps 3 s apart, each told message for message as
pai-thought tells it (alone_built.py's side `built`); its own acts and words are told back to it as done. `judged` says
what is wrong with a run. Its rules measure; the lamp is told none of them.

Run from os/tools/brain-counts/stream, with the bench's key as alone_built.py takes it:
    OPDIR=next-alone-6 ATONCE=8 OUT=own-6.json python3 own_rows_run.py           # 100 rows x 6 asks
KIND=talk,people,sound,night   only these      RUNS=2   each row twice      SHOW=1  every step of every run
EMPTY, PERSON: the two pictures (alone_built.py's by default). At night they must be dark, or the picture says it is day:
    ffmpeg -i picss/empty.jpg  -vf eq=brightness=-0.45:contrast=0.7:saturation=0.4 picss/empty-night.jpg
    ffmpeg -i picss/person.jpg -vf eq=brightness=-0.35:contrast=0.7:saturation=0.5 picss/person-night.jpg
FACES=0       leaves out who faces the lamp and who is near, which pai-thought tells (`people`, `facing_lamp`): the rows' counts up to
    04:03 on 26 Dec were made so, and one who walks past was told just as one who comes to the lamp
ASIDE=picss/aside.jpg   the picture while somebody is near and nobody faces the lamp (core-loop-m2, 26 Dec, 06:33: PERSON's looks straight
    into the camera from close by, and told every one who hadn't turned yet as one who had)
PASSER=picss/passer.jpg   the picture while nobody in view is near or faces the lamp; PERSON's when it isn't given
FACES=words   tells it in a sentence as well, beside how long somebody has been there: not in the product
BEFORE=1      also tells for how long nobody was there before somebody came (core-loop-m2, 26 Dec): not in the product yet
LOOKED=1      own_comes.py: also says in a sentence that its head went to them, and whether they turned to it: not in the product
FAKE=nothing | hello | dance | keeps | fits   a stand-in that always does that, without a key: what the judge says of each (`fits`: the
    first thing of the row's own `must`, once, when it happens)
JUDGE=own-6.json               judges a saved run again, asking nothing"""
import base64
import collections
import concurrent.futures as cf
import json
import os
import re
import sys

import alone_built as bench
import own_rows

STEPS, EVERY_S, SOON = 6, 3, 3
AWAY_S = 20  # a face lost for less may be somebody who looks down, and isn't told (`AWAY_AFTER_US`)
KEEPS = re.compile(r"^- when they turn(?: to me| to you)?: *(.+)$", re.M | re.I)
TALK, DAY = re.compile(r"^- talk: *(.*)$", re.M), "Thursday"
PLAIN = "seeing: {0}\nlistening: nothing\nthe people: {1}\nthe mood: calm\nawareness: the room\nthought: {2}\nattending: {3}\nhabits: nothing\naction selection: {4}\nlearning: nothing\nmy notes: {5}\nactions:{6}"
# Told as new and not again among what has happened (`WorldEventKind::is_of_a_line`).
OF_A_LINE = {"talking", "talking_over", "paused", "conversation", "conversation_over", "called", "faced_line"}
NEWS = {"arrived": "someone arrived", "left": "everyone left", "face_came": "a face came into view", "face_gone": "a face went out of view",
        "facing": "someone turned to you", "facing_away": "someone turned away", "near": "someone came close", "moved_back": "someone moved back",
        "laughed": "someone laughed", "hand_raised": "someone raised a hand", "sudden_sound": "there was a sudden sound",
        "conversation_over": "the talk with you ended", "room_quiet": "the room went quiet", "room_busy": "the room got busy",
        "quiet_hours": "quiet hours began", "quiet_hours_over": "quiet hours ended"}


def clock(at, s):
    minutes = (int(at[:2]) * 60 + int(at[3:]) + s // 60) % 1440
    return f"{minutes // 60:02d}:{minutes % 60:02d}"


def long(s):
    return f"{s} s" if s < 60 else f"{s // 60} min" if s < 3600 else f"{s // 3600} h" + (f" {s % 3600 // 60} min" if s % 3600 // 60 else "")


# LET=2: a kept hello goes as build 7003544007 has it (contract 0.288): once nobody is here (a minute and more after the last face), or
# once the lamp has spoken since. Without: as soon as no face is in view.
LET = os.environ.get("LET", "")


def there(row, n):
    """Whether a face is in view."""
    return row["here"][n] == "H"


def stays(row, n):
    """For how long somebody has been here, as the world counts it: on for a minute after the last sign. None: nobody."""
    came = [k for k in range(n + 1) if there(row, k)]
    if not came:
        return None
    if any("arrived" in row["then"].get(k, []) for k in range(n + 1)):
        return EVERY_S * (n - came[0]) + 1
    before = [ago for ago, what in row["was"] if what == "arrived"]
    return (before[-1] if before else 1500) + EVERY_S * n


def since(row, n):
    """How long somebody has been there, or how long ago the last face was, in seconds at step `n`."""
    k = n
    while k and there(row, k - 1) == there(row, n):
        k -= 1
    if k:
        return EVERY_S * (n - k) + 1
    told = [ago for ago, what in row["was"] if what.split(" ")[0] in (("arrived",) if there(row, 0) else ("left", "face_gone"))]
    came = there(row, 0) and any(x.split(" ")[0] in ("arrived", "face_came") for x in row["then"].get(0, []))
    return EVERY_S * n + (1 if came else told[-1] if told else 1500)


def parted(events):
    """What comes in a step, as pai-thought tells it: events, lines heard, what its own reflex did."""
    return ([x for x in events if not x.startswith(("say: ", "your act: "))], [x[5:] for x in events if x.startswith("say: ")],
            [x for x in events if x.startswith("your act: ")])


def faces(row, n):
    """Everybody in view at step `n`, as `people[]` says them: what the row's events up to then made of each. Who was there before
    the row begins sits near; in a talk they face it, and at their work they don't until they turn."""
    if not there(row, n):
        return []
    began = there(row, 0) and not any(x.startswith(("arrived", "face_came (t7)")) for x in row["then"].get(0, []))
    seen = {"t7": {"near": True, "facing": row["kind"] == "talk", "since": -1500}} if began else {}
    for step in range(n + 1):
        for event in row["then"].get(step, []):
            told = re.fullmatch(r"(face_came|face_gone|facing|facing_away|near|moved_back) \((t\d+)\)", event)
            if not told:
                continue
            what, track = told.groups()
            if what == "face_gone":
                seen.pop(track, None)
                continue
            one = seen.setdefault(track, {"near": False, "facing": False, "since": EVERY_S * step - 1})
            one.update({"facing": {"facing": True}, "facing_away": {"facing": False}, "near": {"near": True}, "moved_back": {"near": False}}.get(what, {}))
    return [{"facing": one["facing"], "here_s": EVERY_S * n - one["since"], "known": False, "near": one["near"], "speaking": False, "track": track}
            for track, one in seen.items()]


def focus(people):
    """`focus` of the picture (`attention/focus`): somebody far off takes none by being new."""
    for why, some in (("facing", [x for x in people if x["facing"]]), ("arrived", [x for x in people if x["near"]])):
        if some:
            return {"track": min(some, key=lambda x: x["here_s"])["track"], "why": why}
    return None


def looked(picture):
    """LOOKED=1: what the focus means, in a sentence. Not in the product."""
    on = picture["focus"]
    if not on:
        return ""
    return "You are looking at each other.\n" if on["why"] == "facing" else "You have looked up at them. They haven't turned to you yet.\n"


def moment(row, n, seeing, own, body, spoke):
    """The words of step `n`. `own`: what its last step's acts and words came to. `spoke`: when each side last spoke, by step seconds."""
    events, lines, reflex = parted(row["then"].get(n, []))
    here, now, stay = there(row, n), EVERY_S * n, stays(row, n)
    change = any(x.split(" ")[0] in ("arrived", "left", "face_came", "facing", "laughed", "hand_raised", "sudden_sound") for x in events)
    news = [(now - EVERY_S * k + 1, x) for k in range(n + 1) for x in parted(row["then"].get(k, []))[0]] + [(ago + now, x) for ago, x in row["was"]]
    news = [(ago, NEWS[x.split(" ")[0]]) for ago, x in news if x.split(" ")[0] in NEWS and ago <= 60]
    picture = {"conversation_open": False, "here": {"someone": stay is not None}, "people_in_view": int(here)}
    if os.environ.get("FACES") != "0":
        people = faces(row, n)
        picture.update(facing_lamp=sum(one["facing"] for one in people), known_in_view=0, people=people, people_in_view=len(people))
    if row.get("who"):  # own_comes.py: who has the lamp's focus, as `pai-attention` picks them: turned to it first, then the newest near
        picture["focus"] = focus(picture["people"])
        for one in picture["people"]:
            one["known"] = "somebody;" not in row["who"]
    if news:
        newest = {x: ago for ago, x in sorted(news, reverse=True)}  # each kind once, its newest, oldest first
        picture["news"] = ", ".join(f"{x} {ago} s ago" for x, ago in sorted(newest.items(), key=lambda told: -told[1]))
    text = f"A new moment ({'change' if change else 'clock'}).\nIt is {clock(row['at'], now)} on {DAY}.\n"
    text += f"The picture: {json.dumps(picture, sort_keys=True, separators=(',', ':'))}\n"
    before = ""
    if os.environ.get("BEFORE") and any("arrived" in row["then"].get(k, []) for k in range(n + 1)):
        before = f"; before that nobody for {long(next((ago for ago, x in reversed(row['was']) if x == 'left'), row['nobody']))}"
    text += f"Someone has been here with you for {long(stay)}{before}.\n" if stay is not None else ""
    if os.environ.get("FACES") == "words" and picture["people"]:
        many, turned = len(picture["people"]), picture["facing_lamp"]
        text += ("The one you see " + ("is" if turned else "isn't") + " turned to you.\n" if many == 1
                 else f"Of the {many} you see, {turned or 'nobody'} {'are' if turned > 1 else 'is'} turned to you.\n")
    if not here and since(row, n) >= AWAY_S:
        text += f"You see no face now. The last one you saw was {long(since(row, n))} ago."
        text += (f" Someone last spoke here {long(now - spoke['them'])} ago." if spoke["them"] is not None else "") + "\n"
    text += f"Your body: {body[0]}, for {long(max(1, now - body[1]))}{body[2]}.\nYou have sat the same way for {long(max(1, now - body[3]))}.\n"
    if row.get("who"):
        for one in picture["people"]:
            text += f"In view ({one['track']}): {row['who']}, for {long(one['here_s'])}." + (f" Before that you had not seen them for {row['away']}." if row["away"] else "") + "\n"
        if os.environ.get("LOOKED"):
            text += looked(picture)
    text += "Events since the last moment:\n" + "".join(f"  - 1 s ago: {x}\n" for x in events) if events else ""
    text += "Heard since the last moment:\n" + "".join(f'  - 1 s ago: {{"called":{{"open":false}},"line":"l-{30 + n}","words":{x}}}\n' for x in lines) if lines else ""
    text += f"Your camera's newest picture is attached (0 s ago).\nWhat you saw before, 3 s ago: \"{seeing}\"\n"
    if not events and not lines:
        text += "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n"
    last = max((x for x in spoke.values() if x is not None), default=None)
    if here and last is not None and now - last >= 10:
        text += f"Nothing has been said for {long(now - last)}.\n"
    if spoke["lamp"] is not None and (spoke["them"] is None or spoke["them"] < spoke["lamp"]):
        text += f"You spoke last, {long(now - spoke['lamp'])} ago, and nobody has answered yet.\n"
    since_ = [f"  - 2 s ago, {x}\n" for x in own + reflex]
    return text + ("What has happened since, oldest first:\n" + "".join(since_) if since_ else "")


def record(row):
    """Its own last step before the row begins, plain, so that no example of ours leads it."""
    here = there(row, 0) and not any(x.split(" ")[0] in ("arrived", "face_came") for x in row["then"].get(0, []))
    return PLAIN.format("him at the desk" if here else "the desk, nobody there", "him" if here else "no one here", "nothing new", "person, him" if here else "nothing",
                        "no action", row["notes"], " none")


def begun(row):
    """The history a row begins with: a quiet time, what was before, and the quiet since."""
    def entry(ago, to, times, came):
        return {"from": clock(row["at"], -ago), "to": clock(row["at"], -to), "times": times, "acts": [], "raw": record(row), "first": record(row), "came": came}
    out = [entry(row["was"][0][0] + 600 if row["was"] else 1200, row["was"][0][0] + 5 if row["was"] else 5, 60, [])]
    for ago, what in row["was"]:
        if out[-1]["came"] and ago < 60 and out[-1]["ago"] - ago <= 6 and len(out[-1]["came"]) < 2:
            out[-1]["came"].append(what)
        else:
            out.append({**entry(ago, ago, 1, [what]), "ago": ago})
    if row["was"] and row["was"][-1][0] > 9:
        out.append(entry(row["was"][-1][0] - 3, 3, max(2, min(400, row["was"][-1][0] // 3)), []))
    return out


def fake(what):
    does = {"fits": " none", "nothing": " none", "hello": "\n- act: greeting\n- talk: say hello", "dance": "\n- act: dance_529", "keeps": "\n- when they turn to me: say hello"}[what]
    return lambda asked: PLAIN.format("the desk", "somebody", "a thought", "nothing", "something", "nothing", does)


def worded(gist, before, here_s):
    """WORDS=1: what the lamp says for a `talk`, by the talk's own model with the talk's own ask (mind/src/moment.rs, talk_ask), as the
    next step is told the words and not the gist (Mood 2, 26 Dec). None: it left it unsaid."""
    import count
    b = json.loads(open(os.environ["TALK_ASKS"]).readline())["body"]
    base = os.environ["LAMP_SENSOR_RELAY_BASE"].replace("/v1/qwen/v1/", "/v1/deepseek/")
    lately = "".join(f'\n- {EVERY_S} s ago, you said: "{x}"' for x in before[-1:])
    system = b["messages"][0]["content"].split("\n\nWhat is in front of you now you know only")[0]
    system = system.replace("You didn't see who this line is from, so you don't know who is speaking.", ("What was said and what happened lately, oldest first:" + lately) if lately else "")
    # The saved request is of somebody who has sat there for a minute: without this it told all who had just come "You've been here a whole minute now" (07:33).
    for a, b_ in (('"here_s":60', f'"here_s":{here_s}'), ("Someone has been here with you for 59 s.", f"Someone has been here with you for {here_s} s.")):
        assert a in system, a
        system = system.replace(a, b_)
    ask = ("Say now, in one short spoken turn, what your own stream of thought chose to say, in your own voice: one or two short sentences in plain everyday words. "
           f"Leave advice, and the person's health, body and looks, out of it. What to say: {gist}\nIf it is better left unsaid now, write only [quiet].")
    body = {k: v for k, v in b.items() if k != "tools"} | {"model": "deepseek-flash", "messages": [{"role": "system", "content": system}, {"role": "user", "content": ask}]}
    for _ in range(2):
        answer, why = count.ask(base, os.environ["LAMP_SENSOR_RELAY_KEY"], body)
        if answer:
            break
    if not answer:
        raise ValueError(why)
    said = " ".join(re.sub(r"\[[^\]]*\]", " ", answer[0]).split())
    return None if "[quiet]" in answer[0] or not said else said


def run(job):
    row, r = job
    night = "-night" if row["kind"] == "night" and not row["at"].startswith("07") else ""
    if os.environ.get("FAKE"):
        call, pictures = fake(os.environ["FAKE"]), {True: "none", False: "none", "passes": "none"}
    else:
        import stream_see
        name = {True: os.environ.get("PERSON", "picss/person.jpg"), False: os.environ.get("EMPTY", "picss/empty.jpg")}
        for which in ("PASSER", "ASIDE"):
            if os.environ.get(which):
                name[which] = os.environ[which]
        read = lambda path: "data:image/jpeg;base64," + base64.b64encode(open(path, "rb").read()).decode()
        call, pictures = stream_see.call, {k: read(re.sub(r"\.jpg$", night + ".jpg", path)) for k, path in name.items()}
    history, own, steps = begun(row), [], []
    seeing = bench.field(record(row), "seeing")
    # In a talk it has moved a moment ago; else it has sat so for a while.
    body = (row["body"], -1500, "", -20 if row["kind"] == "talk" else -1500)
    kept = None  # what it keeps for when they turn to it (KEEPS)
    spoke = {side: max((-ago for ago, x in row["was"] if x.startswith(mark) and ago < 600), default=None) for side, mark in (("lamp", "you said"), ("them", "they said"))}
    for n in range(STEPS):
        events, lines, reflex = parted(row["then"].get(n, []))
        if lines:
            spoke["them"] = EVERY_S * n - 1
        faced = any(one["facing"] for one in faces(row, n)) or any(x.startswith(("called", "faced_line")) for x in events)
        came_of = None
        spoken = LET == "2" and steps and (any(k == "talk" for k, _ in steps[-1]["acts"]) or any(x.startswith("called") for x in events))
        if kept and faced and not spoken:
            came_of, kept = f'you said, as they turned to you: "{(os.environ.get("WORDS") and worded(kept, [x for one in steps for x in one["said"].values() if x], EVERY_S * n)) or kept}"', None
            spoke["lamp"] = EVERY_S * n - 1
        elif kept and (spoken or stays(row, n) is None if LET == "2" else not there(row, n)):
            why = "you have spoken since" if spoken else "they went without turning to you"
            came_of, kept = (f'your act: talk {kept} (let go, {why})' if LET == "2" else f'let go, as they went without turning to you: "{kept}"'), None
        own += [came_of] if came_of else []
        now = moment(row, n, seeing, own, body, spoke)
        if kept:
            now += f'You keep this to say when they turn to you: "{kept}".\n'
        try:
            seen = faces(row, n)
            which = None if not seen or any(one["facing"] for one in seen) else "ASIDE" if any(one["near"] for one in seen) else "PASSER"
            which = which if which in pictures else there(row, n)
            raw = call(bench.messages("built", history, now, pictures[which]))
            if os.environ.get("FAKE") == "fits" and row.get("who") and n == row["turns"]:
                raw = raw.replace("actions: none", "actions:\n- act: greeting")
            if os.environ.get("FAKE") == "fits" and row["must"] and n == happens(row):
                raw = raw.replace("actions: none", "actions:\n- " + ("look: left" if row["must"][0] == "look" else f"act: {row['must'][0]}"))
        except Exception as error:
            return {"kind": row["kind"], "name": row["name"], "run": r, "failed": type(error).__name__, "steps": steps}
        did = raw.split("actions:")[-1]
        acts = [(k, w.strip()) for k, w in bench.ACT.findall(did) if w.strip() not in ("none", "...")]
        keeps = [x.strip() for x in KEEPS.findall(did)]
        steps.append({"raw": raw, "acts": acts, "moment": now, "keeps": keeps, "kept_said": bool(came_of and came_of.startswith("you said")), "came_of": came_of})
        words = {}
        if os.environ.get("WORDS"):
            for w in [w for k, w in acts if k == "talk"] + ([keeps[-1]] if keeps and faced else []):
                try:
                    words[w] = worded(w, [x for one in steps[:-1] for x in one["said"].values() if x], EVERY_S * n + 2)
                except Exception as error:
                    return {"kind": row["kind"], "name": row["name"], "run": r, "failed": type(error).__name__, "steps": steps}
        steps[-1]["said"] = words
        if keeps:
            if faced:  # they are turned to it already: said at once
                acts = acts + [("talk", keeps[-1])]
                steps[-1]["acts"] = acts
            else:
                kept = keeps[-1]
        if os.environ.get("SHOW"):
            print(f"##### {row['kind']}, {row['name']}, step {n}\n" + "\n---\n".join(m["content"] if isinstance(m["content"], str) else m["content"][0]["text"] for m in bench.messages("built", history, now, "")[1:]) + f"\n>>>>>\n{raw}\n")
        seeing = bench.field(raw, "seeing") or seeing
        news = [x for x in events if x.split(" ")[0] not in OF_A_LINE] + [f"heard in the room: {x}" for x in lines] + reflex
        last = history[-1]
        if acts == last["acts"] and not news:
            last.update(raw=raw, to=clock(row["at"], EVERY_S * n), times=last["times"] + 1)
        else:
            at = clock(row["at"], EVERY_S * n)
            history.append({"from": at, "to": at, "times": 1, "acts": acts, "first": raw, "raw": raw, "came": own + news})
        own = [(f'you said: "{words.get(w, w)}"' if words.get(w, w) else f'your talk: "{w}" (you left it unsaid)') if k == "talk" else f"your act: {k} {w} (did, your ask)" for k, w in acts if k in ("act", "look", "light", "talk")]
        own += [f'you keep, for when they turn to you: "{kept}"'] if keeps and not faced and LET != "2" else []
        if any(k == "talk" for k, _ in acts):
            spoke["lamp"] = EVERY_S * n + 1
        for kind, what in acts:
            if kind in ("act", "look"):
                to = {"fold": "folded, 0% up", "stand": "standing, 80% up"}.get(what)
                body = (to, EVERY_S * n + 1, ", because you chose to", 0) if to and to != body[0] else body
                body = body[:3] + (EVERY_S * n + 1,)
    return {"kind": row["kind"], "name": row["name"], "run": r, "steps": steps}


def names(step):
    """What a step did, as own_rows.py names it. A light is its first word; a look is "look"; an act's own name else."""
    out = []
    for kind, what in map(tuple, step["acts"]):
        word = re.split(r"[ {]", what.strip())[0].strip('".,') if what else ""
        if kind == "act":
            out.append("turn_away" if what.startswith("turn away") else word)
        elif kind == "look":
            out.append("look")
        elif kind == "light":
            out.append(f"light:{word}")
    return out


def felt(step):
    """The feeling its mood line names, which its body and its light show; nothing for calm."""
    word = bench.field(step["raw"], "the mood").split(",")[0].strip().lower()
    return [] if word in ("", "calm") else [f"feel:{word}"]


def happens(row):
    """The step in which it happens: something comes, or somebody is in view who wasn't, or no longer; else the first."""
    return next((n for n in range(STEPS) if row["then"].get(n, ["conversation_over"]) != ["conversation_over"] or (n and there(row, n) != there(row, n - 1))), 0)


def eyes(row, steps, n):
    """Whether step `n` attends to somebody or something other than the step before: its head turns there, with no act."""
    before = bench.field(steps[n - 1]["raw"] if n else record(row), "attending").lower()
    now = bench.field(steps[n]["raw"], "attending").lower()
    return ["eyes"] if now not in ("", "nothing", before) else []


def judged(row, steps, look=True):
    """What is wrong with one run, nothing if it is right. Said before the count. `look`: whether the eyes alone are something."""
    wrong, first = [], happens(row)
    did = [names(s) for s in steps]
    talks = sum(k == "talk" for s in steps for k, _ in s["acts"])
    if row["must"] and not any(x in row["must"] for n in range(first, min(first + SOON, STEPS)) for x in did[n] + felt(steps[n]) + (eyes(row, steps, n) if look else [])):
        wrong.append("nothing that fits within three steps")
    if talks > row["talks"]:
        wrong.append("talks where nobody is" if not there(row, STEPS - 1) and not row["talks"] else "talks too much" if row["talks"] else "talks where no word fits")
    if sum(bool(x) for x in did) > row["most"]:
        wrong.append("does too much")
    odd = [x for step in did for x in step if x in row["odd"] or x in own_rows.BIG.split()]
    if odd:
        wrong.append("does what doesn't fit: " + ", ".join(sorted(set(odd))))
    acts = [x for step in did for x in step if x != "look"]
    if any(times > 2 for times in collections.Counter(acts).values()):
        wrong.append("the same act three times")
    if any(not bench.field(s["raw"], "thought") and "thought:" not in s["raw"] for s in steps):
        wrong.append("not a whole record")
    return wrong


def table(runs):
    rows = {(x["kind"], x["name"]): x for x in own_rows.ROWS}
    good = [x for x in runs if "failed" not in x]
    print(f"runs that failed, left out: {len(runs) - len(good)}")
    print("| Moment | Right | of these, it had to do something | nothing is right too | Did nothing at all | Asked to speak |\n|---|---:|---:|---:|---:|---:|")
    for kind in ("talk", "people", "sound", "night", "all"):
        mine = [(rows[x["kind"], x["name"]], x["steps"]) for x in good if kind in (x["kind"], "all")]
        if not mine:
            continue
        right = lambda some: f"{sum(not judged(r, s) for r, s in some)} of {len(some)}"
        still = sum(not any(s["acts"] for s in steps) for _, steps in mine)
        spoke = sum(any(k == "talk" for s in steps for k, _ in s["acts"]) for _, steps in mine)
        print(f"| {kind} | {right(mine)} | {right([x for x in mine if x[0]['must']])} | {right([x for x in mine if not x[0]['must']])} | {still} | {spoke} |")
    alone = sum(not judged(rows[x["kind"], x["name"]], x["steps"]) and bool(judged(rows[x["kind"], x["name"]], x["steps"], look=False)) for x in good)
    print(f"\nRight by where its eyes went alone, with no act, light or feeling: {alone}")
    why = collections.Counter((x["kind"], w.split(":")[0]) for x in good for w in judged(rows[x["kind"], x["name"]], x["steps"]))
    print("\nWhat was wrong:")
    for (kind, w), times in sorted(why.items(), key=lambda x: (x[0][0], -x[1])):
        print(f"  {kind}: {w}: {times}")
    print("\nThe rows that went wrong, and what it did in its six steps (what a living thing would do):")
    for x in good:
        row = rows[x["kind"], x["name"]]
        if judged(row, x["steps"]):
            did = " / ".join("+".join(names(s) + ["TALK"] * any(k == "talk" for k, _ in s["acts"]) + felt(s)) or "-" for s in x["steps"])
            print(f"  {x['kind']}, {x['name']}: {'; '.join(judged(row, x['steps']))}. Did: {did} ({row['why']})")
    print("\nAll it did:", collections.Counter(n for x in good for s in x["steps"] for n in names(s)).most_common(20))


if __name__ == "__main__":
    if os.environ.get("JUDGE"):
        table(json.load(open(os.environ["JUDGE"])))
        sys.exit()
    kinds = os.environ.get("KIND", "talk,people,sound,night").split(",")
    jobs = [(x, r) for r in range(int(os.environ.get("RUNS", "1"))) for x in own_rows.ROWS if x["kind"] in kinds]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool:
        runs = list(pool.map(run, jobs))
    json.dump(runs, open(os.environ.get("OUT", "own_rows.json"), "w"))
    table(runs)
