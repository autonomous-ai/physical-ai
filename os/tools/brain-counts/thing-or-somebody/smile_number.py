"""How far a film's largest face smiles, four looks a second, by Google's own reader.

    smile_number.py FILM face_landmarker.task OUT

Needs mediapipe, numpy, ffmpeg. The model is Google's face_landmarker, float16, version 1
(sha256 64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff). A line a look: the
second, the nose's place between the eyes, the face's height, the mouth's width over the eyes'
distance, that distance in points, the smile from 0 to 1, the open jaw; "-" where it has no face.
It finds the face with its own finder, not the lamp's. No picture is kept.
"""
import sys,subprocess,numpy as np,mediapipe as mp
from mediapipe.tasks.python import vision,BaseOptions
film,model,out=sys.argv[1:4]; W=320
info=subprocess.run(["ffprobe","-v","error","-select_streams","v:0","-show_entries","stream=width,height","-of","csv=p=0",film],capture_output=True,text=True).stdout.strip().split(",")
H=round(W*int(info[1])/int(info[0])/2)*2
d=vision.FaceLandmarker.create_from_options(vision.FaceLandmarkerOptions(base_options=BaseOptions(model_asset_path=model),output_face_blendshapes=True,num_faces=1,running_mode=vision.RunningMode.IMAGE))
p=subprocess.Popen(["ffmpeg","-nostdin","-v","error","-i",film,"-vf",f"fps=4,scale={W}:{H}","-f","rawvideo","-pix_fmt","rgb24","-"],stdout=subprocess.PIPE)
n=0
with open(out,"w") as f:
    while True:
        b=p.stdout.read(W*H*3)
        if len(b)<W*H*3: break
        r=d.detect(mp.Image(image_format=mp.ImageFormat.SRGB,data=np.frombuffer(b,np.uint8).reshape(H,W,3).copy())); t=n/4; n+=1
        if not r.face_landmarks: f.write(f"{t} -\n"); continue
        L=np.array([[q.x*W,q.y*H] for q in r.face_landmarks[0]]); a=(L[33]+L[133])/2; c=(L[362]+L[263])/2; e=np.hypot(*(c-a)); w=np.hypot(*(L[291]-L[61]))/e
        B={x.category_name:x.score for x in r.face_blendshapes[0]}
        f.write(f"{t} {(L[1][0]-(a[0]+c[0])/2)/e:.3f} {np.ptp(L[:,1])/H:.3f} {w:.3f} {e:.1f} {(B['mouthSmileLeft']+B['mouthSmileRight'])/2:.3f} {B['jawOpen']:.3f}\n")
