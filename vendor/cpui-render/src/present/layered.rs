//! Presentation of a window that keeps per-pixel alpha on Windows.
//!
//! What a window draws with GDI has no alpha, so such a window is a layered one, which the
//! system shows from a premultiplied bitmap handed to `UpdateLayeredWindow`. The bitmap covers
//! the whole window, so the window has no decorations, and pixels that are fully transparent let
//! the pointer through to what is behind.
//!
//! winit sets the extended styles of a window anew when it is shown or its level, decorations or
//! the like change, which removes `WS_EX_LAYERED`: the style is set again before every
//! presentation and by [`Layered::restore`].

#![allow(unsafe_code)] // Win32 calls and the bitmap's memory

use std::ptr;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, ClientToScreen,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush,
    HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetClientRect, GetWindowLongW, GetWindowRect, SetWindowLongW, ULW_ALPHA,
    UpdateLayeredWindow, WS_EX_LAYERED,
};

use crate::draw::canvas::Canvas;
use crate::region::Region;

/// The window's outer rectangle and the client area inside it, in physical pixels.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Geometry {
    width: u32,
    height: u32,
    client_x: u32,
    client_y: u32,
    client_width: u32,
    client_height: u32,
}

/// A bitmap selected into a memory device context, with its pixels.
struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    /// What `dc` held before, selected back before the bitmap is deleted.
    former: HGDIOBJ,
    /// `width * (height + 1)` premultiplied `0xAARRGGBB` pixels, top row first, owned by
    /// `bitmap`. The extra row keeps the client subslice in bounds when the client area reaches
    /// the bottom and starts right of the window's left edge.
    pixels: *mut u32,
    geometry: Geometry,
}

