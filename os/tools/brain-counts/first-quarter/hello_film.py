# one of ten hellos: 90 s an empty room; somebody comes, sits down, stays turned to the camera 82 s (its last 20 s are the same ten forwards, backwards and forwards); goes. AMI TS3003b Closeup1
import subprocess,sys
src,out=sys.argv[1:3]
P=[(461.4,551.4,0),(9.3,72,0),(62,72,1),(62,72,0),(2179.6,2192,0)]
# the coming of the first minute begins in the same empty room as the second's
P[0]=(400,486.5,0); P.insert(1,(5.8,9.3,0))
fl=''.join(f"[{i}:v]crop=344:280:4:2,scale=1280:960:flags=bicubic,setsar=1,fps=25{',reverse' if r else ''},setpts=PTS-STARTPTS[v{i}];" for i,(a,b,r) in enumerate(P))+''.join(f'[v{i}]' for i in range(len(P)))+f'concat=n={len(P)}:v=1:a=0[o]'
cmd=['ffmpeg','-v','error','-y']
for a,b,r in P: cmd+=['-ss',f'{a:.2f}','-t',f'{b-a:.2f}','-i',src]
subprocess.run(cmd+['-filter_complex',fl,'-map','[o]','-an','-c:v','libx264','-preset','veryfast','-crf','20','-threads','5','-pix_fmt','yuv420p','-movflags','+faststart',out],check=True)
t=0
for a,b,r in P: print(round(t,1),'-',round(t+b-a,1),'from',a,'backwards' if r else ''); t+=b-a
