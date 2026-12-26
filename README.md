<p align="center"><img src="assets/icon-1024.png" width="150" alt="Pure Photo Viewer logo"></p>
<h1 align="center">Pure Photo Viewer</h1>
<p align="center">Look at photos quickly, find the sharp ones, name the birds, edit and convert.<br>Free, open source, works without the internet. Windows, Mac and Linux.</p>
<p align="center"><a href="https://github.com/PureEye108/pure-photo-viewer/releases/latest"><b>Download</b></a> · <a href="https://pureeye108.github.io/pure-photo-viewer/">Web page</a> · <a href="docs/manual.md">Manual</a> · <a href="https://github.com/PureEye108/pure-photo-viewer/releases/latest/download/how-to-en.mp4">Video</a> · <a href="README.vi.md">Tiếng Việt</a></p>

![The folder view](docs/img/en-browse.jpg)

## What it does

- **Fast**: small pictures are remembered, the next photo is loaded before you ask for it, and JPEGs are read at just the size the screen needs.
- **Stars**: 0 to 5, reject, five colour labels. Saved the way Lightroom, Bridge and digiKam read them: inside JPEG files, or in a small .xmp file beside RAW files. RAW files are never changed.
- **Full screen like FastStone**: move the mouse to an edge for pictures, tools, information or controls. Hold the mouse button to see real size.
- **Compare** 2 to 4 photos with the same zoom and place.
- **Is it sharp?** Shows where the camera focused, recognizes the bird, animal or person, and tells if it is in focus. A filter shows only those that are.
- **Name of the bird or animal** (N): the most likely names in English, Vietnamese and Latin, saved as keywords. Needs one or two extra files, see below.
- **Groups** (U): the same person, the same bird, other animals, shots of the same moment.
- **Import from camera**: RAW, JPEG or videos into folders by year, month, bird name and trip, with a look at the names first.
- **Group copy**: a photo with its RAW, JPEG, edited versions, stars and keywords.
- **RAW from most cameras**, also Nikon High Efficiency (HE and HE★), which many viewers cannot develop yet.
- **Many formats**: JPEG, PNG, GIF, WebP, TIFF, BMP, HEIC, AVIF, JPEG XL, PSD, SVG, ICO, TGA, EXR, HDR and others.
- **Edit**: crop, size, turn, light, curves, sharpen, effects, heal, clone, red eyes, draw, text, hide faces, frame, watermark.
- **Many files at once**: convert, resize, rename, contact sheet, picture strip, PDF, similar pictures.
- **Slide show** with 24 changes between pictures and your own music.
- **Large text and icons**, up to 180 %.
- English, Vietnamese, French, Spanish, German. Dark, gray and light look.

| | |
|---|---|
| ![Compare](docs/img/en-compare.jpg) | ![Edit](docs/img/en-edit.jpg) |
| ![Names of birds](docs/img/en-name.jpg) | ![Import from camera](docs/img/en-import.jpg) |
| ![Full screen with the picture strip](docs/img/en-top.jpg) | ![Convert](docs/img/en-convert.jpg) |

## Install

Take the file for your computer from the [download page](https://github.com/PureEye108/pure-photo-viewer/releases/latest).

- **Windows**: unpack the zip and double-click *Pure Photo Viewer*. The program is not signed, so Windows may show a blue warning: *More info*, then *Run anyway*.
- **Mac**: open the dmg and drag the app to Applications. The first time, right-click the app and choose *Open*. If the Mac refuses: System Settings, Privacy & Security, *Open Anyway*.
- **Linux**: make the AppImage executable and start it, or unpack the tar.gz.

**Names of birds and animals** are two extra downloads, because they are large: [bird-names.ppv](https://github.com/PureEye108/pure-photo-viewer/releases/latest/download/bird-names.ppv) (56 MB) and [animal-names.ppv](https://github.com/PureEye108/pure-photo-viewer/releases/latest/download/animal-names.ppv) (365 MB, mammals, reptiles, frogs, fish, insects). On Windows put them beside the program. On Mac and Linux press N in the program, then *Open the folder for these files*, and put them there. The names are good guesses, not proof: check rare ones yourself.

Put an empty folder named `data` beside the program and it keeps its settings there (portable).

## Not in it

No screen capture, scanner or e-mail sending. Printing makes a PDF and opens it, and you print from there. Colours are shown for a normal (sRGB) screen; the profile of your own monitor is not used. There is no phone version. The French, Spanish and German texts have not been checked by native speakers.

## Build it yourself

Rust, a C++ compiler, nasm and cmake are needed. On Linux also `libasound2-dev`.

    cargo build --release
    cargo test --release

## Licence

MIT, see [LICENSE](LICENSE). Other people's work: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). This is a new program. It is not connected with FastStone Soft and contains none of its code.
