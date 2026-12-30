"""play_times.py RUN…: when did a list of ours play, for whoever has a lamp within earshot: "epoch-seconds name" for each clip, the form that their_clips.py reads. The name is the case's own, with the place of the clip in it; `-room` is the sound that runs behind a case (voices, music, a film). No word."""
import sys, os, json, gzip
def rows(d):
    p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n))
    for x in (gzip.open(p, 'rt') if p.endswith('.gz') else open(p)):
        if not x.strip(): continue
        c = json.loads(x)
        if c.get('room') not in (None, '', 'none') and c.get('room_t0'): yield c['room_t0'] / 1000, c['id'] + '-room'
        for i, s in enumerate(c.get('said') or [], 1):
            if s.get('from'): yield s['from'] / 1000, f"{c['id']}-{i}"
if __name__ == '__main__':
    for t, n in sorted(r for d in sys.argv[1:] for r in rows(os.path.expanduser(d.rstrip('/')))): print(f'{t:.3f} {n}')
