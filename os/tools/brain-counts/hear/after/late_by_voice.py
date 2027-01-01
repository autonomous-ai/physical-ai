#!/usr/bin/env python3
"""late_by_voice.py: Pipeline's table of 21:23 (#13392, 8283095509: ms the first sound handed on came after the sentence's `from`, without "back" and with it), less the time each voice needs from its file's start to the microphone (when_it_sounds.py, the quiet sentences of the same two plays)."""
import json,gzip,os,statistics as st
AT=dict(Samantha=1030,Moira=862,Daniel=735,Rishi=837,Karen=850)
T={'t0101i-second':{'lamp-02':(1918,638),'lamp-04':(1090,330),'lamp-06':(851,301),'lamp-08':(693,403),'lamp-10':(651,421),'lamp-12':(531,531),'lamp-14':(744,724),'lamp-16':(1801,561),'lamp-20':(1255,355),'person-05':(596,516),'person-07':(681,601),'person-09':(1288,458),'person-13':(622,482),'person-17':(522,522)},
't0101i-second-b':{'lamp-04':(871,301),'lamp-06':(-208,-238),'lamp-08':(573,543),'lamp-10':(465,-125),'lamp-12':(596,596),'lamp-14':(795,475),'lamp-16':(663,43),'lamp-20':(426,-154),'person-07':(825,665),'person-09':(1861,661),'person-12-call':(1646,1646),'person-13':(888,258),'person-17':(511,471)}}
A=[];B=[]
for r,t in T.items():
    C={c['id']:c for c in map(json.loads,gzip.open(os.path.expanduser(f'~/lamp-camera/{r}/cases.jsonl.gz'),'rt'))}
    for k,(a,b) in t.items():
        v=[x for x in C['second-'+k]['said'] if x.get('to')][-1]['voice']; a-=AT[v];b-=AT[v]; A.append(a);B.append(b); print(r[-8:],k,v,a,b,'<-- late' if b>0 else '')
for n,x in(('without',A),('with',B)): print(n,len(x),'middle',st.median(x),'| at least 0.1 s before the voice',sum(y<=-100 for y in x),'| before it at all',sum(y<=0 for y in x),'| more than 0.3 s late',sum(y>300 for y in x),'| over 1 s',sum(y>1000 for y in x))
