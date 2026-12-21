//! Thumbnails and icons on macOS: Quick Look draws what Finder shows
//! (PDF, video, HEIC, documents, the icons of apps and file types).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// Quick Look knows what it can draw: every type may be tried.
pub(super) fn can_quicklook(_name: &str) -> bool {
    true
}

/// Where the app with this bundle ID is installed.
pub(super) fn app_for_bundle_id(id: &str) -> Option<PathBuf> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;
    objc2::rc::autoreleasepool(|_| {
        let url = NSWorkspace::sharedWorkspace()
            .URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
        Some(PathBuf::from(url.path()?.to_string()))
    })
}

/// A Quick Look thumbnail of a local file (PDF, video, HEIC, document …).
pub(super) fn quicklook(path: &Path, px: u32, icon: bool) -> Result<image::RgbaImage, String> {
    use block2::RcBlock;
    use objc2::AllocAnyThread;
    use objc2_core_foundation::CGSize;
    use objc2_foundation::{NSError, NSString, NSURL};
    use objc2_quick_look_thumbnailing::{
        QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes,
        QLThumbnailGenerator, QLThumbnailRepresentation,
    };

    let (tx, rx) = mpsc::channel::<Result<image::RgbaImage, String>>();
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    // SAFETY: plain calls into QuickLookThumbnailing; the request and the
    // block live until the generator calls back (we wait for it below).
    unsafe {
        let req = QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
            QLThumbnailGenerationRequest::alloc(),
            &url,
            CGSize {
                width: px as f64,
                height: px as f64,
            },
            1.0,
            if icon {
                QLThumbnailGenerationRequestRepresentationTypes::Icon
            } else {
                QLThumbnailGenerationRequestRepresentationTypes::Thumbnail
            },
        );
        let block = RcBlock::new(
            move |rep: *mut QLThumbnailRepresentation, _err: *mut NSError| {
                let out = match rep.as_ref() {
                    Some(rep) => cgimage_rgba(&rep.CGImage()),
                    None => Err("no thumbnail".to_string()),
                };
                let _ = tx.send(out);
            },
        );
        QLThumbnailGenerator::sharedGenerator()
            .generateBestRepresentationForRequest_completionHandler(&req, &block);
        rx.recv_timeout(Duration::from_secs(15))
            .map_err(|_| "Quick Look timed out".to_string())?
    }
}

/// Draw a CGImage into an RGBA buffer (un-premultiplied for `image`).
fn cgimage_rgba(cg: &objc2_core_graphics::CGImage) -> Result<image::RgbaImage, String> {
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
        CGImageByteOrderInfo,
    };
    let w = CGImage::width(Some(cg));
    let h = CGImage::height(Some(cg));
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return Err(format!("bad thumbnail size {w}×{h}"));
    }
    let mut buf = vec![0u8; w * h * 4];
    let space = CGColorSpace::new_device_rgb().ok_or("no colour space")?;
    // SAFETY: `buf` outlives the context, which is dropped before reading.
    unsafe {
        let ctx = CGBitmapContextCreate(
            buf.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0,
        )
        .ok_or("no bitmap context")?;
        CGContext::draw_image(
            Some(&ctx),
            CGRect {
                origin: CGPoint { x: 0.0, y: 0.0 },
                size: CGSize {
                    width: w as f64,
                    height: h as f64,
                },
            },
            Some(cg),
        );
    }
    for px in buf.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    image::RgbaImage::from_raw(w as u32, h as u32, buf).ok_or_else(|| "bad buffer".to_string())
}
