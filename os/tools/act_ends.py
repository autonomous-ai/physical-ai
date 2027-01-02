"""How each act ended, for the tools that read a recording or the lamp's bus. Since contract 0.336 every end is on
`act/progress`, and `robot/outcome` goes. The tools' checks read an end by the names `robot/outcome` had, and older
recordings have it there: this gives an end that stands on `act/progress` alone by those names.

`brain-v3-bench/` sends it to a lamp in front of its own script, so it needs nothing but Python."""

ENDS, PROGRESS = "robot/outcome", "act/progress"
_WHO = {"speech": "voice", "move": "body", "light": "light", "timer": "schedule", "setting": "actions",
        "skill": "skills", "work": "tasks"}


def end_of(act):
    """An `act/progress` message as `robot/outcome` tells an end; None while the act waits or goes on
    (`pai_msgs::ActProgress::end`)."""
    if not isinstance(act, dict) or act.get("status") not in ("done", "failed", "stopped"):
        return None
    went = {"done": "did", "failed": "failed"}.get(act["status"]) or ("cut" if act.get("began", True) else "dropped")
    end = {"ask": act.get("id"), "cause": act.get("cause"), "who": _WHO.get(act.get("kind")), "what": act.get("what"),
           "outcome": went, "why": act.get("why"), "by": act.get("by"), "at_us": act.get("at_us"), "took_ms": act.get("took_ms")}
    end.update({name: act[name] for name in ("by_ask", "from", "undone", "heard", "effect", "changes") if name in act})
    return end


def ends_beside(told):
    """`told`: each message as (topic, payload). The ends that stand on `act/progress` alone, as (place in `told`, end):
    an ask that has an end on `robot/outcome` keeps that one, and each other its first."""
    had = {payload.get("ask") for topic, payload in told if topic == ENDS and isinstance(payload, dict)}
    found = []
    for place, (topic, payload) in enumerate(told):
        end = end_of(payload) if topic == PROGRESS else None
        if end and end["ask"] not in had:
            had.add(end["ask"])
            found.append((place, end))
    return found
