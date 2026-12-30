# Typefaces built into the app

These files are compiled into the program (`src/render/fonts.rs`), so a
graphic set in them looks the same on macOS, Windows and Linux with
nothing installed. They are listed in the font menu with the computer's
own fonts.

| Family | Weights and styles | Source | Licence |
|---|---|---|---|
| Barlow | Regular 400, Medium 500, SemiBold 600, Bold 700 | [google/fonts `ofl/barlow`](https://github.com/google/fonts/tree/main/ofl/barlow), from [jpt/barlow](https://github.com/jpt/barlow) | SIL Open Font License 1.1 |
| Barlow Condensed | Medium 500, SemiBold 600, Bold 700, ExtraBold 800, Bold Italic 700, ExtraBold Italic 800 | [google/fonts `ofl/barlowcondensed`](https://github.com/google/fonts/tree/main/ofl/barlowcondensed), from [jpt/barlow](https://github.com/jpt/barlow) | SIL Open Font License 1.1 |
| Spectral | Regular 400, Medium 500, SemiBold 600, Italic 400 | [google/fonts `ofl/spectral`](https://github.com/google/fonts/tree/main/ofl/spectral), from [productiontype/Spectral](https://github.com/productiontype/Spectral) | SIL Open Font License 1.1 |

Barlow and Barlow Condensed are Copyright 2017 The Barlow Project
Authors. Spectral is Copyright 2017 The Spectral Project Authors. Each
family's licence is the `OFL.txt` beside its files. The files were
fetched from the `main` branch of https://github.com/google/fonts.

To add a face, put its file in its family's folder, list it in `FACES`
in `src/render/fonts.rs`, and add it to the table above.
