# puts docs/manual*.md into a new order with a full part about bird names (run once)
import re,subprocess as sp
D='/home/claude/ppv/docs/'
START={'en':'''## 1. Start

Download the program from [pureeye.art](https://pureeye.art/software/pure-photo-viewer) or from [GitHub](https://github.com/PureEye108/pure-photo-viewer/releases/latest). It is free and does not need to be installed.

- **Windows**: unpack the zip into a folder that will stay there, then double-click *Pure Photo Viewer*. Leave the file `bird-names.ppv` beside the program: it holds the names of the birds. If Windows warns you, click *More info*, then *Run anyway*. The warning comes because the program is not signed.
- **Mac**: open the dmg file and drag the program to *Applications*. If the Mac warns you, open *System Settings, Privacy & Security* and click *Open Anyway*.
- **Linux**: allow the AppImage file to run (right-click, Properties), then double-click it.

The first time, choose your language and the size of the letters. Both can be changed later: the language in *Settings* (the wheel at the top right) or in the menu *Help*, the size with the button **Aa**.
''','vi':'''## 1. Bắt đầu

Tải phần mềm ở [pureeye.art](https://pureeye.art/software/pure-photo-viewer-vi) hoặc ở [GitHub](https://github.com/PureEye108/pure-photo-viewer/releases/latest). Phần mềm miễn phí và không cần cài đặt.

- **Windows**: giải nén tệp zip vào một thư mục cố định, rồi bấm đúp vào *Pure Photo Viewer*. Hãy để tệp `bird-names.ppv` cạnh phần mềm: đó là tệp chứa tên các loài chim. Nếu Windows cảnh báo, bấm *More info*, rồi *Run anyway*. Có cảnh báo vì phần mềm chưa có chữ ký số.
- **Mac**: mở tệp dmg và kéo phần mềm vào *Applications*. Nếu Mac cảnh báo, mở *System Settings, Privacy & Security* rồi bấm *Open Anyway*.
- **Linux**: cho phép tệp AppImage được chạy (bấm chuột phải, Properties), rồi bấm đúp.

Lần đầu mở, hãy chọn ngôn ngữ và cỡ chữ. Sau này vẫn đổi được: ngôn ngữ trong *Cài đặt* (bánh răng ở góc trên bên phải) hoặc trong menu *Trợ giúp*, cỡ chữ bằng nút **Aa**.
'''}
BIRD={'en':'''## 3. Find the name of a bird

1. **Click the photo** of the bird. The bird should be easy to see.
2. **Press N**, or click *Animal name* in the bar at the top. After a few seconds you see up to four names. The most likely one is on top, and the number shows how sure the program is.
3. **Click the right name**, or press **1** to **4**. The name is saved with the photo as a keyword, in English and Vietnamese. Tick *Latin* if you want that name too.
4. **Find the photo again**: write the name, or a part of it, in the search box at the top right.

![Names of a bird](img/en-d-name.jpg)

**The right name is not in the list.** Write a part of the name in the line below, for example *flycatcher*, and click the bird you mean.

![Write a part of the name](img/en-d-other.jpg)

**The country.** Choose it once under the picture. The program then shows birds that live there, and it also uses the month of the photo.

**Not sure?** *Photos of this animal* opens pictures of the bird in your web browser, so you can compare. *Google Lens* copies the bird and opens Google: only then something leaves your computer.

**Many photos.** Choose them first (**Ctrl** and click), then press **N**: every chosen photo gets the name. To name a whole folder, press **U**, choose *Birds* and click *Write all names as keywords*. Look through the groups first.

![Find a photo by the name of the bird](img/en-find.jpg)

**Other animals.** The program also knows about 58,000 mammals, reptiles, frogs, fish and insects. Their names are a large file (365 MB), so you get it only if you want it: click *Download* in this window. You can go on working meanwhile, stop, and continue later. The same button is in *Groups, Other animals*, in the import window and in the settings. After that, everything works without the internet. If an animal is taken for a bird, click *Other animal*.

| ![Download the names of other animals](img/en-d-load.jpg) | ![The name of a butterfly](img/en-d-animal.jpg) |
|---|---|

**How sure are the names?** They are good guesses, not proof. Common birds in clear photos are usually right. Young birds, small waders and birds in flight are often wrong. For other animals the first name was right in 7 of 10 difficult test photos; insects are the hardest. Check rare ones yourself.
''','vi':'''## 3. Tìm tên loài chim

1. **Bấm vào ảnh** có con chim. Con chim nên nhìn thấy rõ.
2. **Nhấn N**, hoặc bấm nút *Tên chim, thú* trên thanh công cụ. Sau vài giây bạn thấy tối đa bốn cái tên. Tên gần đúng nhất nằm trên cùng, con số cho biết phần mềm chắc đến đâu.
3. **Bấm vào tên đúng**, hoặc nhấn phím **1** đến **4**. Tên được lưu cùng ảnh thành từ khóa, bằng tiếng Việt và tiếng Anh. Đánh dấu ô *Latin* nếu bạn muốn có cả tên Latin.
4. **Tìm lại ảnh**: viết tên chim, hoặc một phần tên, vào ô tìm kiếm ở góc trên bên phải.

![Tên loài chim](img/vi-d-name.jpg)

**Không có tên đúng trong danh sách.** Viết một phần tên vào ô bên dưới, ví dụ *đớp ruồi*, rồi bấm vào loài bạn muốn chọn.

![Viết một phần tên](img/vi-d-other.jpg)

**Quốc gia.** Chọn một lần ở dưới ảnh. Phần mềm sẽ đưa ra những loài sống ở nơi đó, và còn dựa vào tháng chụp ảnh.

**Chưa chắc?** *Ảnh của loài này* mở ảnh của loài chim đó trong trình duyệt web để bạn so sánh. *Google Lens* sao chép hình con chim và mở Google: chỉ khi đó mới có dữ liệu rời khỏi máy bạn.

**Nhiều ảnh cùng lúc.** Chọn các ảnh trước (giữ **Ctrl** rồi bấm), sau đó nhấn **N**: mọi ảnh đang chọn đều nhận tên. Để đặt tên cho cả thư mục, nhấn **U**, chọn *Chim* rồi bấm *Ghi tất cả tên thành từ khóa*. Hãy xem lại các nhóm trước.

![Tìm ảnh theo tên chim](img/vi-find.jpg)

**Thú và loài khác.** Phần mềm còn biết khoảng 58.000 loài thú, bò sát, ếch nhái, cá và côn trùng. Tên của chúng nằm trong một tệp lớn (365 MB), nên bạn chỉ tải nếu cần: bấm *Tải về* ngay trong cửa sổ này. Trong lúc tải, bạn cứ dùng phần mềm, có thể dừng và tải tiếp sau. Nút này cũng có trong *Nhóm ảnh, Thú và loài khác*, trong cửa sổ nhập ảnh và trong cài đặt. Tải xong thì dùng được khi không có mạng. Nếu phần mềm nhầm thú thành chim, bấm *Loài khác*.

| ![Tải tên thú và loài khác](img/vi-d-load.jpg) | ![Tên một loài bướm](img/vi-d-animal.jpg) |
|---|---|

**Tên có chắc đúng không?** Tên chỉ là gợi ý, không phải bằng chứng. Loài phổ biến trong ảnh rõ thường đúng. Chim non, chim choắt nhỏ và chim đang bay hay bị nhầm. Với loài khác, tên đầu tiên đúng ở 7 trên 10 ảnh thử khó; côn trùng là khó nhất. Loài hiếm bạn hãy tự kiểm tra.
'''}
def pair(a,b,l):
    t=('Convert','Rename') if l=='en' else ('Chuyển đổi','Đổi tên'); return a+'\n'+b+f'\n| ![{t[0]}](img/{l}-convert.jpg) | ![{t[1]}](img/{l}-rename.jpg) |\n|---|---|\n\n'
