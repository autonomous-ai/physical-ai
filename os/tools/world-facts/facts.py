#!/usr/bin/env python3
"""Of the facts in the contract, how many does `world/state` tell? python3 facts.py REC [REC...] [--all] [--without=0.184]

REC is a recording by `pai-bus record-all`, of the virtual lamp or of a lamp. Each fact is compared, at each
`world/state`, with what its own sender last said on the bus, so a fact that is told wrongly isn't counted as told.
It prints counts and the facts' names, never a word a person said.

A fact comes out as one of:
  right     its sender said it, and world/state told the same
  WRONG     world/state told another thing in more than 2% of the states
  MISSING   its sender said it, and world/state left it out in more than 2% of them
  NOT BUILT the contract has it, and no program of that build tells it yet (named with --without=)
  not seen  it did not come up in the recording: neither shown nor refuted
A change reaches world/state after its sender said it, so what the sender said in the last 1.5 s counts as well. And the
recorder may take a message after the state that tells it already, so what it took in the next 0.5 s does too."""
import base64, bisect, collections, json, sys

LAG_US, LATE_US, SLACK = 1_500_000, 500_000, 0.02
NONE = object()          # the sender says there is nothing to tell
ANY = object()           # it says there is, and world/state tells it in another shape: only its being there is checked
EVER = 1e9


def read(path):
    for raw in open(path, encoding="utf-8"):
        try:
            row = json.loads(raw)
            yield (row.get("recv_us") or row["header"]["at_us"], row["header"]["topic"] if "topic" in row["header"] else row["topic"],
                   json.loads(base64.b64decode(row["payload_b64"])))
        except (ValueError, KeyError, TypeError):
            continue


def at(d, path):
    for key in path.split("."):
        d = d.get(key) if isinstance(d, dict) else None
        if d is None:
            return None
    return d


def pick(*keys):
    return lambda d: {k: d.get(k) for k in keys} if isinstance(d, dict) else d


def same(a, b):
    if b is ANY:
        return True
    if isinstance(a, set):
        return b in a
    if isinstance(a, dict) and isinstance(b, dict):
        # While the body moves the recorder has not every height it said: the world's may be one between two of them.
        return all(abs((a.get(k) or 0) - (b.get(k) or 0)) <= 10 if k == "share" else same(a.get(k), b.get(k)) for k in set(a) | set(b))
    if isinstance(a, float) or isinstance(b, float):
        return a is not None and b is not None and abs(a - b) < 0.011
    return a == b


def feels(mood, sense=None, key="kind"):
    """What it feels: `calm` for nothing, so that a feeling told after its end is wrong and not just told. Before
    contract 0.175 the world told it among the senses, as `signals.felt`."""
    if not isinstance(mood, dict):
        return None
    felt = sense or mood.get("felt")
    if isinstance(felt, str):
        felt = {"kind": felt}
    return felt.get(key) if isinstance(felt, dict) else "calm" if key == "kind" else None


# A fact: its name; how to read it in world/state; the topic it comes from; what that topic's message says of it
# (NONE: nothing to tell). A fact with no topic is pai-world's own and is only looked for.
F = []
def fact(name, get, topic=None, said=None, good_for=3.0): F.append((name, get, topic, said, good_for))
def path(p): return lambda w: at(w, p)

fact("how many people are in view", path("people_in_view"), "humans/faces/tracked", lambda p: min(255, len(p["faces"])), 1.0)
fact("each person in view, near and turned to it or not", lambda w: sorted(p["facing"] for p in w.get("people") or []) or None,
     "humans/faces/tracked", lambda p: sorted(f.get("facing") is True for f in p["faces"]) if 0 < len(p["faces"]) < 5 else NONE, 1.0)
fact("who a known person is (memory's id)", lambda w: next((q["person"] for q in w.get("people") or [] if q.get("person")), None))
fact("how familiar they are", lambda w: next((q["familiar"] for q in w.get("people") or [] if q.get("familiar")), None))
fact("how long each has been there", lambda w: next((q["here_s"] for q in w.get("people") or []), None))
fact("whether somebody is here, and since when", path("here.someone"), "room/presence",
     lambda p: p["someone"] or NONE)       # it holds "someone" 60 s longer on purpose, so only a yes can be compared
