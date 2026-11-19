//! L1 tests of the icon module (T15i): the in-memory green play ICO
//! and the embedded family PNG. Pure bytes - no window, no nwg state.

/// Reads a little-endian u32 at `at`.
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// Reads a little-endian u16 at `at`.
fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

#[test]
fn the_play_icon_is_a_valid_ico() {
    let ico = gui::icons::play_icon_bytes();
    // ICONDIR: one icon image.
    assert_eq!(u16_at(&ico, 0), 0, "reserved");
    assert_eq!(u16_at(&ico, 2), 1, "type 1 = icon");
    assert_eq!(u16_at(&ico, 4), 1, "one image");
    // ICONDIRENTRY: 32x32, 32 bpp.
    assert_eq!(ico[6], 32, "width");
    assert_eq!(ico[7], 32, "height");
    assert_eq!(u16_at(&ico, 12), 32, "bits per pixel");
    // The payload: BITMAPINFOHEADER of size 40, width 32, double
    // height 64 (XOR mask + AND mask).
    assert_eq!(u32_at(&ico, 22), 40, "BITMAPINFOHEADER size");
    assert_eq!(u32_at(&ico, 26) as i32, 32, "bmp width");
    assert_eq!(u32_at(&ico, 30) as i32, 64, "bmp double height");
    // The entry size matches the file: header + entry + bmp header +
    // pixels + AND mask.
    let pixels = 32 * 32 * 4;
    let mask = 32 * 4;
    assert_eq!(
        u32_at(&ico, 14) as usize,
        40 + pixels + mask,
        "the declared payload size"
    );
    assert_eq!(ico.len(), 6 + 16 + 40 + pixels + mask, "the file size");
}

#[test]
fn the_play_triangle_is_green() {
    let ico = gui::icons::play_icon_bytes();
    // The pixel data starts after ICONDIR + entry + BITMAPINFOHEADER
    // and is bottom-up: the center of the image (16, 16) lives in
    // file row 31 - 16 = 15.
    let at = 6 + 16 + 40 + ((31 - 16) * 32 + 16) * 4;
    let pixel = &ico[at..at + 4];
    assert_eq!(pixel[3], 255, "the triangle is opaque: {:?}", pixel);
    assert!(
        pixel[1] > 150 && pixel[1] > pixel[0] && pixel[1] > pixel[2],
        "the triangle is green (BGRA): {:?}",
        pixel
    );
}

#[test]
fn the_play_background_is_transparent() {
    let ico = gui::icons::play_icon_bytes();
    // A corner of the image, far from the triangle: file row 31 - 2.
    let at = 6 + 16 + 40 + ((31 - 2) * 32 + 2) * 4;
    let pixel = &ico[at..at + 4];
    assert_eq!(pixel[3], 0, "the corner is transparent: {:?}", pixel);
}

#[test]
fn the_family_png_is_embedded() {
    // The family icon recycled from Manto.RustPad (verbale T15i): a
    // valid 64x64 PNG, embedded in the binary. PNG fields are
    // big-endian (fixture correction: the first read was LE).
    let png = gui::icons::FAMILY_PNG;
    assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    assert_eq!(be(16), 64, "width");
    assert_eq!(be(20), 64, "height");
}
