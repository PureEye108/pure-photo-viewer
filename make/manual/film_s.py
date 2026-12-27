#!/usr/bin/env python3
# film.py en|vi : records the how-to video on a virtual screen, scene by scene, and adds voice and captions
import subprocess as sp, sys, time, os, json, wave, shutil, math
L=sys.argv[1]; vi=L=='vi'; PART='part' in sys.argv; W=f'/home/claude/film2/short-{L}'; PART or (shutil.rmtree(W,ignore_errors=True), os.makedirs(W))
E=dict(os.environ,DISPLAY=':78'); HOME='/home/photos'; FF='ffmpeg -hide_banner -loglevel error -y'.split()
def x(*a): sp.run(['xdotool',*map(str,a)],env=E,check=False)
pos=[800,500]
def m(X,Y,t=.55):
    n=max(2,int(t/.03)); a,b=pos
    for i in range(1,n+1):
        k=i/n; k=k*k*(3-2*k); x('mousemove',int(a+(X-a)*k),int(b+(Y-b)*k)); time.sleep(.02)
    pos[:]=[X,Y]
def c(X,Y,t=.55): m(X,Y,t); time.sleep(.12); x('click',1); time.sleep(.25)
def k(s,w=.5): x('key',s); time.sleep(w)
w=time.sleep; SL=1315 if vi else 1286
def drag(X,Y,X2,Y2,t=.8): m(X,Y); x('mousedown',1); w(.15); m(X2,Y2,t); w(.1); x('mouseup',1)
def wheel(b,n,g=.12):
    for _ in range(n): x('click',b); w(g)

P0,P1=("/tmp/cardstore/Camera card","/mnt/Camera card")
tile=lambda i:(390+182*i,770)
B=dict(zip("import groups full compare slide name edit open left right copy gcopy move delete convert rename sheet".split(),
 [98,172,260,344,416,510,594,664,726,780,836,920,1000,1056,1132,1200,1268] if vi else [90,146,216,290,368,462,534,600,664,720,780,850,920,976,1042,1106,1164]))
def btn(n,t=.55): c(B[n],78,t)
def app(folder,data):
    global APP
    APP=sp.Popen(['/tmp/only/pure-photo-viewer',folder],env=dict(E,HOME=HOME,PPV_DATA=data,LIBGL_ALWAYS_SOFTWARE='1',PPV_FETCH='http://127.0.0.1:8099/',no_proxy='127.0.0.1'),stdout=sp.DEVNULL,stderr=sp.DEVNULL); w(4.5)
    sp.run('xdotool search --name "Pure Photo Viewer" windowsize 1600 900 windowmove 0 0',shell=True,env=E); w(2.5)
def typ(t,g=.09):
    for ch in t: x('type',ch); w(g)
def end_left(n):
    k('End',.5)
    for _ in range(n): k('Left',.35)
def s_first(): w(1.2); c(*((694,402) if vi else (904,402)),1.0); w(1.2); c(744,556); w(1.8); c(632,556); w(1.2); m(800,664); w(.8)
def p_main(): APP.terminate(); w(.8); app(HOME+'/Nature 2026','/tmp/ppvfilm'); m(800,420,.2); k('Home')
def s_browse(): w(.8); m(140,166); w(.6); c(110,250) ; w(1.6); m(140,142); c(110,142); w(1.4); m(900,770); k('Home',.6); [k('Right',.7) for _ in range(5)]
def s_layout():
    for X in (1259,1291,1327,1395,1360): c(X,24,.4); w(1.25)
