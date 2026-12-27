import json,sys,subprocess as sp
from PIL import Image
G='/home/claude/ppv/docs/img/'
for l in sys.argv[1:]:
    W=f'/home/claude/film2/short-{l}/'; M={i:(a,b) for i,a,b in json.load(open(W+'marks.json'))['marks']}
    def fr(i,o):
        a,b=M[i]; t=a+o if o>=0 else b+o; f=f'/tmp/w/g-{l}-{i}-{o}.png'; sp.run(f"ffmpeg -loglevel error -y -ss {t} -i {W}raw.mkv -frames:v 1 {f}",shell=True,check=True); return Image.open(f).convert('RGB')
    S=lambda im,n: im.save(G+f'{l}-{n}.jpg',quality=89)
    c=lambda im,x,y,w=750,h=500: im.crop((x,y,x+w,y+h))
    nm=fr(2,3.7); S(nm,'name'); S(nm.crop((428,148,1174,755)),'g-win'); S(c(nm,405,135),'g-name')
    S(c(fr(1,-.3),0,90,1200,800),'g-open'); S(c(fr(3,-.3),290,400),'g-saved'); fi=fr(5,-.3); S(fi,'find'); S(c(fi,700,0,900,600),'g-find')
    S(fr(4,-.3),'other'); S(fr(6,2),'groups'); S(fr(7,-.6),'load'); S(fr(8,.25),'animal'); S(fr(9,-.3),'import')
    fo=fr(10,4.5); S(fo.crop((125,0,1475,900)).resize((1200,800),Image.LANCZOS),'focus')
    r=lambda im: im.crop((0,0,1600,900)).resize((1200,675),Image.LANCZOS)
    S(r(fo),'g-focus'); S(r(fr(9,-.3)),'g-import'); S(r(fr(11,-.3)),'g-stars'); S(r(Image.open(G+f'{l}-compare.jpg').convert('RGB')),'g-compare')
