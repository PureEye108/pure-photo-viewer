# Builds animal-names.ppv. Usage: pack.py WORKFOLDER OUT  (needs counts.json, vi.json, te.npy, te.json, tax.zip, v2q.onnx; see THIRD-PARTY-NOTICES.md)
import sys,os,json,csv,io,zipfile,collections,struct,re,numpy as np
W,OUT=sys.argv[1:3];os.chdir(W);import pycountry
C={k:v for k,v in json.load(open('counts.json')).items() if v};al=collections.Counter();grp={}
for d in C.values():
    for k,(n,g) in d.items():al[k]+=n;grp[k]=g
low={47158:12,47119:8,47178:5}
K=[k for k,n in al.items() if n>=low.get(grp[k],3)]
z=zipfile.ZipFile('tax.zip');tx={}
want=set(K)
for r in csv.DictReader(io.TextIOWrapper(z.open('taxa.csv'),'utf8')):
    if r['id'] in want:tx[r['id']]=[r[x] for x in('kingdom','phylum','class','order','family','genus','specificEpithet')]
def ver(f):
    o={}
    for r in csv.DictReader(io.TextIOWrapper(z.open(f),'utf8')):
        if r['id'] in want and r['id'] not in o:o[r['id']]=r['vernacularName'].strip()
    return o
en=ver('VernacularNames-english.csv');vw=json.load(open('vi.json'));K=[k for k in K if k in tx]
sci={k:' '.join(tx[k][5:7]) for k in K}
vi={}
for k in K:
    v=vw.get(k,['',''])[0].strip();v=re.sub(r'\s*\(.*\)$','',v)
    if v and v.lower() not in(sci[k].lower(),(en.get(k)or'').lower(),vw[k][1].lower()) and not v.lower().startswith(tx[k][5].lower()+' ') and re.search(r'[^\x00-\x7f]',v) and not re.match(r'^[A-Z][a-zë]+ [a-z]+$',v):vi[k]=v[0].upper()+v[1:]
# common names which Wikidata lacks or spells unusually
fix={'Pygathrix nemaeus':'Voọc chà vá chân đỏ','Pygathrix cinerea':'Voọc chà vá chân xám','Pygathrix nigripes':'Voọc chà vá chân đen'}
for k in K:
    if sci[k] in fix:vi[k]=fix[sci[k]]
J=json.load(open('te.json'));A=np.load('te.npy',mmap_mode='r');by={}
for i,(t,c) in enumerate(J):
    if t[0]=='Animalia' and len(t)>6:by.setdefault((t[5]+' '+t[6]).strip(),i)
K=[k for k in K if sci[k] in by or al[k]>=(60 if grp[k]==47158 else 15)];have=[k for k in K if sci[k] in by];miss=[k for k in K if sci[k] not in by];print('species',len(K),'without numbers',len(miss),'vietnamese',len(vi),'english',sum(k in en for k in K))
ix=np.array([by[sci[k]] for k in have]);o=ix.argsort();X=np.empty((len(ix),768),np.float32)
for a in range(0,len(o),4000):X[o[a:a+4000]]=np.array(A[:,ix[o[a:a+4000]]]).T
V={k:X[i] for i,k in enumerate(have)}
import torch,open_clip
torch.set_num_threads(2);m,_,_=open_clip.create_model_and_transforms('hf-hub:imageomics/bioclip-2');tk=open_clip.get_tokenizer('hf-hub:imageomics/bioclip-2');m.eval();m.visual=None
def enc(l):
    r=[]
    with torch.no_grad():
        for a in range(0,len(l),64):
            v=m.encode_text(tk(l[a:a+64]));r.append((v/v.norm(dim=1,keepdim=True)).numpy())
    return np.concatenate(r)
import pickle
CF='text.pkl';KEEP=pickle.load(open(CF,'rb')) if os.path.exists(CF) else {}
def kept(l):
    n=[x for x in dict.fromkeys(l) if x not in KEEP]
    for a in range(0,len(n),512):
        for x,v in zip(n[a:a+512],enc(n[a:a+512])):KEEP[x]=v
        pickle.dump(KEEP,open(CF,'wb'));print('text',a,len(n),flush=True)
    return np.stack([KEEP[x] for x in l])
def many(names,T):
    v=sum(kept([t.format(n) for n in names]) for t in T);return v/np.linalg.norm(v,axis=1,keepdims=True)
