"""What each machine plays: the light shows, on the build before (0) and on the one with the mend (1)."""

SHOWS = ["light_show_calm", "light_show_music", "light_show"]


def plan(machine):
    return ("shows", ["called " + " ".join(SHOWS), " ".join(reversed(SHOWS))])
