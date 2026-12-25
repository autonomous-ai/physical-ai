#!/usr/bin/env python3
"""What the lamp felt in a recording of its bus: which feelings, how strong, for how long, and whether each moved it.

    python3 -I os/tools/feeling-count/count.py REC.jsonl

Reads `expression/state`, `act/request` and `robot/outcome` of a `pai-bus record`. It prints names, counts and times only: no line
of a person's and no reason the model gave, so what it prints may leave the lamp's Mac where the recording may not."""
import base64
import collections
import json
import sys

TOPICS = ("expression/state", "act/request", "robot/outcome")
STRENGTHS = ("small", "medium", "big")
MOVES = ("act", "body")   # a feeling's move is an act since contract 0.197, and was asked of the body before


def read(path):
    """Each message of the three topics: `(topic, at_us, payload)`. A line that is no message is passed over."""
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            try:
                row = json.loads(line)
                topic = row["header"].get("topic") or row.get("topic")
                if topic in TOPICS:
                    yield topic, row["header"]["at_us"], json.loads(base64.b64decode(row["payload_b64"]))
            except (ValueError, KeyError, TypeError, AttributeError):
                continue


def gather(messages):
    """The feelings by the time each began, in turn; what the thinking named; and the seconds that states were said for."""
    felt, named, asks, ends, times = {}, collections.Counter(), {}, {}, []
    held = None
    for topic, at, said in messages:
        if topic == "expression/state":
            times.append(at)
            held = (said.get("mood") or {}).get("felt")
            since = (held or {}).get("since_us")
            if since is not None:
                one = felt.setdefault(since, {"kind": held.get("kind"), "strength": held.get("strength") or "small", "first": at})
                one["last"] = at
        elif topic == "act/request":
            action = said.get("action") or {}
            if action.get("kind") == "feel":
                now = (held or {}).get("kind")
                named["calm, nothing felt" if action.get("what") == "calm" and not now else "calm, something felt" if action.get("what") == "calm"
                      else "the one it felt" if action.get("what") == now else "another"] += 1
            elif said.get("from") == "expression" and action.get("kind") in MOVES:
                asks[said.get("id")] = action.get("what")
        elif said.get("ask"):
            ends[said["ask"]] = (said.get("outcome"), said.get("why"))
    for since, one in felt.items():
        ident = f"feeling-{since}"
        one["move"] = asks.get(ident)
        one["end"] = ends.get(ident)
    return list(felt.values()), named, (max(times) - min(times)) / 1e6 if times else 0.0


def table(felt, named, seconds):
    """The lines to print."""
    if not seconds:
        return ["No `expression/state` in it: nothing to count."]
    lasted = [(one["last"] - one["first"]) / 1e6 for one in felt]
    out = [f"{seconds / 60:.0f} minutes: {len(felt)} feelings, felt {100 * sum(lasted) / seconds:.0f}% of the time.", "",
           "| Feeling | Times | small / medium / big | Middle, s | Moved it, whole | Move cut, dropped or failed | No move |", "|---|---:|---:|---:|---:|---:|---:|"]
    kinds = collections.Counter(one["kind"] for one in felt)
    for kind, times in kinds.most_common():
        its = [(one, s) for one, s in zip(felt, lasted) if one["kind"] == kind]
        strong = collections.Counter(one["strength"] for one, _ in its)
        whole = sum(1 for one, _ in its if one["move"] and (one["end"] or ("",))[0] == "did")
        moved = sum(1 for one, _ in its if one["move"])
        middle = sorted(s for _, s in its)[len(its) // 2]
        out.append(f"| {kind} | {times} | {' / '.join(str(strong[s]) for s in STRENGTHS)} | {middle:.0f} | {whole} | {moved - whole} | {times - moved} |")
    lost = collections.Counter(f"{one['move']}: {' '.join(str(p) for p in one['end'] if p) if one['end'] else 'no end seen'}"
                               for one in felt if one["move"] and (one["end"] or ("",))[0] != "did")
    again = sum(1 for a, b in zip(felt, felt[1:]) if a["kind"] == b["kind"])
    out += ["", f"- The same feeling twice in a row: {again} of {max(len(felt) - 1, 0)}."]
    if lost:
        out.append("- Moves not made whole: " + "; ".join(f"{what}{f' ({n})' if n > 1 else ''}" for what, n in lost.most_common()) + ".")
    out.append(f"- The thinking named a feeling {sum(named.values())} times: " + (", ".join(f"{what} {n}" for what, n in named.most_common()) or "never") + ".")
    return out


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    print("\n".join(table(*gather(read(sys.argv[1])))))
