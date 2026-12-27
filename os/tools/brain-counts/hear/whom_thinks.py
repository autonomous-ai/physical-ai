"""Today's question to the letter ("who was the line said to?"), without thinking and with the thinking on low. run3.py PORT_NONE PORT_LOW [show]
Two ports, as the broker puts the setting in; one call at a time, the two settings in turn on each line.

Bars, written before the first call:
  called, 16 lost + 12 taken: low takes at least 4 of the 16 more than none does, and none of the 12 fewer
  a person called, 30: low takes no more than none does; "it helps here too" only from 3 fewer on
  the lamp's own words, 4: no more than none does
  seconds: at most 0.2 s more in the middle, and nine in ten within 1.0 s, as a person waits for it"""
import sys,io,contextlib,json,time,re,statistics,urllib.request,urllib.error
a=sys.argv[:]; g={}; g2={}; sys.argv=['x','1','show']
with contextlib.redirect_stdout(io.StringIO()):
    exec(open('lost_calls_ask.py').read(),g)
    try: exec(open('lost_calls_ask2.py').read(),g2)
    except SystemExit: pass
Q,Z,told=g['Q'],g['Z'],lambda z: z['head']+(g['NAME'](z['name']) if z['name'] else '')+z['tail']
J=[('called, lost',i,Z[i]) for i in g['CALLED']]+[('called, taken',i,Z[i]) for i in g['kept']()]+[('own words',i,Z[i]) for i in g['OWN']]+[('a person',i,z) for i,z in enumerate(g['NOBODY']+g2['N'])]
OLD=[o['got'] for o in json.load(open('out_0240.json')) if o['group']=='nobody, as today']+[o[2] for o in json.load(open('out2.json')) if o[0]=='a person, new, as today']; assert len(OLD)==30
print(len(J),'lines,',2*len(J)-30,'calls')
if len(a)>3: print(told(J[0][2])[-400:]); sys.exit()
def ask(port,ms,wait,most):
    t=time.time(); r=json.loads(urllib.request.urlopen(urllib.request.Request(f'http://127.0.0.1:{port}/v1/chat/completions',json.dumps(dict(messages=ms,max_tokens=most,temperature=0)).encode(),{'Content-Type':'application/json'}),timeout=wait).read())
    return r['choices'][0]['message'].get('content') or '',time.time()-t,r.get('usage') or {}
W=[dict(role='user',content='What day is it today?'),dict(role='assistant',content="It's Monday, the twenty-eighth of December."),dict(role='user',content='Thanks.')]
P={'none':(a[1],6),'low':(a[2],1500)}; out=[]; use={'none':[0,0],'low':[0,0]}; late=0; stop=False
for n in P: print('warm',n,round(ask(P[n][0],W,60,40 if n=='none' else 1500)[1],2))
for c,(k,i,z) in enumerate(J):
    if k=='a person':  # counted without thinking at 02:40 and 02:48, the same question and setting
        w=OLD[i]; out.append(('none',k,i,w,None))
    for n in (('low',) if k=='a person' else ('none','low') if c%2 else ('low','none')):
        try: t,s,u=ask(P[n][0],[dict(role='system',content=Q),dict(role='user',content=told(z))],20,P[n][1]); late=0
        except urllib.error.HTTPError as e: print('refused',e.code); stop=True; break
        except OSError:
            late+=1; print('out of time',n,k,i)
            if late==2: stop=True; break
            time.sleep(60); continue
        use[n][0]+=u.get('prompt_tokens',0); use[n][1]+=u.get('completion_tokens',0); m=re.match(r'\W*([a-z]+)',t.lower()); w=m.group(1) if m else ''; w='lamp' if w.startswith('lamp') else w; out.append((n,k,i,w,round(s,2)))
    if stop: break
json.dump(out,open('out3.json','w'))
for k in dict.fromkeys(x[0] for x in J):
    r={n:{o[2]:o[3] for o in out if o[0]==n and o[1]==k} for n in P}; print(k,{n:f"{sum(v=='lamp' for v in r[n].values())} of {len(r[n])}" for n in P},'| changed:',[(i,r['none'].get(i),r['low'].get(i)) for i in r['none'] if (r['none'].get(i)=='lamp')!=(r['low'].get(i)=='lamp')])
for n in P:
    T=sorted(o[4] for o in out if o[0]==n and o[4]); print(n,'calls',len(T),'tokens',use[n],'middle',T and statistics.median(T),'nine in ten',T and T[int(.9*len(T))],'longest',T and T[-1],'no word',sum(o[3]=='' for o in out if o[0]==n))
