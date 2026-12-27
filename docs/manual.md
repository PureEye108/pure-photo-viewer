# Pure Photo Viewer: full manual

[Tiếng Việt](manual.vi.md) · [Short guide](https://pureeye.art/software/pure-photo-viewer-guide) · [as PDF](https://pureeye.art/software/pure-photo-viewer-manual-en.pdf) · [Short video](https://github.com/PureEye108/pure-photo-viewer/releases/latest/download/short-en.mp4) · [Long video](https://github.com/PureEye108/pure-photo-viewer/releases/latest/download/how-to-en.mp4)

## 1. Start

Download the program from [pureeye.art](https://pureeye.art/software/pure-photo-viewer) or from [GitHub](https://github.com/PureEye108/pure-photo-viewer/releases/latest). It is free and does not need to be installed.

- **Windows**: unpack the zip into a folder that will stay there, then double-click *Pure Photo Viewer*. Leave the file `bird-names.ppv` beside the program: it holds the names of the birds. If Windows warns you, click *More info*, then *Run anyway*. The warning comes because the program is not signed.
- **Mac**: open the dmg file and drag the program to *Applications*. If the Mac warns you, open *System Settings, Privacy & Security* and click *Open Anyway*.
- **Linux**: allow the AppImage file to run (right-click, Properties), then double-click it.

The first time, choose your language and the size of the letters. Both can be changed later: the language in *Settings* (the wheel at the top right) or in the menu *Help*, the size with the button **Aa**.

## 2. The folder view

![Folder view](img/en-browse.jpg)

Folders are on the left. The large picture is in the middle, all pictures are in the strip below. Click a picture to see it. Hold **Ctrl** (Mac: Cmd) and click to choose more, or **Shift** for a whole row. **Ctrl+A** chooses all.

**Other layouts**: use the six buttons at the top right, press **F6**, or open *View, Layout*. You can have the large picture on the right or in the middle, only thumbnails, or one picture in the window (**Ctrl+Enter**). In the layouts with thumbnails, the same menu shows them as tiles, as a picture wall, as a list or as a table with details. Folders are shown as tiles too; double-click one to open it.

![Layouts](img/en-layouts.jpg)

**Your own order**: drag the thumbnails where you want them. The order is remembered for the folder. Drag pictures onto a folder to copy or move them.

Right-click a picture for all commands. The clock button shows the folders you opened last. Use the menu *Favorites* to keep a folder at the top of the list.

## 3. Find the name of a bird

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

## 4. Groups

Press **U** to see the folder as groups. Esc goes back.

- *People*: every card is one person. Click it and write the name. From then on the program recognizes this person in other folders too. If somebody is in two groups, give both the same name. *Not this person* takes the selected photos out. Names and faces stay on this computer; *Settings > Forget all faces and names* deletes them.
- *Birds*: every card is one kind of bird. *Write all names as keywords* writes them into all photos.
- *Other animals*: the same for mammals, reptiles, frogs, fish, butterflies and other insects, also dogs and cats.
- *Similar shots*: every card is a burst or a scene. *Show the sharpest* measures all shots and goes to the best one.

The first look at a folder takes a while (about a second for each photo). The next time it is there at once.

![Groups of birds](img/en-groups.jpg)

## 5. Import from the camera

Click *Import from camera* in the menu at the top, or **Ctrl+Shift+I**. One window, four steps:

1. *Which card?* Memory cards are found by themselves. You can also choose any folder. A camera on a cable is shown only when it appears as a drive; a card reader always works.
2. *What is copied?* RAW, JPEG, videos, or any mix of them. The numbers show how many there are.
3. *Where to?* Choose the folder, write the name of the trip if you like, and choose the order of the folders, for example *Year ▸ Month ▸ Bird name – Trip name*. An example below shows the result. A folder that already has the English, Vietnamese or Latin name of the bird is used again (in the order *Bird name* also folders like "Duck - Indian Spot-billed Duck").
4. *Check the names first* or *Just import*. When the names are checked, the program looks at the photos on the card (only a few of every burst) and shows one line for every kind of bird or animal. The doubtful ones come first: click the right name, or *Another name*. Then press *Import*. The names can also be written as keywords into the copies.

| ![Import from camera](img/en-d-import.jpg) | ![Check the names](img/en-d-names.jpg) |
|---|---|

Photos that were copied before to the same place are skipped. Nothing on the card is changed or deleted. Look at the copies before you format the card.

**A card is put in**: while the program is running it notices a new card within a few seconds and asks *Do you want to import the photos?* If the import window is already open, it goes to the new card by itself. You can switch the question off in the settings.

## 6. Is it sharp? The focus check

Press **O** in full screen or while comparing. White corners show where the camera focused. A thin frame shows the bird, animal or person that was recognized. Below it you read the result: *in focus*, *a little soft* or *not in focus*. Press **A** to jump to that place in real size. Press **O** again to mark all sharp places in yellow, and once more to switch it off.

![Focus check](img/en-focus.jpg)

**Point or area**: press **Shift+O** to show the focus as the area of the camera, as a small cross, or both. The menu *View, Focus marks* also switches off the frame around the bird or the text.

**Show only sharp birds, animals or people**: in the folder view, open *Focus* in the bar above the pictures and choose *In focus*. Below it you can choose birds, animals or people. The first time, every picture has to be measured; the bar at the bottom shows how far it is. The results are remembered.

Everything is worked out on your computer. The camera's focus point is read from Nikon (mirrorless and live view), Canon, Sony, Fujifilm and Panasonic files and from many phones. Other pictures are still measured. The check looks at how wide the edges are, so it can be wrong with strong grain, fog or very smooth subjects. Look yourself before you delete anything.

## 7. Stars, labels and keywords

| Key | What it does |
|---|---|
| 1 to 5 | gives stars; 0 takes them away |
| X | rejects the picture; X again takes it back |
| 6 7 8 9 | red, yellow, green, blue label |
| T | tags the picture until you close the program |

You can also click the stars under a picture. Stars go inside JPEG files. For RAW files they go into a small `.xmp` file with the same name; keep it together with the photo. The program moves and renames both together.

**Show only some pictures.** The same keys with **Ctrl** filter the folder. Press the same keys again, or **Esc**, to see everything.

| Key | Shows only |
|---|---|
| Ctrl+1 to Ctrl+5 | pictures with exactly these stars |
| Ctrl+Shift+1 to 5 | pictures with this many stars or more |
| Ctrl+0 | pictures without stars |
| Ctrl+6 to Ctrl+9 | red, yellow, green, blue label |
| Ctrl+Shift+X | rejected pictures |
| Ctrl+T | tagged pictures |
| Ctrl+J | pictures where the bird, animal or person is in focus |

You can also click the stars in the bar above the pictures. *Show all* brings everything back.

![Only pictures with four stars or more](img/en-best.jpg)

**Keywords.** Press **G** to write your own words for a photo, for example *heron, flying*. Enter saves them; Enter without a word goes to the next photo. Words you used before can be added with one click, and a click on a word of the photo takes it away. If you choose many photos first, all of them get the word.

To find photos, type the word in the search box, or choose it in *Keywords* above the pictures. The number shows how many photos have it. Tick *Show pictures from subfolders too* to search all folders below this one. The words are kept in the same place as the stars, so Lightroom, Bridge and digiKam can read them.

## 8. Full screen

Press **Enter** or double-click. Arrow keys, Space or the mouse wheel go on. **Esc** goes back.

Hold the left mouse button to see that place in real size, and move the mouse to look around. **Ctrl+wheel**, **+** and **−** zoom. **A** changes between real size and the whole picture.

If you like a magnifying glass better, choose the round or square one in *View, Zoom*. Its strength and size are in *Settings*.

![Real size](img/en-zoom.jpg)

Move the mouse to an edge:

| Top: all pictures | Left: all tools |
|---|---|
| ![Top](img/en-top.jpg) | ![Left](img/en-left.jpg) |
| **Right: information** | **Bottom: control bar** |
| ![Right](img/en-right.jpg) | ![Bottom](img/en-bottom.jpg) |

## 9. Compare

Choose two to four pictures and press **C**. They zoom and move together. Click one and give it stars, or change it with the arrow keys.

Hold **Ctrl** or the right mouse button to zoom or move only one of them. **F** shows one picture on the whole screen; the arrow keys then go from one to the other.

![Compare](img/en-compare.jpg)

## 10. RAW files

At first you see the picture the camera made, because that is fastest. Press **D** to develop the sensor data. Press **D** again to go back. Nikon High Efficiency files work both ways.

## 11. Edit, and Photoshop

Press **E**. Choose a tool on the left, then *Apply*. **Ctrl+Z** goes one step back.

![Crop](img/en-edit.jpg)

*Save as* makes a new file and keeps your original. *Save* writes over the original JPEG or PNG. Turning (**L** and **R**) and *Save cut-out without loss* do not lower the quality of a JPEG.

![Effects](img/en-effects.jpg)

**Open in Photoshop**: press **Ctrl+E**, or click *Photoshop* in the bar above the pictures. Full screen (at the bottom edge) and the compare view have the same button. The program finds Photoshop, Lightroom and some others by itself; for any other, use *File, Open with, Add a program*. RAW files are handed over as they are. When you come back after saving, the picture is read again.

## 12. Many pictures at once

Choose the pictures, then click **Convert** to change format, size or light. Your settings can be saved under a name. New files are made beside the old ones, unless you choose another folder.

Click **Rename** for new names. You see the result before anything happens, and **Ctrl+Z** takes the last renaming back.

| ![Convert](img/en-d-convert.jpg) | ![Rename](img/en-d-rename.jpg) |
|---|---|

The menu *Create* has contact sheet, picture strip, PDF, moving GIF, TIFF with pages, and a slide show as one file that plays in every web browser. *Take a file with pages apart* saves the pages of a GIF or TIFF as single pictures. The menu *Tools* finds similar pictures and corrects the date when the clock of the camera was wrong.

**Copy, cut and paste** files with **Ctrl+C**, **Ctrl+X** and **Ctrl+V**. On Windows this also works with Explorer. *Print* (**Ctrl+P**) puts 1 to 12 pictures on a page.

## 13. Group copy

*Group copy* (button in the bar, or **Ctrl+Shift+K**) copies a photo with everything that belongs to it: the RAW file, the JPEG, edited and exported versions such as `_BIR4375-Edit.psd` or `500px_BIR4375.jpg`, and the files with stars, keywords and edit settings (`.xmp`, `.acr`, `.pp3`, `.dop`, Capture One, NX Studio). You can begin with any one of these files. The program looks in the same folder, the folders inside it and, if you like, the folders beside it. There the moment of the photo must be the same, because cameras use a number again after 9999. When it is done, a list shows every file, where it came from and where it is now. Nothing is replaced: if another photo with this name is already there, all files of the set get the same number.

![After a group copy](img/en-d-gcopy.jpg)

## 14. Slide show

Press **S**. **P** pauses. In the menu *View* you choose the seconds, the changes and the music.

## 15. Large text, settings and keys

**Larger letters and icons**: click **Aa** at the top right, or press **Ctrl +** and **Ctrl −** in the folder view. Six sizes, up to 180 %. Tools that no longer fit are in the menu *More*. The first start asks for the language and the size.

![Large text](img/en-big.jpg)

The wheel at the top right has language, dark or light look, size of text, layout, focus marks and the folder to start with. The **i** beside it shows who made the program and how to reach him. **F1** shows all keys.

| ![Settings](img/en-d-settings.jpg) | ![Keys](img/en-d-keys.jpg) |
|---|---|

## 16. If something goes wrong

- **A picture does not open**: the file may be damaged, or the format is not known. The program shows what it can still read.
- **Deleted by mistake**: look in the recycle bin.
- **Thumbnails look old**: press F5, or empty the saved thumbnails in Settings.
- **Something else**: write to us at [Issues](https://github.com/PureEye108/pure-photo-viewer/issues).