fact("who it attends to, and why", lambda w: pick("track", "why")(w.get("focus")), "attention/focus",
     lambda p: pick("track", "why")(p) if p.get("track") else NONE)
fact("where a person's line is (speaking, pausing)", path("turn.state"), "hearing/turn",
     lambda p: p["state"] if p.get("state") in ("speaking", "pausing", "resumed") else NONE, 0.5)
fact("somebody is talking", path("someone_talking"))
fact("whether they talk to the lamp or to each other", lambda w: w.get("talking_to") if w.get("talking_to") != "unknown" else None)
fact("a talk is open, and for how long yet", lambda w: w.get("conversation_open") or None)
fact("when the lamp last spoke, and what kind", path("lamp_last_spoke_ms_ago"), "voice/line", lambda p: ANY, EVER)
fact("when words were last heard", path("heard.spoke_ms_ago"), "hearing/line", lambda p: ANY if p.get("words") else NONE, EVER)
fact("when it was last called", path("heard.called_ms_ago"))
fact("a laugh", path("heard.laughed_ms_ago"))
fact("music, and its style", path("heard.music_playing_s"))
fact("when and where a face was last seen", path("seen.face_ms_ago"))
fact("a raised hand", path("seen.raised_hand_ms_ago"))
fact("the last touch", path("touch.kind"), "controls/touch", lambda p: p.get("kind") or NONE, EVER)
fact("what the room sounds like", lambda w: w.get("room") if w.get("room") != "unknown" else None, "room/state",
     lambda p: p["state"] if p["state"] != "unknown" else NONE)
fact("the air", path("air.feel"), "air/state", lambda p: p.get("feel") or NONE, 15.0)
fact("somebody at the desk or away", path("signals.desk.state"), "room/activity",
     lambda p: p["state"] if p.get("state") in ("at_desk", "away") else NONE)
fact("how long they have sat", path("signals.desk.sitting_since_us"), "room/activity",
     lambda p: ANY if p.get("sitting_s") else NONE)
fact("the time zone, once a person gave it", path("zone"), "setup/zone", lambda p: p.get("zone") or NONE, EVER)
fact("the camera's slide", path("signals.slide"))
fact("muted", path("muted"), "voice/mute", lambda p: p["muted"])
fact("quiet hours", path("quiet_hours"))
fact("what is held back, and why", lambda w: sorted(h["scope"] for h in w.get("hold") or []) or None, "gate/hold",
     lambda p: sorted(s if isinstance(s, str) else s["scope"] for s in p["scopes"]) or NONE)
fact("what changed just now, in words", path("news"))
fact("how long it has watched", path("watching_s"))
fact("what happened, in order: the newest line heard is in it", lambda w: {e["ref"] for e in at(w, "happened.entries") or [] if e["kind"] == "heard"} or None,
     "hearing/line", lambda p: p["line"] if p.get("final") and p.get("words") else None, 30.0)
IN_THE_LIST = 20.0       # the list keeps 64 entries, so what was told in the last 20 s is in it
def listed(kind, of):
    """What `happened` says in its entries of these kinds, as a set."""
    return lambda w: {x for x in (of(e) for e in at(w, "happened.entries") or [] if e["kind"] in kind) if x} or None
def a_say(p): return p["what"] == "say" or p["what"].startswith("say.")
def cut_told(e):
    how = (e.get("went") or {}) if e["kind"] == "outcome" else (e.get("said") or {}).get("ended") or {}
    if e["kind"] == "outcome" and not (how.get("outcome") == "cut" and a_say(how)): return None
    return (e.get("ref"), e["at_us"], how.get("by"), how.get("heard"))
fact("who cut the lamp off, when, and how much was heard (0.234)", listed(("outcome", "said"), cut_told), "robot/outcome",
     lambda p: (p["ask"], p["at_us"], p.get("by"), p.get("heard")) if p["outcome"] == "cut" and a_say(p) else None, IN_THE_LIST)
fact("what it said itself: which ask, to which line, cut or whole",
     listed(("said",), lambda e: (e.get("ref"), e["said"].get("answers"), e["said"].get("cut", False))), "voice/line",
     lambda p: (p.get("ask"), p.get("answers"), p.get("cut", False)) if p.get("text", "").strip() else None, IN_THE_LIST)
