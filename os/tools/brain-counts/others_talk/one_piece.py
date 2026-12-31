"""Of the lines in which the lamp sounded and no voice was told: the longest piece of speech without the lamp, and all of it together. Beside beside_the_lamps_voice.py. Numbers only."""
import os,sys; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import beside_the_lamps_voice as b
from concurrent.futures import ProcessPoolExecutor
def runs(run):
    keep=[]; real=b.common; calls=[]
    def common(some,others): calls.append((some,others)); return real(some,others)
    b.common=common
    for voice,lamp,_,clean in b.lines_of(run):
        spoke,others=calls[-1]
        best=0
        for s,e in spoke:
            at=s
            for x,y in sorted(others):
                if y<=at or x>=e: continue
                best=max(best,x-at); at=max(at,y)
            best=max(best,e-at)
        if lamp and not voice: keep.append((best/1e6,clean))
    b.common=real; return keep
if __name__=='__main__':
    with ProcessPoolExecutor(3) as e: L=[x for r in e.map(runs,sys.argv[1:]) for x in r]
    n=len(L); print(n,'lines'); print('| at least | in one piece | all together |\n|---|---:|---:|')
    for s in(.5,.8,1.0,1.2,1.8): print(f'| {s} s | {sum(a>=s for a,_ in L)} | {sum(c>=s for _,c in L)} |')
