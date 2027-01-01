"""The kit's own body/gaze, twice a second for 8 s to one side and 8 s to the other; where the head's turn stood each second."""
import time, pai
with pai.connect():
    def yaw():
        j = pai.latest("body/joint_states", timeout=8)
        return None if j is None else round(dict(zip(j["name"], j["position"]))["base_yaw"], 2)
    print("start", yaw())
    for x in (0.6, -0.6):
        seen = []
        for k in range(16):
            r = pai.call("body/gaze", {"face": {"x": x, "y": 0, "size": 0.4, "turned": 0}}); time.sleep(0.5)
            if k % 2: seen.append(yaw())
        print("x", x, r, "yaw", seen)
    print(pai.call("body/gaze", {"face": None}))