fact("whether a line was for the lamp",
     listed(("heard", "judged"), lambda e: (e["ref"], (e.get("judged") or (e.get("heard") or {}).get("called") or {}).get("open"))),
     "call/verdict", lambda p: (p["line"], p["called"]["open"]) if p.get("settled") else None, IN_THE_LIST)
fact("how an act ended, in what happened", listed(("outcome",), lambda e: (e["ref"], e["went"]["outcome"])), "robot/outcome",
     lambda p: (p["ask"], p["outcome"]) if p["who"] != "voice" else None, IN_THE_LIST)
fact("the newest picture's time", path("happened.picture.at_us"))
fact("its stand and height", lambda w: pick("stand", "share", "since_us", "by_hand")(at(w, "self.posture")), "body/posture",
     pick("stand", "share", "since_us", "by_hand"))
fact("whether a hand pushes it", path("self.hand.pushed"), "body/hand", lambda p: p["pushed"], 1.0)
fact("its motors' heat", lambda w: [m["temperature_c"] for m in at(w, "self.motors.motors") or []] or None, "body/motors",
     lambda p: [m["temperature_c"] for m in p["motors"]])
fact("the light it shows", lambda w: pick("on", "colour", "level")(at(w, "self.light")), "light/show",
     lambda p: pick("on", "colour", "level")(p) if p.get("on") is not None else NONE)
fact("whose that light is", path("self.light.whose"))
fact("how lively and how warm it feels", lambda w: pick("energy", "warmth")(at(w, "self.mood")), "its mood", pick("energy", "warmth"), 2.5)
fact("what it feels, calm too", lambda w: feels(at(w, "self.mood"), at(w, "signals.felt")), "its mood", lambda p: feels(p), 2.5)
fact("how strongly it feels it", lambda w: feels(at(w, "self.mood"), at(w, "signals.felt"), "strength"), "its mood",
     lambda p: feels(p, key="strength") or NONE, 2.5)
fact("whether it can think, and why not", path("signals.mind.thinking"), "mind/state", lambda p: p["thinking"])
fact("its health", path("self.health"), "robot/health", lambda p: ANY, 15.0)
fact("what its voice does now", lambda w: next((d["what"] for d in at(w, "self.doing") or [] if d["who"] == "voice"), None), "voice/state",
     lambda p: p["state"] if p["state"] in ("listening", "thinking", "speaking") else NONE)
fact("what its body does now", lambda w: next((d["what"] for d in at(w, "self.doing") or [] if d["who"] == "body"), None), "body/gesture",
     lambda p: NONE)
fact("what waits for its turn", lambda w: (at(w, "self.waiting") or [None])[0], "skills/impulses",
     lambda p: ANY if p.get("impulses") else NONE)
fact("what it did, and how it ended", lambda w: {x["ask"] for x in at(w, "self.last") or []} or None, "robot/outcome",
     lambda p: p["ask"] if p.get("outcome") != "dropped" else NONE, EVER)
fact("what it passed over, and why", lambda w: {x["ask"] for x in at(w, "self.passed") or []} or None, "robot/outcome",
     lambda p: p["ask"] if p.get("outcome") == "dropped" else NONE, EVER)
fact("a reminder that is due", path("signals.due"), "schedule/due", lambda p: ANY if p.get("oldest") else NONE)
fact("how many tasks run", path("tasks_running"))
work = lambda tasks: [(t.get("id"), t.get("status"), t.get("person")) for t in tasks] if isinstance(tasks, list) else None
fact("each task: how it goes, whose it is (0.184)", lambda w: work(at(w, "self.tasks")), "tasks/progress", lambda p: work(p.get("tasks")), EVER)
fact("each timer and reminder ahead, and whose (0.189)", lambda w: at(w, "self.timers"), "schedule/next", lambda p: p or NONE)


REST = ("idle", "tilt_left", "tilt_right", "look_up", "dip", "settle")


