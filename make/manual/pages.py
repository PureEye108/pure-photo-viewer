# makes the short guide and the full manual: web pages for pureeye.art and PDFs, English and Vietnamese
import re,json,html,os,shutil,markdown,subprocess as sp
from PIL import Image
D='/home/claude/ppv/docs/'; O='/home/claude/man/site/'; P='/home/claude/man/pdf/'; IMG='images/pure-photo-viewer-manual/'
for d in (O+IMG,P): os.makedirs(d,exist_ok=True)
import sys; sys.argv=['x']; src=open('/home/claude/site/gen.py',encoding='utf-8').read(); base=open('/mnt/user-data/uploads/main website/main website v7 by claude/software/pure-photo-viewer.html',encoding='utf-8').read(); basev=open('/mnt/user-data/uploads/main website/main website v7 by claude/software/pure-photo-viewer-vi.html',encoding='utf-8').read()
FR=json.loads(re.search(r'const T = (\{.*?\});?\n',base).group(1)); e=html.escape
V='https://pureeye108.github.io/pure-photo-viewer/video/'
def pic(name):   # web copy of a picture
    o=O+IMG+name+'.webp'; s=D+'img/'+name+'.jpg'
    if not os.path.exists(o) or os.path.getmtime(o)<os.path.getmtime(s): im=Image.open(s).convert('RGB'); im.thumbnail((1400,1400),Image.LANCZOS); im.save(o,quality=82)
    return Image.open(s).size
def fig(name,alt,cap='',cls=''):
    w,h=pic(name); return f'<figure class="{cls}"><img src="@{name}@" width="{w}" height="{h}" loading="lazy" alt="{e(alt)}">'+(f'<figcaption>{e(cap)}</figcaption>' if cap else '')+'</figure>'
KEY=r'(?:Ctrl(?:\+[^<]{1,12}| [+−])?|Shift\+\w|Shift|Enter|Esc|F\d{1,2}|[A-Z]|[0-9]|\+|−)'
def rich(s):
    h=markdown.markdown(s,extensions=['tables','sane_lists'])
    h=re.sub(rf'<strong>({KEY})</strong>',r'<kbd>\1</kbd>',h)
    h=re.sub(r'<td>((?:Ctrl\+|\d|X|T)[^<]*)</td>',r'<td><b>\1</b></td>',h)
    h=re.sub(r'<p><img alt="([^"]*)" src="img/([\w-]+)\.jpg" ?/?></p>',lambda m:fig(m[2],html.unescape(m[1]),html.unescape(m[1])),h)
    h=re.sub(r'<img alt="([^"]*)" src="img/([\w-]+)\.jpg" ?/?>',lambda m:fig(m[2],html.unescape(m[1])).replace('<figure class="">','').replace('</figure>',''),h)
    h=re.sub(r'(<figure class=")("><img src="@\w\w-d-)',r'\1dlg\2',h)
    return re.sub(r'<table>(?=\s*<thead>\s*<tr>\s*<th>(?:<img|Top|Left|Trên))','<table class="pics">',h)
def full(l):
    s=open(D+('manual.vi.md' if l=='vi' else 'manual.md'),encoding='utf-8').read(); s=s[s.index('## 1.'):]; parts=re.split(r'(?m)^## ',s)[1:]; toc=[]; out=[]
    for p in parts:
        t,b=p.split('\n',1); n,name=t.split('. ',1); toc.append(f'<li><a href="#s{n}">{e(name)}</a></li>'); out.append(f'<section id="s{n}"><h2><span>{n}</span> {e(name)}</h2>{rich(b.strip())}</section>')
    return '<ol class="toc">'+''.join(toc)+'</ol>',''.join(out)
