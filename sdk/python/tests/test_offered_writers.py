"""Every topic a program is offered has somebody on the robot who says it, so no program waits on a
name without a word. The virtual lamp is not the robot, and the old voice is being deleted: neither
counts. Who says what is read off the code by os/tools/no-orphans/orphans.py."""

import json
import re
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
ORPHANS = ROOT / "os/tools/no-orphans/orphans.py"
NOT_ON_THE_ROBOT = {"pai-sim", "pai-voice"}

BRIDGE_MAKES = {"camera/jpeg", "room/state", "think/slow/events", "voice/heard", "voice/mute", "voice/said"}
# Only a program says these, and the robot reads them.
PROGRAMS_SAY = {"body/mood_command"}
# Said on the robot through a name the reading cannot follow: the file that says each, and what
# stands in it.
BY_HAND = {
    "board/heat": ("os/crates/health/src/serve.rs", "Out::new(BoardHeat::TOPIC"),
    "board/state": ("os/crates/health/src/serve.rs", "Out::new(BoardState::TOPIC"),
    "diagnostics": ("os/crates/ipc/src/well.rs", "publisher_declared(Diagnostic::TOPIC"),
    "hearing/turn": ("os/crates/hear/src/ear.rs", "turn: HearingTurn::TOPIC"),
    "logs": ("os/crates/bus/src/logging.rs", "publisher_declared(Log::TOPIC"),
    "memory/forget_calls": ("os/crates/ipc/src/service_call.rs", "ServiceCall::MEMORY_FORGET"),
    "memory/rules": ("os/crates/memory/src/told.rs", "Rules::TOPIC"),
    "robot/health": ("os/crates/health/src/serve.rs", "Out::new(Health::TOPIC"),
    "robot/online": ("os/crates/health/src/serve.rs", "Out::new(Online::TOPIC"),
}
# Offered, said by nobody on the robot, and in no release: nothing released waits on them.
NEVER_RELEASED_AND_SILENT = {
    "clock/local",  # the skills engine makes it for itself, not on the bus
    "hear2/turn",  # only a hearing part run by hand beside the old voice
}


def offered():
    source = (ROOT / "sdk/bridge/src/offered.rs").read_text()
    names = source[source.index("pub const OFFERED:"):]
    return re.findall(r'^    "([^"]+)",$', names[:names.index("\n];")], re.M)


@pytest.mark.skipif(not ORPHANS.is_file(), reason="needs the robot's code beside the SDK")
@pytest.mark.skipif(sys.version_info < (3, 11), reason="orphans.py reads the manifests with tomllib, new in 3.11")
def test_every_offered_topic_has_a_writer_on_the_robot(tmp_path):
    report = tmp_path / "names.json"
    subprocess.run([sys.executable, str(ORPHANS), "--root", str(ROOT / "os"), "--json", str(report)],
                   check=True, capture_output=True)
    names = json.loads(report.read_text())["names"]

    def said(topic):
        return set(names.get(topic, {}).get("publish", {})) - NOT_ON_THE_ROBOT

    listed = BRIDGE_MAKES | PROGRAMS_SAY | set(BY_HAND) | NEVER_RELEASED_AND_SILENT
    silent = [topic for topic in offered() if not said(topic) and topic not in listed]
    assert not silent, f"offered, and nobody on the robot says it: give each a sentence in GONE: {silent}"
    stale = sorted(topic for topic in listed if topic not in offered() or said(topic))
    assert not stale, f"no longer needs its line here: {stale}"
    for topic, (file, words) in BY_HAND.items():
        assert words in (ROOT / file).read_text(), f"{topic}: {file} no longer says it"
    released = json.loads((ROOT / "sdk/reference/released.json").read_text())["topics"]
    assert not NEVER_RELEASED_AND_SILENT & set(released)
