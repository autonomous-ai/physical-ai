# from the last word to the first sound, all runs together
import sys,statistics as st
sys.path.insert(0,'/private/tmp/claude-501/s/198066654810/scratchpad/steps'); import steps2
x=[]
for r in sys.argv[1:]:
    try: x+=[(a['sound']-a['last'])/1e6 for a in steps2.answers(r) if a['given']]
    except Exception as e: print(r,'?',e)
v=sorted(x); print(len(v),'middle %.2f'%st.median(v),'nine in ten %.2f'%v[int(len(v)*.9)],'within 4 s',sum(a<=4 for a in v),'within 2 s',sum(a<=2 for a in v),'over 8 s',sum(a>8 for a in v),'longest %.1f'%v[-1])
