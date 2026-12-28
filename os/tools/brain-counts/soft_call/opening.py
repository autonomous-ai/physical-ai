"""When an isolated soft15 line began, using the player's case clock.

An active turn is published repeatedly. Its receipt time need not be the
start. Match the line's start_us with timestamps on the same lamp. Map to
player milliseconds using the case's own events, never the journal clock.
Show the range of the estimates, not an assumed bound on transport delay.
"""


def _window(case):
    play, = case["said"]
    start, end = play["from"], play["to"]
    rows = [(e["at"], e["t"], e["b"]) for e in case.get("events", ())
            if isinstance(e.get("b"), dict)]
    turns = [(at, b) for at, t, b in rows if t == "hearing/turn" and b.get("line")]
    active = {b["line"] for at, b in turns
              if start <= at < end and b.get("state") != "ended"}
    return start, end, rows, turns, active


def observed_pair(case):
    """Player saw the opening pair inside the play, separate from sound onset.

    Lines::began emits speaking and a non-final empty line with the same
    lamp timestamp. Neither a heartbeat nor a later pause is that pair.
    Only the arrival offsets of those two records leave this function.
    """
    start, end, rows, turns, active = _window(case)
    if len(active) != 1:
        return "ambiguous" if active else "missing"
    line, = active
    reports = [(at, b) for at, b in turns if b["line"] == line]
    readings = [(at, b) for at, t, b in rows
                if t == "hearing/line" and b.get("line") == line]
    if not readings:
        return "missing"
    turn_at, turn = min(reports, key=lambda item: item[0])
    line_at, initial = min(readings, key=lambda item: item[0])
    if min(turn_at, line_at) < start:
        return "earlier"
    if max(turn_at, line_at) >= end:
        return "late"
    if (turn.get("state") != "speaking" or not initial.get("start_us")
            or turn.get("since_us") != initial["start_us"]
            or initial.get("final") is not False or initial.get("words")
            or initial.get("until_us") is not None
            or initial.get("opened") in ("typed", "computer", "touch")):
        return "unconfirmed"
    return f"pair+{turn_at-start},+{line_at-start}ms"


def opening(case):
    start, end, rows, turns, active = _window(case)
    if not active:
        return "unobserved", "-"
    if len(active) > 1:
        return "multiple", "-"
    line, = active
    first = min(at for at, b in turns if b["line"] == line)
    readings = [(at, b) for at, t, b in rows
                if t == "hearing/line" and b.get("line") == line]
    if any(b.get("opened") in ("typed", "computer", "touch") for _, b in readings):
        return "other-input", "-"
    first = min([first] + [at for at, _ in readings])
    starts = {b["start_us"] for _, b in readings if b.get("start_us")}
    # A prior report proves that this very line was already open, even
    # when no verdict is present or the first speech report was lost.
    if first < start:
        return "already-open", f"seen{first - start:+}ms"
    if len(starts) != 1:
        return "unknown-start", "-"
    began, = starts
    # The two times of one event relate the player's clock to lamp uptime.
    # A verdict is about this line. The voice heartbeat is independent
    # of whether or not this line got a verdict.
    estimates = [(at - start) * 1000 + began - b["at_us"] for at, t, b in rows
                 if b.get("at_us") and (
                     (t == "call/verdict" and b.get("line") == line)
                     or (t == "voice/now" and start <= at < end))]
    if not estimates:
        return "unknown-clock", f"seen+{first - start}ms"
    lo, hi = min(estimates), max(estimates)
    span = f"{lo / 1000:+.1f}..{hi / 1000:+.1f}ms"
    if hi < 0:
        return "already-open", span
    if lo < 0 or hi >= (end - start) * 1000:
        return "uncertain", span
    return "began", span
