# 16.5 min an empty room, 2 min somebody, 16.5 min the empty room, from AMI TS3003b Closeup1
import subprocess,sys,numpy as np
src,raw,out=sys.argv[1:4]; W,H=352,288; F=W*H*3//2
def cut(a,n,f): subprocess.run(['ffmpeg','-v','error','-y','-ss',str(a),'-t',str(n),'-i',src,'-f','rawvideo','-pix_fmt','yuv420p',f],check=True)
cut(200,470,raw+'/a.yuv'); cut(182,8,raw+'/b.yuv')
A=np.memmap(raw+'/a.yuv',np.uint8,'r').reshape(-1,F); B=np.memmap(raw+'/b.yuv',np.uint8,'r').reshape(-1,F)
i=lambda s:int(round((s-200)*25)); s0,e1=i(200),i(541)
f=list(range(s0,e1)); r=f[::-1]; come=i(550.6)
first=990*25-(come-s0)-len(r)
P=[('A',k) for k in f[-first:]+r+list(range(s0,come))]
P+=[('A',k) for k in range(come,i(550.6)+int(115*25))]+[('B',k) for k in range(int(1.5*25),int(5.9*25))]
n=len(P); back=(f+r+f)[:990*25]; P+=[('A',k) for k in back]
print('comes at',990.0,'gone at',n/25,'whole',len(P)/25,flush=True)
p=subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','yuv420p','-s',f'{W}x{H}','-r','25','-i','-','-vf','crop=344:280:4:2,scale=1280:960:flags=bicubic,setsar=1','-an','-c:v','libx264','-preset','veryfast','-crf','20','-threads','4','-pix_fmt','yuv420p','-movflags','+faststart',out],stdin=subprocess.PIPE)
for w,k in P: p.stdin.write((A if w=='A' else B)[k].tobytes())
p.stdin.close(); print('exit',p.wait())
