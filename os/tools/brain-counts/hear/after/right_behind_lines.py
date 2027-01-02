"""Our own played lines begun up to 3.03 s behind the lamp's last word, for own_words/at_the_first_pause.py --lines: today nobody asks whether these are the lamp's own; read from further in front, it would be asked.   right_behind_lines.py DAY WHOSE.jsonl OUT.jsonl
saying: what it had said in the 3.03 s before the line. heard: the line's last reading. All are a person's by the played lists. OUT holds words and stays here; printed are numbers.
Beside it: lines of nobody's list that are the lamp's own by their words (6 in 10 of two and more), which are asked about only if read from further in front."""
import sys,os,json,re,collections; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE); os.umask(0o077)
from whom_from_further import load
g=load(*sys.argv[1:3]); rows,f,said,V,W=(g[k] for k in('rows','f','said','V','W')); w=lambda s:re.findall(r"[a-z0-9']+",str(s).lower()); n=collections.Counter(); seen=set(); R=[]
for h,b in rows(f('hearing_line')):
    l=b['line']
    if not b.get('final') or not w(b.get('words') or '') or l in seen: continue
    seen.add(l); a=b['start_us']; z=b.get('until_us') or a+((b.get('sound') or {}).get('for_ms') or 0)*1000; now=h['at_us']
    if said(a,z,now): continue
    far=said(a-3_030_000,z,now)
    if not far: continue
    H=w(b['words']); F=w(far); share=sum(x in F for x in H)/len(H); k='played' if W.get(l)=='played' else 'the room'
    n[k,'lines']+=1
    if share>=.6: n[k,'6 in 10 of its words are the lamp\'s just before']+=1; n[k,'… of two words and more']+=len(H)>1; n[k,'… the judge in the end: '+str(V.get(l))]+=1
    if k=='played': R.append({'saying':far,'heard':b['words'],'asking':far.rstrip().endswith('?'),'whose':'person'})
open(sys.argv[3],'w').writelines(json.dumps(r)+'\n' for r in R)
for k,v in sorted(n.items()): print(v,*k,sep=' | ')
