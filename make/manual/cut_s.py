import json,sys,subprocess as sp,os,wave
from PIL import Image,ImageDraw,ImageFont
L=sys.argv[1]; vi=L=='vi'; W=f'/home/claude/film2/short-{L}'; sys.argv=['film.py',L,'voice']
src=open('/home/claude/film2/film_s.py').read(); ns={}; a=src.index('S=['); b=src.index('import re\n'); exec('import collections\n'+src[a:b],collections_ns:=type('N',(dict,),{'__missing__':lambda s,k:'fn' if k[:2] in('s_','q_') else None if k=='N' else (_ for _ in ()).throw(KeyError(k))})()); S=collections_ns['S']
J=json.load(open(W+'/marks.json')); D=J['D']; M={i:(x,y,'raw.mkv') for i,x,y in J['marks']}
F='/home/claude/ppv/assets/'; fs=[f for f in os.listdir(F) if f.endswith('.ttf')]; reg=F+next(f for f in fs if 'Bold' not in f); bold=F+next(f for f in fs if 'Bold' in f)
def font(p,n): return ImageFont.truetype(p,n)
def lines(d,t,f,w):
    o=['']
    for x in t.split(): 
        q=(o[-1]+' '+x).strip()
        if d.textlength(q,font=f)<=w: o[-1]=q
        else: o.append(x)
    return o
BG=(15,16,18)
FF='ffmpeg -hide_banner -loglevel error -y'.split(); parts=[]
def card(i,big,small,out):
    im=Image.new('RGB',(1920,1080),BG); d=ImageDraw.Draw(im); lo=Image.open('/home/claude/ppv/assets/icon-1024.png').convert('RGBA').resize((330,330),Image.LANCZOS); im.paste(lo,(795,190),lo)
    f=font(bold,86); d.text((960,630),big,font=f,fill='white',anchor='mm'); f=font(reg,40)
    for n,l in enumerate(lines(d,small,f,1300)): d.text((960,745+n*58),l,font=f,fill=(190,200,204),anchor='mm')
    im.save(out)
srt=[]; t=0
def ts(x): return f'{int(x//3600):02}:{int(x//60)%60:02}:{int(x%60):02},{int(x%1*1000):03}'
for i,s in enumerate(S):
    text=s[2 if vi else 1]; o=f'{W}/p{i:02}.mp4'; au=f'{W}/v{i:02}.wav'
    if i in M: x,y,rw=M[i]; n=y-x
    else: n=D[i]+1.2
    common=['-r','25','-c:v','libx264','-preset','medium','-crf','21','-g','100','-pix_fmt','yuv420p','-c:a','aac','-b:a','160k','-ar','48000','-ac','2','-t',f'{n:.3f}',o]
    af=['-filter_complex']
    if i not in M:
        end=i>0; p=f'{W}/c{i}.png'; card(i,'Pure Photo Viewer','pureeye.art' if end else text.split('. ',1)[1],p)
        sp.run([*FF,'-loop','1','-i',p,'-i',au,'-filter_complex',f'[0:v]fade=t=in:st=0:d=0.5,fade=t=out:st={n-.5:.3f}:d=0.5[v];[1:a]adelay=400|400,apad[a]','-map','[v]','-map','[a]',*common],check=True)
    else:
        im=Image.new('RGB',(1920,1080),BG); d=ImageDraw.Draw(im); f=font(reg,34); x0=96; key=s[3]
        if key: g=font(bold,36); q=d.textlength(key,font=g); d.rounded_rectangle((96,993,96+q+44,1059),14,fill=(23,145,143)); d.text((118+q/2,1025),key,font=g,fill='white',anchor='mm'); x0=96+q+76
        ll=lines(d,text,f,1824-x0); assert len(ll)<=2,(i,ll)
        for n2,l in enumerate(ll): d.text((x0,1026+(n2-(len(ll)-1)/2)*44),l,font=f,fill=(235,238,240),anchor='lm')
        p=f'{W}/c{i}.png'; im.save(p)
        sp.run([*FF,'-loop','1','-framerate','25','-i',p,'-ss',f'{x:.3f}','-i',W+'/'+rw,'-i',au,'-filter_complex','[1:v]setpts=PTS-STARTPTS,scale=1728:972:flags=lanczos[s];[0:v][s]overlay=96:0:format=auto,setsar=1[v];[2:a]adelay=250|250,apad[a]','-map','[v]','-map','[a]',*common],check=True)
    srt.append(f'{len(srt)+1}\n{ts(t+.2)} --> {ts(t+n)}\n{text}\n'); parts.append(o); t+=float(sp.check_output(['ffprobe','-v','error','-show_entries','format=duration','-of','csv=p=0',o]))
open(W+'/list.txt','w').write(''.join(f"file '{p}'\n" for p in parts)); out=f'/home/claude/film2/short-{L}.mp4'
sp.run([*FF,'-f','concat','-safe','0','-i',W+'/list.txt','-c:v','copy','-af','loudnorm=I=-16:TP=-1.5,aresample=48000','-c:a','aac','-b:a','160k','-movflags','+faststart',out],check=True); open(f'/home/claude/film2/short-{L}.srt','w').write('\n'.join(srt)); print(out,round(t,1),os.path.getsize(out)//1024,'KB')
