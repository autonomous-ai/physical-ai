"""Makes fit.py's sets from photos: each cut as the eyes cut it (read.py), its embedding made of length one.

    sets.py NAME < LIST      (LIST: a JSON list of {"path", "truth", "box": null or [x, y, w, h] of the person})

A photo in which YuNet finds no face is left out: the lamp reads none either. Writes NAME.npy and NAME.json."""
import json, sys
from collections import Counter
import cv2, numpy as np
from read import Encoder, camera, faces, model_input, small

rows, cuts = [], []
for item in json.load(sys.stdin):
    photo = cv2.imread(item["path"])
    if photo is None:
        continue
    look = small(camera(photo[:, :, ::-1], item.get("box"))[0])
    found = faces(look, 0.6)
    if found:
        face = max(found, key=lambda one: one[3])
        cuts.append(model_input(look, face))
        rows.append({"truth": item["truth"], "face_px": round(face[3], 1)})
np.save(sys.argv[1] + ".npy", Encoder()(cuts))
json.dump(rows, open(sys.argv[1] + ".json", "w"))
print(sys.argv[1], Counter(row["truth"] for row in rows))
