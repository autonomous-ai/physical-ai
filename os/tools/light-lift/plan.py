"""What each machine plays: its lamps, each a light and how strong the feelings are."""

LAMPS = [["white:1:small", "white:1:medium"], ["white:2:medium", "white:2:small"]]


def plan(machine):
    return "feelings", LAMPS[machine]
