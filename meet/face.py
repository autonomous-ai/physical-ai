"""One face to the right of the middle, ten times a second, as the eyes would say it (the virtual lamp lets a program play them)."""
import time, pai
with pai.connect():
    for _ in range(150):
        pai.publish("humans/faces/tracked", {"faces": [{"id": "t1", "xmin": 0.7, "ymin": 0.3, "xmax": 0.95, "ymax": 0.65, "confidence": 0.95, "yaw": 0.0, "facing": True}]}); time.sleep(0.1)
