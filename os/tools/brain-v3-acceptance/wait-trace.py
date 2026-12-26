import runpy, sys
from pathlib import Path
c = runpy.run_path(str(Path(__file__).with_name("check.py")))
messages = c['read'](sys.argv[1])
for m in sorted(messages, key=lambda m: m.n):
    p = m.payload
    if m.topic not in ('act/request', 'act/progress', c['STOPS'], 'robot/outcome', 'hearing/line', 'name/heard', 'body/stop'):
        continue
    if not isinstance(p,dict): continue
    keys = ('id','ask','kind','status','what','cause','outcome','by_ask','by','why','from','line','held','began')
    values = {k:p[k] for k in keys if k in p and p[k] is not None}
    if m.topic == 'act/request':
        values['what'] = c['act_what'](m)
    print('TRACE',m.n,m.at_us,m.topic,values)
