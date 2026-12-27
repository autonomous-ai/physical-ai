"""Who tells the lamp that somebody is on a call: the eyes' activity model, or the cue beside it.
usage: python3 -B -I calls_seen.py RUN… [--calls 10:05:00-10:09:30,…] [--day YYYY-MM-DD]
A run is a folder with bus.jsonl or bus.jsonl.gz, a line {"t": topic, "at": unix ms, "by": …, "b": body}. Only `humans/doing_now` is read, and only
kinds, numbers and times come out. --calls are the calls there really were, by the clock of this computer, on --day (the day of the first read).

Both go out as `on_a_call` on one topic, and the cue is laid over the model's answer (`CallCue::over`, os/crates/eyes/src/doing_now.rs). They are told
apart by `confidence`: the cue's is the share of 20 seconds, a whole twentieth from 0.50 on; the model's is a free number. Where both would say it
only the cue is seen. `pai-mind` asks for 0.5 or more (`moment::SURE_ENOUGH`), and a value holds until the next, 15 s at the most."""
import datetime, gzip, json, os, sys

TOPIC, CALL, ENOUGH, HOLDS_S = "humans/doing_now", "on_a_call", 0.5, 15.0


def who(body):
    """Of one read: cue, model, unsure (the model's, too weak for the mind to go by), or None when it is no call."""
    if body.get("doing") != CALL:
        return None
    share = float(body["confidence"])
    if share >= 0.5 - 1e-6 and abs(share * 20 - round(share * 20)) < 1e-5:
        return "cue"
    return "model" if share >= ENOUGH else "unsure"


def reads(run):
    """The reads of a run, in order: (seconds, kind, who)."""
    path = os.path.join(run, "bus.jsonl")
    rows = open(path, errors="replace") if os.path.exists(path) else gzip.open(path + ".gz", "rt", errors="replace")
    found = []
    with rows:
        for row in rows:
            if TOPIC not in row:
                continue
            try:
                one = json.loads(row)
                if one["t"] == TOPIC:
                    found.append((one["at"] / 1000, one["b"]["doing"], who(one["b"])))
            except (ValueError, KeyError, TypeError):
                continue  # a line cut off as the recording ended
    return sorted(found)


def spells(found):
    """What the mind goes by: each stretch in which a call holds, as {from, to, cue, model}, the seconds by whom."""
    out = []
    for i, (at, _, by) in enumerate(found):
        if by not in ("cue", "model"):
            continue
        end = min(at + HOLDS_S, found[i + 1][0] if i + 1 < len(found) else at + HOLDS_S)
        if not out or at > out[-1]["to"]:
            out.append({"from": at, "to": at, "cue": 0.0, "model": 0.0})
        out[-1][by] += end - at
        out[-1]["to"] = end
    return out


def against(real, found, stretches):
    """Each real call: how long after its begin the cue and the model first told it, and for how long each held in it. And what was told outside of all."""
    first = lambda a, b, by: next((round(at - a, 1) for at, _, whose in found if a <= at <= b and whose == by), None)
    calls = [{"s": round(b - a), "reads": sum(a <= at <= b for at, *_ in found), "cue_after_s": first(a, b, "cue"), "model_after_s": first(a, b, "model")} for a, b in real]
    wrong = {by: sum(whose == by and not any(a <= at <= b + HOLDS_S for a, b in real) for at, _, whose in found) for by in ("cue", "model")}
    alone = [s for s in stretches if not s["cue"]]
    return {"calls": calls, "told_with_no_call": wrong,
            "stretches_of_the_model_alone": {"in_a_call": sum(any(s["from"] <= b and s["to"] >= a for a, b in real) for s in alone), "all": len(alone)}}


def say(found, real):
    clock = lambda at: datetime.datetime.fromtimestamp(at).strftime("%H:%M:%S")
    kinds = {}
    for _, kind, _ in found:
        kinds[kind] = kinds.get(kind, 0) + 1
    print(f"{len(found)} reads:", ", ".join(f"{k} {n}" for k, n in sorted(kinds.items(), key=lambda x: -x[1])) or "none")
    if not found:
        return print("Nobody was in view, or there was no yes to seen activity: this says nothing of either.")
    by = {b: sum(whose == b for *_, whose in found) for b in ("cue", "model", "unsure")}
    print(f"a call: by the cue {by['cue']}, by the model {by['model']}, by the model but too weak for the mind {by['unsure']}")
    stretches = spells(found)
    for s in stretches:
        print(f"  {clock(s['from'])} to {clock(s['to'])}: cue {s['cue']:.0f} s, model {s['model']:.0f} s" + ("" if s["cue"] else "  <- the model alone"))
    if not stretches:
        print("No call was told: with no call on these lists, that says nothing of either.")
    if not real:
        return print("Whether there was a call isn't known: give --calls.")
    told = against(real, found, stretches)
    for (a, b), c in zip(real, told["calls"]):
        when = lambda after: "never" if after is None else f"after {after:.0f} s"
        print(f"real call {clock(a)} to {clock(b)}, {c['reads']} reads: cue {when(c['cue_after_s'])}, model {when(c['model_after_s'])}")
    print(f"told with no call: cue {told['told_with_no_call']['cue']} reads, model {told['told_with_no_call']['model']}")
    alone = told["stretches_of_the_model_alone"]
    print(f"stretches of the model alone: {alone['all']}, {alone['in_a_call']} of them in a real call")


def main(args):
    given = {}
    for name in ("--calls", "--day"):
        if name in args:
            at = args.index(name)
            given[name] = args[at + 1]
            del args[at:at + 2]
    if not args:
        return print(__doc__)
    found = sorted(read for run in args for read in reads(run))
    day = given.get("--day") or (datetime.datetime.fromtimestamp(found[0][0]).strftime("%Y-%m-%d") if found else "1970-01-01")
    at = lambda clock: datetime.datetime.strptime(f"{day} {clock}", "%Y-%m-%d %H:%M:%S").timestamp()
    say(found, [tuple(map(at, one.split("-"))) for one in given.get("--calls", "").split(",") if one])


if __name__ == "__main__":
    main(sys.argv[1:])
