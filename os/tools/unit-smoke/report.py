"""A smoke that started no unit fails the job. One that ran is enforced only after a verified train and a seven-day trial."""
from datetime import datetime, timedelta, timezone
import os
from pathlib import Path


def counted(path):
    """(started, in the build), as smoke.py left it; None when the guest never came to start a unit."""
    try:
        started, built = map(int, Path(path).read_text().split())
    except (OSError, ValueError):
        return None
    return started, built


def report(outcome, first_green, now, summary, count):
    if not count or not count[0]:
        of = f" of {count[1]}" if count else ""
        message = (f"ARM64 product unit smoke did not run: 0{of} units started. "
                   "See its own tests and the guest setup in the smoke step.")
        print(f"## Product unit startup — did not run\n**{message}**", file=summary)
        print("::error::" + message)
        return 1
    total = f"{count[0]} of the build's {count[1]} service and socket units started"
    required = bool(first_green) and now >= (
        datetime.fromisoformat(first_green.replace("Z", "+00:00")) + timedelta(days=7)
    )
    mode = "required" if required else "report only"
    print(f"## Product unit startup — {outcome} ({mode}): {total}", file=summary)
    if outcome == "success":
        print(total)
        return 0
    message = (f"ARM64 product unit smoke {outcome} ({mode}): {total}. See the "
               "FAIL lines and unit journals in the smoke step.")
    print(f"**{message}**", file=summary)
    print(("::error::" if required else "::warning::") + message)
    return int(required)


if __name__ == "__main__":
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a") as stream:
        raise SystemExit(report(os.environ["SMOKE_OUTCOME"], os.environ["FIRST_GREEN_TRAIN_UTC"],
                                datetime.now(timezone.utc), stream,
                                counted(os.environ["SMOKE_COUNT"])))