H={'en':['The folder view','Groups','Import from the camera','Is it sharp? The focus check','Stars, labels and keywords','Full screen','Compare','RAW files','Edit, and Photoshop','Many pictures at once','Group copy','Slide show','Large text, settings and keys','If something goes wrong'],
'vi':['Màn hình thư mục','Xem theo nhóm','Nhập ảnh từ máy ảnh','Ảnh có nét không? Kiểm tra nét','Chấm sao, nhãn màu và từ khóa','Xem toàn màn hình','So sánh','Ảnh RAW','Chỉnh sửa và Photoshop','Nhiều ảnh cùng lúc','Chép cả nhóm','Trình chiếu','Chữ lớn, cài đặt và phím tắt','Khi có trục trặc']}
for l,f in (('en','manual.md'),('vi','manual.vi.md')):
    L=[None]+sp.check_output(['git','-C',D,'show','962b18f:docs/'+f],text=True).split('\n'); g=lambda a,b:'\n'.join(L[a:b+1]).strip()+'\n'
    link='[Tiếng Việt](manual.vi.md)' if l=='en' else '[English](manual.md)'; R='https://github.com/PureEye108/pure-photo-viewer/releases/latest/download/'; W='https://pureeye.art/software/pure-photo-viewer-'
    head=f'''# {'Pure Photo Viewer: full manual' if l=='en' else 'Pure Photo Viewer: hướng dẫn đầy đủ'}

{link} · {f'[Short guide]({W}guide) · [as PDF]({W}manual-en.pdf) · [Short video]({R}short-en.mp4) · [Long video]({R}how-to-en.mp4)' if l=='en' else f'[Hướng dẫn ngắn]({W}guide-vi) · [bản PDF]({W}manual-vi.pdf) · [Video ngắn]({R}short-vi.mp4) · [Video dài]({R}how-to-vi.mp4)'}
'''
    gr=g(98,107); gr=re.sub(r'^\*\*[^*]+\*\* ','',gr)
    imp=g(147,157); a,b=imp.split('\n',1); a=re.sub(r'^\*\*[^*]+\*\* ?','',a); imp=(('Click *Import from camera* ' if l=='en' else 'Bấm *Nhập ảnh từ máy ảnh* ')+a).replace(' (in the menu',' in the menu').replace('**Ctrl+Shift+I**). ','**Ctrl+Shift+I**. ').replace(' (trên thanh menu',' trên thanh menu')+'\n'+b
    gc=g(143,145); gc=re.sub(r'^\*\*[^*]+\*\* ','*Group copy* ' if l=='en' else '*Chép cả nhóm* ',gc)
    P=[g(9,20),gr,imp+'\n'+g(141,141),g(80,88),g(23,50),g(54,68),g(72,76),g(111,111),g(115,123),pair(g(127,127),g(131,131),l)+g(135,135)+'\n'+g(159,159),gc,g(163,163),g(137,139)+'\n'+g(167,170),g(174,177)]
    nums=[2,4,5,6,7,8,9,10,11,12,13,14,15,16]; sec=[(n,f'## {n}. {t}\n\n{p}') for n,t,p in zip(nums,H[l],P)]
    out=[head,START[l],sec[0][1],BIRD[l]]+[s for n,s in sec[1:]]
    s='\n'.join(x.strip()+'\n' for x in out)
    if l=='vi': s=s.replace('Ứng dụng','Phần mềm').replace('ứng dụng','phần mềm').replace('Nhấp ','Bấm ').replace('nhấp ','bấm ').replace('nhấn *Nhập ảnh*','bấm *Nhập ảnh*')
    else: s=s.replace('The app','The program').replace('the app','the program')
    for n in ('import','names','gcopy','convert','rename','settings','keys'): s=s.replace(f'img/{l}-{n}.jpg',f'img/{l}-d-{n}.jpg')
    open(D+f,'w',encoding='utf-8').write(s)
