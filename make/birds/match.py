import json,sqlite3,collections,re
G=json.load(open('/tmp/bird/c/cm.json'));S=json.load(open('/tmp/bird/c/spp.json'));K=json.load(open('/tmp/bird/c/gkeys.json'))
N=json.load(open('/mnt/user-data/uploads/source/names.json'))
D='/tmp/bird/pp/u/preen/birdid/data/bird_reference.sqlite';c=sqlite3.connect(D)
M={r[0]:r[1:] for r in c.execute('select model_class_id,english_name,scientific_name,ebird_code from BirdCountInfo where model_class_id is not null')}
T=collections.Counter()
for k,(n,f) in G.items():
    for s,v in f.items():T[s]+=v
info={}
for k in T:
    x=S.get(k)
    info[k]=(x['sci'],x['en'],x.get('eb')) if x else (K.get(k,''),'',None)
bysci={v[1].lower():i for i,v in M.items()};byeb={v[2]:i for i,v in M.items() if v[2]};byen={re.sub('[^a-z]','',v[0].lower().replace('gray','grey')):i for i,v in M.items()}
av={}
for a,m,e in c.execute('select scientific_name_avilist,scientific_name_model,cornell_code from avilist_map where scientific_name_model is not null'):
    i=bysci.get(m.lower())
    if i is not None: av[a.lower()]=i; av.setdefault(e,i)
root=lambda s:re.sub('(us|a|um|is|e|es|i|os|on)$','',s)
ep=collections.defaultdict(set)
for i,v in M.items():
    p=v[1].lower().split()
    if len(p)>1: ep[root(p[1])].add(i)
HINT={'stachyridopsis':'cyanoderma','seicercus':'phylloscopus','turdoides':('argya','turdoides'),'aratinga':('psittacara','eupsittula','thectocercus'),'puffinus':'ardenna','pitta':('hydrornis','erythropitta'),'porzana':('zapornia','poliolimnas','amaurornis','laterallus'),'garrulax':('pterorhinus','ianthocincla','trochalopteron','garrulax','grammatoptila','montecincla'),'pipra':('ceratopipra','pseudopipra','dixiphia'),'sylvia':'curruca','lonchura':('spermestes','odontospiza'),'coracina':('lalage','edolisoma','ceblepyris'),'notiochelidon':('pygochelidon','orochelidon','atticora'),'egretta':'ardea','muscicapa':('fraseria','bradornis','agricola'),'parus':('melaniparus','machlolophus','periparus','poecile'),'alcippe':('schoeniparus','fulvetta'),'rhopodytes':'phaenicophaeus','erythropygia':'cercotrichas','sturnella':'leistes','cuculus':('hierococcyx','cacomantis','heteroscenes'),'gallinula':('tribonyx','porphyriops','paragallinula'),'pomatorhinus':('erythrogenys','megapomatorhinus'),'macronus':'mixornis','luscinia':('calliope','larvivora'),'chaimarrornis':'phoenicurus','iduna':'arundinax','chroicocephalus':'saundersilarus','gallirallus':('lewinia','hypotaenidia'),'hypogramma':'kurochkinegramma','napothera':('turdinus','gypsophila'),'neosuthora':'suthora','anthocincla':('hydrornis','anthocincla'),'pycnonotus':('rubigula','brachypodius','microtarsus'),'buteo':'geranoaetus','leucopternis':'pseudastur','xiphorhynchus':'dendroplex','cercomacra':'cercomacroides','poecile':'sittiparus','mirafra':'corypha','leucolia':'ramosomyia','chrysocolaptes':'chrysocolaptes'}
MAN={'muscicapa latirostris':'Muscicapa dauurica','ardea modesta':'Ardea alba','acridotheres leucocephalus':'Acridotheres burmannicus','seicercus affinis':'Phylloscopus intermedius','pomatorhinus phayrei':'Pomatorhinus ferruginosus','niltava oatesi':'Niltava vivida','alcippe klossi':'Schoeniparus klossi','phalacrocorax brasilianus':'Nannopterum brasilianum','larus brachyrhynchus':'Larus canus','troglodytes musculus':'Troglodytes aedon','myrmeciza exsul':'Poliocrania exsul','prinia lepida':'Prinia gracilis','ciconia microscelis':'Ciconia episcopus','falco atricapillus':'Accipiter gentilis'}
key2={}; un=[]
for k in T:
    s,e,b=info[k]; l=s.lower()
    i=bysci.get(l)
    if i is None:i=byen.get(re.sub('[^a-z]','',e.lower().replace('gray','grey'))) if e else None
    if i is None:i=av.get(l)
    if i is None and b:i=byeb.get(b,av.get(b))
    if i is None and len(l.split())>1:
        q=ep[root(l.split()[1])]
        if len(q)==1:i=next(iter(q))
    if i is None and len(l.split())>1:
        g,q=l.split()[0],ep[root(l.split()[1])]; h=HINT.get(g,()); h=[h] if isinstance(h,str) else h
        q=[j for x in h for j in q if M[j][1].split()[0].lower()==x]
        if q:i=q[0]
    if i is None:i=MAN.get(l) and bysci.get(MAN[l].lower())
    if i is None:un.append((T[k],k,s,e))
    else:key2[k]=i
if __name__=='__main__':
    un.sort(reverse=True);print(len(key2),len(un),sum(u[0] for u in un)/sum(T.values()))
    print(sum(1 for u in un if not u[2]));
    vn=collections.Counter()
    for m in range(1,13):
        for k,v in G[f'VN|{m}'][1].items():vn[k]+=v
    print('VN',len(vn),[ (vn[u[1]],)+u for u in un if u[1] in vn])
    print([u for u in un if u[2]][:70])
