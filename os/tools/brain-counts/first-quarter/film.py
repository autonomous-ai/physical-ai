# 3 min an empty room, 11 min one person, 5 min the empty room, the same person again 2 min; AMI TS3003b Closeup1, nothing but cuts
import subprocess,sys,numpy as np
src,out=sys.argv[1:3]
def small(a,n):
    b=subprocess.run(['ffmpeg','-v','error','-ss',str(a),'-t',str(n),'-i',src,'-vf','fps=5,scale=44:36','-f','rawvideo','-pix_fmt','gray','-'],capture_output=True,check=True).stdout
    return np.frombuffer(b,np.uint8).reshape(-1,36,44).astype(np.int16)
def join(a,na,b,nb):   # the pair of moments that look most alike
    A,B=small(a,na),small(b,nb); D=np.abs(A[:,None]-B[None]).mean((2,3)); i,j=np.unravel_index(D.argmin(),D.shape); return a+i/5,b+j/5,D.min()
COME,GO,AGAIN=551.4,2185.6,9.3
x,y,d1=join(1172,22,2157,12); stay=(x-COME)+(GO-y)
e1,e2,d2=join(2187,11,200,40); need=300-(e1-GO)-AGAIN+2.0; f,g,d3=join(e2+need-15,30,2,2)
P=[(COME-180,x),(y,e1),(e2,f),(g,AGAIN+120)]
print('joins',[round(float(v),2) for v in(d1,d2,d3)],'parts',[(round(a,1),round(b,1)) for a,b in P]); t=180; print('comes',t,'goes',round(t+stay,1),'again',round(t+stay+(e1-GO)+(f-e2)+(AGAIN-g),1),'end',round(sum(b-a for a,b in P),1),flush=True)
fl=''.join(f"[{i}:v]crop=344:280:4:2,scale=1280:960:flags=bicubic,setsar=1,fps=25,setpts=PTS-STARTPTS[v{i}];" for i in range(4))+''.join(f'[v{i}]' for i in range(4))+'concat=n=4:v=1:a=0[o]'
cmd=['ffmpeg','-v','error','-y']
for a,b in P: cmd+=['-ss',f'{a:.2f}','-t',f'{b-a:.2f}','-i',src]
subprocess.run(cmd+['-filter_complex',fl,'-map','[o]','-an','-c:v','libx264','-preset','veryfast','-crf','20','-threads','5','-pix_fmt','yuv420p','-movflags','+faststart',out],check=True); print('done')
