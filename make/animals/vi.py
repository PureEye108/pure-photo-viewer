# Vietnamese names of animals from Wikidata, by their iNaturalist number. Usage: vi.py counts.json out.json
import json,sys,urllib.request,urllib.parse,time
C={k:v for k,v in json.load(open(sys.argv[1])).items() if v};ids=sorted({k for d in C.values() for k in d},key=int);R={}
for i in range(0,len(ids),400):
    q='SELECT ?t ?l ?en WHERE { VALUES ?t { '+' '.join(f'"{x}"' for x in ids[i:i+400])+' } ?i wdt:P3151 ?t . OPTIONAL { ?i rdfs:label ?l FILTER(LANG(?l)="vi") } OPTIONAL { ?i rdfs:label ?en FILTER(LANG(?en)="en") } }'
    for k in range(6):
        try:
            j=json.load(urllib.request.urlopen(urllib.request.Request('https://query.wikidata.org/sparql',data=urllib.parse.urlencode({'query':q,'format':'json'}).encode(),headers={'User-Agent':'PurePhotoViewer-build (pureeye.art)'}),timeout=90));break
        except Exception as e:print(e,flush=True);time.sleep(10*(k+1))
    else:continue
    for b in j['results']['bindings']:R[b['t']['value']]=[b.get('l',{}).get('value',''),b.get('en',{}).get('value','')]
    print(i,len(R),flush=True);time.sleep(1)
json.dump(R,open(sys.argv[2],'w'),ensure_ascii=False)
