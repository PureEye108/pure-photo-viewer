import sys,json,pickle,struct,re
sys.path.insert(0,'/tmp/bird')
import numpy as np,onnx
from onnx import numpy_helper as nh,TensorProto as T
import match as m
L,VN=pickle.load(open('ev2.pkl','rb'));Y,bad=pickle.load(open('prior.pkl','rb'));W=sum(Y.values());bad=np.array(bad);bad=bad[W[bad]<2000]
def half(p,o,noin=False):
    g=onnx.load(p)
    if noin:
        ini={t.name for t in g.graph.initializer};keep=[i for i in g.graph.input if i.name not in ini];del g.graph.input[:];g.graph.input.extend(keep)
    for t in g.graph.initializer:
        if t.data_type==T.FLOAT and np.prod(t.dims)>16:
            a=nh.to_array(t);t.CopyFrom(nh.from_array(np.clip(a,-65000,65000).astype(np.float16),t.name))
    del g.graph.value_info[:];g.doc_string='';onnx.save(g,o)
half('/tmp/bird/m/model20240824.onnx','osea16.onnx');half('/tmp/face/sface.onnx','/tmp/face/sface16.onnx',True);half('/tmp/face/yunet.onnx','/tmp/face/yunet16.onnx',True)
# names
vi={};
for k,x in m.S.items():
    i=m.key2.get(k);v=x.get('vi')
    if i is not None and v and v.lower()!=x['sci'].lower() and not re.match(r'^[A-Z][a-z]+ [a-z]+$',v):vi.setdefault(i,v)
for k,x in m.N.items():
    i=m.bysci.get(x['sci'].lower()) or m.key2.get(k);v=(x['vi'] or [None])[0] or x['wd'].get('vi')
    if i is not None and v and v.lower()!=x['sci'].lower() and v!=x['wd'].get('n') and not re.match(r'^[A-Z][a-z]+ [a-z]+$',v):vi[i]=v
en={}
for a,b in m.c.execute('select scientific_name_model,en_name_clements from avilist_map where scientific_name_model is not null and match_type="exact"'):
    pass
names=[]
for i in range(10964):
    e,s,c=m.M[i];names.append([e,s,vi.get(i,''),c or ''])
iso={'':''}
src=json.load(open('c/countries.json'))
import pycountry
def cn(c):
    x=pycountry.countries.get(alpha_2=c);return (getattr(x,'common_name',None) or x.name) if x else {'XK':'Kosovo'}.get(c,c)
C=sorted(((cn(c).split(',')[0],c) for c in src if c in Y));C=[c for _,c in C]
blob=bytearray();idx=[]
for c in C:
    mon=np.zeros((12,10964))
    for mo in range(12):
        for k,v in m.G[f'{c}|{mo+1}'][1].items():
            i=m.key2.get(k)
            if i is not None:mon[mo,i]+=v
    y=mon.sum(0)
    if y.sum()==0:print('none',c);continue
    A=np.zeros((12,10964))
    for mo in range(12):
        a=mon[mo]+.5*mon[mo-1]+.5*mon[(mo+1)%12];a=a/max(a.sum(),1)+.1*y/y.sum()
        if c=='VN':
            for i in VN:a[i]=max(a[i],2e-5)
        a[bad]=np.maximum(a[bad],3e-7);A[mo]=a
    q=np.where(A>0,np.clip(np.round((np.log(np.maximum(A,1e-9))+20.7)*12),1,255),0).astype(np.uint8)
    z=np.where(q.max(0)>0)[0]; z=z[[not(i in set(bad) and y[i]==0 and not(c=='VN' and i in VN)) for i in z]]
    idx.append([c,cn(c).split(',')[0],len(blob),len(z)]);blob+=z.astype('<u2').tobytes()+q[:,z].T.tobytes()
splits={'asia':['VN','TH','LA','KH','MM','MY','SG','ID','PH','CN','TW','HK','MO','JP','KR','IN','BD','NP','BT','LK','BN','TL']}
special={'Cinnyris jugularis':['Ornate Sunbird','Cinnyris ornatus',['VN','TH','LA','KH','MM','MY','SG','ID','CN','BN']],'Acridotheres burmannicus':['Vinous-breasted Myna','Acridotheres leucocephalus',['VN','TH','LA','KH','MY']],'Merops orientalis':['Asian Green Bee-eater','Merops orientalis',splits['asia']],'Butorides striata':['Little Heron','Butorides atricapilla',splits['asia']]}
sp=[[m.bysci[k.lower()]]+v for k,v in special.items()]
for q in sp:print(q[:3],vi.get(q[0]))
J=json.dumps({'names':names,'countries':idx,'renamed':sp,'soft':[int(b) for b in bad]},ensure_ascii=False,separators=(',',':')).encode()
o=open('osea16.onnx','rb').read()
open('bird-names.ppv','wb').write(b'PPVBIRD1'+struct.pack('<I',len(J))+J+struct.pack('<I',len(blob))+bytes(blob)+o)
print(len(J),len(blob),len(o),'vi names',len(vi),'countries',len(idx));print([ (names[i][0],names[i][2]) for i in list(VN)[:12]])
