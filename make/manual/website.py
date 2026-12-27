import json,re,html
SRC='/mnt/user-data/uploads/main website/main website v7 by claude/software/'
R='https://github.com/PureEye108/pure-photo-viewer'; V='1.5.0'; D=f'{R}/releases/download/v{V}/'; A=D+f'PurePhotoViewer-{V}-'
base=open(SRC+'file-rescue.html',encoding='utf-8').read(); FR=json.loads(re.search(r'const T = (\{.*?\});?\n',base).group(1))
T={
'en':dict(page='Pure Photo Viewer: free photo viewer that names the birds | Phùng Quang Hưng',h='See your photos. Keep the best.',p='A free photo viewer for people who come home with hundreds of pictures. It opens RAW files, finds the sharp ones, tells you the name of the bird, and copies your memory card into tidy folders. It works offline.',alt='Pure Photo Viewer with a large picture of a White-rumped Shama and the film strip below',
 fh='Is it sharp?',fp='Press O. The program finds the bird, the animal or the person in the picture and tells you if it is in focus. In a folder, one filter hides everything that is not.',
 nh='Which bird is it?',np='Press N. You get the most likely names in English, Vietnamese and Latin, for the country and the month of the photo. Click one, and it is saved with the photo. It also knows about 58,000 other animals: one click in the app gets them. The names are good guesses, so check rare ones yourself.',
 ih='From the card into named folders',ip='Put in the memory card and the program asks if you want to import. You look at the names first. Then the photos go into folders by year, month, bird and trip. Nothing on the card is changed.',
 gh='And for every day',g=[['Large text','Choose the size of letters and icons, up to 180 %. Easier for older eyes.'],['Group copy','A photo goes together with its RAW, JPEG, edited versions, stars and keywords.'],['Groups','The same bird, the same person, or similar shots, side by side.'],['Stars and Photoshop','Give stars that Lightroom can read. One key opens the photo in Photoshop.']],
 vh='Manual and videos',vp='The short ones show how to find the name of a bird, then the other basics. The long ones explain everything.',m1='Short guide',m2='Full manual',m3='Short guide, PDF',m4='Full manual, PDF',m5='Short video: the name of a bird',m6='Long video: every main function',
 k=[['Your photos stay with you','Everything runs on your own computer. There is no account, and nothing is uploaded. RAW files are never changed.'],['The first start','Your computer may warn you, because the program is not signed. Windows: More info, then Run anyway. Mac: System Settings, Privacy & Security, Open Anyway.'],['Languages','English, Vietnamese, French, Spanish and German. There is no version for phones.'],['Photos on this page','Birds and animals from Vietnam by russnamitz, finch_fanatic, zooillogix and dugald on iNaturalist, given to the public domain (CC0).']]),
'vn':dict(page='Pure Photo Viewer: phần mềm xem ảnh miễn phí, nhận tên loài chim | Phùng Quang Hưng',h='Xem ảnh. Giữ lại ảnh đẹp nhất.',p='Phần mềm xem ảnh miễn phí cho người hay đi chụp về với cả trăm tấm. Mở được ảnh RAW, tìm ra tấm nét, cho biết tên loài chim, và chép thẻ nhớ vào thư mục gọn gàng. Chạy không cần mạng.',alt='Pure Photo Viewer với ảnh lớn của chim chích chòe lửa và dải ảnh ở dưới',
 fh='Ảnh có nét không?',fp='Nhấn O. Phần mềm tìm con chim, con thú hoặc người trong ảnh, rồi cho biết có nét hay không. Trong thư mục, một bộ lọc sẽ ẩn hết những tấm không nét.',
 nh='Đây là chim gì?',np='Nhấn N. Bạn thấy những tên gần đúng nhất bằng tiếng Việt, tiếng Anh và tiếng Latin, theo nơi chụp và tháng chụp. Bấm vào một tên để lưu cùng ảnh. Phần mềm còn biết khoảng 58.000 loài khác: chỉ cần bấm một nút trong phần mềm để tải. Tên chỉ là gợi ý, loài hiếm bạn hãy tự kiểm tra.',
 ih='Từ thẻ nhớ vào thư mục có tên chim',ip='Cắm thẻ nhớ, phần mềm hỏi bạn có muốn nhập ảnh không. Bạn xem lại tên trước. Sau đó ảnh được chép vào thư mục theo năm, tháng, tên chim và chuyến đi. Không có gì trên thẻ bị thay đổi.',
 gh='Và để dùng mỗi ngày',g=[['Chữ lớn','Chọn cỡ chữ và biểu tượng, đến 180 %. Người lớn tuổi đọc dễ hơn.'],['Chép cả nhóm','Một ảnh đi cùng tệp RAW, JPEG, bản đã sửa, số sao và từ khóa.'],['Xem theo nhóm','Cùng loài chim, cùng một người, hoặc các ảnh giống nhau nằm cạnh nhau.'],['Chấm sao và Photoshop','Lightroom đọc được số sao bạn chấm. Một phím để mở ảnh bằng Photoshop.']],
 vh='Hướng dẫn và video',vp='Bản ngắn chỉ cách tìm tên chim, rồi đến những việc cơ bản khác. Bản dài giải thích mọi chức năng.',m1='Hướng dẫn ngắn',m2='Hướng dẫn đầy đủ',m3='Bản ngắn, PDF',m4='Bản đầy đủ, PDF',m5='Video ngắn: tìm tên chim',m6='Video dài: mọi chức năng chính',
 k=[['Ảnh ở lại trên máy bạn','Mọi thứ chạy ngay trên máy của bạn. Không cần tài khoản, không có gì bị tải lên. Tệp RAW không bao giờ bị thay đổi.'],['Lần đầu mở','Máy có thể cảnh báo vì phần mềm chưa có chữ ký số. Windows: More info, rồi Run anyway. Mac: System Settings, Privacy & Security, Open Anyway.'],['Ngôn ngữ','Tiếng Việt, Anh, Pháp, Tây Ban Nha và Đức. Không có bản cho điện thoại.'],['Ảnh trên trang này','Chim và thú ở Việt Nam của russnamitz, finch_fanatic, zooillogix và dugald trên iNaturalist, tặng cho mọi người dùng tự do (CC0).']]),
'es':dict(page='Pure Photo Viewer: visor de fotos gratis que nombra las aves | Phùng Quang Hưng',h='Mira tus fotos. Quédate con las mejores.',p='Un visor de fotos gratis para quien vuelve a casa con cientos de imágenes. Abre archivos RAW, encuentra las fotos nítidas, te dice el nombre del ave y copia tu tarjeta en carpetas ordenadas. Funciona sin conexión.',alt='Pure Photo Viewer con una foto grande de un shama y la tira de fotos debajo',
 fh='¿Está nítida?',fp='Pulsa O. El programa encuentra el ave, el animal o la persona y te dice si está enfocada. En una carpeta, un filtro oculta todo lo demás.',
 nh='¿Qué ave es?',np='Pulsa N. Verás los nombres más probables en inglés, vietnamita y latín, según el país y el mes de la foto. Haz clic en uno y se guarda con la foto. También conoce unos 58.000 animales más: un clic en el programa los descarga. Son buenas suposiciones: comprueba tú mismo las especies raras.',
 ih='De la tarjeta a carpetas con nombre',ip='Pon la tarjeta y el programa pregunta si quieres importar. Primero revisas los nombres. Después las fotos van a carpetas por año, mes, ave y viaje. En la tarjeta no cambia nada.',
 gh='Y para cada día',g=[['Letra grande','Elige el tamaño de letras e iconos, hasta el 180 %.'],['Copia en grupo','La foto va junto con su RAW, JPEG, versiones editadas, estrellas y palabras clave.'],['Grupos','La misma ave, la misma persona o fotos parecidas, una al lado de otra.'],['Estrellas y Photoshop','Lightroom lee tus estrellas. Una tecla abre la foto en Photoshop.']],
 vh='Manual y vídeos',vp='Los cortos enseñan a encontrar el nombre de un ave y lo básico. Los largos lo explican todo. Están en inglés y vietnamita.',m1='Guía corta',m2='Manual completo',m3='Guía corta, PDF',m4='Manual completo, PDF',m5='Vídeo corto: el nombre de un ave',m6='Vídeo largo: todas las funciones',
 k=[['Tus fotos se quedan contigo','Todo funciona en tu ordenador. No hay cuenta y no se sube nada. Los archivos RAW no cambian nunca.'],['El primer inicio','El ordenador puede avisarte porque el programa no está firmado. Windows: More info y luego Run anyway. Mac: System Settings, Privacy & Security, Open Anyway.'],['Idiomas','Inglés, vietnamita, francés, español y alemán. No hay versión para móviles.'],['Fotos de esta página','Aves y animales de Vietnam de russnamitz, finch_fanatic, zooillogix y dugald en iNaturalist, de dominio público (CC0).']]),
'zh':dict(page='Pure Photo Viewer：能认出鸟名的免费看图软件 | Phùng Quang Hưng',h='看照片，留下最好的。',p='适合一次拍回几百张照片的人的免费看图软件。能打开 RAW 文件，找出清晰的照片，告诉你鸟的名字，并把存储卡里的照片整理到文件夹。离线使用。',alt='Pure Photo Viewer：上方是大图，下方是胶片条',
 fh='照片清晰吗？',fp='按 O 键，软件会找到照片里的鸟、动物或人，并告诉你是否对上焦。在文件夹里，一个筛选就能隐藏不清晰的照片。',
 nh='这是什么鸟？',np='按 N 键，软件会根据拍摄国家和月份，给出最可能的英文名、越南文名和拉丁学名。点一下，名字就和照片一起保存。它还认识约 58,000 种其他动物，在软件里点一下即可下载。名字只是推测，稀有种类请自己核对。',
 ih='从存储卡到有名字的文件夹',ip='插入存储卡，软件会问你是否导入。你先核对名字，然后照片按年、月、鸟名和行程放进文件夹。卡上的内容不会改变。',
 gh='日常使用',g=[['大字体','文字和图标最大可放大到 180 %，长辈看得更清楚。'],['成组复制','照片连同 RAW、JPEG、修改版、星级和关键词一起复制。'],['分组','同一种鸟、同一个人或相似的照片放在一起。'],['星级和 Photoshop','Lightroom 能读取你打的星级。按一个键就能用 Photoshop 打开照片。']],
 vh='使用手册和视频',vp='短版先教你查鸟名，再讲其他基本操作。长版讲解全部功能。有英文和越南文。',m1='简短指南',m2='完整手册',m3='简短指南 PDF',m4='完整手册 PDF',m5='短视频：查鸟名',m6='长视频：全部主要功能',
 k=[['照片留在你的电脑里','一切都在你自己的电脑上运行，不需要账号，也不会上传任何内容。RAW 文件不会被改动。'],['第一次打开','软件没有签名，电脑可能会提醒你。Windows：点 More info，再点 Run anyway。Mac：System Settings、Privacy & Security、Open Anyway。'],['语言','软件界面有英语、越南语、法语、西班牙语和德语，暂时没有中文界面，也没有手机版。'],['本页照片','越南的鸟类和动物，由 iNaturalist 用户 russnamitz、finch_fanatic、zooillogix 和 dugald 拍摄并放入公有领域（CC0）。']])}
