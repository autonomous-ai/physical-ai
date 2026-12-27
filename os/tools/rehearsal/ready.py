import sys, subprocess, json
from pathlib import Path
sys.path.insert(0, "/rehearsal")
import guest

guest.guest_only()
guest.provision()
proof = Path("/var/lib/pai-rehearsal")
if not proof.exists():
    proof.mkdir()
    for item in ("pai-hermes/.hermes/hermes-agent", "pai-hermes/.hermes/memories",
                 "pai-openclaw/node", "pai-openclaw/state", "pai-tasks/.harness/runtime",
                 "pai-tasks/.harness/auth", "pai/skills/handmade", "pai-tasks/.local/share/harness/cli/data",
                 "pai-tasks/.local/share/harness/cli/0.7.80", "pai-tasks/.local/state/harness/runtime",
                 "pai-hermes.old/.hermes/hermes-agent"):
        folder = Path("/var/lib") / item
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "rehearsal-proof").write_text("ours")
    (proof / "memory").write_text("before")
    mute = Path("/var/lib/pai/voice/mute/record.json")
    mute.parent.mkdir(mode=0o700, exist_ok=True)
    mute.write_text(json.dumps(dict(version=1, clock_id=Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
                                    muted=True, through_us=1), separators=(",",":")))
    mute.chmod(0o600)
    # Have the host replace one missing model from the selected manifest, without touching a real lamp.
    Path("/opt/pai/eyes/models/face_detection_yunet_2023mar.onnx").rename(proof / "withheld")
# A running, harmless stand-in for the original motor unit. Its mask must disappear on boot.
Path("/etc/systemd/system/pai-body.service").write_text("[Service]\nExecStart=/bin/sleep infinity\n")
units = Path("/etc/systemd/system")
(units / "lamp-update.service").write_text("[Service]\nExecStart=/bin/sleep infinity\n")
(units / "lamp-update-back.timer").write_text("[Timer]\nUnit=rehearsal-standin.service\nOnActiveSec=1d\n")
mask = Path("/run/systemd/system.control/lamp-update-back.service")
mask.parent.mkdir(exist_ok=True)
mask.symlink_to("/dev/null")
subprocess.run(["systemctl","daemon-reload"],check=True)
subprocess.run(["systemctl","start","pai.target","pai-body.service","lamp-update.service","lamp-update-back.timer"],check=True)
Path("/run/rehearsal-ready").touch()
