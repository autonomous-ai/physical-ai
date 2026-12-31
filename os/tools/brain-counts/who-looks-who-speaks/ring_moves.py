#!/usr/bin/env python3
"""How much of the day does the lamp's own ring move, and is it dark then? In a low light a ring that breathes makes another picture of a still room, so `pai-thought` doesn't look at once
while it moves. By daylight it changes nothing in the picture, and there the condition would only make a flame wait its ten seconds.
From the bus's record (`world/state`), one state a second; no model is asked. It prints seconds and shares: no word, name, place or time of day.

    python3 -B -I ring_moves.py [--from "YYYY-MM-DD HH:MM"] [--to "YYYY-MM-DD HH:MM"] FILE...
    python3 -B -I ring_moves.py --test

The ring *moves*: its light has a pattern, it's the mood's, the lamp chose it and feels something (contract 0.459), or a sign over it isn't still. *Dark*: by the eyes' own word (`seen.light.dark`).
A `pulse` goes round once and is still from then on (Light on #13331, 31 December, 09:39): six seconds after it's first told it counts as still.
*Untold*: a light over time or one a paired computer draws (`light/show`'s `drawn`, or `pixels` that change): the world tells it as one still colour.
A state stands till the next one, five seconds at the most. What isn't told (no light, no word of the eyes) is a row of its own and in no share.

**Bars, before any run,** over the seconds of which both are told, half an hour of them at least: moves by daylight in 1 of 4 or more: the condition should hold only where it's dark ·
in fewer than 1 of 10: it can stay as it is · between: whoever owns it decides.
Moves untold for a minute an hour or more, over half an hour at least: `pai-world` tells it (Stage)."""
import argparse, base64, collections, datetime, json, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from three_models import AT, TOPIC, WORLD, ZONE, opened  # noqa: E402

LONGEST_MS, LEAST_S, PULSE_MS = 5_000, 1_800, 6_000
SHOW = "light/show"


def why_it_moves(lamp):
    """Why the ring moves, None where it stands still; and False where the world says nothing of the light."""
    light, sign = lamp.get("light"), lamp.get("sign") or {}
    if not light:
        return False
    if (sign.get("looks") or {}).get("moves", "still") != "still":
        return "a sign over it"
    if not light.get("on"):
        return None
    if light.get("pattern") or light.get("whose") == "mood":
        return "the mood's, or a pattern"
    return "the lamp's own, with a feeling" if light.get("whose") == "lamp" and (lamp.get("mood") or {}).get("felt") else None


def states(name):
    """(ms, topic, body) of `world/state` and `light/show`, one of each a second at the most. A line that can't be read is (None, None, None)."""
    lasts = {WORLD: 0, SHOW: 0}
    with opened(name) as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in lasts:
                    continue
                last = lasts[found[1]]
                at = AT.search(text[:200]) or AT.search(text[-200:])
                if at and '"payload_b64"' not in text and 0 <= int(at[1]) - last < 1_000:
                    continue
                try:
                    one = json.loads(text)
                    packed = "payload_b64" in one
                    ms = one["header"]["at_unix_ms"] if packed else one["at"]
                    if 0 <= ms - last < 1_000:
                        continue
                    world = json.loads(base64.b64decode(one["payload_b64"])) if packed else one["b"]
                    yield ms, found[1], world if isinstance(world, dict) else {}
                    lasts[found[1]] = ms
                except (ValueError, KeyError, TypeError):
                    yield None, None, None
        except (EOFError, OSError):
            yield None, None, None


def count(rows, begin=0, end=float("inf")):
    """Seconds by (why it moves, dark), how many lines couldn't be read, and the seconds that `light/show` tells of beside those in which the ring moved untold."""
    told, bad, before, shows = collections.Counter(), 0, {}, collections.Counter()
    pulse, pixels = (None, 0), None
    for ms, topic, body in rows:
        if ms is None:
            bad += 1
            continue
        if topic in before and ms > before[topic][0]:
            since, what = before[topic]
            (told if topic == WORLD else shows)[what] += min(ms - since, LONGEST_MS) / 1_000
        if topic == SHOW:
            asked = body.get("request") or {}
            changed, pixels = asked.get("pixels") not in (None, pixels), asked.get("pixels")
            what = bool((asked.get("light") or {}).get("on") and (asked.get("drawn") or changed))
        else:
            lamp = body.get("self") or {}
            light = lamp.get("light") or {}
            if light.get("pattern") == "pulse":
                if light.get("since_us") != pulse[0]:
                    pulse = light.get("since_us"), ms
                if ms - pulse[1] >= PULSE_MS:
                    lamp = lamp | {"light": light | {"pattern": None}}
            what = why_it_moves(lamp), ((body.get("seen") or {}).get("light") or {}).get("dark")
        before.pop(topic, None)
        if begin <= ms < end:
            before[topic] = ms, what
    return told, bad, shows


def untold(shows):
    whole = sum(shows.values())
    if not whole:
        print("moves untold: not known, `light/show` isn't in this record")
        return "not known"
    an_hour = shows[True] / whole * 60
    word = "no verdict: under half an hour" if whole < LEAST_S else "worth telling" if an_hour >= 1 else "leave it"
    print(f"moves untold: {an_hour:.1f} minutes an hour, over {whole / 60:.0f} min · **{word}**")
    return word


