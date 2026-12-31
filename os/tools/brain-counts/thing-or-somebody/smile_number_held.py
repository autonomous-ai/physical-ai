"""The smile number on pictures its line wasn't looked for on: IS1004d's two close cameras.

    smile_number_held.py FOLDER face_landmarker.task

FOLDER holds IS1004d.Closeup1 and IS1004d.Closeup3, a picture every ten seconds (0001.jpg on).
The marks are smile_further_back.json's, by one reader. Needs mediapipe, opencv and numpy.
"""
import json
import os
import sys

import cv2
import mediapipe as mp
from mediapipe.tasks.python import vision,BaseOptions
S, MODEL = sys.argv[1:3]
J = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "smile_further_back.json")))["IS1004d"]
d=vision.FaceLandmarker.create_from_options(vision.FaceLandmarkerOptions(base_options=BaseOptions(model_asset_path=MODEL),output_face_blendshapes=True,num_faces=1))
def num(cam,i,w=320):
    im=cv2.imread(f"{S}/IS1004d.{cam}/{i+1:04d}.jpg"); h,W=im.shape[:2]; im=cv2.cvtColor(cv2.resize(im,(w,h*w//W),interpolation=cv2.INTER_AREA),cv2.COLOR_BGR2RGB)
    r=d.detect(mp.Image(image_format=mp.ImageFormat.SRGB,data=im.copy()))
    if not r.face_landmarks: return None
    b={x.category_name:x.score for x in r.face_blendshapes[0]}; return (b["mouthSmileLeft"]+b["mouthSmileRight"])/2

for cam, side in (("Closeup1", "left"), ("Closeup3", "right")):
    v = {i: num(cam, i) for i in range(196)}
    for name, its in (("smiles", J["smile"][side]), ("none", J["none"])):
        print(cam, name, len(its), "no face", sum(v[i] is None for i in its), {line: sum((v[i] or 0) >= line for i in its) for line in (0.1, 0.2, 0.3, 0.5)})
