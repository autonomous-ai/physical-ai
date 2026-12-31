# Tea timer: says when your tea is ready, and never talks over anybody. The light waits with you.
# Uses pai.world, pai.light and pai.say.
# Run: python tea_timer.py --minutes 4; or set ROBOT.
import argparse

import pai


def quiet(now):
    """Whether nobody talks. "unknown" isn't quiet: the robot can't tell, so it keeps still."""
    return now["someone_talking"] is False


def main(minutes=4.0, patience=120.0):
    with pai.connect():
        print(f"Tea in {minutes:g} min (Ctrl-C ends)", flush=True)
        pai.sleep(minutes * 60)
        with pai.light("orange", 3):  # shown at once: it interrupts nobody
            for now in pai.world.listen(seconds=patience):
                if quiet(now):
                    print(pai.say("Your tea is ready."), flush=True)
                    return True
        print("Tea is ready. Not said aloud: somebody talked all the time, or the robot couldn't tell.", flush=True)
        return False


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Say when the tea is ready, once nobody talks.")
    parser.add_argument("--minutes", type=float, default=4)
    parser.add_argument("--patience", type=float, default=120, help="seconds to wait for a quiet moment")
    args = parser.parse_args()
    try:
        main(args.minutes, args.patience)
    except KeyboardInterrupt:
        pass