X={'en':dict(short='Short guide',long='Full manual',st='Pure Photo Viewer: short guide',lt='Pure Photo Viewer: full manual',sl='Find the name of a bird first. The other things you need every day are below.',ll='All functions, step by step. The names of birds are in part 3.',pdf='Save as PDF',vid='Short video',vidl='Long video',back='← Pure Photo Viewer',cont='Contents',
  a='Find the name of a bird',b='The rest, in short',steps=[('Open the folder','Click the folder with your photos on the left, then a photo of a bird.','open'),('Press **N**','Or click *Animal name* at the top. The most likely name is the first one.','name'),('Click the name','The right name is saved with the photo.','saved'),('Find it again','Later, write the name in the search box at the top right.','find')],
  win='The window with the names',num=['**The names.** The number shows how sure the program is. Click the right one, or press **1** to **4**.','**Your country.** Choose it once. Then you see birds that live there.','**Download.** Birds are included. Click here once if you also want about 58,000 other animals, from deer to butterflies (365 MB).','**Not in the list?** Write a part of the name here and choose the bird.','**What is saved.** Vietnamese, English or Latin, as you like.'],
  tip='**A whole folder:** press **U** and choose *Birds*. You see one card for every kind of bird. *Write all names as keywords* saves them all. The names are good guesses, so check rare birds yourself.',
  cards=[('Is it sharp?','Press **Enter** for full screen, then **O**. The program finds the bird and tells you if it is in focus.','focus'),('Import from the card','Put in the memory card and say yes. The photos go into folders by year, month and bird.','import'),('Keep the best','Press **1** to **5** for stars. Click the stars at the top to see only the best.','stars'),('Compare','Choose two to four photos, then press **C**.','compare')],
  keyh=('Key','What it does'),keys=[('Enter','full screen; Esc goes back'),('N','name of the bird or animal'),('U','groups: birds, animals, people, similar shots'),('O','is it sharp?'),('1 to 5','stars; X rejects the photo'),('G','write your own keywords'),('C','compare two to four photos'),('E','edit: crop, light, text'),('Ctrl+E','open in Photoshop'),('Ctrl+Shift+K','copy a photo with its RAW, stars and edits'),('Ctrl + and Ctrl −','larger or smaller text; also the button Aa'),('F1','all keys')],
  first='**The first time:** unpack the zip, then double-click the program. If Windows warns you, click *More info*, then *Run anyway*. Choose your language and the size of the letters.',more='Everything else is in the full manual.',foot='Pure Photo Viewer 1.5 · pureeye.art'),
'vi':dict(short='Hướng dẫn ngắn',long='Hướng dẫn đầy đủ',st='Pure Photo Viewer: hướng dẫn ngắn',lt='Pure Photo Viewer: hướng dẫn đầy đủ',sl='Trước hết là cách tìm tên chim. Những việc khác cần dùng mỗi ngày nằm ở dưới.',ll='Mọi chức năng, từng bước một. Tên chim ở phần 3.',pdf='Tải bản PDF',vid='Video ngắn',vidl='Video dài',back='← Pure Photo Viewer',cont='Mục lục',
  a='Tìm tên loài chim',b='Những việc khác, nói ngắn gọn',steps=[('Mở thư mục','Bấm vào thư mục ảnh ở bên trái, rồi bấm vào một tấm ảnh chim.','open'),('Nhấn phím **N**','Hoặc bấm nút *Tên chim, thú* ở trên. Tên gần đúng nhất nằm đầu tiên.','name'),('Bấm vào tên đúng','Tên được lưu cùng ảnh.','saved'),('Tìm lại ảnh','Sau này, viết tên chim vào ô tìm kiếm ở góc trên bên phải.','find')],
  win='Cửa sổ tên loài',num=['**Các tên.** Con số cho biết phần mềm chắc đến đâu. Bấm vào tên đúng, hoặc nhấn phím **1** đến **4**.','**Quốc gia.** Chọn một lần. Phần mềm sẽ đưa ra những loài sống ở đó.','**Tải về.** Tên chim có sẵn. Bấm nút này một lần nếu bạn muốn có thêm khoảng 58.000 loài khác, từ nai đến bướm (365 MB).','**Không có trong danh sách?** Viết một phần tên vào đây rồi chọn loài chim.','**Tên được lưu.** Tiếng Việt, tiếng Anh hoặc Latin, tùy bạn.'],
  tip='**Cả thư mục cùng lúc:** nhấn **U** rồi chọn *Chim*. Mỗi loài hiện thành một thẻ. *Ghi tất cả tên thành từ khóa* sẽ lưu hết các tên. Tên chỉ là gợi ý, loài hiếm bạn hãy tự kiểm tra.',
  cards=[('Ảnh có nét không?','Nhấn **Enter** để xem toàn màn hình, rồi nhấn **O**. Phần mềm tìm con chim và cho biết có nét hay không.','focus'),('Nhập ảnh từ thẻ nhớ','Cắm thẻ nhớ rồi bấm đồng ý. Ảnh được chép vào thư mục theo năm, tháng và tên chim.','import'),('Giữ lại ảnh đẹp','Nhấn phím **1** đến **5** để chấm sao. Bấm vào các ngôi sao ở trên để chỉ xem ảnh đẹp nhất.','stars'),('So sánh','Chọn hai đến bốn ảnh, rồi nhấn **C**.','compare')],
  keyh=('Phím','Tác dụng'),keys=[('Enter','xem toàn màn hình; Esc để quay lại'),('N','tên loài chim hoặc thú'),('U','xem theo nhóm: chim, thú, người, ảnh giống nhau'),('O','ảnh có nét không?'),('1 đến 5','chấm sao; X để loại ảnh'),('G','viết từ khóa của bạn'),('C','so sánh hai đến bốn ảnh'),('E','chỉnh sửa: cắt ảnh, ánh sáng, chữ'),('Ctrl+E','mở bằng Photoshop'),('Ctrl+Shift+K','chép ảnh cùng tệp RAW, số sao và bản đã sửa'),('Ctrl + và Ctrl −','chữ to hơn hoặc nhỏ hơn; hoặc dùng nút Aa'),('F1','mọi phím tắt')],
  first='**Lần đầu mở:** giải nén tệp zip, rồi bấm đúp vào phần mềm. Nếu Windows cảnh báo, bấm *More info*, rồi *Run anyway*. Sau đó chọn ngôn ngữ và cỡ chữ.',more='Mọi chức năng khác có trong hướng dẫn đầy đủ.',foot='Pure Photo Viewer 1.5 · pureeye.art')}