def s_rate(): m(1000,400); [k('Home',.4)]; k('Right',.6); k('5',1); k('Right',.4);k('Right',.6); k('4',.8); k('8',.9); k('Right',.4); k('x',1)
def s_filter(): c(774,127); w(2.2); c(774,127); w(.8)
def p_lake(): k('Home',.3); [k('Right',.25) for _ in range(9)]
def s_full(): k('Return',2); k('Right',1.3); wheel(4,1); w(1); wheel(4,1); w(1.0); m(760,520); x('mousedown',1); w(.8); m(560,430,1.0); w(.8); x('mouseup',1); w(.5)
def s_edges(): m(800,3); w(1.6); m(800,500,.4); m(2,480); w(1.6); m(800,500,.4); m(1597,480); w(1.8); m(800,500,.4); m(800,896); w(1.5); m(800,500,.4); w(.3)
def p_birds(): k('Escape',.8); c(110,250,.2); w(2.5); k('Home',.8); m(800,300,.2)
def s_focus(): k('Return',2); k('o',3); k('a',2.4); k('a',1.6)
def p_comp(): k('o',.3); k('o',.3); k('Escape',.8); c(110,142,.2); w(2); k('Home',.6)
def s_compare():
    c(*tile(2)); x('keydown','shift'); c(*tile(4)); x('keyup','shift'); w(.6); k('c',2); m(270,430)
    for _ in range(5): k('plus',.3)
    w(.5); drag(300,480,230,420); w(1.5)
def p_edit(): k('Escape',1); k('Home',.4); [k('Right',.25) for _ in range(9)]
def s_edit(): k('e',2.2); c(56,90); w(1.6); k('Escape',.6); c(56,152); w(.8); drag(*LIGHT,LIGHT[0]+50,LIGHT[1],.9); w(1.2); c(56,212); w(1.8); 
LIGHT=(150,470)
def p_raw(): k('Escape',.6); k('Escape',.6); k('Escape',.6); c(860,500,.2); w(.6); im('afteredit'); end_left(2); w(1); m(1000,300,.2)
def s_raw(): k('Return',2.2); k('d',3.5); k('d',1.2); k('5',1.6)
def p_card(): k('Escape',1); c(110,250,.2); w(2); k('Home',.6); m(1100,300,.2)
def s_card(): w(.6); os.rename(P0,P1); w(3.2); c(*((1142,111+0) if False else ((686,223) if vi else (652,223))),.8); w(2.2)
def s_import(): m(560,224,.5); w(.8); m(560,316,.5); w(1); m(660,436,.5); w(1.4); m(700,474,.5); w(1.6); m(600,576,.6); w(1.6); m(1130,768,.6); w(.6)
def p_names(): c(1130,768,.2); w(100)
def s_names(): m(700,330,.6); w(1.8); c(612,216,.6); w(1.6); wheel(5,2,.4); w(1); wheel(5,2,.4); w(.8); m(1146,796,.6); w(.8)
def p_done(): im('beforeimport'); c(1146,796,.2); w(5); im('imported')
def dbl(X,Y): m(X,Y); w(.3); x('click','--repeat',2,'--delay',90,1); w(.3)
def s_done(): w(1.2); dbl(808,270); w(2); dbl(440,270); w(3)
DONE=(1130,600)
def p_name(): k('Escape',.6); im('afterdone'); os.path.exists(P1) and os.rename(P1,P0); w(2); c(110,250,.2); w(2.5); k('Home',.6); m(1100,300,.2)
def s_name(): btn('name'); w(3.5); m(930,162+0,.5); w(1.4); m(930,284,.5); w(.8); c(930,250,.5); w(1.6)
def p_groups(): k('Escape',.5); btn('groups'); w(1); c(456 if not vi else 460,128,.2); w(70)
def s_groups(): m(406,320,.6); w(1); m(700,320,.8); w(1.2); c(606 if not vi else 610,128); w(3); m(406,320); w(1.5)
def p_keys(): btn('groups'); w(1); k('Home',.6); m(1100,300,.2)
def s_keys(): k('Right',.6); k('g',1.4); typ('Cuc Phuong'); w(.5); k('Return',1.2); k('Escape',.7); c(1476,74); typ('phuong'); w(1.8)
def p_gc(): k('ctrl+a',.2); k('BackSpace',.4); k('Escape',.6); c(110,142,.2); w(2); end_left(2); m(1000,300,.2); w(1)
def s_gc(): btn('gcopy'); w(4.2); m(700,400,.6); w(1.4)
def p_gc2(): im('gc')
def s_gc2(): c(700,*GC); w(4.5); m(700,420,.6); w(1.5)
GC=(572,) if vi else (580,)
def p_many(): im('gcdone'); k('Escape',.6); k('Escape',.6); k('Home',.5)
def s_many(): k('ctrl+a',.8); btn('convert'); w(3); k('Escape',.6); btn('rename'); w(2.6)
def p_slides(): k('Escape',.6); k('Home',.3); [k('Right',.25) for _ in range(9)]
def s_slides(): k('s',8)
def p_size(): k('Escape',1); m(1100,400,.2)
def s_size(): c(1530,24); w(1.6); c(1400+0,212); w(3.2); m(900,420,.5); k('ctrl+minus',.7); k('ctrl+minus',.7); k('ctrl+minus',.7); w(.6)
def s_keys1(): c(1576,24); w(2.6); k('Escape',.5); k('F1',3.4)
def p_end(): k('Escape',.6)
def im(n): sp.run(['import','-window','root',f'{W}/x-{n}.png'],env=E)
N=None

