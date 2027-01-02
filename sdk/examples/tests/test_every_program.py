"""Check the examples index, the six program cards, how the examples ask pai.world, and clean shutdown on Ctrl-C."""

import ast
import json
from pathlib import Path
import re
import time

import pai
import pytest

from program_lamp import EXAMPLES

PROGRAMS = ("hello-nod", "clap-light", "little-dance", "see-you", "plan-evening", "focus-buddy")


def test_index_lists_each_python_example_once_in_level_order():
    index = (EXAMPLES / "README.md").read_text()
    rows = re.findall(r"^\| (\d+) \| \[.+?\]\(([^)]+)\) \| `python ([^ `]+)", index, re.M)
    levels = [int(level) for level, _, _ in rows]
    assert levels == sorted(levels)
    expected = [path.name for path in EXAMPLES.glob("*.py")] + [f"{name}/main.py" for name in PROGRAMS]
    assert sorted(command for _, _, command in rows) == sorted(expected)
    for level, link, command in rows:
        target = EXAMPLES / command
        assert target.is_file()
        if target.name == "main.py":
            assert EXAMPLES / link == target.with_name("README.md")
            assert f"**Level {level} ·" in (EXAMPLES / link).read_text()
        else:
            assert link == command


@pytest.mark.parametrize("name", PROGRAMS)
def test_its_card_shows_its_code_as_it_is(name):
    card, code = (EXAMPLES / name / "README.md").read_text(), (EXAMPLES / name / "main.py").read_text()
    shown = re.search(r"^## The code\n\n```python\n(.*?)^```$", card, re.S | re.M)
    assert shown, f"{name}'s card has no code"
    assert shown.group(1) == code, f"{name}'s card shows other code than its main.py"
    lines = re.search(rf"`{name}/main\.py`, (\d+) lines", card)
    assert lines and int(lines.group(1)) == len(code.splitlines()), f"{name}'s card says another length"


def taken_for_yes_or_no(code):
    """The lines that ask a field of world/state as if it were only yes or no: "unknown" is true to Python."""
    catalog = json.loads(Path(pai.__file__).with_name("catalog.json").read_text())
    fields = {field["name"] for field in catalog["topics"]["world/state"]["fields"]}
    asked = []
    for node in ast.walk(ast.parse(code)):
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
            asked.append(node.operand)
        elif isinstance(node, (ast.If, ast.While, ast.IfExp, ast.Assert)):
            asked.append(node.test)
        elif isinstance(node, ast.BoolOp):
            asked += node.values
        elif isinstance(node, ast.comprehension):
            asked += node.ifs
    return sorted({
        each.lineno for each in asked
        if isinstance(each, ast.Subscript) and isinstance(each.slice, ast.Constant) and each.slice.value in fields
    })


def test_no_example_takes_unknown_for_yes_or_no():
    assert taken_for_yes_or_no('if not now["someone_talking"]:\n    pass\nwhile now["quiet_hours"] or x:\n    pass') == [1, 3]
    assert taken_for_yes_or_no('if now["someone_talking"] is False:\n    pass') == []
    for path in EXAMPLES.rglob("*.py"):
        assert not taken_for_yes_or_no(path.read_text()), f'{path}: ask "is True" or "is False", "unknown" is neither'


@pytest.mark.parametrize("name", ("hello-nod", "clap-light", "little-dance", "see-you"))
def test_ctrl_c_ends_it_quietly(fake, run, name):
    program = run(name)
    time.sleep(2.5)  # connected, and listening
    assert program.alive(), program.lines
    assert program.interrupt() == 0
    assert not program.said("Traceback") and not program.said("KeyboardInterrupt"), program.lines
