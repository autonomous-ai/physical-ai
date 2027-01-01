#!/usr/bin/env python3
"""Could a small finder of things on the lamp itself be the reason for a look? What it calls ("new", "gone", by kind and place, once it has stood for some seconds) against the sheets of the films, and how often it calls at a quiet desk.

    python3 -B finder_of_things.py MODEL.onnx FILMS SHEETS [WIDTH] > seen.json      FILMS: *.mp4, SHEETS: films/moves/*.csv; WIDTH: the picture's, 320 as the thinking has it

MODEL: YOLOX-tiny, Apache 2.0, from the release 0.1.1rc0 of Megvii-BaseDetection/YOLOX (yolox_tiny.onnx, 20,219,662 bytes): 80 kinds of things, among them cup, bottle, bowl, glass, cell phone, laptop, book, remote, scissors, fork, spoon.
No card, paper, pen, door or box is among them. Two pictures a second here; nothing of it has run on a lamp.
Chosen on the 32 films with odd places in the list, judged on the 31 others (print with this file): `new` .45, `keep` .15, `hold` 2.5 s, `gone` 3 s."""
import csv,json,pathlib,sys
import cv2,numpy as np
K="person bicycle car motorcycle airplane bus train truck boat traffic_light fire_hydrant stop_sign parking_meter bench bird cat dog horse sheep cow elephant bear zebra giraffe backpack umbrella handbag tie suitcase frisbee skis snowboard sports_ball kite baseball_bat baseball_glove skateboard surfboard tennis_racket bottle wine_glass cup fork knife spoon bowl banana apple sandwich orange broccoli carrot hot_dog pizza donut cake chair couch potted_plant bed dining_table toilet tv laptop mouse remote keyboard cell_phone microwave oven toaster sink refrigerator book clock vase scissors teddy_bear hair_drier toothbrush".split()
STANDS={'chair','couch','bed','dining_table','toilet','tv','refrigerator','sink','oven','bench','person','potted_plant'}  # furniture is no news at a desk
ALIKE={'wine_glass':'cup','bowl':'cup','vase':'cup','bottle':'cup','remote':'cell_phone','tie':None,'handbag':'bag','backpack':'bag','suitcase':'bag'}
g=[np.stack(np.meshgrid(range(416//k),range(416//k)),-1).reshape(-1,2) for k in(8,16,32)]; G=np.concatenate(g); T=np.concatenate([np.full((len(a),1),k) for a,k in zip(g,(8,16,32))])
def see(net,img,least=.12):
    """[[kind, how sure, x, y, w, h]] in shares of the picture"""
    h,w=img.shape[:2]; r=min(416/h,416/w); p=np.full((416,416,3),114,np.uint8); q=cv2.resize(img,(int(w*r),int(h*r))); p[:q.shape[0],:q.shape[1]]=q
    net.setInput(p.astype(np.float32).transpose(2,0,1)[None]); o=net.forward()[0]; sc=o[:,4:5]*o[:,5:]; c=sc.argmax(1); v=sc.max(1); k=v>least
    if not k.any(): return []
    xy=(o[k,:2]+G[k])*T[k]; wh=np.exp(o[k,2:4])*T[k]; B=np.concatenate([xy-wh/2,wh],1)/r; C=c[k]; V=v[k]
    return [[int(C[j]),round(float(V[j]),2)]+[round(float(z),3) for z in (B[j][0]/w,B[j][1]/h,B[j][2]/w,B[j][3]/h)] for j in np.array(cv2.dnn.NMSBoxesBatched(B.tolist(),V.tolist(),C.tolist(),least,.5)).reshape(-1)]
def near(a,b):
    (ax,ay,aw,ah),(bx,by,bw,bh)=a,b; return abs(ax+aw/2-bx-bw/2)<.6*max(aw,bw) and abs(ay+ah/2-by-bh/2)<.6*max(ah,bh)
def calls(seen,fps,new=.45,keep=.15,hold=2.5,gone=3.0,warm=0):
    """[(second, "new" or "gone", kind)] of [(second, boxes)]. A thing is there once it was in most pictures of `hold` seconds and once surely; gone once in none for `gone` seconds, four times as long with somebody in front of it."""
    had,out=[],[]
    for t,boxes in seen:
        people=[b[2:] for b in boxes if K[b[0]]=='person' and b[1]>.35]; used=set()
        for c,v,*b in sorted(boxes,key=lambda q:-q[1]):
            k=ALIKE.get(K[c],K[c])
            if k is None or K[c] in STANDS or v<keep: continue
            m=next((n for n,x in enumerate(had) if n not in used and x['k']==k and near(x['b'],b)),None)
            if m is None: had.append({'k':k,'b':b,'at':[t],'top':v,'in':False,'last':t}); used.add(len(had)-1)
            else: x=had[m]; used.add(m); x['b']=[.7*p+.3*q for p,q in zip(x['b'],b)]; x['at']=[z for z in x['at'] if z>t-hold]+[t]; x['top']=max(x['top'],v); x['last']=t
        for x in had:
            if not x['in'] and x['top']>=new and len(x['at'])>=.6*hold*fps+.5 and t-x['at'][0]>=hold*.7:
                x['in']=True
                if t-seen[0][0]>warm: out.append((t,'new',x['k']))
            bx,by,bw,bh=x['b']; hidden=any(px<bx+bw/2<px+pw and py<by+bh/2<py+ph for px,py,pw,ph in people)
            if x['in'] and not x.get('out') and t-x['last']>=(4*gone if hidden else gone): x['out']=True; out.append((t,'gone',x['k']))
        had=[x for x in had if not x.get('out') and (x['in'] or t-x['last']<hold)]
    return out
if __name__=='__main__':
    net=cv2.dnn.readNetFromONNX(sys.argv[1]); films,sheets=map(pathlib.Path,sys.argv[2:4]); wide=int(sys.argv[4]) if len(sys.argv)>4 else 320; all_={}
    for p in sorted(films.glob('*.mp4'))[1::2]:
        f,t,o=cv2.VideoCapture(str(p)),0.,[]
        while True:
            now=f.get(cv2.CAP_PROP_POS_MSEC)/1000
            if not f.grab(): break
            if now>=t-.02: _,im=f.retrieve(); o.append([t,see(net,cv2.resize(im,(wide,round(wide*im.shape[0]/im.shape[1])),interpolation=cv2.INTER_AREA))]); t+=.5
        all_[p.stem]=o
    print(json.dumps(all_)); names=sorted(all_); had=tot=luck=n=0
    of={f:[(float(r['from']),float(r['until'] or r['from'])) for r in csv.DictReader(open(sheets/f'{f}.csv')) if r['kind'] in ('new','gone','moved','changed')] for f in names}
    for j,f in enumerate(names):
        e=[t for t,*_ in calls(all_[f],2,warm=2.2)]; hit=lambda ms:sum(any(a-.5<=t<=b+5 for t in e) for a,b in ms); other=of[names[(j+7)%len(names)]]; n+=len(e); tot+=len(of[f]); had+=hit(of[f]); luck+=hit(other)*len(of[f])/max(1,len(other))
    print(f'{had} of {tot} things that came, went or moved had a call within 5 s, by luck {luck:.0f}; {n} calls',file=sys.stderr)
