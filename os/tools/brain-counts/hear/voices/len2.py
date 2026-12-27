from prints import feats; M='camp.onnx'
import wave,glob,numpy as np,onnxruntime as ort
def rd(f): w=wave.open(f); return w.getframerate(),np.frombuffer(w.readframes(w.getnframes()),'<i2').astype(float)/32768
F=sorted(glob.glob('rz/first/*.wav')); print(rd(F[0])[0]); D=[f for f in F if 'aniel' in f] or F[:14]; O=[f for f in F if 'amantha' in f]
x=np.concatenate([rd(f)[1] for f in D]); y=np.concatenate([rd(f)[1] for f in O]); x=x[abs(x)>-1]
for lv in (ort.GraphOptimizationLevel.ORT_ENABLE_ALL,ort.GraphOptimizationLevel.ORT_DISABLE_ALL):
    s=ort.SessionOptions(); s.graph_optimization_level=lv; m=ort.InferenceSession(M,s); I=m.get_inputs()[0]; U=lambda z:(lambda p:p/np.linalg.norm(p))(m.run(None,{I.name:feats(z)[None]})[0][0]); a=U(x[:28800]); print(I.shape,str(lv)[-12:])
    for t in(1.5,1.8,1.9,2.0,2.01,2.02,2.03,2.1,2.5,3.0,3.02,3.05,4.0,6.0): n=int(t*16000); print(t,feats(x[:n]).shape[0],'own',round(float(a@U(x[:n])),2),'other',round(float(a@U(y[:n])),2),end=' | ')
    print()
