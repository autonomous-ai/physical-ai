"""own_stop.py FOLDER... : every settled or first verdict "stop"/"pause" of a line that a person (not a hand) opened: was a test voice playing near its words? If not, it may be the lamp's own voice (in a list with nobody in the room). Lists with cases only. Shows no words."""
import gzip,json,os,sys,time
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from record import op, rd, rows
T=[0,0,0];bad=[];ans=0;loud=0
for d in sys.argv[1:]:
    C=list(rows(d,'cases'))
    said=[(s['from'],s['to']) for c in C for s in c.get('said',[]) if s.get('from') and s.get('to')]
    if not said: continue
    start={};own=[];first={};begun=set()
    for x in rows(d,'bus'):
        b=x.get('b') or {}
        if x['t']=='hearing/line' and b.get('line') not in start and b.get('start_us'):
            start[b['line']]=x['at']
        if x['t']=='call/verdict' and b.get('kind') in('stop','pause'): first.setdefault(b.get('line') or 'word@%d'%(x['at']//3000),(x['at'],b['kind']))
        if x['t']=='speaker/played' and b.get('level',0)>.02: own.append(x['at']);loud+=1
        if x['t']=='act/progress' and x.get('by')=='speak' and b.get('status')=='started' and b.get('kind')=='speech': begun.add(b['id'])
    n=0;ans+=len(begun)
    for l,(at,k) in first.items():
        a=start.get(l,at)
        near=any(f-500<=at and t+4000>=a for f,t in said)
        T[0]+=1;n+=1
        if near: T[1]+=1
        else:
            spoke=any(a-1500<=o<=at for o in own);T[2]+=1
            bad.append((os.path.basename(d.rstrip('/')),'by its sound alone' if l.startswith('word@') else 'line '+l[-4:],time.strftime('%H:%M:%S',time.localtime(at/1000)),k,'lamp spoke' if spoke else 'lamp silent'))
    if n: print(os.path.basename(d.rstrip('/')),'stops or waits',n)
print('answers',ans,'| minutes of its voice',round(loud*.02/60,1));print('ALL',T[0],'with a test voice',T[1],'with none',T[2])
for b in bad: print('  NONE PLAYED',*b)