F=(800,631)
def q_a(): m(1100,500,.2)
def q_p(): k('n',9); k('Escape',.8); m(1100,300,.2)
def s_open(): w(.7); c(110,250,.8); w(2.2); c(390,770,.8); w(1.2)
def s_press(): btn('name',.8); w(3.2); m(930,238,.6); w(1); m(1130,238,.5); w(1)
def s_pick(): w(.6); c(900,238,.6); w(2.2)
def q_w(): im('picked'); k('Escape',.6); c(572,770,.2); w(.8); m(1100,300,.2); k('n',6)
def s_write(): c(*F,.7); w(.3); sp.run(['xdotool','type','--delay','260' if vi else '110','đớp ruồi' if vi else 'flycatcher'],env=E); w(2.6)
def q_f(): im('written'); k('Escape',.5); k('Escape',.6); w(.5); m(1100,300,.2)
def s_find(): c(1476,74,.7); typ('Chích chòe' if vi else 'shama',.13); w(2.4)
def q_g(): im('found'); k('ctrl+a',.3); k('BackSpace',.8); k('Escape',.6); btn('groups'); w(1); c(460 if vi else 456,128,.2); w(75); k('Escape',.5); im('groups'); k('u',1); k('u',.8) ; im('groups2')
def s_groups(): btn('groups',.7); w(1.6); m(406,320,.7); w(1.2); m(900,320,.9); w(1.6)
def q_n(): k('Escape',.8); im('back'); k('End',.6); k('Left',.6); m(1100,300,.2)
def s_animal(): k('n',2.6); c(565,573,.8); w(4.5)
def q_n2(): im('load'); w(45); im('ready')
def s_animal2(): m(930,238,.7); w(3)
def q_c(): k('Escape',.8); k('Home',.6); m(1100,300,.2)
def s_card(): w(.4); os.rename(P0,P1); w(3); c(*((686,223) if vi else (652,223)),.7); w(2); m(700,474,.7); w(1.2); m(600,576,.5); w(1)
def q_o(): im('import'); k('Escape',.8); os.path.exists(P1) and os.rename(P1,P0); w(2.5); k('Home',.6); m(800,300,.2)
def s_focus(): k('Return',1.8); k('o',3); k('a',2)
def q_r(): im('focus'); k('o',.3); k('o',.3); k('Escape',.8); c(110,142,.2); w(2); k('Home',.5); m(1000,400,.2)
def s_rate(): k('Right',.4); k('5',.9); k('Right',.4); k('Right',.4); k('4',.9); c(774,127,.6); w(2)
def q_s(): c(774,127,.2); w(.6); m(1100,400,.2)
def s_size(): c(1530,24,.7); w(1.3); c(1400,212,.5); w(2.6); k('F1',2)
S=[
(N,"Pure Photo Viewer. Which bird is it? See how to find its name.","Pure Photo Viewer. Đây là chim gì? Cách tìm tên chim bằng phần mềm này.","",N),
(s_open,"Click the folder with your photos on the left. Then click a photo of a bird.","Bấm vào thư mục ảnh ở bên trái. Rồi bấm vào một tấm ảnh chim.","",q_a),
(s_press,"Press N, or click Animal name. The most likely name is on top. The number shows how sure the program is.","Nhấn phím N, hoặc bấm nút Tên chim, thú. Tên gần đúng nhất nằm trên cùng. Con số cho biết phần mềm chắc đến đâu.","N",q_p),
(s_pick,"Click the right name. It is saved with the photo.","Bấm vào tên đúng. Tên được lưu cùng ảnh.","",N),
(s_write,"Is the right bird not in the list? Write a part of its name, and choose it.","Không thấy tên đúng? Viết một phần tên vào ô bên dưới, rồi chọn.","",q_w),
(s_find,"Later, write the name in the search box, and you find the photo again.","Sau này, viết tên chim vào ô tìm kiếm là thấy lại ảnh.","",q_f),
(s_groups,"Press U to see the whole folder sorted by bird.","Nhấn phím U để xem cả thư mục xếp theo từng loài chim.","U",q_g),
(s_animal,"For other animals, click Download once. The program gets the names by itself.","Với thú và loài khác, bấm Tải về một lần. Phần mềm tự tải tên về.","",q_n),
(s_animal2,"Then it also knows deer, monkeys, lizards and butterflies.","Sau đó phần mềm nhận được cả nai, khỉ, thằn lằn và bướm.","",q_n2),
(s_card,"Put in a memory card. The photos go into folders by year, month and bird.","Cắm thẻ nhớ vào. Ảnh được chép vào thư mục theo năm, tháng và tên chim.","",q_c),
(s_focus,"Is the bird sharp? Press Enter for full screen, then O.","Chim có nét không? Nhấn Enter để xem toàn màn hình, rồi nhấn phím O.","Enter   O",q_o),
(s_rate,"Give stars with the keys one to five. Click the stars at the top to see only the best photos.","Chấm sao bằng phím từ một đến năm. Bấm vào ngôi sao ở trên để chỉ xem ảnh đẹp nhất.","1–5",q_r),
(s_size,"The two letters at the top right make the text larger. F1 shows all keys.","Nút hai chữ A ở góc trên làm chữ to hơn. Phím F1 cho xem mọi phím tắt.","F1",q_s),
(N,"That is all you need to start. The long video shows everything. Enjoy your photos.","Vậy là đủ để bắt đầu. Video dài hướng dẫn mọi chức năng. Chúc bạn xem ảnh vui.","",N),
]
import re
def voice():
    from piper_tts import PiperVoice, SynthesisConfig
    v=PiperVoice.load('/home/claude/voice/'+('vi_VN-vais1000-medium.onnx' if vi else 'en_GB-cori-high.onnx')); D=[]
    for i,s in enumerate(S):
        t=s[2 if vi else 1]; 
        if vi: t=t.replace('RAW','ro').replace('High Efficiency','hai ép phi sần xi').replace('Nikon','ni con').replace('Enter','en tơ').replace('phím X','phím ích').replace('phím C','phím xê').replace('phím O','phím ô').replace('Phím A','Phím a').replace('Control và E','con trôn và e').replace('Photoshop','phô tô sóp').replace('phím N','phím en nờ').replace('phím U','phím u').replace('phím G','phím gờ').replace('JPEG','giây péc').replace('video','vi đi ô').replace('phím E','phím e').replace('phím D','phím đê').replace('phím S','phím ét').replace('Phím F1','Phím ép một').replace('Phím X','Phím ích').replace('Windows, Mac và Linux','uyn đâu, mác và li nút').replace('GitHub','ghít hớp').replace('Pure Photo Viewer','piu phô tô viu ơ')
        else: t=t.replace('RAW','raw')
        with wave.open(f'{W}/v{i:02}.wav','wb') as f: v.synthesize_wav(t,f,syn_config=SynthesisConfig(length_scale=1.06 if vi else 1.08))
        with wave.open(f'{W}/v{i:02}.wav') as f: D.append(f.getnframes()/f.getframerate())
    return D
