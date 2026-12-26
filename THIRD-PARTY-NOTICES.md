# Other people's work in Pure Photo Viewer

Pure Photo Viewer itself is under the MIT licence. It was written new in Rust. No code was taken from FastStone Image Viewer (closed source), nor from Diffractor, nomacs, digiKam, ImageGlass or PicView; they were looked at for ideas on what a good viewer should do.

| Part | What for | Licence |
|---|---|---|
| [LibRaw](https://www.libraw.org) (in `vendor/LibRaw`, commit in `COMMIT.txt`, unchanged) | camera RAW files, also Nikon High Efficiency | LGPL 2.1 or CDDL 1.0 |
| [libjpeg-turbo](https://libjpeg-turbo.org) | JPEG | BSD and IJG |
| [heifer](https://crates.io/crates/heifer) | HEIC and AVIF | MIT or Apache-2.0 |
| [jxl-oxide](https://github.com/tirr-c/jxl-oxide) | JPEG XL | MIT or Apache-2.0 |
| [image](https://github.com/image-rs/image), [psd](https://crates.io/crates/psd), [resvg](https://github.com/linebender/resvg), [libwebp](https://chromium.googlesource.com/webm/libwebp) | other formats | MIT, Apache-2.0, BSD |
| [moxcms](https://crates.io/crates/moxcms) | colour profiles | BSD-3-Clause or Apache-2.0 |
| [egui](https://github.com/emilk/egui) | the window | MIT or Apache-2.0 |
| [SQLite](https://sqlite.org) | saved thumbnails | public domain |
| [rodio](https://github.com/RustAudio/rodio), [Symphonia](https://github.com/pdeljanov/Symphonia) and others | music in the slide show | MIT, Apache-2.0, MPL-2.0 |
| [YOLOX-s](https://github.com/Megvii-BaseDetection/YOLOX) by Megvii (`assets/subjects.onnx`, stored with 16 bits), trained on the COCO pictures | finding birds, animals and people | Apache-2.0 |
| [YuNet](https://huggingface.co/opencv/face_detection_yunet) (`assets/faces.onnx`, stored with 16 bits) | finding faces | MIT |
| [SFace](https://huggingface.co/opencv/face_recognition_sface) (`assets/people.onnx`, stored with 16 bits) | telling people apart | Apache-2.0 |
| [tract](https://github.com/sonos/tract) | runs that network | MIT or Apache-2.0 |
| [Phosphor Icons](https://phosphoricons.com) | icons | MIT |
| [Be Vietnam Pro](https://github.com/bettergui/BeVietnamPro) | font | SIL OFL 1.1 |

**The separate file `bird-names.ppv`** is not a part of the program and has its own terms: the network is [OSEA](https://github.com/sun-jiao/osea) by Sun Jiao (GPL-3.0, trained on the DongNiao DIB-10K pictures), stored with 16 bits. Where and when birds are seen was counted from the open records of [GBIF](https://www.gbif.org) (bird records by country and month). Vietnamese names come from Wikidata, Wikipedia and GBIF.

The complete list with exact versions is in `Cargo.lock`. You can rebuild the app with another version of LibRaw: replace `vendor/LibRaw` and run `cargo build --release`.

Photos in the manual and videos: Peter Thomas, David Emrich, Ashim D'Silva, Benjamin Voros, Martin Adams, Nick Cooper, Nattu Adnan, Aniket Deole, Ian Beckley, Paul Carmona and Tj Holowaychuk (Unsplash and Pexels, by way of the elementary OS wallpapers); the RAW photos were taken by NASA astronauts on the International Space Station. The birds, mammals and butterflies, all photographed in Vietnam, were given to the public domain (CC0) on iNaturalist by the users russnamitz, finch_fanatic, zooillogix and dugald.

Voices in the videos are computer voices made with [Piper](https://github.com/OHF-Voice/piper1-gpl): English "cori" (trained on public domain LibriVox recordings), Vietnamese "vais1000" (trained on the VAIS-1000 corpus, CC BY 4.0).

**The separate file `animal-names.ppv`** is not a part of the program either. The network and the numbers of the species are [BioCLIP 2](https://huggingface.co/imageomics/bioclip-2) by the Imageomics Institute (MIT), the picture part as an 8-bit ONNX file by Tom Harteveld; the numbers of most species come from [TreeOfLife-200M](https://huggingface.co/datasets/imageomics/TreeOfLife-200M). How often a species is seen in a country and the English names come from [iNaturalist](https://www.inaturalist.org), Vietnamese names from [Wikidata](https://www.wikidata.org) (CC0). `make/animals` shows how the file is made.