DOT=[(99.5,14.8),(24,58.8),(38,70.2),(99.5,79.6),(62,86.2)]   # places of the numbers in the picture of the window, in percent
def r1(s): return re.sub(r'^<p>|</p>$','',rich(s))
def short(l):
    x=X[l]; st=''.join(f'<li><h3>{r1(t)}</h3><p>{r1(p)}</p>{fig(l+"-g-"+i,re.sub("[*]","",t))}</li>' for t,p,i in x['steps'])
    dots=''.join(f'<i style="left:{a}%;top:{b}%">{n+1}</i>' for n,(a,b) in enumerate(DOT)); w=fig(l+'-g-win',x['win'])
    nums=''.join(f'<li>{r1(n)}</li>' for n in x['num'])
    cards=''.join(f'<li>{fig(l+"-g-"+i,t)}<h3>{e(t)}</h3><p>{r1(p)}</p></li>' for t,p,i in x['cards'])
    keys=''.join(f'<tr><td><b>{e(a)}</b></td><td>{e(b)}</td></tr>' for a,b in x['keys'])
    return f'''<section id="birds"><h2>{e(x['a'])}</h2><ol class="steps">{st}</ol><div class="win"><div class="shot">{w}{dots}</div><ol class="nums">{nums}</ol></div><p class="tip">{r1(x['tip'])}</p><p class="tip first">{r1(x['first'])}</p></section>
<section id="rest"><h2>{e(x['b'])}</h2><ul class="cards">{cards}</ul><table class="keys"><thead><tr><th>{x['keyh'][0]}</th><th>{x['keyh'][1]}</th></tr></thead><tbody>{keys}</tbody></table></section>'''
COMMON='''.mn h2{text-wrap:balance}.mn figure{margin:0}.mn figure img{width:100%;height:auto;display:block}.mn kbd{font-family:inherit;font-size:.88em;font-weight:600;line-height:1.35;border:1px solid currentColor;border-radius:4px;padding:.12em .42em;white-space:nowrap;display:inline-block;break-inside:avoid}.mn ol.steps,.mn ul.cards,.mn ol.nums{list-style:none;margin:0;padding:0}.mn .steps{counter-reset:s}.mn .shot{position:relative}.mn .shot i{position:absolute;transform:translate(-50%,-50%);width:1.9em;height:1.9em;border-radius:50%;background:#e0a526;color:#171614;font:600 .95em/1.9em inherit;font-family:inherit;font-style:normal;text-align:center;box-shadow:0 0 0 2px #171614}.mn .nums{counter-reset:n}.mn .nums li{counter-increment:n;position:relative;padding-left:2.7em}.mn .nums li::before{content:counter(n);position:absolute;left:0;top:.05em;width:1.8em;height:1.8em;border-radius:50%;background:#e0a526;color:#171614;font-weight:600;line-height:1.8em;text-align:center}.mn table{border-collapse:collapse;width:100%}.mn th{text-align:left}.mn table.pics{table-layout:fixed}.mn table.pics thead{display:table-row-group}.mn table.pics td,.mn table.pics th{width:50%;vertical-align:top;font-weight:600}.mn table.pics img{width:100%;height:auto;display:block}.mn .tip+.tip{margin-top:.8rem}'''
WEB=COMMON+'''.mn{max-width:1080px;margin:0 auto;padding:1rem 1rem 4rem;font-size:1.06rem;line-height:1.65}.mn .back{color:var(--accent-color);font-weight:600;display:inline-block;padding:.6rem 0}.mn h1{font-size:clamp(2.2rem,5vw,3.3rem);line-height:1.1;font-family:var(--font-heading);margin:1.2rem 0 .7rem;text-wrap:balance}.mn .lead{color:var(--text-secondary);font-size:1.15rem;max-width:60ch}
.mn .bar{display:flex;flex-wrap:wrap;gap:.6rem;margin:1.5rem 0 1rem}.mn .bar a{border:1px solid var(--accent-color);color:var(--accent-color);font-weight:600;padding:.6rem 1rem;min-height:44px;display:inline-flex;align-items:center}.mn .bar a[aria-current]{background:var(--text-primary);border-color:var(--text-primary);color:#fff}.mn .bar a.pdf{background:var(--accent-color);color:#fff}
.mn section{border-top:1px solid var(--border-color);padding:2.6rem 0 1.2rem;margin-top:1.6rem;scroll-margin-top:1rem}.mn section h2{font-size:clamp(1.8rem,3.6vw,2.4rem);line-height:1.15;margin-bottom:1.3rem}.mn section h2 span{color:#a87410;margin-right:.35rem}.mn section h3{font-size:1.3rem;line-height:1.25;margin:.2rem 0 .3rem}.mn section>p{max-width:72ch;margin:0 0 1rem}.mn section>ul:not([class]),.mn section>ol:not([class]){max-width:72ch;margin:0 0 1.2rem;padding-left:1.4rem}.mn section>ul:not([class]) li,.mn section>ol:not([class]) li{margin-bottom:.5rem}
.mn figure img,.mn table img{border:1px solid var(--border-color);width:100%;height:auto;display:block}.mn section>figure{margin:1.2rem 0 1.8rem}.mn section>figure.dlg{max-width:640px}.mn figcaption{color:var(--text-secondary);font-size:.95rem;padding-top:.4rem}.mn section a{color:var(--accent-color);text-decoration:underline;text-underline-offset:3px}
.mn .steps{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:2rem 2.2rem}.mn .steps li{counter-increment:s;display:grid;grid-template-rows:subgrid;grid-row:span 3;gap:.3rem}.mn .steps h3::before{content:counter(s) ". ";color:#a87410}.mn .win{display:grid;grid-template-columns:minmax(0,1.25fr) minmax(0,1fr);gap:2.2rem;align-items:center;margin:2.6rem 0 1.6rem}.mn .nums li{margin-bottom:.9rem}
.mn .tip{background:#f4f1ea;padding:1.1rem 1.3rem;max-width:none!important;color:#2b2a27}.mn ul.cards{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:2rem 2.2rem;margin-bottom:2.6rem}.mn .cards h3{margin-top:.8rem}
.mn th{font-family:var(--font-heading);font-size:1.12rem;border-bottom:2px solid var(--text-primary);padding:.5rem 1rem .5rem 0}.mn td{border-bottom:1px solid var(--border-color);padding:.6rem 1rem .6rem 0;vertical-align:top}.mn table:not(.pics) td:first-child{width:34%}.mn table.pics{margin:1rem 0 1.6rem}.mn table.pics td,.mn table.pics th{border:0;padding:.3rem .5rem .3rem 0}.mn table:not(.pics){margin:0 0 1.6rem}.mn code{font-size:.92em;overflow-wrap:anywhere}
.mn .toc{columns:3 220px;padding-left:1.6rem;margin:1.6rem 0 0}.mn .toc li{padding:.28rem 0;break-inside:avoid}.mn .toc a{color:var(--accent-color)}.mn video{width:100%;aspect-ratio:16/9;background:#0f1012;display:block;margin-top:1.4rem}.mn a:focus-visible{outline:3px solid #e0a526;outline-offset:3px}
@media(max-width:760px){.mn .steps,.mn .cards,.mn .win{grid-template-columns:minmax(0,1fr)}.mn .steps li{display:block}.mn .steps figure{margin-top:.6rem}.mn .shot i{font-size:.72em}}'''
def page(kind,l):
    x=X[l]; vi=l=='vi'; long=kind=='manual'; suf='-vi' if vi else ''; slug=f'pure-photo-viewer-{kind}'; U='https://pureeye.art/software/'; t=x['lt'] if long else x['st']; lead=x['ll'] if long else x['sl']
    b=basev if vi else base; i=b.index('    <link rel="icon"'); st=b.index('    <style>'); links=b[i:st]; hd=b[b.index('<body>'):b.index('    <main')]; ft=b[b.index('    <footer'):b.index('</footer>')+9]
    toc,body=full(l) if long else ('',short(l)); body=re.sub(r'@([\w-]+)@',lambda m:IMG+m[1]+'.webp',body)
    bar=f'''<nav class="bar"><a href="pure-photo-viewer-guide{suf}.html"{'' if long else ' aria-current="page"'}>{e(x['short'])}</a><a href="pure-photo-viewer-manual{suf}.html"{' aria-current="page"' if long else ''}>{e(x['long'])}</a><a class="pdf" href="{slug}-{l}.pdf" target="_blank">{e(x['pdf'])}</a></nav>'''
    vid=f'''<video controls preload="none" poster="{IMG}{l}-g-{'names' if long else 'name'}.webp" src="{V}{'how-to' if long else 'short'}-{l}.mp4" aria-label="{e(x['vidl'] if long else x['vid'])}"></video>'''
    pic(l+'-g-name')
    if long: vid=vid.replace(f'{l}-g-names',f'{l}-names'); pic(l+'-names')
    end='' if long else f'<p class="lead"><a href="pure-photo-viewer-manual{suf}.html" style="color:var(--accent-color);text-decoration:underline">{e(x["more"])}</a></p>'
    sh={k:{a:FR[k][a] for a in('sub','foot','nav')} for k in FR}
    js=f'''const T = {json.dumps(sh,ensure_ascii=False)};
        const here = {json.dumps('vn' if vi else 'en')}, $ = id => document.getElementById(id);
        function shell(l) {{ const d = T[l]; $('logo-subtitle').textContent = d.sub; $('footer-text').textContent = d.foot; ["nav-galleries", "nav-all-photos", "nav-software", "nav-about", "nav-contact"].forEach((id, i) => {{ $(id).textContent = d.nav[i]; }}); document.querySelectorAll('.lang-btn').forEach(b => b.classList.toggle('active', b.dataset.lang === l)); }}
        document.querySelectorAll('.lang-btn').forEach(b => b.addEventListener('click', x => {{ const l = x.target.dataset.lang; SiteLang.set(l); sessionStorage.setItem('pure-photo-viewer-lang', l); if ((l === 'vn') !== (here === 'vn')) location.href = l === 'vn' ? '{slug}-vi.html' : '{slug}.html'; else shell(l); }})); // the manual exists in Vietnamese and English
        $('footer-year').textContent = new Date().getFullYear();
        if (here === 'vn') SiteLang.set('vn'); shell(here);'''
    out=f'''<!DOCTYPE html>
<html lang="{l}">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{e(t)} | Phùng Quang Hưng</title>
    <meta name="description" content="{e(lead)}">
    <link rel="canonical" href="{U}{slug}{suf}">
    <link rel="alternate" hreflang="en" href="{U}{slug}"><link rel="alternate" hreflang="vi" href="{U}{slug}-vi">
    <meta property="og:type" content="article"><meta property="og:url" content="{U}{slug}{suf}"><meta property="og:title" content="{e(t)}"><meta property="og:description" content="{e(lead)}">
    <meta property="og:image" content="{U}images/pure-photo-viewer-share-{l}.jpg"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta name="twitter:card" content="summary_large_image">
{links}    <style>{WEB}</style>
</head>
{hd}    <main class="site-main">
        <div class="mn"><a href="pure-photo-viewer{suf}.html" class="back">{x['back']}</a><h1>{e(t)}</h1><p class="lead">{e(lead)}</p>{bar}{vid}{toc}
{body}{end}</div>
    </main>

{ft}

    <script>
        {js}
    </script>
</body>
</html>
'''
    open(O+slug+suf+'.html','w',encoding='utf-8').write(out)
