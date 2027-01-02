# Tea timer: the light says at once that your tea is ready, and the lamp says it once nobody has talked for 3 seconds.
# Talk that goes on lets no tea go cold: after two minutes it says it all the same.
# Uses pai.world, pai.light and pai.say.
# Run: python tea_timer.py --minutes 4; or set ROBOT.
import argparse
import time

import pai

QUIET_S = 3  # between two sentences someone_talking is False too, for a moment


def quiet(now):
    """Whether nobody talks. "unknown" isn't quiet: the robot can't tell, so it keeps still."""
    return now["someone_talking"] is False


def main(minutes=4.0, patience=120.0):
    with pai.connect():
        print(f"Tea in {minutes:g} min (Ctrl-C ends)", flush=True)
        pai.sleep(minutes * 60)
        with pai.light("orange", 3):  # shown at once: it interrupts nobody
            words = "Excuse me, your tea is ready."
            since = None  # since when it has been quiet
            for now in pai.world.listen(seconds=patience):
                if not quiet(now):
                    since = None
                elif since is None:
                    since = time.monotonic()
                elif time.monotonic() - since >= QUIET_S:
                    words = "Your tea is ready."
                    break
            print(pai.say(words), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Say when the tea is ready, once nobody talks.")
    parser.add_argument("--minutes", type=float, default=4)
    parser.add_argument("--patience", type=float, default=120, help="seconds to wait for a quiet moment at most")
    args = parser.parse_args()
    try:
        main(args.minutes, args.patience)
    except KeyboardInterrupt:
        pass
