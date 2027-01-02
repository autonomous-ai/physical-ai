"""Keeping time with music the lamp hears: when its own phrase must start so its first note lands on a downbeat,
and a sway of the body on the same beat.

The tempo and where a beat fell are facts a sense publishes (DESIGN.md, the proposed `ears/music`); nothing here
listens. Times are seconds on the lamp's monotonic clock (`time.monotonic()`, CLOCK_MONOTONIC on Linux, the clock the
lamp's programs stamp `*_us` on)."""

from dataclasses import dataclass

# The door's `move`: step_ms 40 to 1,000, the whole move 1.5 to 10 s (os/docs/control.md, `move`). Plumbing limits.
STEP_MS_LEAST, STEP_MS_MOST = 40, 1000
MOVE_S_LEAST, MOVE_S_MOST = 1.5, 10.0
# How far it sways, in degrees of base yaw and head roll: small, as the brief's own moves (sdk/AGENTS.md, "Moves").
SWAY_YAW, SWAY_ROLL = 6.0, 3.0
# The door's `move` takes encoder counts from standing (os/docs/control.md, `move`): 4096 a turn, as
# `pai.client.move_counts` converts; yaw and roll keep their sign.
COUNTS_A_DEGREE = 4096 / 360


def counts(degrees: float) -> int:
    return round(degrees * COUNTS_A_DEGREE)


@dataclass(frozen=True)
class Grid:
    """The music's beat: its tempo, one beat's time, and, when known, one downbeat's (a bar's first beat)."""

    bpm: float
    beat_at: float
    beats_per_bar: int = 4
    bar_at: float | None = None

    @property
    def period(self) -> float:
        return 60.0 / self.bpm

    def next_onset(self, now: float, lead: float) -> float:
        """The first downbeat at least `lead` seconds from `now`; the first beat, where no downbeat is known."""
        anchor, step = (self.bar_at, self.period * self.beats_per_bar) if self.bar_at is not None else (
            self.beat_at, self.period)
        earliest = now + lead
        if anchor >= earliest:
            # an anchor ahead of time (a fact stamped for a beat to come): step back to the first one past `earliest`
            k = int((anchor - earliest) // step)
            return anchor - k * step
        k = -(-(earliest - anchor) // step)  # ceiling
        return anchor + k * step


def phrase_seconds(bars: int, bpm: float, beats_per_bar: int = 4) -> float:
    return bars * beats_per_bar * 60.0 / bpm


def send_at(onset: float, play_latency: float) -> float:
    """When to ask for a sound so it is heard at `onset`: the time from the `sound` ask to the speaker, measured on
    the lamp (DESIGN.md, "Latency"), before it."""
    return onset - play_latency


def sway(bpm: float, beats: int) -> tuple[list[list[int]], int]:
    """A sway to the beat for the door's `move`: frames `[head_pitch, head_roll, base_yaw, shoulder, elbow]` in counts, one a
    beat, left and right in turn, starting and ending standing; and its step in ms. Halved or doubled until the step
    is within the door's limits; fewer beats where the whole would run past 10 s. Returns ([], 0) when no sway
    fits."""
    step = 60_000.0 / bpm
    while step < STEP_MS_LEAST:
        step *= 2
        beats = max(1, beats // 2)
    while step > STEP_MS_MOST:
        step /= 2
        beats *= 2
    step_ms = round(step)
    most = int(MOVE_S_MOST * 1000 // step_ms)  # frames - 1 at most
    beats = min(beats, most - 1)
    if beats < 2 or (beats + 1) * step_ms < MOVE_S_LEAST * 1000:
        return [], 0
    frames = [[0, 0, 0, 0, 0]]
    for n in range(beats):
        side = 1 if n % 2 == 0 else -1
        frames.append([0, counts(SWAY_ROLL) * side, counts(SWAY_YAW) * side, 0, 0])
    frames.append([0, 0, 0, 0, 0])
    return frames, step_ms
