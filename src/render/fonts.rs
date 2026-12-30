//! The typefaces the app carries: built into the program, so a graphic
//! made with them looks the same on every computer and needs nothing
//! installed. All are under the SIL Open Font License; see
//! `assets/fonts/README.md`.

/// The families carried, as the font menu lists them.
pub const FAMILIES: [&str; 3] = ["Barlow", "Barlow Condensed", "Spectral"];

macro_rules! faces {
    ($($file:literal),* $(,)?) => {
        [$(include_bytes!(concat!("../../assets/fonts/", $file)).as_slice()),*]
    };
}

/// Every face carried, as its file's bytes.
static FACES: [&[u8]; 14] = faces![
    "Barlow Condensed/BarlowCondensed-Medium.ttf",
    "Barlow Condensed/BarlowCondensed-SemiBold.ttf",
    "Barlow Condensed/BarlowCondensed-Bold.ttf",
    "Barlow Condensed/BarlowCondensed-ExtraBold.ttf",
    "Barlow Condensed/BarlowCondensed-BoldItalic.ttf",
    "Barlow Condensed/BarlowCondensed-ExtraBoldItalic.ttf",
    "Barlow/Barlow-Regular.ttf",
    "Barlow/Barlow-Medium.ttf",
    "Barlow/Barlow-SemiBold.ttf",
    "Barlow/Barlow-Bold.ttf",
    "Spectral/Spectral-Regular.ttf",
    "Spectral/Spectral-Medium.ttf",
    "Spectral/Spectral-SemiBold.ttf",
    "Spectral/Spectral-Italic.ttf",
];

/// Hands each face's bytes to `load`: the text renderer's font database
/// and the one SVG pictures use are different types, so each passes its
/// own way of taking them.
pub(super) fn each(mut load: impl FnMut(Vec<u8>)) {
    for face in FACES {
        load(face.to_vec());
    }
}
