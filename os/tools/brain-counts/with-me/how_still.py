#!/usr/bin/env python3
"""How long does the lamp's body really stand still while somebody is there, whatever moves it? No model is asked and no word is read.

    python3 -B how_still.py BUS...       BUS: a folder with body_joint_states.jsonl.gz and world_state.jsonl.gz

It stirs where any joint stands so many degrees from where it stood at its last stir, looked at twice a second. Both topics go by the wall's clock, as the joints
have another `at_us` in some records. Somebody is there by `here.someone` or a face in view. A hole of over 20 s, and whoever goes, begins anew."""
import base64, bisect, gzip, json, math, pathlib, sys  # noqa: E401


def rows(file, every):
    last = -math.inf
    for line in gzip.open(file, "rt"):
        try:
            row = json.loads(line)
            at = row["header"]["at_unix_ms"] / 1e3
            if at - last >= every:
                yield at, json.loads(base64.b64decode(row["payload_b64"]))
                last = at
        except ValueError:
            continue


def still(joints, here, degrees):
    """(seconds with somebody there, [how long it stood still each time])"""
    times = [at for at, _ in here]
    total, spans, stood, since, before = 0, [], None, None, None
    for at, now in joints:
        n = bisect.bisect(times, at) - 1
        if n < 0 or not here[n][1] or before is not None and at - before > 20:
            if since is not None:
                spans.append(before - since)
            since = None
        if n >= 0 and here[n][1]:
            if since is None:
                since, stood = at, now
            else:
                total += at - before
                if max(abs(a - b) for a, b in zip(now, stood)) >= degrees:
                    spans.append(at - since)
                    since, stood = at, now
        before = at
    return total, sorted(spans + ([before - since] if since is not None else []))


def main():
    for folder in map(pathlib.Path, sys.argv[1:]):
        here = [(at, (w.get("people_in_view") or 0) > 0 or (w.get("here") or {}).get("someone") is True) for at, w in rows(folder / "world_state.jsonl.gz", 1)]
        joints = [(at, [math.degrees(a) for a in j["position"]]) for at, j in rows(folder / "body_joint_states.jsonl.gz", 0.5)]
        for degrees in (3, 8, 20):
            total, spans = still(joints, here, degrees)
            print(f"{folder.parent.name} | {degrees} degrees | with somebody {total / 60:.0f} min | stirs {len(spans)} | still, middle {spans[len(spans) // 2]:.1f} s, 9 of 10 {spans[len(spans) * 9 // 10]:.1f} s, longest {spans[-1] / 60:.1f} min")


if __name__ == "__main__":
    # Still from 0 to 10 s, then turned by 5 degrees, and nobody there from 20 s on.
    assert still([(t, [0.0 if t < 10 else 5.0]) for t in range(31)], [(0, True), (20, False)], 3) == (19, [9, 10])
    main()
