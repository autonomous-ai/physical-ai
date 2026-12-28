"""decl4, and what the 115 calls showed: the agent's first sentence whole as today's; "yourself" at the volume; softer and put it back."""
import copy,json
import decl4,decl2
from decl2 import size,today,WHEN
F="Let your agent work, when they ask or say yes: finding a file or opening a page on their computer, code, research, making a file or an app."
G="Start long work the person asks for (finding a file or opening a page on their computer, writing or changing code, research, making a file or an app): the lamp's agent does it, and they are told when it is done."
YOU='Whoever says yourself ("turn yourself down") means the voice.'
SOFT='"Softer": speech or light, by what they speak of and what you last changed; if both fit, ask. "Put it back": the value just before that change.'
def r(d,a,b): assert d.count(a)==1,(a,d); return d.replace(a,b)
ABOUT=dict(decl4.ABOUT); k=next(iter(ABOUT)); ABOUT[k]=r(ABOUT[k],'mute, unmute.','mute, unmute. '+YOU+' '+SOFT)
S2=copy.deepcopy(decl4.S2)
S2['start_agent_task']=(r(S2['start_agent_task'][0],F,G),S2['start_agent_task'][1])
S2['set_setting']=("Change a setting, only when asked. "+" ".join(ABOUT.values()),{})
S2['light']=(r(S2['light'][0],' "Turn yourself up" is your voice.',''),S2['light'][1])
def short():
    out=json.loads(json.dumps(decl4.short())); f={t['function']['name']:t['function'] for t in out}
    for n in('start_agent_task','set_setting','light'): f[n]['description']=S2[n][0]
    return out
if __name__=='__main__': print(size(today()),size(decl4.short()),size(short()))
