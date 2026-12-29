"""Who called the lamp by its name, going by the sound: does the name stand in any reading of the line, and was it answered? Counts and clocks, never a word.

    by_name.py BUS.jsonl[.gz] YYYY-MM-DD HH:MM HH:MM      topics: hearing/line, call/verdict, voice/line; some ten seconds

A sound of 0.9 and more calls by itself, unless other words of the line stand before it: then the call is taken back. Whether the words fit is asked of nobody.
`never written` isn't yet wrong: somebody may have called, and their name was written as another word. `written` goes by spellings seen on the lamp.
"""
import json,subprocess,sys,time,re,datetime,collections
f,day,a,b=sys.argv[1:5]
ms=lambda c:datetime.datetime.fromisoformat(f'{day}T{c}:00+07:00').timestamp()*1000
A,B=ms(a),ms(b)
p=subprocess.Popen(['/bin/sh','-c','case "$0" in *.gz) gzip -dc "$0" 2>/dev/null;; *) cat "$0";; esac | LC_ALL=C grep -E \'"(call/verdict|hearing/line|voice/line)"\'',f],stdout=subprocess.PIPE,text=True,errors='replace')
L={};V={};S={}
for l in p.stdout:
    try:r=json.loads(l)
    except ValueError: continue
    t=r.get('t');b_=r.get('b') or {}
    if t=='voice/line' and b_.get('answers'): S.setdefault(b_['answers'],[]).append(b_)
    if not b_.get('line'): continue
    if t=='hearing/line':
        x=L.setdefault(b_['line'],{'at':r['at'],'ws':[]})
        if b_.get('words'): x['ws'].append(b_['words'])
    elif t=='call/verdict': V.setdefault(b_['line'],[]).append(b_)
N=re.compile(r'\b(lamp\w*|lam|lynn|linn|land|lamb|lan)\b',re.I)
T=collections.Counter(); prov=0
for k,x in sorted(L.items(),key=lambda z:z[1]['at']):
    if not A<=x['at']<=B: continue
    vs=V.get(k,[]); name=[v for v in vs if (v.get('called')or{}).get('why')=='name' and v['called'].get('open')]
    if not name: continue
    prov+=1; last=[v for v in vs if v.get('settled',True)]
    end=last[-1] if last else vs[-1]; opened=(end.get('called')or{}).get('open') and end['called'].get('why')=='name'
    w=x['ws'][-1] if x['ws'] else ''; ever=any(N.search(q) for q in x['ws'])
    key=('call' if opened else 'taken back'),('name written' if N.search(w) else 'written once' if ever else 'never written' if x['ws'] else 'no words'),('answered' if S.get(k) else 'silent'); T[key]+=1
    if opened: print(time.strftime('%H:%M:%S',time.localtime(x['at']/1000)),*key[1:],round(max(v.get('score') or 0 for v in name),3),sep=' · ')
h=(B-A)/3.6e6; print(f'{day} {a}-{b} {h:.2f} h, opened by the name {prov}'); [print('  ',n,*k) for k,n in sorted(T.items())]
