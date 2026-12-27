#!/usr/bin/env python3
"""The same ten deeds, streamed as the lamp asks them, with and without one ordinary exchange in front. Texts A and B of words_beside.py
(mirror/count-heard-already, 920f7e3758: run it beside that file). One call at a time, 40 calls, at most 200 tokens an answer.
LOOK_READ_URL and LOOK_READ_KEY from the environment. 27 Dec, 13:14, our Qwen: thoughts in the words 9 of 20 alone, 0 of 20 after an exchange."""
import json, os, re, urllib.request
import words_beside as W

U, K = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
think = re.compile(r"\b(the user|user wants|I should|I need to|I have to|they want)\b", re.I)
use = [0, 0, 0]
BEFORE=[{'role':'user','content':"What day is it today?"},{'role':'assistant','content':"It's Sunday, the twenty-seventh of December."}]
def ask(way,line,before):
    s,t=W.TEXTS[way]
    body={**W.READ['request'],'tools':t,'max_tokens':200,'messages':[{'role':'system','content':s}]+before+[{'role':'user','content':line+'\n/no_think'}],'stream':True,'stream_options':{'include_usage':True}}
    rq=urllib.request.Request(U,json.dumps(body).encode(),{'Content-Type':'application/json','User-Agent':'brain-counts/1.0','Authorization':'Bearer '+K})
    use[0]+=1; say='';calls=[]
    with urllib.request.urlopen(rq,timeout=60 if use[0]==1 else 20) as r:
        for l in r:
            if not l.startswith(b'data:') or l[5:].strip()==b'[DONE]': continue
            d=json.loads(l[5:]); u=d.get('usage')
            if u: use[1]+=u.get('prompt_tokens',0); use[2]+=u.get('completion_tokens',0)
            for c in d.get('choices',[]):
                x=c['delta']; say+=x.get('content') or ''; calls+=[k['function']['name'] for k in x.get('tool_calls') or [] if (k.get('function')or{}).get('name')]
    return say,calls
D=[c for c in W.CASES['lines'] if c['kind']=='D']
D=D[::4][:10]
tot={}
for c in D:
    for way in 'AB':
        for name,b in (('alone',[]),('after an exchange',BEFORE)):
            s,calls=ask(way,c['line'],b); T=tot.setdefault((way,name),[0,0,0,0]); w=W.words(s)
            T[0]+=1; T[1]+=bool(calls); T[2]+=bool(w) and bool(calls) and not think.search(w); T[3]+=bool(think.search(w))
            print(way,name.ljust(17),c['line'][:44].ljust(44),'|',w[:90],'|',calls)
for k,T in sorted(tot.items()): print(k,'asked',T[0],'called',T[1],'real words beside the call',T[2],'thoughts',T[3])
print('calls',use)
