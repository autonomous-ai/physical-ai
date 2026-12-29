"""An act that failed as the lamp couldn't stand: what was the one who asked told of its body just then, and for how long (row 9 of #13122)?
usage: python3 -B asked_while_down.py BUS... [--from WHEN] [--to WHEN]       (BUS and WHEN as in every_ask.py)

`pai-body` says why it lies there on `diagnostics`; `pai-world` tells it on `world/state` as `self.unwell` of the part `body`, with `self.posture`, and both
models read that. Three things can be: it stood as it was asked and sat down on the way, it had sat down only just before, so the thought was
older than the news, or it had been told long ago and asked all the same. Only the last is a fault of whoever asks.

It prints askers, codes, counts and times. Never a word: of what the body says only its kind is told, by its first words."""
import collections, sys

import every_ask
from every_ask import clock, code, files_of, joined, lines_of, moment, taken, when

TOPICS = ("act/request", "act/progress", "world/state")
KINDS = ("seated:", "resting:", "its arm sat down")
# How long it had been told so, in seconds: bounds for the table alone.
AGES = ((0, 2), (2, 10), (10, 30), (30, float("inf")))


def kind_of(says):
    """What the body says keeps it down, by its first words; anything else it says doesn't keep it from standing."""
    return next((kind.rstrip(":") for kind in KINDS if says.startswith(kind)), "strained" if "sat down to rest" in says else None)


def body_of(state):
    """How it stands, and what keeps it down, as `world/state` tells both models."""
    lamp = state.get("self") or {}
    says = next((kind_of(str(one.get("says") or "")) for one in lamp.get("unwell") or [] if one.get("part") == "body"), None)
    return (lamp.get("posture") or {}).get("stand") or "not known", says


def read(names, begins, ends):
    asked, progress, body, spans = {}, collections.defaultdict(list), [], []
    for name in names:
        first = last = None
        for line in lines_of(name):
            if not any(topic in line[:300] for topic in TOPICS):
                continue
            try:
                at, topic, one, _ = taken(line)
            except (ValueError, KeyError, TypeError):
                continue
            if topic not in TOPICS or not isinstance(one, dict) or not begins <= at < ends:
                continue
            first, last = min(first or at, at), max(last or at, at)
            if topic == "act/request":
                if one.get("id") not in asked or at < asked[one["id"]][0]:
                    asked[one.get("id")] = (at, one)
            elif topic == "act/progress":
                progress[one.get("id")].append((at, one))
            else:
                body.append((at, body_of(one)))
        if first:
            spans.append((first, last))
    # Only the changes.
    turns = []
    for at, now in sorted(body):
        if not turns or turns[-1][1] != now:
            turns.append((at, now))
    return asked, progress, turns, spans


def told(turns, at):
    """What stood in `world/state` at `at`, and since when what keeps it down has stood there."""
    before = [turn for turn in turns if turn[0] <= at]
    if not before:
        return "not known", None, None
    (stand, down), since = before[-1][1], before[-1][0]
    for then, (_, was) in reversed(before):
        if was != down:
            break
        since = then
    return stand, down, since


def table(asked, progress, turns):
    rows, tries = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
    times = []
    for ask, (at, one) in asked.items():
        action = one.get("action") or {}
        if action.get("kind") not in ("act", "body") or one.get("cause") == "feeling":
            continue
        end = next((one for _, one in sorted(progress[ask], key=lambda row: row[0]) if one.get("status") in every_ask.ENDS), None)
        if end is None:
            continue
        who = str(one.get("from"))
        stand, down, since = told(turns, at)
        if down:
            tries[who][end["status"]] += 1
        if end["status"] != "failed" or end.get("why") != "not_standing":
            continue
        if down is None:
            how = "nothing kept it down" + ("" if stand == "standing" else f", {stand}")
        else:
            how = next(f"told so for {low} to {high} s" if high < float("inf") else f"told so for over {low} s" for low, high in AGES if low <= at - since < high)
        rows[who][how] += 1
        times.append((at, who, f"{action['kind']} {code(action.get('what'))}", stand, down or "-", at - since if down else None))
    return rows, tries, sorted(times)


def main(args):
    names, begins, ends = [], None, None
    while args:
        arg = args.pop(0)
        if arg == "--from":
            begins = args.pop(0)
        elif arg == "--to":
            ends = args.pop(0)
        else:
            names.append(arg)
    if not names:
        sys.exit(__doc__)
    first = every_ask.first_of(names)
    if first is None:
        sys.exit("nothing in this record")
    asked, progress, turns, spans = read(names, when(begins, first) if begins else first, when(ends, first) + 60 if ends else float("inf"))
    if not asked or not turns:
        sys.exit("no act/request or no world/state in this record at that time")
    rows, tries, times = table(asked, progress, turns)
    print(f"{moment(turns[0][0]):%Y-%m-%d}, recorded: " + ", ".join(f"{clock(a)} to {clock(b)}" for a, b in joined(spans)))
    late = f"told so for over {AGES[-1][0]} s"
    print(f"\n## Failed as it couldn't stand: **{sum(sum(how.values()) for how in rows.values())}**, of these asked though it had been told so for over {AGES[-1][0]} s: "
          f"**{sum(how[late] for how in rows.values())}**\n\n| who asked | what it had been told as it asked | times |\n|---|---|---:|")
    for who, how in sorted(rows.items()):
        for what, many in sorted(how.items()):
            print(f"| {code(who)} | {what} | {many} |")
    print("\n## All moves asked for while it was told that it's down\n\n| who asked | done | stopped | failed |\n|---|---:|---:|---:|")
    for who, how in sorted(tries.items()):
        print(f"| {code(who)} | {how['done']} | {how['stopped']} | {how['failed']} |")
    downs = [(at, down, next((then for then, (_, now) in turns[n + 1:] if now != down), None)) for n, (at, (_, down)) in enumerate(turns) if down and (n == 0 or turns[n - 1][1][1] != down)]
    print("\n## When it was down, by its own word\n\n| from | for | kind |\n|---|---:|---|")
    for at, down, until in downs:
        print(f"| {clock(at)} | {f'{until - at:.0f} s' if until else 'to the end'} | {down} |")
    print("\n## Each one\n\n| clock | who | what | posture told | down | told so for |\n|---|---|---|---|---|---:|")
    for at, who, what, stand, down, age in times:
        print(f"| {clock(at)} | {code(who)} | {what} | {code(stand)} | {down} | {'' if age is None else f'{age:.1f} s'} |")


if __name__ == "__main__":
    # A folder with one file a topic: `world/state` is read here as well.
    every_ask.wanted = lambda topic: topic in TOPICS
    main(sys.argv[1:])