PDF=COMMON+f'''@font-face{{font-family:V;src:url(file://{D}font/BeVietnamPro-Regular.ttf)}}@font-face{{font-family:V;font-weight:600 700;src:url(file://{D}font/BeVietnamPro-SemiBold.ttf)}}
*{{box-sizing:border-box}}body{{font:10.5pt/1.5 V;color:#1b1d1f;margin:0}}h1,h2,h3,p{{margin:0}}.mn a{{color:#0d6e6c;text-decoration:none}}.head{{display:flex;gap:5mm;align-items:center;margin-bottom:5mm}}.head img{{width:15mm;height:15mm}}.head h1{{font-size:19pt;line-height:1.2;font-weight:600}}.head p{{color:#4e565b;margin-top:.6mm}}
h2{{font-size:15pt;line-height:1.25;font-weight:600;color:#0d6e6c;margin-bottom:3mm;break-after:avoid}}h2 span{{margin-right:1.5mm}}h3{{font-size:11pt;line-height:1.3;font-weight:600;break-after:avoid}}b,strong,th{{font-weight:600}}.mn figure img,.mn table img{{border:.3mm solid #c9ced1;border-radius:1mm}}
.mn .tip{{background:#e9f3f2;border-radius:1.5mm;padding:3mm 4mm}}.mn th{{border-bottom:.4mm solid #1b1d1f;padding:1mm 3mm 1mm 0}}.mn td{{border-bottom:.2mm solid #cfd4d7;padding:1.1mm 3mm 1.1mm 0;vertical-align:top}}.mn table.pics td,.mn table.pics th{{border:0;padding:1mm 1.5mm 1mm 0}}.mn tr{{break-inside:avoid}}.mn table.pics td img{{width:100%;height:auto;display:block}}.mn code{{font-size:9.5pt;overflow-wrap:anywhere}}'''
PS=PDF+'''.mn .steps{display:grid;grid-template-columns:repeat(4,1fr);gap:4mm}.mn .steps li{counter-increment:s;display:grid;grid-template-rows:subgrid;grid-row:span 3;gap:1mm;font-size:10.5pt;line-height:1.4}.mn .steps h3::before{content:counter(s) ". "}.mn .win{display:grid;grid-template-columns:104mm 1fr;gap:7mm;align-items:center;margin:9mm 0 8mm}.mn .nums li{margin-bottom:3mm;font-size:10.5pt;line-height:1.42}.mn .shot i{font-size:9pt}#rest{break-before:page}.mn .cards{display:grid;grid-template-columns:1fr 1fr;gap:4.5mm 6mm;margin-bottom:5mm}.mn .cards h3{margin-top:1.6mm}.mn .cards p{font-size:10pt;line-height:1.42}.mn .keys td:first-child{width:46mm}.mn .keys{margin:7mm 0 5mm}.mn .keys td{padding:.85mm 3mm .85mm 0}'''
PL=PDF+'''.mn section{margin-top:8mm}.mn section>p,.mn section>ul:not([class]),.mn section>ol{margin:0 0 3mm}.mn section>ul:not([class]),.mn section>ol:not([class]){padding-left:6mm}.mn section li{margin-bottom:1.2mm}.mn section>figure{margin:2.5mm auto 5mm;width:138mm;break-inside:avoid}.mn section>figure.dlg{width:104mm}.mn figcaption{font-size:9.5pt;color:#4e565b;padding-top:1mm}.mn table{margin-bottom:4mm}.mn table:not(.pics) td:first-child{width:46mm}.toc{columns:2;padding-left:7mm;margin:0;font-size:11pt}.toc li{padding:.9mm 0}.tocbox{background:#e9f3f2;border-radius:1.5mm;padding:4mm 5mm;margin-bottom:5mm}.tocbox h3{margin-bottom:2mm}'''
def pdf(pw,kind,l):
    x=X[l]; long=kind=='manual'; t=x['lt'] if long else x['st']; toc,body=full(l) if long else ('',short(l)); body=re.sub(r'@([\w-]+)@',lambda m:f'file://{D}img/{m[1]}.jpg',body).replace(' loading="lazy"','')
    h=f'''<!DOCTYPE html><html lang="{l}"><head><meta charset="utf-8"><title>{e(t)}</title><style>{PL if long else PS}</style></head><body class="mn"><div class="head"><img src="file:///home/claude/ppv/assets/icon-1024.png"><div><h1>{e(t)}</h1><p>{e(x['ll'] if long else x['sl'])}</p></div></div>{f'<div class="tocbox"><h3>{x["cont"]}</h3>{toc}</div>' if long else ''}{body}</body></html>'''
    f=P+f'{kind}-{l}.html'; open(f,'w',encoding='utf-8').write(h); g=pw.new_page(); g.goto('file://'+f); g.wait_for_timeout(500); o=O+f'pure-photo-viewer-{kind}-{l}.pdf'
    g.pdf(path=o,format='A4',print_background=True,tagged=True,outline=long,display_header_footer=True,header_template='<span></span>',footer_template=f'<div style="font:8.5pt sans-serif;color:#596166;width:100%;padding:0 16mm;display:flex;justify-content:space-between"><span>{x["foot"]}</span><span class="pageNumber"></span></div>',margin=dict(top='14mm',bottom='17mm',left='16mm',right='16mm')); g.close(); return o
if __name__=='__main__':
    from playwright.sync_api import sync_playwright
    with sync_playwright() as p:
        b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--allow-file-access-from-files'])
        for k in('guide','manual'):
            for l in('en','vi'): page(k,l); o=pdf(b,k,l); print(o,sp.check_output(f'pdfinfo "{o}" | grep Pages',shell=True,text=True).strip(),os.path.getsize(o)//1024,'KB')
