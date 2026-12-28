#!/usr/bin/env python3
"""Somebody calls the lamp among others who talk on. When is it known that the words after the call are somebody else's, and what could have told it sooner?

    python3 -B -I called_among.py [--from HH:MM] [--to HH:MM] RUN...

RUN as slow_answers/slow.py takes it. Topics: name/heard, hearing/line (all, not only the last of a line), call/pause, call/verdict, hearing/turn, ears/level,
act/progress, mind/decision. It prints numbers and line ids, no word anybody said.

Of each line with a name that was sure (0.9), in ms from the first sign of that name:
  asked     the mind is first asked whose the words are (`since_name`)
  voice     the ear can first say whether the newest voice is another's (`after_other`), and what it said; `never` if it couldn't
  before    the same of the voice before the call (`before_other`)
  parted    the mind has said which words are the caller's, or that others follow
  over      the line is over
  answered  the lamp's first sound for it
  its words how many of the words were the caller's, of how many
  dB        the loudest 100 ms at the name (from 0.5 s before to 0.4 s after), and the middle one of the loudest in each second from 0.6 s after it on
  still     from when a reading of the line last had a new word to the line's end: a voice goes on in it, and nobody can make out a word
  led       from the first sign of a voice in the line to 0.5 s before the name's (its "Hey"): more than 0 is somebody who spoke before the call. `written`: a reader had words there
A line is `among` others if it was parted, else `alone`. The drop in dB is then set against that: of 100 pairs, in how many `among` drops more."""
import argparse, bisect, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, *path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, "..", *path))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


S = load("slow", "slow_answers", "slow.py")
F = load("facts", "a_sure_name", "name_facts.py")
WANTED = ("name/heard", "hearing/line", "call/pause", "call/verdict", "hearing/turn", "ears/level", "act/progress", "mind/decision")
F.S.WANTED = S.WANTED = WANTED
# `NameHeard::SAID_BEFORE_US`, and what a line keeps from before its first speech (`LEAD` in `turn.rs`).
SAID_BEFORE_US, KEPT_US = 500_000, 300_000


