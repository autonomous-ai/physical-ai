import json
import re
from pathlib import Path

import pai
import pai.api

SDK = Path(__file__).resolve().parents[2]
RELEASED = json.loads((SDK / "reference/released.json").read_text())


def attribute(name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")


def test_every_released_name_is_in_the_libraries():
    js = (SDK / "js/src/api.js").read_text()
    for kind, group in (("topics", pai.api.topics), ("services", pai.api.services)):
        assert RELEASED[kind]
        assert [n for n in RELEASED[kind] if not hasattr(group, attribute(n))] == []
        assert [n for n in RELEASED[kind] if not re.search(r"\b%s\b" % attribute(n), js)] == []


def test_every_released_name_of_pai_is_still_there():
    assert RELEASED["pai"]
    assert [n for n in RELEASED["pai"] if not hasattr(pai, n)] == []
