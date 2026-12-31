"""A timer that fell due while the lamp spoke: what it waited for. No word that anybody said is printed, only ids, times and states.

    python3 when.py CASES.json [CASE …]        a list's cases ({"id", "events": [[s, topic, body]]}), or a recording's events in that form

For each delivery that fell due: what sounded then and for whom (an answer to a person's line, or the lamp's own), each word of `pai-act` and
the voice on it, who else spoke meanwhile, who set a timer then and for which line, and how long it took until its first word. `voice/now` and `act/now` are told where they were recorded."""
import json, re, sys


def main(path, *names):
    for case in json.load(open(path, encoding="utf-8")):
        if names and case["id"] not in names:
            continue
        events = case["events"]
        dues = {}
        for at, topic, b in events:
            if topic == "schedule/due" and b.get("oldest"):
                dues.setdefault((b["oldest"]["id"], b["oldest"].get("delivery")), at)
        decided = {b.get("id"): b for _, topic, b in events if topic == "mind/decision"}
        for (timer, delivery), due in dues.items():
            its = re.compile(rf"^due-[0-9a-f]+-{timer}-{delivery}-")
            told = next((at for at, topic, b in events if topic == "act/progress" and its.match(str(b.get("id"))) and b.get("status") == "started"), None)
            print(f"\n{case['id']}, timer {timer}: due at {due:.1f} s, " + (f"begun {told - due:.1f} s later" if told else "never begun here"))
            until, last = (told or due + 60) + 3, {}
            for at, topic, b in events:
                if not due - 30 <= at <= until:
                    continue
                name = None
                if topic == "act/progress" and b.get("kind") == "speech":
                    # Of whom it is: the decision's cause, a line of a person's or a moment of the lamp's own.
                    cause = (decided.get(re.sub(r"(-p\d+)?-s\d+$", "", str(b.get("id")))) or {}).get("cause", "")
                    name = f"speech {b.get('id')} {b.get('status')} {b.get('why') or ''} {cause}"
                elif topic == "act/request" and ((b.get("action") or {}).get("kind") == "timer" or (b.get("action") or {}).get("what") in ("set_timer", "set_reminder")):
                    act = b["action"]
                    name = f"A TIMER IS SET by {b.get('from')}: {(act.get('args') or {}).get('seconds')} s, for {b.get('asked_by') or act.get('answers')}"
                    name = None if b.get("id") in last.setdefault("set", set()) else name
                    last["set"].add(b.get("id"))
                elif topic == "act/request" and its.match(str(b.get("id"))):
                    name = "pai-act is asked for it" if at - last.get("asked", -99) > 10 else None
                    last["asked"] = at if name else last["asked"]
                elif topic == "hearing/line":
                    name = f"somebody speaks: {b.get('line')} {'whole' if b.get('final') else 'begins'}" if (b.get("line"), b.get("final")) != last.get("line") else None
                    last["line"] = (b.get("line"), b.get("final"))
                elif topic == "call/verdict":
                    called = b.get("called") or {}
                    name = f"judged: {b.get('line')} for the lamp: {called.get('open')} {'settled' if b.get('settled') else ''}"
                elif topic in ("voice/state", "voice/now", "act/now"):
                    told_now = {"voice/state": (b.get("state"), b.get("remark")), "voice/now": (b.get("answers"), b.get("owed")),
                                "act/now": json.dumps(b.get("voice"), sort_keys=True)}[topic]
                    name = f"{topic} {told_now}" if told_now != last.get(topic) else None
                    last[topic] = told_now
                if name:
                    print(f"  {at - due:+6.1f} s  {name}")


if __name__ == "__main__":
    main(*sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
