#!/usr/bin/env python3
"""Case 15 only. Start the real unmodified setup at the handover.

The lamp begins with a saved face. If setup starts at the beginning of
the scene, the returning user has already legitimately completed this
step before the stranger arrives. Launch when the second face sits down
while the identity service can still be holding the first answer.
"""
from pathlib import Path
import os
import sys
import time

root=Path(sys.argv[0]).resolve().parent.parent
end=time.monotonic()+120
while time.monotonic()<end:
    log=root/'eyes.log'
    if log.exists():
        edges=[line.split()[-1] for line in log.read_text().splitlines() if line.startswith('edge ')]
        # Both a reappearance and an overlapping replacement are a
        # second occupied edge. The first arrival is never the trigger.
        if sum(edge!='empty' for edge in edges)>=2:
            binary=(root/'bin/pai-sim').resolve().with_name('pai-setup')
            os.execv(binary,[str(binary),*sys.argv[1:]])
    time.sleep(.025)
sys.exit('no handover')
