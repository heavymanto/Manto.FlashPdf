// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The dark painter (T15l): the confined Win32 hook that paints the
//! semi-dark theme. **The only unsafe module of the product** -
//! reviser decision, 19 nov 2026 (question tool): nwg can darken the
//! background of the statics (Label, CheckBox, RadioButton, Frame)
//! but its `WM_CTLCOLORSTATIC` hook never sets the text color, so a
//! readable dark surface needs `SetTextColor` of our own, and the
//! window surface needs `WM_ERASEBKGND`. Every `unsafe` block below
//! is justified inline; the reviser reviews this file personally at
//! ratification (Sacra 7.2). The brushes and the handlers it owns
//! are released in `Drop` - a light shell never touches this module.

use native_windows_gui as nwg;
use winapi::shared::minwindef::{LPARAM, LRESULT, UINT, WPARAM};
use winapi::shared::windef::{HBRUSH, HDC, HGDIOBJ, HWND, RECT};
use winapi::um::wingdi::{CreateSolidBrush, DeleteObject, RGB, SetBkColor, SetTextColor};
use winapi::um::winuser::{
    FillRect, GetClientRect, InvalidateRect, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_ERASEBKGND,
};

use crate::theme::Palette;

/// The raw handler id of the painter on every hooked surface. NWG
/// reserves the ids up to 0xFFFF for its own hooks; a fixed high id
/// keeps ours distinguishable (an nwg counter would have to count to
/// billions to reach it).
const HANDLER_ID: usize = 0x5415_0001;

/// The color triple of the palette as the COLORREF wingdi speaks.
fn colorref(color: [u8; 3]) -> u32 {
    RGB(color[0], color[1], color[2])
}

/// The painter of the dark theme: owns the surface brush and the raw
/// hooks it attached. Built only for `ThemeId::Dark`; dropping it
/// unbinds the hooks and frees the brush, so the surfaces fall back
/// to the system colors of the light look.
pub struct Painter {
    brush: HBRUSH,
    handlers: Vec<nwg::RawEventHandler>,
}

impl Painter {
    /// Creates the painter with the surface brush of the palette.
    pub fn new(palette: &Palette) -> Painter {
        // SAFETY: CreateSolidBrush only allocates one GDI handle from
        // the color we pass - it reads nothing we own, writes
        // nothing of ours, and its failure mode (a null handle) would
        // just paint nothing. The handle is freed exactly once, in
        // Drop (DeleteObject below).
        let brush = unsafe { CreateSolidBrush(colorref(palette.surface)) };
        Painter {
            brush,
            handlers: Vec::new(),
        }
    }

    /// Hooks the surfaces of the shell: its windows (the main one
    /// and the settings popup - T15m D29) and the framed groups -
    /// the statics and the input parented to a group send their color
    /// requests to their *immediate* parent, so the groups need the
    /// hook of their own. Every static child (labels, checkboxes,
    /// radios, frames) and the edit input speak light text on the
    /// dark surface; the buttons, the combos and the list header stay
    /// with the system (declared lacuna).
    pub fn attach(
        &mut self,
        windows: &[&nwg::Window],
        groups: &[&nwg::Frame],
        palette: &Palette,
    ) -> Result<(), nwg::NwgError> {
        let brush = self.brush;
        let text = colorref(palette.text);
        let surface = colorref(palette.surface);
        let mut handles: Vec<_> = windows.iter().map(|window| window.handle).collect();
        handles.extend(groups.iter().map(|group| group.handle));
        for handle in handles {
            let handler =
                nwg::bind_raw_event_handler(&handle, HANDLER_ID, move |hwnd, msg, w, l| {
                    paint_message(hwnd, msg, w, l, brush, text, surface)
                })?;
            self.handlers.push(handler);
        }
        Ok(())
    }

    /// Unbinds every hook this painter attached.
    pub fn detach(&mut self) {
        for handler in self.handlers.drain(..) {
            let _ = nwg::unbind_raw_event_handler(&handler);
        }
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        self.detach();
        // SAFETY: DeleteObject releases the GDI handle created in
        // `new` - the brush is ours alone, is never selected into a
        // DC we keep, and this is its only release.
        unsafe {
            DeleteObject(self.brush as HGDIOBJ);
        }
    }
}

/// The message hook: paints the surface of the window and speaks the
/// palette colors for every color request of the children.
fn paint_message(
    hwnd: HWND,
    msg: UINT,
    w: WPARAM,
    _l: LPARAM,
    brush: HBRUSH,
    text: u32,
    surface: u32,
) -> Option<LRESULT> {
    match msg {
        WM_ERASEBKGND => {
            // SAFETY: the three calls only touch the window and the
            // DC the message carries (w): GetClientRect writes into
            // our stack RECT, FillRect paints the brush we own into
            // that DC, and neither can fail in an observable way.
            unsafe {
                let mut rect = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rect);
                FillRect(w as HDC, &rect, brush);
            }
            Some(1)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            // SAFETY: SetTextColor and SetBkColor only write the
            // colors of the DC the message carries (w) - no memory of
            // ours is read or written.
            unsafe {
                SetTextColor(w as HDC, text);
                SetBkColor(w as HDC, surface);
            }
            Some(brush as LRESULT)
        }
        _ => None,
    }
}

/// Asks the window to repaint itself and its children (the pixels of
/// the old theme must not survive the switch).
pub fn refresh(window: &nwg::Window) {
    let Some(hwnd) = window.handle.hwnd() else {
        return;
    };
    // SAFETY: InvalidateRect only marks the window for repainting -
    // the null rectangle means "the whole client area", and the
    // return value (whether anything was invalidated) is of no
    // interest here.
    unsafe {
        InvalidateRect(hwnd, std::ptr::null(), 1);
    }
}