TP=['a photo of a {}.','a close-up photo of a {}.','a photo of {}.']
# animals of people: photos of them are not counted as wild ones
pets=[('Dog','Canis familiaris','Chó nhà','Animalia Chordata Mammalia Carnivora Canidae Canis familiaris',.02,['dog','puppy','beagle','domestic dog']),('Domestic Cat','Felis catus','Mèo nhà','Animalia Chordata Mammalia Carnivora Felidae Felis catus',.02,['cat','kitten','domestic cat']),('Domestic Cattle','Bos taurus','Bò nhà','Animalia Chordata Mammalia Artiodactyla Bovidae Bos taurus',.008,['cow','domestic cattle']),('Domestic Water Buffalo','Bubalus bubalis','Trâu nhà','Animalia Chordata Mammalia Artiodactyla Bovidae Bubalus bubalis',.005,['water buffalo']),('Horse','Equus caballus','Ngựa nhà','Animalia Chordata Mammalia Perissodactyla Equidae Equus caballus',.006,['horse','pony']),('Domestic Goat','Capra hircus','Dê nhà','Animalia Chordata Mammalia Artiodactyla Bovidae Capra hircus',.004,['goat','domestic goat']),('Domestic Sheep','Ovis aries','Cừu nhà','Animalia Chordata Mammalia Artiodactyla Bovidae Ovis aries',.004,['sheep','domestic sheep']),('Domestic Pig','Sus domesticus','Lợn nhà','Animalia Chordata Mammalia Artiodactyla Suidae Sus domesticus',.004,['pig','domestic pig']),('Domestic Rabbit','Oryctolagus cuniculus domesticus','Thỏ nhà','Animalia Chordata Mammalia Lagomorpha Leporidae Oryctolagus cuniculus',.002,['pet rabbit','domestic rabbit'])]
t=[]
for k in miss:t.append(' '.join(x for x in tx[k] if x)+(' with common name '+en[k] if en.get(k) else ''))
if t:
    for k,v in zip(miss,many(t,['a photo of {}.'])):V[k]=v
names=[(en.get(k,''),sci[k],vi.get(k,'')) for k in K];VV=[V[k]/np.linalg.norm(V[k]) for k in K];inv={s:i for i,s in enumerate(sci[k] for k in K)};pi=[]
for e,s,v,full,sh,w in pets:
    x=many([full+' with common name '+y for y in w]+['a '+y for y in w],TP).mean(0);x/=np.linalg.norm(x)
    if s in inv:i=inv[s];names[i]=(e,s,v);VV[i]=x
    else:i=len(names);names.append((e,s,v));VV.append(x)
    pi.append((i,sh))
birds=['bird','Animalia Chordata Aves','small songbird on a branch','duck on water','wading bird','bird of prey','bird in flight','chicken','parrot','owl','kingfisher','sunbird']
oth=['landscape','mountain','beach and sea','river','waterfall','forest','rice field','sky with clouds','sunset','night sky with stars','building','house','temple','city street','bridge','interior of a room','flower','plant','tree','green leaves','grass','fruit','mushroom','food on a plate','person','portrait of a woman','portrait of a man','group of people','child','bride and groom','crowd','hand','car','motorbike','boat','airplane','computer screen','document with text','sign with text','chart','drawing','statue','toy','blurred background','empty background','stones','water surface']
S=['a photo of a {}.','a photo of the {}.','a picture of {}.'];B=many(birds,S);O=many(oth,S)
# all kinds of birds, only to know that something is a bird; their names come from bird-names.ppv
bx=np.array(sorted({i for i,(t,c) in enumerate(J) if t[0]=='Animalia' and t[2]=='Aves' and len(t)>6 and t[6] and c}));print('birds',len(bx))
Y=np.concatenate([np.array(A[:,bx[a:a+4000]]).T for a in range(0,len(bx),4000)]);B=np.concatenate([B,Y/np.linalg.norm(Y,axis=1,keepdims=True)])
hm=np.array(sorted(i for i,(t,c) in enumerate(J) if t[5]=='Homo'));h=np.array(A[:,hm]).T;O=np.concatenate([O,h/np.linalg.norm(h,axis=1,keepdims=True),many(['Animalia Chordata Mammalia Primates Hominidae Homo sapiens','Animalia Chordata Mammalia Primates Hominidae Homo sapiens with common name human'],['{}','a photo of {}.'])])
X=np.stack(VV+list(B)+list(O));Q=np.round(X/np.abs(X).max(1,keepdims=True)*127).astype(np.int8)
pos={k:i for i,k in enumerate(K)};blob=bytearray();idx=[]
def cn(c):
    x=pycountry.countries.get(alpha_2=c);return ((getattr(x,'common_name',None) or x.name) if x else {'XK':'Kosovo'}.get(c,c)).split(',')[0]
for c in sorted(C,key=cn):
    s=sum(n for n,g in C[c].values());d={pos[k]:n/s for k,(n,g) in C[c].items() if k in pos}
    for i,sh in pi:d[i]=max(d.get(i,0),sh)
    if not d:continue
    idx.append([c,cn(c),len(blob),len(d)])
    for i in sorted(d):blob+=struct.pack('<HH',i,min(65535,round(-np.log(d[i])*2000)))
assert len(names)<65536
H=json.dumps({'names':names,'birds':len(B),'others':len(O),'countries':idx},ensure_ascii=False,separators=(',',':')).encode()
import onnx
g=onnx.load('v2q.onnx');del g.graph.value_info[:];g.doc_string='';net=g.SerializeToString()
with open(OUT,'wb') as f:f.write(b'PPVZOO01'+struct.pack('<I',len(H))+H+struct.pack('<I',len(blob))+bytes(blob)+Q.tobytes()+net)
print(len(B),len(names),len(idx),os.path.getsize(OUT)/1e6,[n for n in names if 'Pygathrix' in n[1]])
