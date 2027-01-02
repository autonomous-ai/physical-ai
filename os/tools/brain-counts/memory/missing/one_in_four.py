"""The second way of sitting 5: of the lamp's own `seeing:` one notice in four by lot, and beside it what each look says of `thing:`, `who:` and `doing:`.   one_in_four.py SEEING.jsonl LOOKS.jsonl OUT.jsonl
The lot is the checksum of a notice's time, so it's the same in each run. SEEING is seeing.py's; a line with its times counts as that many notices. LOOKS: {id, at, w:{text}}. A look's words in the order it wrote them; the same again with nothing between is one line with its times."""
import sys,json,os,hashlib,collections; os.umask(0o077)
S=[json.loads(l) for l in open(sys.argv[1])]; keep=[]
lot=lambda k:int(hashlib.sha256(str(k).encode()).hexdigest(),16)%4==0
for o in S:
    n=sum(lot(f"{o['at']}-{i}") for i in range(o['times']))
    if n: keep.append({**o,'times':n})
L=[]
for l in open(sys.argv[2]):
    r=json.loads(l); t=(r['w'].get('text') or '').split('\n'); p=[x.strip() for x in t if x.split(':')[0] in('thing','who','doing') and x.split(':',1)[1].strip()]
    if p: L.append({'at':r['at'],'end':r['at'],'times':1,'sort':'seeing','text':'you looked: '+'; '.join(p),'rows':[r['id']]})
L.sort(key=lambda o:o['at']); M=[]
for o in L:
    if M and M[-1]['text']==o['text']: M[-1]['end']=o['end']; M[-1]['times']+=1
    else: M.append(o)
out=sorted(keep+M,key=lambda o:o['at']); open(sys.argv[3],'w').writelines(json.dumps(o,ensure_ascii=False)+'\n' for o in out)
print('notices',sum(o['times'] for o in S),'kept',sum(o['times'] for o in keep),'| lines',len(S),'kept',len(keep),sum(len(o['text']) for o in keep),'letters | looks',len(L),'lines',len(M),sum(len(o['text']) for o in M),'letters')