def report(told, bad):
    both = {key: s for key, s in told.items() if key[0] is not False and key[1] is not None}
    whole = sum(both.values())
    print(f"{whole / 60:.0f} min with the ring's and the eyes' word · {(sum(told.values()) - whole) / 60:.0f} min without one of them · {bad} lines not read")
    if not whole:
        return "no verdict"
    print("| the ring | by daylight | in the dark |\n|---|---:|---:|")
    for why in sorted({key[0] for key in both}, key=str):
        cells = " | ".join(f"{100 * both.get((why, dark), 0) / whole:.0f} %" for dark in (False, True))
        print(f"| {'stands still' if why is None else 'moves: ' + why} | {cells} |")
    by_day = sum(s for (why, dark), s in both.items() if why and not dark) / whole
    if whole < LEAST_S:
        verdict = "no verdict: under half an hour"
    elif by_day >= 0.25:
        verdict = "the condition should hold only where it's dark"
    else:
        verdict = "it can stay as it is" if by_day < 0.1 else "between the bars: whoever owns it decides"
    print(f"moves by daylight: {100 * by_day:.0f} % · **{verdict}**")
    return verdict


def test():
    light = {"on": True, "level": 2, "colour": "warm", "whose": "lamp"}
    felt, round_ = {"felt": {"kind": "content"}}, {"looks": {"moves": "round"}}
    for lamp, why in [
        ({}, False), ({"light": light}, None), ({"light": light, "mood": {"felt": None}}, None),
        ({"light": light, "mood": felt}, "the lamp's own, with a feeling"),
        ({"light": light | {"whose": "person"}, "mood": felt}, None),
        ({"light": light | {"whose": "mood"}}, "the mood's, or a pattern"),
        ({"light": light | {"pattern": "breathe"}}, "the mood's, or a pattern"),
        ({"light": light | {"on": False, "whose": "mood"}}, None),
        ({"light": light | {"on": False}, "sign": round_}, "a sign over it"),
        ({"light": light, "sign": {"what": "muted", "looks": {"moves": "still"}}}, None),
        ({"light": light, "sign": {"what": "muted"}}, None),
    ]:
        assert why_it_moves(lamp) == why, (lamp, why_it_moves(lamp))
    world = lambda moves, dark: {"self": {"light": light | ({"pattern": "breathe"} if moves else {})}, "seen": {"light": {"dark": dark}}}  # noqa: E731
    rows = [(s * 1_000, WORLD, world(s % 10 < 3, False)) for s in range(2_000)]
    told, bad, shows = count(rows + [(None, None, None), (9_000_000, WORLD, world(True, True))])
    assert untold(shows) == "not known"
    assert bad == 1 and told[("the mood's, or a pattern", False)] == 600 and told[(None, False)] == 1_399 + 5, told
    assert report(told, bad) == "the condition should hold only where it's dark"
    assert report(count([(s * 1_000, WORLD, world(s % 10 < 3, True)) for s in range(2_000)])[0], 0) == "it can stay as it is"
    assert report(count(rows[:900])[0], 0).startswith("no verdict") and report(*count([(1, WORLD, {}), (2_000, WORLD, {})])[:2]) == "no verdict"
    assert sum(count(rows, 500_000, 600_000)[0].values()) == 100
    # A pulse is still six seconds on, and another one moves again.
    pulses = [(s * 1_000, WORLD, {"self": {"light": light | {"pattern": "pulse", "since_us": s // 20}}, "seen": {"light": {"dark": False}}}) for s in range(41)]
    assert count(pulses)[0] == {("the mood's, or a pattern", False): 12, (None, False): 28}, count(pulses)[0]
    # Untold: a light over time, and pixels as they change; not those that stay, nor a light that's out.
    ask = lambda **more: {"request": {"light": light, **more}}  # noqa: E731
    show_ = lambda bodies: count([(s * 1_000, SHOW, body) for s, body in enumerate(bodies)])[2]  # noqa: E731
    assert show_([ask(drawn={"kind": "x"})] * 40 + [{}] * 2_000) == {True: 40, False: 1_999} and untold(show_([ask(drawn={"kind": "x"})] * 40 + [{}] * 2_000)) == "worth telling"
    assert show_([ask(pixels=[[n % 2, 0, 0]]) for n in range(10)] + [ask(pixels=[[1, 0, 0]])] * 11) == {True: 10, False: 10}
    assert show_([{"request": {"light": light | {"on": False}, "drawn": {}}}] * 3) == {False: 2} and untold(show_([{}] * 2_000)) == "leave it" and untold(show_([{}] * 9)).startswith("no verdict")
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        body = world(True, False)
        packed = {"header": {"topic": WORLD, "at_unix_ms": 2_500}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}
        lines = [{"t": WORLD, "at": 1_000, "b": body}, {"t": WORLD, "at": 1_400, "b": body}, packed, {"t": "hearing/line", "at": 3_000, "b": {}}, {"t": SHOW, "at": 1_100, "b": {}}]
        file = pathlib.Path(folder) / "bus.jsonl"
        file.write_text("\n".join(map(json.dumps, lines)) + '\n{"t": "world/state", "at": 9000, "b"')
        assert [ms for ms, *_ in states(file)] == [1_000, 2_500, 1_100, None], list(states(file))
    print("test: all as it should be")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--from", dest="begin")
    ask.add_argument("--to", dest="end")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("files", nargs="*")
    ask = ask.parse_args()
    if ask.test:
        return test()
    if not ask.files:
        raise SystemExit("which recording?")
    at = lambda text, other: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000 if text else other  # noqa: E731
    told, bad, shows = collections.Counter(), 0, collections.Counter()
    for name in ask.files:
        some, unread, shown = count(states(name), at(ask.begin, 0), at(ask.end, float("inf")))
        told, bad, shows = told + some, bad + unread, shows + shown
    report(told, bad)
    untold(shows)


if __name__ == "__main__":
    main()