def judge(messages):
    by = collections.defaultdict(lambda: ([], []))
    for t, topic, payload in messages:
        by[topic][0].append(t); by[topic][1].append(payload)
    states = list(zip(*by["world/state"]))
    # The voice says a line again when `pai-call` comes back: it was heard once.
    if "hearing/line" in by:
        first, kept = set(), []
        for t, p in zip(*by["hearing/line"]):
            if p.get("line") not in first:
                first.add(p.get("line")); kept.append((t, p))
        by["hearing/line"] = tuple(map(list, zip(*kept)))
    # What it feels is `pai-expression`'s to say since contract 0.175, and was `pai-thought`'s on `mood/state`.
    by["its mood"] = by["mood/state"] if "mood/state" in by else tuple(map(list, zip(
        *((t, p["mood"]) for t, p in zip(*by["expression/state"]) if p.get("mood"))))) or ([], [])
    # An act is one thing: the world tells its own end, not each move and light in it (contract 0.197).
    acts = {p["id"] for p in by["act/turns"][1] if p.get("kind") == "act" and p.get("turn") == "given"} if "act/turns" in by else set()
    # The body's own small moves at rest are no acts of the lamp (`pai-world`, `REST_MOVES`), when nobody asked for them.
    if "robot/outcome" in by:
        kept = [(t, p) for t, p in zip(*by["robot/outcome"])
                if not (p.get("who") == "body" and not p.get("cause") and p.get("outcome") in ("did", "cut")
                        and p.get("what", "").removeprefix("move.") in REST) and p.get("cause") not in acts]
        by["robot/outcome"] = ([t for t, _ in kept], [p for _, p in kept])
    # The first 5 s after a start tell little: the senses are still coming up.
    states = [s for s in states if s[0] - states[0][0] > 5_000_000]
    out = {}
    for name, get, topic, said, good in F:
        n = collections.Counter()
        # What the sender said of this fact; a message that isn't about it (None) neither shows nor excuses anything.
        times, values = [], []
        for t, payload in zip(*by.get(topic, ([], []))):
            try: value = said(payload)
            except (KeyError, TypeError): continue
            if value is not None: times.append(t); values.append(value)
        for t, w in states:
            value = get(w)
            if topic is None or topic not in by:
                n["told" if value is not None else "none"] += 1
                continue
            last = bisect.bisect_right(times, t) - 1
            first = max(0, bisect.bisect_left(times, t - LAG_US) - 1)
            if last < 0 or t - times[last] > good * 1e6:
                n["silent"] += 1; continue
            could = values[first:bisect.bisect_right(times, t + LATE_US)]
            # The sender's first message has the same time to arrive as any other.
            if times[first] > t - LAG_US: could.append(NONE)
            real = [c for c in could if c is not NONE]
            if value is None:
                n["none" if len(real) < len(could) or not real else "missing"] += 1
            elif not real: n["told"] += 1
            elif any(same(value, c) for c in real) or len(real) < len(could): n["right"] += 1
            else: n["wrong"] += 1
        out[name] = (n, topic in by, topic)
    return out, len(states), (states[-1][0] - states[0][0]) / 1e6 if states else 0


def word(n):
    judged = n["right"] + n["wrong"] + n["missing"]
    if judged and n["missing"] / judged > SLACK: return "MISSING"
    if judged and n["wrong"] / judged > SLACK: return "WRONG"
    if n["right"] or n["told"]: return "right" if n["right"] else "told"
    return "not seen"


if __name__ == "__main__":
    paths = [a for a in sys.argv[1:] if not a.startswith("--")]
    # Which build it was isn't in a recording: `--without=0.184` for one whose world doesn't tell the tasks yet (Build A).
    unbuilt = [a.split("=")[1] for a in sys.argv[1:] if a.startswith("--without=")]
    total = collections.defaultdict(collections.Counter)
    for p in paths:
        out, states, seconds = judge(read(p))
        print(f"{p.split('/')[-2] if '/' in p else p}: {states} states in {seconds:.0f} s")
        for name, (n, _, _) in out.items(): total[name] += n
    kinds = collections.defaultdict(list)
    for name, get, topic, _, _ in F:
        n, w = total[name], word(total[name])
        if w == "not seen" and name.split("(")[-1].rstrip(")") in unbuilt: w = "NOT BUILT"
        kinds[w].append(name)
        if "--all" in sys.argv or w in ("WRONG", "MISSING"): print(f"{w:9} {name}  {dict(n)}  {topic or '-'}")
    print(f"\n{len(F)} facts: " + ", ".join(f"{k} {len(v)}" for k, v in kinds.items()))
    for k in ("WRONG", "MISSING", "NOT BUILT", "not seen"):
        if kinds[k]: print(f"  {k}: " + "; ".join(kinds[k]))
