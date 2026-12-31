"""Of the second a short piece has: how much is opening the connection, how much is the reading? From this Mac, one after the other, a second between. RELAY_ENV, TOOLS, MIXED as for short_pieces.py. Numbers alone."""
import json,sys,os,time,numpy as np,statistics as st
sys.path.insert(0,os.environ['MIXED']); import calls_mixed as c, read_calls as rc
S=os.environ['MIXED']+'/set/'; P=json.load(open(S+'places.json'))[::5][:20]; con=[]; rd=[]; al=[]; bad=0
for p in P:
    y=c.pcm(f"{S}c{p['n']}.wav"); s=np.concatenate([np.zeros(int(.3*c.RATE)),y[:int((p['ends']+.15)*c.RATE)],np.zeros(int(.3*c.RATE))]).astype('<i2').tobytes()
    try: t=time.monotonic(); live=rc.live(); a=time.monotonic(); _,_,ok=rc.ask(lambda:live,s,1e-4); b=time.monotonic()
    except Exception as e: bad+=1; print(type(e).__name__); continue
    con.append(a-t); rd.append(b-a); al.append((b-t,ok)); time.sleep(1)
q=lambda v:f"middle {st.median(v)*1000:.0f}, nine in ten {sorted(v)[int(.9*len(v))]*1000:.0f}, most {max(v)*1000:.0f} ms"
print('pieces',len(con),'failed',bad); print('connecting:',q(con)); print('reading:   ',q(rd)); print('both:      ',q([x for x,_ in al]),'| over 1 s:',sum(x>1 for x,_ in al),'| never finished in 4 s:',sum(not o for _,o in al))
