"""A play's recording and record on the scene's own clock: scene_clock.py REC.jsonl RECORD_DIR OUT_BUS OUT_RECORD. A row of the machine's clock is placed by the scene's rows around it, so a scene that
jumps an hour ahead keeps its rows beside the pages of then."""
import sys,json,base64,glob,gzip,bisect
rec,record,out,out2=sys.argv[1:]
# A scene without memory keeps no day's record: then RECORD is the play's `brain/thought.asked.jsonl`, all that its model was sent, each with the scene's time.
now=scene=None
with open(out,'w') as o:
    for l in open(rec,errors='replace'):
        try: m=json.loads(l)
        except ValueError: continue
        h=m.get('header')
        if not h or not m.get('payload_b64'): continue
        if h.get('clock')=='pai-sim-scene':
            scene=max(scene or 0,h['at_us']); base=now
        else:
            now=max(now or 0,h['at_us'])
        if scene is None or now is None: continue
        at=scene+max(0,now-(base or now)) if h.get('clock')!='pai-sim-scene' else scene
        try: b=json.loads(base64.b64decode(m['payload_b64']))
        except ValueError: continue
        o.write(json.dumps({"t":h['topic'],"at":at//1000,"b":b})+"\n")
def lines(f):
    h=gzip.open(f,'rt') if open(f,'rb').read(2)==b'\x1f\x8b' else open(f)
    try: yield from h
    except EOFError: return
def text(content):
    return content if isinstance(content,str) else next((one.get('text') or '' for one in content or [] if isinstance(one,dict) and one.get('text')),'')
with open(out2,'w') as o:
    if record.endswith('.asked.jsonl'):
        for n,l in enumerate(open(record)):
            r=json.loads(l); m=(r.get('body') or {}).get('messages') or [{}]
            if text(m[-1].get('content')).startswith('A new moment'):
                o.write(json.dumps({"by":"stream","what":"asked","id":f"play-{n}","at_ms":r['scene_us']//1000,"facts":{"round":1},"words":{"messages":[{"content":text(m[-1]['content'])}]}})+"\n")
        sys.exit()
    for f in sorted(glob.glob(record+'/day.*.jsonl*')):
        for l in lines(f):
            try: r=json.loads(l)
            except ValueError: continue
            if 'at_us' in r: r['at_ms']=r['at_us']//1000
            o.write(json.dumps(r)+"\n")
