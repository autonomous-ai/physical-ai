#!/usr/bin/env python3
"""Is it the model, the size of the face, or how it is cut out? Known looks through the eyes' own detector, crop, mesh and reader (#13006).

The twenty free photos of `turned.json`: ten people look into the camera, ten are busy with a screen, a book or a page. Each is laid into a frame of
1280 by 960, scaled so that the eyes are so many pixels apart in the picture the detector gets (320 across). What a product lamp runs: the mesh alone.

Counted 27 Dec, right of those found, the bound of `gaze.rs` (16 degrees), nothing fitted:
  px  into the camera  elsewhere      px  into the camera  elsewhere
  24       8 of 8        6 of 6       10       9 of 9        7 of 7
  18       9 of 9        6 of 6        8       8 of 8        6 of 6
  14       9 of 9        5 of 5        6       5 of 5        6 of 6
  12       9 of 9        5 of 5      The lamp reads from 12 px on (`npu::MESH_LEAST_EYES_PX`).
Still, sharp photos in good light, and a face the detector lost isn't counted.

  known_looks.py REPLAY MODELS [FOLDER]   REPLAY: `cargo build --release -p pai-eyes --example gaze_replay`. MODELS: its two files. Needs ffmpeg. 30 s
"""
import json
import pathlib
import statistics as st
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parents[1] / "see-count"))
import pictures

if len(sys.argv) < 3:
    sys.exit(__doc__)
T, M = sys.argv[1:3]
H = pathlib.Path(sys.argv[3] if len(sys.argv) > 3 else tempfile.mkdtemp())
(H / "ph").mkdir(parents=True, exist_ok=True)
photos = []
for n, photo in enumerate(json.loads((HERE / "turned.json").read_text())["photos"]):
    named = H / f"{n:02d}-{photo['kind']}.jpg"
    named.write_bytes(pictures.fetched(photo, H / "ph").read_bytes())
    photos.append(named)


def frame(src,out,scale):
    w,h=round(1280*scale),round(960*scale)
    vf=f"scale={w}:{h}:force_original_aspect_ratio=decrease:flags=area,pad=1280:960:(ow-iw)/2:(oh-ih)/2:gray" if scale<=1 else f"scale={w}:{h}:force_original_aspect_ratio=decrease:flags=bicubic,crop='min(iw,1280)':'min(ih,960)',pad=1280:960:(ow-iw)/2:(oh-ih)/2:gray"
    subprocess.run(["ffmpeg","-v","error","-y","-i",str(src),"-vf",vf,"-pix_fmt","yuvj422p","-q:v","3",str(out)],check=True)
def run(name,jobs):
    d=H/name; (d/"frames").mkdir(parents=True,exist_ok=True)
    with ThreadPoolExecutor(6) as p: list(p.map(lambda j: frame(j[1],d/"frames"/f"{j[0]}.jpg",j[2]),jobs))
    # far apart in time: no vote between photos
    (d/"looks.jsonl").write_text("".join(json.dumps({"frame":f"{j[0]}.jpg","at_us":(n+1)*10_000_000,"at_unix_ms":n+1})+"\n" for n,j in enumerate(jobs)))
    subprocess.run([T,"--recording",str(d),"--models",M,"--out",str(d/"out.jsonl"),"--threads","6","--least","1"],check=True)
    return dict(zip([j[0] for j in jobs],map(json.loads,(d/"out.jsonl").read_text().splitlines())))
base=run("base",[(p.stem,p,1.0) for p in photos])
for k,v in base.items(): print(k,"eyes",v["eyes_px"],"angle",v["head_iris_deg"],"yaw/pitch",*( [round(v["features"][x]) for x in("head_yaw","head_pitch")] if v["features"] else []), "box",[round(x) for x in v["face"]] if v["face"] else None)
sizes=[24,18,14,12,10,8,6]
jobs=[(f"{p.stem}@{s}",p,s/base[p.stem]["eyes_px"]) for p in photos if base[p.stem]["eyes_px"] for s in sizes]
got=run("sized",jobs); json.dump(got,open(H/"sized.json","w"))
print("\neyes px | turn: found, at<=16, median | passing: found, >16, median")
for s in sizes:
    r=[]
    for kind in("turn","passing"):
        a=[v["head_iris_deg"] for k,v in got.items() if k.endswith(f"@{s}") and kind in k]
        a=[x for x in a if x is not None]
        r.append((len(a),sum((x<=16)==(kind=="turn") for x in a),round(st.median(a),1) if a else None))
    print(s,*r)
