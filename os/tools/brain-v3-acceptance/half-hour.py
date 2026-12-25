"""Run one made scene and index a recording without loading half an hour of bus traffic into memory."""
import base64
import collections
import gzip
import json
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent
# Keep the recording itself too. The index keeps every finished line, every move,
# and every light and joint sample. Repeating status is included when it changes.
ALWAYS = set("""voice/heard voice/turn voice/said voice/line voice/say/result robot/outcome
body/gesture act/request act/turns act/progress policy/decisions world/events mind/decision
hearing/turn hearing/line call/verdict tasks/step light/request light/reached light/outranked
light/show expression/body body/move/reply name/heard stop/heard""".split())
CHANGES = set("""voice/state body/now light/drawn gate/hold gate/senses tasks/progress tasks/status
schedule/due schedule/next act/now room/presence room/activity""".split())


def index(folder):
    origin, last, sample, prior = None, None, {}, {}
    counts = collections.Counter()
    with (folder/'rec.jsonl').open() as f, gzip.open(folder/'room.jsonl.gz','wt',compresslevel=3) as out:
        for l in f:
            row = json.loads(l)
            if 'payload_b64' not in row:
                continue
            h = row['header']
            topic = h['topic']
            counts[topic] += 1
            if topic == 'humans/faces/tracked':
                if origin is None:
                    origin = h['at_us']
                last = h['at_us']
            if topic not in ALWAYS and topic not in CHANGES and topic not in (
                'humans/faces/tracked', 'body/joint_states', 'voice/progress', 'world/state', 'mind/state'):
                continue
            data = json.loads(base64.b64decode(row['payload_b64']))
            if topic == 'body/joint_states':
                data = [round(v,5) for v in data['position']]
            elif topic == 'humans/faces/tracked':
                data = [[face.get(k) for k in ('id','speaking','xmin','xmax')] for face in (data.get('faces') or [])]
            elif topic == 'voice/progress':
                data = {k:data.get(k) for k in ('state','request','turn','event','accepting_input')}
            elif topic in ('mind/state','world/state'):
                if row['recv_us'] - sample.get(topic,-1000000) < 500000:
                    continue
                sample[topic] = row['recv_us']
                if topic == 'world/state':
                    data = {k:data[k] for k in ('people','someone_talking','room','doing','tasks') if k in data}
            if topic in CHANGES or topic == 'voice/progress':
                key = {k:v for k,v in data.items() if k not in ('at_us','stamp','seq')} if isinstance(data,dict) else data
                if prior.get(topic) == key:
                    continue
                prior[topic] = key
            out.write(json.dumps([row['n'],row['recv_us'],h['at_us'],topic,h['source'],data],
                                 separators=(',',':'))+'\n')
    stats = dict(start=origin, last=last, duration=(last-origin)/1e6 if origin is not None else 0, counts=counts)
    (folder/'recorded.json').write_text(json.dumps(stats))
    print('Indexed',stats['duration'],'seconds',counts['voice/line'],'lines')
    return stats


def play(seed,root):
    root.mkdir(parents=True,exist_ok=False,mode=0o700)
    runner = runpy.run_path(str(HERE/'run-scene.py'))
    # This long test has its own streaming reader. Only register it here.
    runner['SCENES']['made-half-hour'] = dict(made="half-hour", at="10:00", speed=1, owner="Ana",
        run=runner['LOOP'] + ("--tasks", "--tasks-for", "150"))
    def collect(args,scene,folder,recording,speed,load):
        # The visitor verdict requires looking at overlapping events in context.
        # The only automatic pass here is completeness of the trace.
        return int(index(Path(folder))['duration'] < 1799)
    runner['run'].__globals__['check'] = collect
    return runner['main'](['made-half-hour','--root',str(root),'--no-build','--seed',str(seed)])


if __name__ == '__main__':
    if sys.argv[1] == 'index':
        index(Path(sys.argv[2]))
    else:
        seed=int(sys.argv[1])
        root=Path('/tmp/desk')/str(seed)
        sys.exit(play(seed,root))
