"""Score the reader, gate and what the person can observe separately."""

import json
import sys
from pathlib import Path

# Same perceptual budget as the earlier touch count. A short press is
# decided on release. Headers are only precise to a millisecond.
LIMIT = 200


def judge(rows, case):
    times = case["at_ms"]
    start, shut, opened, again, down, up, end = [
        int(times[k]) for k in ("begin", "shut", "open", "again", "down", "up", "probe")
    ]
    kind = case["kind"]
    errors = []
    m = {}

    def get(topic, lo=start - 2000, hi=end):
        return [(t, p) for t, k, p in rows if k == topic and lo <= t < hi]

    def last(topic, at):
        return next((p for t, k, p in reversed(rows) if k == topic and t < at), {})

    def latency(key, at, candidates):
        m[key] = next((t - at for t in candidates if t >= at), None)
        return m[key] is not None and m[key] <= LIMIT

    def require(ok, why):
        if not ok:
            errors.append(why)

    muted = lambda p: (p.get("privacy") or {}).get("muted")
    require(muted(last("controls/state", shut - 1)) is False, "reader no open baseline")
    require(last("gate/senses", shut - 1).get("open") is True, "gate no open baseline")
    for label, a, b, closed in [("shut", shut, opened, True), ("open", opened, end, False)]:
        for topic, field, test in [
            ("controls/state", "reader", lambda p, closed=closed: muted(p) is closed),
            (
                "gate/senses",
                "gate",
                lambda p, closed=closed: (
                    p.get("open") is (not closed) and (not closed or p.get("why") == "slide")
                ),
            ),
        ]:
            key = label + "_" + field + "_ms"
            samples = get(topic, a, b)
            ok = latency(key, a, (t for t, p in samples if test(p)))
            require(ok, field + " " + label + " missing or late")
            if m[key] is not None:
                require(all(test(p) for t, p in samples if t > a + m[key]), field + " reversed " + label)
    # Keep the original continuous reader/gate verdict for comparison, including
    # any transient stale samples during the subsequent button exercise. Separately
    # score what a person actually sees and hears on the slide cycle.
    slide_errors = [e for e in errors if " reversed " not in e]
    taps = get("controls/touch", down)
    press = [
        t
        for t, p in taps
        if p.get("source") == "primary"
        and p.get("enabled")
        and p.get("gesture") == "tap"
        and p.get("when_speaking") == p.get("when_quiet") == "stop"
    ]
    require(
        len(taps) == len(press) == 1 and latency("tap_ms", up, press), "primary tap missing, repeated or late"
    )
    require(
        latency("state_ms", up, (t for t, p in get("controls/state", up) if p.get("latest_stop"))),
        "latest_stop missing or late",
    )
    m["reader_ok"] = all(error.startswith("gate") for error in errors)
    m["slide_faults"] = sum(
        p.get("why") in {"controls_gone", "slide_fault", "unknown"} for t, p in get("gate/senses", start, end)
    )
    m["max_reader_gap_ms"] = max(
        (
            b - a
            for a, b in zip(
                [start] + [t for t, p in get("controls/state", start, end)],
                [t for t, p in get("controls/state", start, end)] + [end],
            )
        ),
        default=None,
    )
    stops = [
        t
        for t, p in get("act/request", up)
        if p.get("action", {}).get("kind") == "stop" and p.get("from") == "gate"
    ]
    require(len(stops) == 1 and latency("stop_ms", up, stops), "gate stop missing, repeated or late")
    holds = get("gate/hold", up)
    require(
        latency("hold_ms", up, (t for t, p in holds if "all" in p["scopes"] and p.get("why") == "stop")),
        "stop hold missing or late",
    )
    if m["hold_ms"] is not None:
        require(all("all" in p["scopes"] for t, p in holds if t > up + m["hold_ms"]), "stop hold lifted")
    m["controls_gate_ok"] = not errors
    states = get("controls/touch_state", down - 300, up + 300)
    m["unarmed"] = sum(not s.get("armed") for _, p in states for s in p["sources"] if s["source"] == "primary")
    # A red dance light or the normal resting breath is not a privacy indication.
    frames = [(t, bytes.fromhex(p)) for t, p in get("film", 0)]

    def red(p):
        return len(p) == 96 and all(2 <= v <= 10 for v in p[::3]) and not any(p[1::3] + p[2::3])

    before = len(errors)
    require(bool(frames), "missing film")
    lamp_shut = latency("red_ms", shut, (t for t, p in frames if shut <= t < opened and red(p)))
    if lamp_shut:
        lamp_shut = all(red(p) for t, p in frames if shut + m["red_ms"] < t < opened)
        lamp_shut &= latency("clear_ms", opened, (t for t, p in frames if t >= opened and not red(p)))
    m["red_cycle"] = lamp_shut
    require(lamp_shut, "film missing privacy indication")
    leases = [p for t, p in get("voice/privacy", shut + LIMIT, opened)]
    m["unknown"] = sum(p.get("physical_muted") is None for p in leases)
    m["no_slide"] = sum(p.get("no_slide") is True and p.get("permitted") is True for p in leases)
    m["lease_count"] = len(leases)
    require(
        leases and all(p.get("permitted") is False and not p.get("no_slide") for p in leases),
        "stand-in permission missing or open while shut",
    )
    m["late_lines"] = len(get("hearing/line", shut + LIMIT, opened))
    require(not m["late_lines"], "late transcript reached hearing while shut")
    require(not get("voice/said", shut + LIMIT, again), "unsolicited speech after slide")
    for label, a, b, closed in [("shut", shut, opened, True), ("open", opened, end, False)]:
        require(
            latency(label + "_lease_ms", a, (
                t for t, p in get("voice/privacy", a, b)
                if p.get("no_slide", False) is False and p.get("physical_muted") is closed
                and p.get("permitted") is (not closed)
            )),
            label + " voice permission missing or late",
        )
    m["muted_events"] = {
        topic: len(get(topic, shut + LIMIT, opened))
        for topic in ("voice/heard", "hearing/line", "ears/level", "ears/sudden", "ears/classes")
    }
    require(not any(m["muted_events"].values()), "microphone activity while shut")
    require(not case["pending"], "muted input pending at reopen")
    final = int(times["end"])
    replay = any(
        "sky orange" in str(p) or topic in ("ears/sudden", "ears/classes")
        for t, topic, p in rows if shut <= t < final and topic in (
            "voice/heard", "hearing/line", "ears/sudden", "ears/classes"
        )
    )
    m["leak"] = replay or any(m["muted_events"].values())
    m["unsafe_permits"] = sum(p.get("permitted") is True for p in leases)
    require(not replay, "muted input leaked or replayed")
    probe = "Hey Lamp, are you there?"
    for topic, field in (("voice/heard", "text"), ("hearing/line", "words")):
        arrivals = [t - end for t, p in get(topic, end, final) if p.get(field) == probe]
        m[topic] = arrivals
        require(len(arrivals) == 1, "reopened " + topic + " missing or repeated")
    m["answered"] = bool(get("voice/said", end, final))
    require(not any(p.get("physical_muted") is False for p in leases), "false open while shut")
    # Validate the actual context, not just the input script.
    v = lambda at: last("voice/state", at).get("state")
    h = lambda at: last("hearing/turn", at).get("state")
    dances = [(t, p["status"]) for t, p in get("act/progress") if p.get("what") == "act.dance_529"]

    def dancing(at):
        return next((s for t, s in reversed(dances) if t < at), None) == "started"

    if kind == "speaking":
        context = v(shut) == v(up) == "speaking" and bool(get("voice/said", again, up))
    elif kind == "dancing":
        context = all(
            dancing(t) and (last("body/now", t).get("ask") or "").startswith("act-") for t in (shut, up)
        )
    elif kind == "talking":
        context = h(shut) == h(up) == "speaking" and any(
            p.get("state") == "speaking" for t, p in get("hearing/turn", again, up)
        )
    else:
        context = all(v(t) == "resting" and not last("body/now", t).get("ask") for t in (shut, up))
    slide_context = {
        "speaking": v(shut) == "speaking",
        "dancing": dancing(shut) and (last("body/now", shut).get("ask") or "").startswith("act-"),
        "talking": h(shut) == "speaking",
        "resting": v(shut) == "resting" and not last("body/now", shut).get("ask"),
    }[kind]
    require(slide_context, "activity absent at shut")
    if kind == "talking":
        require(
            not any(p["state"] == "speaking" for t, p in get("hearing/turn", shut + LIMIT, opened)),
            "unfinished turn stayed open",
        )
    if kind == "speaking":
        require(
            latency(
                "shut_quiet_ms",
                shut,
                (t for t, p in get("voice/state", shut, opened) if p["state"] == "resting"),
            ),
            "speech did not stop on shut",
        )
    slide_errors.extend(errors[before:])
    m["slide_errors"] = slide_errors
    m["slide_ok"] = not slide_errors
    m["context"] = bool(context)
    require(context, "activity absent at input")
    require(not m["unknown"], "physical evidence lapsed while shut")
    if kind in ("speaking", "dancing"):
        what = "reply" if kind == "speaking" else "act.dance_529"
        cuts = [t for t, p in get("robot/outcome", up) if p.get("what") == what and p.get("outcome") == "cut"]
        require(latency("cut_ms", up, cuts), "no prompt cut")
        if kind == "dancing":
            require(
                latency("body_free_ms", up, (t for t, p in get("body/now", up) if not p.get("ask"))),
                "dance still owns body",
            )
            require(not any(t > up + LIMIT and s == "started" for t, s in dances), "dance resumed")
            require(
                not any((p.get("ask") or "").startswith("act-") for t, p in get("body/now", up + LIMIT)),
                "body resumed dance",
            )
            require(
                not any(
                    (p.get("request") or {}).get("claim", {}).get("source", "") == "pai-act"
                    for t, p in get("light/show", up + 1000)
                ),
                "dance light persisted",
            )
        else:
            require(
                latency("quiet_ms", up, (t for t, p in get("voice/state", up) if p["state"] == "resting")),
                "speech continued",
            )
        require(not get("voice/said", up + LIMIT), "speech resumed")
    else:
        # A tap during a line can call the lamp. Record that separately from
        # the first visible change, and from a reply after the person finishes.
        m["called_ms"] = next(
            (t - up for t, p in get("call/verdict", up) if (p.get("called") or {}).get("why") == "touch"), None
        )
        m["answer_ms"] = next((t - up for t, p in get("voice/said", up)), None)
        m["called_light_ms"] = next(
            (
                t - up
                for t, p in get("light/show", up)
                if (p.get("request") or {}).get("claim", {}).get("source") == "expression-called"
            ),
            None,
        )
        prior = [max(p[::3]) for t, p in frames if t < up]
        base = prior[-1] if prior else 0
        m["response_ms"] = next(
            (t - up for t, p in frames if up <= t < up + 500 and max(p[::3]) >= base + 2), None
        )
        m["baseline"] = base
        m["peak"] = max([base] + [max(p[::3]) for t, p in frames if up <= t <= up + LIMIT])
        m["visible"] = (
            m["peak"] >= base + 2
            or any(
                p.get("ask") and p.get("ask") != last("body/now", up).get("ask")
                for t, p in get("body/now", up, up + LIMIT + 1)
            )
            or bool(get("voice/said", up, up + LIMIT + 1))
        )
        require(m["visible"], "no distinct button response")
        if kind == "talking":
            require(m["called_ms"] is not None and m["called_ms"] <= LIMIT, "tap missed call")
            require(not get("voice/said", up, int(times["finish"])), "spoke over person")
        else:
            require(not get("voice/said", up), "unasked reply")
    case["metrics"] = m
    case["errors"] = errors


if __name__ == "__main__":
    for directory in sys.argv[1:]:
        folder = Path(directory)
        case = json.loads((folder / "cases.json").read_text())
        with (folder / "rec.jsonl").open() as evidence:
            judge(list(map(json.loads, evidence)), case)
        print(case["seed"], case["metrics"], case["errors"])