for l in T:
    for k in ('back','dl','see','git','sub','foot','nav'): T[l][k]=FR[l][k]
e=html.escape
MAN=lambda v: [f'pure-photo-viewer-{k}{"-vi" if v=="vi" else ""}.html' for k in ('guide','manual')]+[f'pure-photo-viewer-{k}-{v}.pdf' for k in ('guide','manual')]
def page(l):
    t=T[l]; v='vi' if l=='vn' else 'en'; slug='pure-photo-viewer'+('-vi' if l=='vn' else ''); U='https://pureeye.art/software/'
    og={'en':'Pure Photo Viewer: see your photos, keep the best','vn':'Pure Photo Viewer: xem ảnh, giữ lại ảnh đẹp nhất'}[l]
    head=f'''<!DOCTYPE html>
<html lang="{'vi' if l=='vn' else 'en'}">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title id="page-title">{e(t['page'])}</title>
    <meta name="description" content="{e(t['p'])}">
    <link rel="canonical" href="{U}{slug}">
    <link rel="alternate" hreflang="en" href="{U}pure-photo-viewer"><link rel="alternate" hreflang="vi" href="{U}pure-photo-viewer-vi">
    <meta property="og:type" content="website">
    <meta property="og:url" content="{U}{slug}">
    <meta property="og:title" content="{e(og)}">
    <meta property="og:description" content="{e(t['p'])}">
    <meta property="og:image" content="{U}images/pure-photo-viewer-share-{v}.jpg">
    <meta property="og:image:width" content="1200"><meta property="og:image:height" content="630">
    <meta name="twitter:card" content="summary_large_image">
'''
    s=base; s=head+s[s.index('    <link rel="icon"'):]
    s=s.replace("        @media(max-width:768px){.site-main",'''        .fr-two{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:1.6rem 3rem;align-items:center}.fr-two h3{font-size:clamp(1.9rem,3.6vw,2.5rem);line-height:1.12;margin-bottom:1rem}.fr-two p,.fr-vid p{color:var(--text-secondary)}
        .fr-two img,.fr-vid video{width:100%;height:auto;display:block;border:1px solid var(--border-color)}.fr-vid video{margin-top:1rem;aspect-ratio:16/9;background:#0f1012}
        .fr-v2{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:1.4rem 2.4rem}.fr-v2 figure{margin:0}.fr-v2 figcaption{padding-top:.5rem;font-weight:600}
        @media(max-width:900px){.fr-v2{grid-template-columns:minmax(0,1fr)}.fr-two{grid-template-columns:minmax(0,1fr)}.fr-two img{order:2}}
        @media(max-width:768px){.site-main''',1)
    a=s.index('        <div class="fr">'); b=s.index('    </main>')
    two=lambda i,k,n: f'''        <section class="fr-two">{'<img data-i="'+i+'" src="images/pure-photo-viewer-'+i+'-'+v+'.webp" width="1200" height="675" loading="lazy" alt="">' if n else ''}<div><h3 data-k="{k}h">{e(t[k+'h'])}</h3><p data-k="{k}p">{e(t[k+'p'])}</p></div>{'' if n else '<img data-i="'+i+'" src="images/pure-photo-viewer-'+i+'-'+v+'.webp" width="1200" height="675" loading="lazy" alt="">'}</section>\n'''
    know=lambda k,i: f'<div class="fr-kn" id="{i}">'+''.join(f'<div><h4>{e(x)}</h4><p>{e(y)}</p></div>' for x,y in t[k])+'</div>'
    dl=''.join(f'<a href="{A+f}">{n}</a>' for n,f in (('Windows','windows-x64.zip'),('Windows ARM','windows-arm64.zip'),('Mac, Apple M1+','macos-apple.dmg'),('Mac, Intel','macos-intel.dmg'),('Linux','linux-x64.AppImage'),('Linux ARM','linux-arm64.AppImage')))
    man=''.join(f'<a href="{u}" data-m="{n}" data-k="m{n+1}">{e(t[f"m{n+1}"])}</a>' for n,u in enumerate(MAN(v)))
    main=f'''        <div class="fr">
        <a href="index.html" class="back" data-k="back">{e(t['back'])}</a>
        <div class="fr-top">
            <div>
                <h2 data-k="h">{e(t['h'])}</h2>
                <p class="lead" data-k="p">{e(t['p'])}</p>
                <h4 data-k="dl">{e(t['dl'])}</h4>
                <div class="fr-dl">{dl}</div>
                <p class="fr-links"><a id="more" href="https://pureeye108.github.io/pure-photo-viewer/{'vi.html' if v=='vi' else ''}" target="_blank" rel="noopener" data-k="see">{e(t['see'])}</a><a href="#manual" data-k="vh">{e(t['vh'])}</a><a href="{R}" target="_blank" rel="noopener" data-k="git">{e(t['git'])}</a></p>
            </div>
            <img id="shot" data-i="main" src="images/pure-photo-viewer-main-{v}.webp" width="1200" height="675" alt="{e(t['alt'])}">
        </div>
{two('name','n',0)}{two('import','i',1)}{two('focus','f',0)}        <section class="fr-vid" id="manual"><h3 data-k="vh">{e(t['vh'])}</h3><p data-k="vp">{e(t['vp'])}</p><div class="fr-dl" id="man">{man}</div><div class="fr-v2"><figure><video id="vids" controls preload="none" poster="images/pure-photo-viewer-poster-{v}.webp" src="https://pureeye108.github.io/pure-photo-viewer/video/short-{v}.mp4"></video><figcaption data-k="m5">{e(t['m5'])}</figcaption></figure><figure><video id="vid" controls preload="none" poster="images/pure-photo-viewer-import-{v}.webp" src="https://pureeye108.github.io/pure-photo-viewer/video/how-to-{v}.mp4"></video><figcaption data-k="m6">{e(t['m6'])}</figcaption></figure></div></section>
        <section><h3 data-k="gh">{e(t['gh'])}</h3>{know('g','day')}</section>
        <section>{know('k','know')}</section>
        </div>
'''
    s=s[:a]+main+s[b:]
    s=s.replace('        .fr .fr-know{border-top:0;','        .fr-kn{').replace("        .fr .fr-know h3{font-size:1.4rem;margin-bottom:.4rem}","        .fr-kn p{color:var(--text-secondary)}.fr .fr-kn h4{margin-bottom:.3rem}")
    s=re.sub(r'const T = \{.*?\};?\n',lambda m:'const T = '+json.dumps(T,ensure_ascii=False)+';\n',s,count=1)
    a=s.index("            [['steps', 's']"); b=s.index("            document.querySelectorAll('.lang-btn').forEach(b => b.classList")
    s=s[:a]+'''            [['day', 'g'], ['know', 'k']].forEach(([id, k]) => [...$(id).children].forEach((x, i) => { x.children[0].textContent = d[k][i][0]; x.children[1].textContent = d[k][i][1]; }));
            document.querySelectorAll('[data-i]').forEach(x => { const s = 'images/pure-photo-viewer-' + x.dataset.i + '-' + v + '.webp'; if (x.getAttribute('src') !== s) x.src = s; });
            $('shot').alt = d.alt;
            const m = 'https://pureeye108.github.io/pure-photo-viewer/video/how-to-' + v + '.mp4'; if ($('vid').src !== m) { $('vid').src = m; $('vid').poster = 'images/pure-photo-viewer-import-' + v + '.webp'; $('vids').src = m.replace('how-to-', 'short-'); $('vids').poster = 'images/pure-photo-viewer-poster-' + v + '.webp'; }
            const w = v === 'vi' ? '-vi.html' : '.html'; ['guide' + w, 'manual' + w, 'guide-' + v + '.pdf', 'manual-' + v + '.pdf'].forEach((x, i) => { document.querySelector('[data-m="' + i + '"]').href = 'pure-photo-viewer-' + x; });
            $('more').href = 'https://pureeye108.github.io/pure-photo-viewer/' + (v === 'vi' ? 'vi.html' : '');
'''+s[b:]
    if l=='vn':
        vb=open(SRC+'file-rescue-vi.html',encoding='utf-8').read(); h0=vb[vb.index('<body>'):vb.index('    <main')]; s=s[:s.index('<body>')]+h0+s[s.index('    <main'):]
        f0=vb[vb.index('    <footer'):vb.index('</footer>')]; s=s[:s.index('    <footer')]+f0+s[s.index('</footer>'):]
        i=vb.index("        document.querySelectorAll('.lang-btn').forEach(b => b.addEventListener"); j=vb.index('</script>',i); i2=s.index("        document.querySelectorAll('.lang-btn').forEach(b => b.addEventListener"); s=s[:i2]+vb[i:j].replace('file-rescue-lang','pure-photo-viewer-lang')+s[s.index('</script>',i2):]
    assert 'file-rescue' not in s.lower().replace('content.',''), re.findall(r'.{40}file-rescue.{20}',s)
    open(slug+'.html','w',encoding='utf-8').write(s)
