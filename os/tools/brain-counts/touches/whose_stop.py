#!/usr/bin/env python3
"""An answer broke off and nobody had spoken: was it `pai-gate`, and by whose word?

    python3 -B -I whose_stop.py FILE --at HH:MM:SS,HH:MM:SS,...
    python3 -B -I whose_stop.py --test

FILE as for `nobody.py`. For each time: every ask of the gate's to stop from 2 s before it to 1 s behind (`act/request`, `from: gate`), what asked for it
(`said`, `wait`, `touch`), by which way (a line's own id, a word heard before any line, a press), the newest word that may have been a stop before it
(`stop/heard`), what the mind had said of a stop just before (`call/verdict`), and whether a line was open. No ask of the gate's there: it wasn't the gate.
It says nothing of whether "stop" is heard well, and counts none. No model is asked, nothing is started or written, no word and no id is printed."""
import argparse, json, os, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

HEARD, VERDICT, TURN = "stop/heard", "call/verdict", "hearing/turn"
nobody.WANTED += (HEARD, VERDICT, TURN)


def way(ask):
    ask = ask.split(":")[-1]
    ask = ask[5:] if ask.startswith("wait-") else ask
    return "a hand or a press" if ask.startswith("touch-") else "a word before any line" if ask.startswith("said-") else "a line's words"


def around(rows, second):
    day = lambda at: (at + 7 * 3600) % 86400  # noqa: E731
    near = [(at, topic, body) for at, topic, body in rows if topic and second - 6 <= day(at) <= second + 3]
    out = []
    for at, topic, body in near:
        if topic != nobody.ASK or body.get("from") != "gate" or (body.get("action") or {}).get("kind") != "stop" or not second - 2 <= day(at) <= second + 1:
            continue
        before = lambda name: [(t, b) for t, n, b in near if n == name and t <= at + 0.05]  # noqa: E731
        heard, judged = before(HEARD), [(t, b) for t, b in before(VERDICT) if b.get("kind") in ("stop", "pause") and at - t < 1.5]
        turn = before(TURN)
        out.append({"ms": round(1000 * (day(at) - second)), "what": body["action"].get("what"), "way": way(str(body.get("id", ""))),
                    "heard_ms": round(1000 * (heard[-1][0] - at)) if heard else None, "sure": next((heard[-1][1][k] for k in ("score", "sure") if k in heard[-1][1]), None) if heard else None,
                    "judged": f"{judged[-1][1]['kind']}, {'for good' if judged[-1][1].get('settled') else 'by the sound so far'}, {round(1000 * (at - judged[-1][0]))} ms before" if judged else "nothing",
                    "line": bool(turn) and turn[-1][1].get("state") != "ended" and at - turn[-1][0] < 0.5})
    return out, len(near)


def show(rows, times):
    for time in times:
        stops, near = around(rows, nobody.seconds(time))
        if not near:
            print(f"{time}  nothing of it in the record there")
        elif not stops:
            print(f"{time}  no stop of the gate's: it was somebody else")
        for one in stops:
            heard = "no word heard before it" if one["heard_ms"] is None else f"a word that may be a stop {-one['heard_ms']} ms before it, {one['sure']}"
            print(f"{time}  THE GATE, {one['ms']:+d} ms: `{one['what']}`, {one['way']}; {heard}; a line open: {'yes' if one['line'] else 'no'}; the mind had said: {one['judged']}")


def test():
    base, rows = 1_798_474_000.0, []
    base -= (base + 7 * 3600) % 86400
    say = lambda s, topic, body: rows.append((base + s, topic, body))  # noqa: E731
    say(99.8, HEARD, {"score": 0.7}), say(100.0, nobody.ASK, {"from": "gate", "id": "said-5", "action": {"kind": "stop", "what": "said"}}), say(99.95, VERDICT, {"line": "", "kind": "stop", "called": {"open": False}})
    say(200, nobody.ASK, {"from": "talk", "id": "x", "action": {"kind": "stop", "what": "said"}})
    say(300, TURN, {"state": "speaking"}), say(300.1, nobody.ASK, {"from": "gate", "id": "l-4", "action": {"kind": "stop", "what": "said"}})
    first, _ = around(rows, 100)
    assert (first[0]["way"], first[0]["heard_ms"], first[0]["line"], first[0]["judged"]) == ("a word before any line", -200, False, "stop, by the sound so far, 50 ms before"), first
    assert around(rows, 200) == ([], 1) and around(rows, 300)[0][0]["way"] == "a line's words" and around(rows, 300)[0][0]["line"]
    show(rows, ["00:01:40", "00:03:20", "00:05:00", "01:00:00"])
    print("ok")
    return 0


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--at", default="")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    show(nobody.rows(args.files), [time for time in args.at.split(",") if time])
    return 0


if __name__ == "__main__":
    sys.exit(main())
