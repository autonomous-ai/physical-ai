# The lamp gets up by itself, 26 Dec 2026 (#12964)

`gets-up.mp4`: the way up from where lamp-dbda's arm fell (elbow 3,758), drawn with the lamp's CAD in MuJoCo at twice its
speed, without sound. It is a drawing of the goals, not physics and not the lamp. The lamp's own zeros aren't known here
to better than some 5 degrees, so the table is drawn where the fallen head touches it.

`physics.py` (with `shape.py`): the same way in MuJoCo with the lamp standing free on a table, so that it can tip: the
body study's masses (`lean-cad.json`), the head's real shape resting on the table at the start, each motor held to
1.16 Nm. Set the paths (`PATH_TO`, `REPO`) and build the lamp first (`os/tools/mujoco/lamp`).
