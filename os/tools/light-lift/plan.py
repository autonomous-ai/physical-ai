"""What each machine plays: calls over a light the lamp marked, on the build before (0) and on the one with the mend (1)."""

SHOWS = ["warm:5", "white:5", "warm:4", "blue:5", "warm:2", "white:4", "blue:3", "red:5", "warm:3", "white:2"]


def plan(machine):
    return ("over", [" ".join([own, *SHOWS]) for own in ("white:5", "white:3")])
