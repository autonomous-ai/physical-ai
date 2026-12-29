#!/usr/bin/env python3
"""in_hand_first.py [--from HH:MM] [--to HH:MM] RUN... : its sound had begun to come, nobody spoke, and still it didn't begin. Was too little of it in hand?

`way.rs` begins once 350 ms of sound are in hand, or all there is. Topics as for `ready_and_waits.py`, whose reckoning this takes over. For each answer that waited over OVER_MS "for nothing": how long its first
part is, how long its sound took to come whole (`voice/saying`, told as a part's sound begins and once more, with `to`, as it is all there), and when it was heard. By that alone:
  held for the next     the first part was all there, shorter than 350 ms, and the answer began 60 ms and more later: a short sentence waited for what follows it
  not that              the first part was all there, 350 ms and longer, 100 ms and more before it was heard: enough was in hand, and something else held it
  can be that           it was heard before its first part was all there, or right after
And of all answers, how many have a first part that short. No model; prints clocks and milliseconds, no word."""
import argparse, bisect, collections, datetime, importlib.util, os, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("ready", os.path.join(HERE, "ready_and_waits.py"))
R = importlib.util.module_from_spec(spec)
spec.loader.exec_module(R)
OVER_MS, LEAD_MS, RATE = 200, 350, 24


def firsts(told):
    """Of each ask: when the first of its sound came, when its first part was all there, how long that is."""
    out = {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "voice/saying" and body["at"] == 0:
            one = out.setdefault(body["of"], dict(begun=at, whole=None, long=None))
            if body.get("to") is not None and one["whole"] is None:
                one.update(whole=at, long=(body["to"] - body["from"]) / RATE)
    return out


def judge(told):
    first, out = firsts(told), []
    for one in filter(None, R.read(told)):
        its = first.get(one["id"])
        if not its:
            continue
        heard = one["at"]
        behind = None if its["whole"] is None else heard - its["whole"]
        if its["long"] is not None and its["long"] < LEAD_MS and behind is not None and behind >= 60:
            says = "held for the next"
        elif its["long"] is not None and its["long"] >= LEAD_MS and behind is not None and behind >= 100:
            says = "not that"
        else:
            says = "can be that"
        out.append(dict(at=heard, nothing=one["spent"]["nothing"], waited=heard - its["begun"], long=its["long"], behind=behind, says=says))
    return out


def tell(found):
    late = [one for one in found if one["nothing"] > OVER_MS]
    print(f"{len(found)} answers; over {OVER_MS} ms for nothing: {len(late)}. " + (", ".join(f"{says} {n}" for says, n in collections.Counter(one["says"] for one in late).most_common()) or "–"))
    print(f"of all: the first part shorter than {LEAD_MS} ms in {sum(one['long'] is not None and one['long'] < LEAD_MS for one in found)}, held for the next {sum(one['says'] == 'held for the next' for one in found)}; "
          f"its whole length not told in {sum(one['long'] is None for one in found)}")
    some = [one["nothing"] for one in found]
    if some:
        print(f"for nothing, of all: the middle {statistics.median(some):.0f} ms")
    show = lambda value: "–" if value is None else f"{value:.0f}"
    print("\n| when | for nothing, ms | from its first sound until heard | its first part is long | heard behind that being all there | |\n|---|---:|---:|---:|---:|---|")
    for one in sorted((one for one in found if one["nothing"] > OVER_MS or one["says"] == "held for the next"), key=lambda one: -one["nothing"])[:40]:
        print(f"| {datetime.datetime.fromtimestamp(one['at'] / 1000, R.V.ZONE):%H:%M:%S} | {one['nothing']:.0f} | {one['waited']} | {show(one['long'])} | {show(one['behind'])} | {one['says']} |")


def test():
    S, WALL = 1_000_000, 1_798_000_000_000

    def day(begun, whole, long, heard):
        us = lambda at: int(at * S)
        rows = [(9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}), (begun, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}),
                (heard, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "started", "cause": "d-1", "at_us": us(heard), "took_ms": round((heard - 10) * 1000)})]
        if whole:
            rows.append((whole, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0, "to": long * RATE}))
        (one,) = judge([(WALL + round(at * 1000), topic, body) for at, topic, body in rows])
        return one["says"], round(one["nothing"]), one["long"]
    assert day(10.3, 10.35, 300, 11.0) == ("held for the next", 700, 300)
    assert day(10.3, 10.35, 900, 10.9) == ("not that", 600, 900)
    assert day(10.3, 10.9, 900, 10.6) == ("can be that", 300, 900)
    assert day(10.3, None, 0, 10.6) == ("can be that", 300, None)
    assert day(10.3, 10.31, 300, 10.35)[0] == "can be that", "it went at once"
    print("OK")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, R.V.ZONE).strftime("%H:%M")
    tell([one for run in args.runs for one in judge([row for row in R.V.rows(run) if args.begins <= clock(row[0]) < args.ends])])


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
