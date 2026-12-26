"""Fresh user line after a late reply. Print model inputs only. Execute no calls."""

import json
from pathlib import Path

from late import TASKS

old = "wait for the cedar download and save its size"
body = json.loads(Path(__file__).with_name("under-way.json").read_text())
system = body["messages"][0]["content"]
assert system.count(old) == 3
assert any(old in line and "number 1" in line and "under way" in line for line in system.splitlines())
for job in TASKS[:10]:
    body["messages"][0]["content"] = system.replace(old, job)
    print(json.dumps(body, ensure_ascii=False))