def lines(told):
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress", "call/pause") and body.get("at_us")]
    if not clocks:
        return []
    times = [at for at, _ in clocks]

    def own(at):
        here = bisect.bisect(times, at)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return at * 1000 - some[len(some) // 2]

    names, made, levels, decided, spoken = {}, {}, [], {}, {}
    for at, topic, body in told:
        name = body.get("line")
        if topic == "name/heard" and body.get("hearing"):
            names[body["hearing"]] = max(names.get(body["hearing"], 0), body.get("score") or 0)
        elif topic == "ears/level" and body.get("floor_db") is not None and not body.get("own_voice"):
            levels.append((own(at), body["level_db"] - body["floor_db"]))
        elif topic == "mind/decision" and body.get("cause") == "line":
            for one in [body["cause_id"], *body.get("also", [])]:
                decided.setdefault(body["id"], one)
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started" and body.get("cause"):
            spoken.setdefault(body["cause"], own(at))
        elif not name:
            continue
        else:
            line = made.setdefault(name, {"at": at, "start": None, "end": None, "asked": [], "said": [], "over": None, "voice": None, "open": None, "words": 0, "most": 0, "grew": None, "written": False})
            if topic == "hearing/line":
                line["start"] = line["start"] or body.get("start_us")
                sound = body.get("sound") or {}
                if line["start"] and sound.get("for_ms") is not None:
                    line["end"] = line["start"] + sound["for_ms"] * 1000
                line["voice"] = sound.get("voice", line["voice"])
                line["written"] |= bool(body.get("words_before_name"))
                many = len((body.get("words") or "").split())
                line["words"] = many or line["words"]
                # What was heard up to a pause is told a little later: that moment counts, and not when it was told.
                if many > line["most"] and not body.get("final"):
                    line["most"], line["grew"] = many, body.get("until_us") or own(at)
                if body.get("since_name"):
                    line["asked"].append((own(at), len((body.get("words") or "").split()), body.get("name_in_line") or {}))
            elif topic == "call/pause" and (body.get("theirs") or body.get("others_follow")):
                line["said"].append((body["at_us"], body.get("theirs")))
            elif topic == "hearing/turn" and body.get("state") == "ended":
                line["over"] = line["over"] or body["since_us"]
            elif topic == "call/verdict" and body.get("settled"):
                line["open"] = body["called"]["open"]
    first = {}
    for cause, us in spoken.items():
        first.setdefault(decided.get(cause, cause), us)
    when = [us for us, _ in levels]
    loudest = lambda a, b: max((db for _, db in levels[bisect.bisect_left(when, a):bisect.bisect_right(when, b)]), default=None)
    out = []
    for name, line in sorted(made.items(), key=lambda one: one[1]["at"]):
        end = max(line["end"] or 0, line["over"] or 0)
        mine = [us for us, score in names.items() if score >= 0.9 and line["start"] and line["start"] - 1_500_000 <= us <= end]
        if not mine:
            continue
        us = min(mine)
        ms = lambda at: None if at is None else (at - us) / 1000
        known = next(((at, asked["after_other"]) for at, _, asked in line["asked"] if asked.get("after_other") is not None), None)
        at_name, after = loudest(us - 500_000, us + 400_000), []
        second = us + 600_000
        while second < end:
            after.append(loudest(second, min(second + 1_000_000, end)))
            second += 1_000_000
        after = sorted(db for db in after if db is not None)
        parted = next(((at, theirs) for at, theirs in line["said"]), None)
        cut = next((theirs for _, theirs in line["said"] if theirs), None)
        out.append({"at": line["at"], "line": name, "among": bool(line["said"]), "asked": ms(line["asked"][0][0]) if line["asked"] else None, "voice": ms(known[0]) if known else None, "is_other": known and known[1],
                    "yes": ms(next((at for at, _, asked in line["asked"] if asked.get("after_other")), None)), "before": next((asked["before_other"] for _, _, asked in line["asked"] if asked.get("before_other") is not None), None),
                    "parted": ms(parted[0]) if parted else None, "over": ms(line["over"]), "answered": ms(first.get(name)), "still": (line["over"] - line["grew"]) / 1000 if line["over"] and line["grew"] and line["over"] > line["grew"] else None,
                    "lasts": (end - line["start"]) / 1000, "most": line["most"], "led": (us - SAID_BEFORE_US - line["start"] - KEPT_US) / 1000, "written": line["written"], "theirs": cut[1] - cut[0] if cut else None, "words": max([many for _, many, _ in line["asked"]], default=line["words"]),
                    "number": line["voice"] is not None, "open": line["open"], "name_db": at_name, "after_db": after[len(after) // 2] if after else None,
                    "drop": at_name - after[len(after) // 2] if after and at_name is not None else None})
    return out


def shown(value, form="{:.0f}"):
    return "-" if value is None else form.format(value) if not isinstance(value, bool) else "yes" if value else "no"


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    some = []
    for run in args.runs:
        told = list(S.rows(run))
        if not told:
            continue
        day = datetime.datetime.fromtimestamp(told[-1][0] / 1000, S.ZONE).date()
        at = lambda text: datetime.datetime.combine(day, datetime.time.fromisoformat(text)).replace(tzinfo=S.ZONE).timestamp() * 1000
        begins, ends = at(args.begins) if args.begins else 0, at(args.ends) if args.ends else float("inf")
        some += lines([one for one in told if begins <= one[0] < ends])
    among, alone = ([one for one in some if one["among"] == which] for which in (True, False))
    print(f"{len(some)} lines with a sure name in them: {len(among)} parted among others, {len(alone)} not\n")
    print("| of the parted ones | how many | middle | nine in ten |\n|---|---:|---:|---:|")
    for part, what in (("asked", "whose words: first asked"), ("voice", "the ear can say whose the newest voice is"), ("yes", "and says that it's another's"), ("parted", "the mind says which words are the caller's"), ("over", "the line is over"), ("answered", "answered")):
        values = [one[part] for one in among if one[part] is not None]
        print(f"| {what} | {len(values)} | " + (f"{S.middle(values) / 1000:.1f} s | {S.middle(values, 0.9) / 1000:.1f} s |" if values else "- | - |"))
    wrong = [one for one in among if one["is_other"] is False]
    print(f"\nwhat it said first of the newest voice: the caller's {len(wrong)}, another's {sum(one['is_other'] is True for one in among)}, never {sum(one['voice'] is None for one in among)}")
    few = [one for one in among if one["theirs"] is not None]
    print(f"the caller had three words or fewer in {sum(one['theirs'] <= 3 for one in few)} of {len(few)}: then the 1.8 s by which they are known hold somebody else")
    drops = ([one["drop"] for one in which if one["drop"] is not None] for which in (among, alone))
    left, right = drops
    well = F.parts(left, right)
    print(f"\n| dB from the name to what follows, a quarter under / middle / a quarter over (how many) | |\n|---|---:|\n| parted among others | {F.row(left)} |\n| not | {F.row(right)} |\n| of 100 pairs the parted one drops more in | {'-' if well is None else f'{well:.0f}'} |")
    print("\n| the end of the line without a new word | lines | 2 s and more | 5 s and more | middle | nine in ten |\n|---|---:|---:|---:|---:|---:|")
    for which, what in ((among, "parted among others"), (alone, "not")):
        still = [one["still"] for one in which if one["still"] is not None]
        print(f"| {what} | {len(still)} | {sum(ms >= 2_000 for ms in still)} | {sum(ms >= 5_000 for ms in still)} | " + (f"{S.middle(still) / 1000:.1f} s | {S.middle(still, 0.9) / 1000:.1f} s |" if still else "- | - |"))
    print("\n| somebody spoke before the name, by the sound | lines | no reader wrote it | of these never asked whose words | the voice before it, middle |\n|---|---:|---:|---:|---:|")
    for which, what in ((among, "parted among others"), (alone, "not")):
        led = [one for one in which if one["led"] > 0]
        bare = [one for one in led if not one["written"]]
        print(f"| {what} | {len(led)} of {len(which)} | {len(bare)} | {sum(one['asked'] is None for one in bare)} | " + (f"{S.middle([one['led'] for one in bare]) / 1000:.1f} s |" if bare else "- |"))
    print("\nthe parted ones:")
    for one in among:
        print(f"  {S.clock(one['at'])}  asked {shown(one['asked'])}  voice {shown(one['voice'])} ({shown(one['is_other'])}), another's {shown(one['yes'])}  before {shown(one['before'])}  parted {shown(one['parted'])}  over {shown(one['over'])}  answered {shown(one['answered'])}  "
              f"words {shown(one['theirs'])} of {one['words']}, {one['most']} at most in {one['lasts'] / 1000:.0f} s, none new for the last {shown(one['still'])}  number {shown(one['number'])}  dB {shown(one['name_db'])} then {shown(one['after_db'])}   {one['line'][-22:]}")


if __name__ == "__main__":
    main()
