"""Count judgments sent in the heard entry itself. Distinct line IDs stay in memory."""

import json
import sys
import time
from pathlib import Path

root = Path(sys.argv[1])
inline = {}
separate = set()
changes = set()
errors = 0
while True:
    try:
        latest = (root / "bus/world/state/latest").read_bytes().split(b"\n", 1)[1]
        for e in json.loads(latest)["happened"]["entries"]:
            if e.get("kind") == "judged":
                separate.add(e["ref"])
            if e.get("kind") != "heard":
                continue
            tag = e.get("ref")
            if not tag:
                continue
            value = (e.get("heard", {}).get("called") or {}).get("open")
            if value is None:
                continue
            if tag in inline and inline[tag] != value:
                changes.add(tag)
            inline[tag] = value
        temp = root / "inline.tmp"
        temp.write_text(
            json.dumps(
                dict(
                    inline=len(inline),
                    positive=sum(inline.values()),
                    separate=len(separate),
                    both=len(inline.keys() & separate),
                    changed=len(changes),
                    errors=errors,
                )
            )
        )
        temp.replace(root / "inline.json")
    except (KeyError, IndexError, ValueError, OSError):
        errors += 1
    if (root / "final.json").exists():
        break
    time.sleep(5)
