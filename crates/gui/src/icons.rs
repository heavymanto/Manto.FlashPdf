//! The icons of the shell (T15i): the family PNG recycled from
//! Manto.RustPad (title bar and taskbar) and the green play triangle
//! of Converti, built in memory as an ICO. The action buttons stay
//! free of binary assets: this icon is code, not a file.

use native_windows_gui as nwg;

/// The family icon (64x64 PNG, recycled from Manto.RustPad - verbale
/// della serie T15i): the window title bar and the taskbar.
pub const FAMILY_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// The family icon as nwg wants it.
pub fn family_icon() -> Result<nwg::Icon, nwg::NwgError> {
    nwg::Icon::from_bin(FAMILY_PNG)
}

/// The side of the play triangle icon, in pixels.
const SIZE: usize = 32;

/// True when the top-down point (x, y) falls inside the play
/// triangle A(10, 8) -> B(24, 16) -> C(10, 24): three half-plane
/// tests, no floating point.
fn in_triangle(x: i32, y: i32) -> bool {
    let cross = |ax: i32, ay: i32, bx: i32, by: i32| ax * by - ay * bx;
    let (ax, ay) = (10, 8);
    let (bx, by) = (24, 16);
    let (cx, cy) = (10, 24);
    cross(bx - ax, by - ay, x - ax, y - ay) >= 0
        && cross(cx - bx, cy - by, x - bx, y - by) >= 0
        && cross(ax - cx, ay - cy, x - cx, y - cy) >= 0
}

/// The green play triangle as ICO bytes: ICONDIR + ICONDIRENTRY +
/// BITMAPINFOHEADER + 32bpp BGRA pixels (bottom-up) + AND mask. Zero
/// dependencies, zero files - the triangle is decided here.
pub fn play_icon_bytes() -> Vec<u8> {
    let pixels = SIZE * SIZE * 4;
    let mask = SIZE * 4;
    let payload = 40 + pixels + mask;
    let mut ico = Vec::with_capacity(6 + 16 + payload);
    // ICONDIR: one icon image.
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    // ICONDIRENTRY.
    ico.push(SIZE as u8);
    ico.push(SIZE as u8);
    ico.push(0);
    ico.push(0);
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&(payload as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    // BITMAPINFOHEADER: the height is doubled (XOR + AND masks).
    ico.extend_from_slice(&40u32.to_le_bytes());
    ico.extend_from_slice(&(SIZE as i32).to_le_bytes());
    ico.extend_from_slice(&((SIZE * 2) as i32).to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&[0u8; 24]);
    // The pixels, bottom-up: #2ECC71 emerald as BGRA on transparent.
    for row in (0..SIZE).rev() {
        for col in 0..SIZE {
            if in_triangle(col as i32, row as i32) {
                ico.extend_from_slice(&[113, 204, 46, 255]);
            } else {
                ico.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    // The AND mask, all zero: the alpha channel does the work.
    ico.resize(6 + 16 + payload, 0);
    ico
}

/// The green play triangle as nwg wants it.
pub fn play_icon() -> Result<nwg::Icon, nwg::NwgError> {
    nwg::Icon::from_bin(&play_icon_bytes())
}
