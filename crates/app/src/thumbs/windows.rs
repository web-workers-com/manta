//! Thumbnails and icons on Windows, from the shell: what Explorer shows
//! for a file (`IShellItemImageFactory`). The counterpart of Quick Look
//! on the Mac: PDFs, videos, HEIC, documents … get a thumbnail when a
//! handler for their type is installed, programs and file types their
//! icon.

use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    SIIGBF_THUMBNAILONLY,
};

/// The shell's picture of `path`, at most `px` pixels wide and high:
/// its thumbnail, or with `icon` its icon. An error when the shell has
/// none (no handler for the type): the caller keeps Manta's own symbol.
pub fn shell_image(path: &Path, px: u32, icon: bool) -> Result<image::RgbaImage, String> {
    // The shell wants a plain absolute path with backslashes.
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
    let wide: Vec<u16> = std::ffi::OsStr::new(&text)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let flags = if icon {
        SIIGBF_ICONONLY
    } else {
        SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK
    };
    // SAFETY: COM calls with valid arguments; the bitmap the shell
    // returns is read into a buffer of its size and freed.
    unsafe {
        // Once per worker thread; a second call just says "already done".
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).map_err(|e| e.message())?;
        let bitmap = factory
            .GetImage(
                SIZE {
                    cx: px as i32,
                    cy: px as i32,
                },
                flags,
            )
            .map_err(|e| e.message())?;
        let mut info = BITMAP::default();
        let got = GetObjectW(
            bitmap.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some((&mut info as *mut BITMAP).cast()),
        );
        let (w, h) = (info.bmWidth, info.bmHeight.abs());
        if got == 0 || w <= 0 || h <= 0 || w > 8192 || h > 8192 {
            let _ = DeleteObject(bitmap.into());
            return Err(format!("bad thumbnail size {w}×{h}"));
        }
        // 32 bits per pixel, top row first.
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            h as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut header,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        if lines == 0 {
            return Err("the thumbnail can't be read".into());
        }
        Ok(rgba_from_bgra(pixels, w as u32, h as u32))
    }
}

/// Windows bitmaps are blue-green-red-alpha with the colours already
/// multiplied by alpha; a bitmap without transparency has alpha 0
/// everywhere and means "opaque".
fn rgba_from_bgra(mut pixels: Vec<u8>, w: u32, h: u32) -> image::RgbaImage {
    let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        if opaque {
            p[3] = 255;
        } else if p[3] != 0 && p[3] != 255 {
            let a = u32::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    image::RgbaImage::from_raw(w, h, pixels).unwrap_or_default()
}

/// The shell knows what it can draw: every type may be tried.
pub(super) fn can_quicklook(_name: &str) -> bool {
    true
}

/// What Explorer shows, from the shell.
pub(super) fn quicklook(path: &Path, px: u32, icon: bool) -> Result<image::RgbaImage, String> {
    shell_image(path, px, icon)
}

/// Apps are not looked up by a bundle ID here.
pub(super) fn app_for_bundle_id(_id: &str) -> Option<std::path::PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_become_rgba() {
        // An opaque bitmap (alpha 0 everywhere): blue and red swap.
        let img = rgba_from_bgra(vec![10, 20, 30, 0, 1, 2, 3, 0], 2, 1);
        assert_eq!(img.as_raw(), &[30, 20, 10, 255, 3, 2, 1, 255]);
        // With transparency: the colours lose the multiplied alpha.
        let img = rgba_from_bgra(vec![0, 0, 64, 128, 0, 0, 0, 0], 2, 1);
        assert_eq!(img.as_raw(), &[128, 0, 0, 128, 0, 0, 0, 0]);
    }

    /// The real shell: a picture's thumbnail and a program's icon.
    #[test]
    fn the_shell_draws_thumbnails_and_icons() {
        let tmp = tempfile::tempdir().unwrap();
        let png = tmp.path().join("red wide.png");
        image::RgbaImage::from_pixel(200, 100, image::Rgba([255, 0, 0, 255]))
            .save(&png)
            .unwrap();
        let thumb = shell_image(&png, 64, false).expect("a thumbnail");
        assert!(
            thumb.width() >= 64 && thumb.width() > thumb.height(),
            "{thumb:?}"
        );
        let mid = thumb.get_pixel(thumb.width() / 2, thumb.height() / 2);
        assert!(
            mid[0] > 200 && mid[1] < 50 && mid[2] < 50 && mid[3] == 255,
            "{mid:?}"
        );

        let exe = std::env::current_exe().unwrap();
        let icon = shell_image(&exe, 64, true).expect("an icon");
        assert_eq!((icon.width(), icon.height()), (64, 64));
        assert!(icon.pixels().any(|p| p[3] != 0), "not empty");

        // A type without a handler has no thumbnail (the symbol stays),
        // but it has an icon.
        let odd = tmp.path().join("notes.manta-test-type");
        std::fs::write(&odd, b"x").unwrap();
        assert!(shell_image(&odd, 64, false).is_err());
        assert!(shell_image(&odd, 64, true).is_ok());
        assert!(shell_image(&tmp.path().join("missing.png"), 64, false).is_err());
    }
}