impl Bitmap {
    /// `None` if the system cannot create it.
    fn new(geometry: Geometry) -> Option<Bitmap> {
        let rows = geometry.height.checked_add(1)?;
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: i32::try_from(geometry.width).ok()?,
            // Negative: the first row is the top one.
            biHeight: -i32::try_from(rows).ok()?,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        // SAFETY: all-zero bytes are a valid `BITMAPINFO`; the header is set next.
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader = header;
        let mut pixels = ptr::null_mut();
        // SAFETY: a null device context asks for one compatible with the screen. `info` and
        // `pixels` live through the call, and no file mapping is given. Failures are checked,
        // and what was created before one is released.
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let bitmap =
                CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, ptr::null_mut(), 0);
            if bitmap.is_null() || pixels.is_null() {
                DeleteDC(dc);
                return None;
            }
            let former = SelectObject(dc, bitmap);
            Some(Bitmap {
                dc,
                bitmap,
                former,
                pixels: pixels.cast(),
                geometry,
            })
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the handles were created in `new` and are released once, here; the bitmap is
        // deselected first, as a selected one cannot be deleted.
        unsafe {
            SelectObject(self.dc, self.former);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Presents frames with alpha to the window `window`.
pub(crate) struct Layered {
    window: HWND,
    /// `None` until the first frame at a size, or when it cannot be created.
    bitmap: Option<Bitmap>,
    /// At least 1, in physical pixels.
    width: u32,
    /// At least 1, in physical pixels.
    height: u32,
    /// Whether the bitmap holds a frame, to present again in [`Self::restore`].
    drawn: bool,
}

impl Layered {
    /// Makes `window`, which must stay alive as long as the value, a layered window. It shows
    /// nothing until the first frame.
    pub(crate) fn new(window: HWND, width: u32, height: u32) -> Layered {
        let layered = Layered {
            window,
            bitmap: None,
            width: width.max(1),
            height: height.max(1),
            drawn: false,
        };
        layered.set_style(true);
        layered
    }

    /// Makes the window an ordinary one again, shown from what it draws with GDI.
    pub(crate) fn release(self) {
        self.set_style(false);
    }

    /// The window's extended styles.
    fn style(&self) -> u32 {
        // SAFETY: the window is alive, as `new` requires.
        unsafe { GetWindowLongW(self.window, GWL_EXSTYLE) as u32 }
    }

    /// Sets or removes `WS_EX_LAYERED`; returns whether that changed the style.
    fn set_style(&self, layered: bool) -> bool {
        let style = self.style();
        let wanted = match layered {
            true => style | WS_EX_LAYERED,
            false => style & !WS_EX_LAYERED,
        };
        if wanted != style {
            // SAFETY: the window is alive, as `new` requires.
            unsafe { SetWindowLongW(self.window, GWL_EXSTYLE, wanted as i32) };
        }
        wanted != style
    }

    /// The window's current outer rectangle and client area, or `None` when unavailable.
    fn geometry(&self) -> Option<Geometry> {
        // SAFETY: the window is alive, as `new` requires, and the structures live through the
        // calls.
        unsafe {
            let mut outer: RECT = std::mem::zeroed();
            let mut client: RECT = std::mem::zeroed();
            let mut origin = POINT { x: 0, y: 0 };
            if GetWindowRect(self.window, &mut outer) == 0
                || GetClientRect(self.window, &mut client) == 0
                || ClientToScreen(self.window, &mut origin) == 0
            {
                return None;
            }
            let width = u32::try_from(outer.right.checked_sub(outer.left)?).ok()?;
            let height = u32::try_from(outer.bottom.checked_sub(outer.top)?).ok()?;
            let client_width = u32::try_from(client.right.checked_sub(client.left)?).ok()?;
            let client_height = u32::try_from(client.bottom.checked_sub(client.top)?).ok()?;
            if width == 0 || height == 0 || client_width == 0 || client_height == 0 {
                return None;
            }
            let client_x = u32::try_from(origin.x.checked_sub(outer.left)?).ok()?;
            let client_y = u32::try_from(origin.y.checked_sub(outer.top)?).ok()?;
            if client_x.checked_add(client_width)? > width
                || client_y.checked_add(client_height)? > height
            {
                return None;
            }
            Some(Geometry {
                width,
                height,
                client_x,
                client_y,
                client_width,
                client_height,
            })
        }
    }

    /// Whether the system still shows the last frame: it keeps a layered window's bitmap, so
    /// an unchanged frame need not be drawn again.
    pub(crate) fn retains(&self) -> bool {
        self.drawn
            && self.style() & WS_EX_LAYERED != 0
            && self
                .bitmap
                .as_ref()
                .is_some_and(|bitmap| self.geometry() == Some(bitmap.geometry))
    }

    /// Sizes below 1 become 1. The bitmap is made anew by the next frame.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        let size = (width.max(1), height.max(1));
        if size != (self.width, self.height) {
            (self.width, self.height) = size;
            (self.bitmap, self.drawn) = (None, false);
        }
    }

    /// Draws into the bitmap and shows it. The bitmap covers the whole window; the client canvas
    /// is placed inside it, since a maximized or decorated window has a client area smaller than
    /// its outer rectangle. The bitmap keeps the last frame, so it is one frame old to `paint`,
    /// unless it was made anew here. What `paint` returns is unused: the whole window is
    /// presented.
    ///
    /// Always returns `true`, even when the bitmap cannot be created, as retrying would not help.
    pub(crate) fn frame(
        &mut self,
        paint: impl FnOnce(Canvas<'_>, Option<u32>) -> Option<Region>,
    ) -> bool {
        let Some(geometry) = self.geometry() else {
            (self.bitmap, self.drawn) = (None, false);
            return true;
        };
        if geometry.client_width != self.width || geometry.client_height != self.height {
            (self.bitmap, self.drawn) = (None, false);
            return true;
        }
        let fresh = self
            .bitmap
            .as_ref()
            .is_none_or(|bitmap| bitmap.geometry != geometry);
        if fresh {
            self.bitmap = Bitmap::new(geometry);
        }
        let Some(bitmap) = &self.bitmap else {
            self.drawn = false;
            return true;
        };
        let stride = geometry.width as usize;
        let height = geometry.client_height as usize;
        let start = geometry.client_y as usize * stride + geometry.client_x as usize;
        let len = stride * (geometry.height as usize + 1);
        // SAFETY: the bitmap owns `stride * (height + 1)` pixels at `pixels`, aligned as a DIB
        // section's are, and GDI is not drawing into it: `present` flushes after its only use.
        // `geometry` keeps the client subslice within that allocation. `paint` accepts any
        // lifetime, so it cannot keep the slice.
        let pixels = unsafe { std::slice::from_raw_parts_mut(bitmap.pixels, len) };
        let client = &mut pixels[start..start + stride * height];
        let age = (!fresh && self.drawn).then_some(1);
        let _ = paint(
            Canvas::new(client, geometry.client_width as usize, height, stride),
            age,
        );
        self.drawn = true;
        self.present();
        true
    }

    /// Presents the last frame again if the window stopped being a layered one.
    pub(crate) fn restore(&mut self) {
        if self.set_style(true) && self.drawn {
            self.present();
        }
    }

    /// Hands the bitmap to the system; returns whether the system took it.
    ///
    /// Skipped while the window or its client area is not where the bitmap puts it, as presenting
    /// would resize the window: the frame drawn for the new geometry presents.
    fn present(&self) -> bool {
        let Some(bitmap) = &self.bitmap else {
            return false;
        };
        self.set_style(true);
        if self.geometry() != Some(bitmap.geometry) {
            return false;
        }
        let size = SIZE {
            cx: bitmap.geometry.width as i32,
            cy: bitmap.geometry.height as i32,
        };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: the window is alive, as `new` requires, and the structures live through the
        // calls. A null destination context and position keep the screen's and the window's; the
        // size matches the window's outer rectangle checked above, so it does not resize it.
        // `GdiFlush` lets the copy finish before the pixels are written again.
        unsafe {
            let shown = UpdateLayeredWindow(
                self.window,
                ptr::null_mut(),
                ptr::null(),
                &size,
                bitmap.dc,
                &origin,
                0,
                &blend,
                ULW_ALPHA,
            );
            GdiFlush();
            shown != 0
        }
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetClientRect, WS_OVERLAPPEDWINDOW, WS_POPUP,
    };
    use windows_sys::w;

    use super::*;

    #[test]
    fn a_layered_window_takes_a_frame_and_restores_its_style() {
        // SAFETY: a top-level window of a system class, destroyed below.
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                ptr::null(),
                WS_POPUP,
                0,
                0,
                64,
                48,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!window.is_null());
        let mut layered = Layered::new(window, 64, 48);
        // Half-transparent red, premultiplied.
        layered.frame(|canvas, _| {
            canvas.px.fill(0x8080_0000);
            None
        });
        assert!(layered.present(), "the system takes the bitmap");
        assert!(layered.retains());

        // The style is lost as when winit sets the styles anew, and comes back.
        assert!(layered.set_style(false));
        assert!(!layered.retains());
        layered.restore();
        assert!(!layered.set_style(true));
        // A bitmap of another size than the window is not presented.
        layered.resize(32, 32);
        layered.frame(|_, _| None);
        assert!(!layered.present());
        // SAFETY: the window was created above and is not used again.
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn a_layered_window_covers_its_whole_outer_rectangle() {
        // SAFETY: a top-level window of a system class, destroyed below.
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                ptr::null(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                96,
                72,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!window.is_null());
        let mut client: RECT = unsafe { std::mem::zeroed() };
        assert_ne!(unsafe { GetClientRect(window, &mut client) }, 0);
        let width = (client.right - client.left) as u32;
        let height = (client.bottom - client.top) as u32;
        let mut layered = Layered::new(window, width, height);
        let geometry = layered.geometry().unwrap();
        assert!(geometry.width > width || geometry.height > height);
        assert!(geometry.client_x > 0 || geometry.client_y > 0);
        layered.frame(|canvas, _| {
            canvas.px[0] = 0xff80_0000;
            None
        });
        assert!(layered.present(), "the bitmap covers the whole window");
        assert!(layered.retains());
        // SAFETY: the window was created above and is not used again.
        unsafe { DestroyWindow(window) };
    }
}
