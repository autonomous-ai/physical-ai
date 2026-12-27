"""Drop only our own fake SSH child, once the guest's switch owns the work."""
from pathlib import Path
import signal
import subprocess
import sys
import time

assert Path("/run/systemd/container").read_text().strip() == "systemd-nspawn"
assert sys.argv[1:3] == ["python3", "-IBc"] and sys.argv[4] == "on"
assert not Path("/run/pai-home-trial").exists()
child = subprocess.Popen(sys.argv[1:])
while child.poll() is None:
    if Path("/run/pai-home-trial").exists():
        child.send_signal(signal.SIGHUP)
        assert child.wait() == -signal.SIGHUP
        print("Trial has started. Simulated SSH child hung up.", flush=True)
        Path("/run/rehearsal-dropped").touch()
        sys.exit(255)
    time.sleep(.02)
sys.exit("Never saw the trial start before SSH ended")
