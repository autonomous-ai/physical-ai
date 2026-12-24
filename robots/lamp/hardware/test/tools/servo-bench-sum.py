#!/usr/bin/env python3
"""servo-bench-sum.py TRACE.csv SUMMARY.json [BLOCKS.csv] — the servo benchmark's log in numbers, one line a block added to BLOCKS.csv.
Rows: t,kind,phase,cycle,servo,goal,pos,speed,load,volt,temp,current (load is signed drive duty in 0.1 %, current in 6.5 mA units, temp the
raw register, kind t = clean or lowest-of-five temperature). A maker's cycle is 60 degrees out and 60 back (the C018 sheet, 8-1)."""
import csv,sys,json,math,collections,statistics as st
p=sys.argv[1]; out=sys.argv[2]
N={1:'base yaw',2:'shoulder',3:'elbow',4:'wrist roll',5:'head pitch'}
S={i:dict(n=0,trav=0,rev=0,prev=None,dirn=0,ext=None,move_t=0.0,hold_t=0.0,mL=[],hL=[],mI=[],hI=[],hs=collections.defaultdict(list),lo=9999,hi=0,last=None,maxI=0,maxL=0) for i in N}
clean=collections.defaultdict(list); raw=collections.defaultdict(list); T=0; goals=collections.Counter(); phases=collections.OrderedDict(); volt=[]; on={i:None for i in N}
for x in csv.reader(open(p)):
    if len(x)<12 or x[0]=='t' : continue
    t=float(x[0]); k,ph,cy,s=x[1],x[2],x[3],int(x[4]); T=t; phases.setdefault(ph,[t,t]); phases[ph][1]=t
    if k=='g': goals[s]+=1
    if k=='q': on[s]=int(x[8] or 0) if x[8]!='' else on[s]
    if k=='t': clean[s].append((round(t,1),int(x[10])))
    if k!='s': continue
    d=S[s]; pos=int(x[6]); sp=int(x[7]); L=int(x[8])/10; I=int(x[11] or 0)*6.5; g=x[5]; volt.append(float(x[9])); raw[s].append((t,int(x[10])))
    d['n']+=1; d['lo']=min(d['lo'],pos); d['hi']=max(d['hi'],pos); d['maxI']=max(d['maxI'],abs(I)); d['maxL']=max(d['maxL'],abs(L))
    dt=(t-d['last']) if d['last'] is not None else 0; d['last']=t
    if d['ext'] is None: d['ext']=pos
    # travel with an 8-count dead band, so the reading's flicker is not movement
    if abs(pos-d['ext'])>=8:
        dn=1 if pos>d['ext'] else -1
        d['trav']+=abs(pos-d['ext']); d['rev']+= (d['dirn']!=0 and dn!=d['dirn']); d['dirn']=dn; d['ext']=pos
    moving=abs(sp)>15 or (g!='' and abs(int(g)-pos)>80)
    if dt<1.0:
        if moving: d['move_t']+=dt; d['mL'].append(abs(L)); d['mI'].append(abs(I))
        else: d['hold_t']+=dt; d['hL'].append(abs(L)); d['hI'].append(abs(I)); d['hs'][ph].append((abs(L),abs(I)))
avg=lambda a: round(sum(a)/len(a),2) if a else None
rms=lambda a: round(math.sqrt(sum(v*v for v in a)/len(a)),2) if a else None
R={'minutes':round(T/60,2),'reads':sum(d['n'] for d in S.values()),'supply_V':[min(volt),round(sum(volt)/len(volt),2),max(volt)],'phases':{k:[round(a/60,2),round(b/60,2)] for k,(a,b) in phases.items()},'servos':{}}
for i,d in S.items():
    R['servos'][i]=dict(name=N[i],range=[d['lo'],d['hi']],range_deg=round((d['hi']-d['lo'])*360/4096,1),turns=round(d['trav']/4096,2),maker_cycles=round(d['trav']*360/4096/120,1),maker_share_pct=round(d['trav']*360/4096/120/1000,4),reversals=d['rev'],goals=goals[i],
        moving_min=round(d['move_t']/60,2),holding_min=round(d['hold_t']/60,2),move_load_mean=avg(d['mL']),move_mA_mean=avg(d['mI']),hold_load_mean=avg(d['hL']),hold_load_rms=rms(d['hL']),hold_mA_mean=avg(d['hI']),peak_load=d['maxL'],peak_mA=d['maxI'],
        hold_by_phase={ph:dict(load_mean=avg([a for a,_ in v]),load_rms=rms([a for a,_ in v]),mA_mean=avg([b for _,b in v]),reads=len(v)) for ph,v in d['hs'].items()},
        temps=clean[i])
json.dump(R,open(out,'w'),indent=1)
print(f"{R['minutes']} min, {R['reads']} reads, supply {R['supply_V']} V, phases {R['phases']}")
for i,r in R['servos'].items():
    c=r['temps']; print(f"{i} {r['name']:10s} {r['range_deg']:5.0f} deg  {r['turns']:6.1f} turns = {r['maker_cycles']:6.1f} maker cycles ({r['maker_share_pct']} %)  {r['reversals']:4d} reversals  moving {r['moving_min']:5.2f} min  hold {r['holding_min']:5.2f} min at {r['hold_load_mean']} % ({r['hold_mA_mean']} mA)  moving at {r['move_load_mean']} % ({r['move_mA_mean']} mA)  peak {r['peak_load']} % {r['peak_mA']:.0f} mA  temp {c[0][1] if c else '-'} -> {c[-1][1] if c else '-'}")
if len(sys.argv)>3:
    import os,time
    new=not os.path.exists(sys.argv[3])
    with open(sys.argv[3],'a') as f:
        if new: f.write('ended,minutes,servo,turns,maker_cycles,reversals,moving_min,move_load,move_mA,hold_load,hold_mA,peak_load,temp_start,temp_end\n')
        for i,r in R['servos'].items():
            c=r['temps']; f.write(','.join(str(v) for v in (time.strftime('%F %T'),R['minutes'],i,r['turns'],r['maker_cycles'],r['reversals'],r['moving_min'],r['move_load_mean'],r['move_mA_mean'],r['hold_load_mean'],r['hold_mA_mean'],r['peak_load'],c[0][1] if c else '',c[-1][1] if c else ''))+'\n')
