import sys, subprocess
from pathlib import Path
sys.path.insert(0, "/rehearsal")
import guest

guest.guest_only()
guest.provision()
proof = Path("/var/lib/pai-rehearsal")
if not proof.exists():
    proof.mkdir()
    (proof / "memory").write_text("before")
    mute = Path("/var/lib/pai-gate/mute.json")
    mute.parent.mkdir(exist_ok=True)
    mute.write_text('{"version":1,"muted":true,"muted_by":"button","by":"button","at_ms":1}\n')
# A running, harmless stand-in for the original motor unit. Its mask must disappear on boot.
Path("/etc/systemd/system/pai-body.service").write_text("[Service]\nExecStart=/bin/sleep infinity\n")
subprocess.run(["systemctl","daemon-reload"],check=True)
subprocess.run(["systemctl","start","pai.target","pai-body.service"],check=True)
Path("/run/rehearsal-ready").touch()
