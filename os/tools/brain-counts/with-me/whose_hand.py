#!/usr/bin/env python3
"""A hand that pushes the lamp's body: somebody's, or the lamp's own arm taken for one? From a recorded hour, before such a hand may begin a thought (Quiet 2, 8263027700 on #13392). No model, seconds.

    python3 -B whose_hand.py HOUR...
    python3 -B whose_hand.py --test
    topics: world/events act/now world/state

HOUR: one JSON a line, {"t": topic, "at": ms, "b": body}. For each `hand_on`: whether an act had the head or the body then, or until a second before, and whether anybody was there by the world's word.
- *an act of its own moved it*: it may be its own arm, or somebody who stops it. The record can't part these two.
- *nothing moved it, somebody there*: a hand.
- *nothing moved it, nobody there*: neither; the body felt something that no sense and no act explains.
**Bar, set on 1 January, 2:15, before any number:** a push may begin a thought if at most 1 in 10 had an act of the lamp's own beside it or nobody there. Fewer than ten pushes in all: no verdict.
*What it can't say:* a breath or a look of the eyes' own moves the head and is no act, so it counts as "nothing moved it". And a build before the mend of #13202 took its own lag for a hand; which build made the hour stands in its record, not here.
Numbers alone are printed."""
import collections, contextlib, io, json, pathlib, sys, tempfile  # noqa: E401

BESIDE_MS, KINDS = 1_000, ("an act of its own moved it", "nothing moved it, somebody there", "nothing moved it, nobody there")


def rows(path):
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            if '"world/events"' in line or '"act/now"' in line or '"world/state"' in line:
                row = json.loads(line)
                if row.get("t") in ("world/events", "act/now", "world/state"):
                    yield row


def pushes(path):
    """[(which of KINDS, seconds it lay there or None)]"""
    out, moved_ms, moves, there, begun = [], None, False, None, None
    acts = 0
    for row in sorted(rows(path), key=lambda row: row["at"]):
        at, body = row["at"], row["b"]
        if row["t"] == "act/now":
            acts += 1
            held = (body.get("head") or {}).get("now")
            if moves and not held:
                moved_ms = at
            moves = bool(held)
        elif row["t"] == "world/state":
            there = (body.get("here") or {}).get("someone") is True or (body.get("people_in_view") or 0) > 0
        elif body.get("kind") == "hand_on":
            own = moves or moved_ms is not None and at - moved_ms <= BESIDE_MS
            out.append([KINDS[0] if own else KINDS[1] if there else KINDS[2], None])
            begun = at
        elif body.get("kind") == "hand_off" and begun is not None:
            out[-1][1], begun = (at - begun) / 1000, None
    if out and not acts:
        sys.exit(f"{path}: no act/now in it, so nobody can say what the lamp did itself")
    return out


def tell(paths):
    every = []
    print("| | " + " | ".join(KINDS) + " | in all |\n|---|" + "---:|" * 4)
    for path in paths:
        found = pushes(path)
        every += found
        by = collections.Counter(kind for kind, _ in found)
        print(f"| {pathlib.Path(path).stem} | " + " | ".join(str(by[kind]) for kind in KINDS) + f" | {len(found)} |")
    for kind in KINDS:
        lay = sorted(lay for of, lay in every if of == kind and lay is not None)
        if lay:
            print(f"- {kind}: it lay there {lay[len(lay) // 2]:.1f} s, the middle; {lay[0]:.1f} to {lay[-1]:.1f}")
    doubt = sum(kind != KINDS[1] for kind, _ in every)
    held = None if len(every) < 10 else 10 * doubt <= len(every)
    print(f"\n**a push may begin a thought: { {True: 'HELD', False: 'MISSED', None: 'NO VERDICT'}[held]}** ({doubt} of {len(every)} in doubt)")
    return held


def test():
    with tempfile.TemporaryDirectory() as folder:
        def hour(name, own, alone, seen):
            out = [{"t": "act/now", "at": 0, "b": {"head": {"now": None}}}]
            for n in range(own + alone + seen):
                at = 60_000 * (n + 1)
                out.append({"t": "world/state", "at": at - 5_000, "b": {"here": {"someone": n >= own + alone}}})
                if n < own:
                    out += [{"t": "act/now", "at": at - 3_000, "b": {"head": {"now": {"id": "a"}}}}, {"t": "act/now", "at": at - 500, "b": {"head": {"now": None}}}]
                out += [{"t": "world/events", "at": at, "b": {"kind": "hand_on"}}, {"t": "world/events", "at": at + 2_000, "b": {"kind": "hand_off"}}]
            path = pathlib.Path(folder, name)
            path.write_text("\n".join(map(json.dumps, out)) + "\n")
            return path
        with contextlib.redirect_stdout(io.StringIO()) as shown:
            assert tell([hour("a", 2, 1, 7)]) is False and "| a | 2 | 7 | 1 | 10 |" in shown.getvalue(), shown.getvalue()
            assert tell([hour("b", 1, 0, 9)]) is True and tell([hour("c", 0, 0, 9)]) is None
            assert "2.0 s, the middle" in shown.getvalue()
        bare = pathlib.Path(folder, "bare")
        bare.write_text(json.dumps({"t": "world/events", "at": 1, "b": {"kind": "hand_on"}}) + "\n")
        try:
            pushes(bare)
            raise AssertionError("an hour without act/now was counted")
        except SystemExit:
            pass
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        tell(sys.argv[1:])
    else:
        sys.exit(__doc__)
