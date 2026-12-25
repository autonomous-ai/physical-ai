"""Read the virtual ring as a viewer would, beside a made-light scene. No bus writes."""
import json
from pathlib import Path
import sys
import time

folder = Path(sys.argv[1])
view = folder / "ring.json"
with (folder / "ring-view.jsonl").open("w", buffering=1) as out:
    while True:
        try:
            pixels = json.loads(view.read_text())
        except FileNotFoundError:
            pass
        else:
            print(json.dumps(dict(pixels, us=time.monotonic_ns() // 1000), separators=(",", ":")), file=out)
        time.sleep(0.05)
