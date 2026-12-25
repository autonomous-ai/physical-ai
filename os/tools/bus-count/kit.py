#!/usr/bin/env python3
"""A person's program on the developer kit that reads the picture and the first microphone's sound: kit.py PORT

`camera/jpeg` is the picture itself, and what makes the camera open for the kit; `camera/image` says that there is a new one.

pai-bridge reads a topic on the bus only while a program asks it to. This one lets go and asks again every 20 seconds, so that its reading
also begins anew."""

import os
import sys
import threading
import time

SDK = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))), "sdk", "python")
sys.path[:0] = [os.path.join(SDK, "src"), os.path.join(SDK, "vendor")]
import pai  # noqa: E402  (found through the path above)


def read(topic, begins):
    time.sleep(begins)
    while True:
        try:
            with pai.connect("127.0.0.1", int(sys.argv[1])) as robot:
                heard = sum(1 for _ in robot.listen(topic, seconds=20))
            print(f"kit: {topic}: {heard} in 20 s", flush=True)
        except Exception as error:  # the bridge may be away for a moment: said, and asked again
            print(f"kit: {topic}: {type(error).__name__}: {error}", flush=True)
            time.sleep(1)


for number, name in enumerate(("camera/jpeg", "camera/image", "mic1/audio")):
    threading.Thread(target=read, args=(name, number * 7), daemon=True).start()
while True:
    time.sleep(60)
