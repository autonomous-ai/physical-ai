"""Who speaks into or right behind the lamp's own question, where "back" may have read from before it was over?   answers_right_behind.py DAY WHOSE.jsonl
may_answer (for_me.rs) asks "is it the answer to what you asked?" only if the lamp said nothing in the line's stretch. Begun up to 3.03 s sooner, a question that was over before they began counts as in it. Counts, no words."""
import sys,os,collections; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE)
from whom_from_further import load
g=load(*sys.argv[1:3]); rows,f,said,V,W=(g[k] for k in('rows','f','said','V','W')); n=collections.Counter(); seen=set()
for h,b in rows(f('hearing_line')):
    l=b['line']
    if not b.get('final') or not (b.get('words') or '').strip() or l in seen: continue
    seen.add(l); a=b['start_us']; z=b.get('until_us') or a+((b.get('sound') or {}).get('for_ms') or 0)*1000; who='played' if W.get(l)=='played' else 'the room'; now=h['at_us']
    near=said(a,z,now); far=said(a-3_030_000,a,now)
    n[who,'all lines']+=1
    if near or not far: continue
    n[who,'it was silent in the line, and spoke in the 3 s before']+=1
    if far.rstrip().endswith('?'): n[who,'… and its last words were a question']+=1; n[who,'… … the judge: '+str(V.get(l))]+=1
for k,v in sorted(n.items()): print(v,*k,sep=' | ')