D=json.load(open(W+'/marks.json'))['D'] if PART else voice(); print('voice',[round(d,1) for d in D],round(sum(D)))
if 'voice' in sys.argv: sys.exit()
if PART: sp.run(f'pkill -f "Xvfb [:]78"; mkdir -p /tmp/ppvfilm; rm -rf "{HOME}/Birds 2026" "{HOME}/Best of 2026"; mkdir -p "{HOME}/Best of 2026"; cp -rp /home/claude/film2/src/birds "{HOME}/Birds 2026"; cp /tmp/pf{int(vi)}/names-1.db* /tmp/ppvfilm/',shell=True)
else: sp.run(f'pkill -f "Xvfb [:]78"; pkill -f "tq/release/[p]ure"; rm -rf {HOME} /tmp/ppvfilm /tmp/ppvfirst; mkdir -p "{HOME}/Family" "{HOME}/Best of 2026" "{HOME}/Birds by name" /tmp/ppvfilm /tmp/ppvfirst; cp -r /home/claude/demo/keep "{HOME}/Nature 2026"; cp /tmp/ss.jpg "{HOME}/Nature 2026/Space station-Edit.jpg"; cp -rp /home/claude/film2/src/birds "{HOME}/Birds 2026"; cp /tmp/pf{int(vi)}/names-1.db* /tmp/ppvfilm/',shell=True)
if os.path.exists(P1): os.rename(P1,P0)
json.dump({"asked":True,"lang":int(vi),"facts":False,"thumb":200,"country":"VN","bird_words":3,"favs":[HOME+"/Nature 2026"],"targets":[HOME+"/Best of 2026"],"import":{"to":HOME+"/Birds by name","trip":"Cuc Phuong"},"slide_secs":2.4,"music":[]},open('/tmp/ppvfilm/settings.json','w'))
xv=sp.Popen(['Xvfb',':78','-screen','0','1600x900x24'],stdout=sp.DEVNULL,stderr=sp.DEVNULL); w(1.2); ob=sp.Popen(['openbox','--config-file','/home/claude/film/rc.xml'],env=E,stdout=sp.DEVNULL,stderr=sp.DEVNULL); w(.5)
app(HOME+'/Nature 2026','/tmp/ppvfilm')
rec=sp.Popen([*FF,'-f','x11grab','-draw_mouse','1','-framerate','25','-video_size','1600x900','-i',':78+0,0','-c:v','libx264','-preset','ultrafast','-crf','12',f'{W}/raw{2 if PART else ""}.mkv'],stdin=sp.PIPE,env=E); w(1.0)
t0=time.time(); marks=[]
for i,s in enumerate(S):
    if not s[0] or (PART and i<16): continue
    if s[4]: s[4]()
    a=time.time(); s[0](); 
    left=D[i]+.7-(time.time()-a)
    if left>0: w(left)
    marks.append((i,a-t0,time.time()-t0)); sp.run(['import','-window','root',f'{W}/end{i:02}.png'],env=E)
rec.communicate(b'q'); APP.terminate(); ob.terminate(); xv.terminate()
json.dump(dict(marks=marks,D=D),open(f'{W}/marks{2 if PART else ""}.json','w')); print(marks)