page('en'); page('vn')
CARD='''            <!-- Pure Photo Viewer -->
            <a href="pure-photo-viewer.html" class="app-box">
                <div class="app-box-icon"><img src="images/logos/pure-photo-viewer.svg" alt="" width="56" height="56" style="display:block;border-radius:13px"></div>
                <span class="app-box-tag" id="ppv-tag">Photo Viewer</span>
                <h3 class="app-box-name" id="ppv-title">Pure Photo Viewer</h3>
                <p class="app-box-desc" id="ppv-desc">@</p>
                <div class="app-box-footer">
                    <div class="app-box-pills">
                        <span class="app-pill">Windows</span>
                        <span class="app-pill">macOS</span>
                        <span class="app-pill">Linux</span>
                        <span class="app-pill">MIT</span>
                    </div>
                    <span class="app-box-arrow">→</span>
                </div>
            </a>

'''
C={'en':("Photo Viewer","Look through hundreds of photos and RAW files, find the sharp ones, get the names of the birds, and import your memory card. Offline."),'vn':("Xem Ảnh","Xem hàng trăm ảnh và file RAW, tìm tấm nét, biết tên loài chim, và chép ảnh từ thẻ nhớ. Không cần mạng."),'es':("Visor de fotos","Repasa cientos de fotos y archivos RAW, encuentra las nítidas, averigua el nombre de las aves e importa tu tarjeta. Sin conexión."),'zh':("看图软件","浏览上百张照片和 RAW 文件，找出清晰的，认出鸟名，并导入存储卡。离线使用。")}
def index(src,dst):
    s=open(src,encoding='utf-8').read(); assert 'ppv-title' not in s
    s=s.replace('            <!-- File Rescue -->',CARD.replace('@',C['en'][1])+'            <!-- File Rescue -->',1)
    a='        content.en.frs = '; assert s.count(a)==1
    s=s.replace(a,''.join(f"        content.{l}.ppv = "+json.dumps(dict(tag=x,title='Pure Photo Viewer',desc=y),ensure_ascii=False)+';\n' for l,(x,y) in C.items())+a)
    print([l for l in s.split('\n') if "'frs'" in l]); s=s.replace("'frs'","'ppv', 'frs'"); open(dst,'w',encoding='utf-8').write(s)

