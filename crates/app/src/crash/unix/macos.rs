//! macOS: the binary is a Mach-O image named by its `LC_UUID`, and the
//! signal stack Rust sets up has room to walk the stack on.

use super::super::{atos_arch, format_uuid, Image, MAX_FRAMES};
use super::SigBuf;

/// Every fatal signal is handled on the signal stack.
pub(super) const ALWAYS_ON_SIGNAL_STACK: bool = true;

/// Nothing to prepare: the signal stack is big enough.
pub(super) fn prepare_signal_stack() {}

/// Whether the handler runs where walking the stack is safe: always.
pub(super) fn room_to_unwind() -> bool {
    true
}

/// Raw return addresses of the current stack.
pub(in super::super) fn capture_addrs(buf: &mut [*mut libc::c_void; MAX_FRAMES]) -> usize {
    // SAFETY: `buf` holds MAX_FRAMES pointers.
    let n = unsafe { libc::backtrace(buf.as_mut_ptr(), MAX_FRAMES as libc::c_int) };
    n.max(0) as usize
}

/// The main executable's name, UUID, load address and `__TEXT` size.
pub(in super::super) fn main_image() -> Option<Image> {
    // The image this function is in: the executable (Manta links its
    // Rust code statically). Its base is the mapped Mach-O header.
    let mut info = libc::Dl_info {
        dli_fname: std::ptr::null(),
        dli_fbase: std::ptr::null_mut(),
        dli_sname: std::ptr::null(),
        dli_saddr: std::ptr::null_mut(),
    };
    let here = main_image as *const () as *const libc::c_void;
    // SAFETY: dladdr only reads the loader's tables.
    if unsafe { libc::dladdr(here, &mut info) } == 0 || info.dli_fbase.is_null() {
        return None;
    }
    let header = info.dli_fbase as *const u8;
    // SAFETY: a valid Mach-O header (64-bit on every Mac Manta runs on).
    let (uuid, text_size) = unsafe { parse_load_commands(header) };
    let name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "manta".into());
    Some(Image {
        name,
        uuid,
        base: header as usize,
        text_size,
    })
}

/// `LC_UUID` and the `__TEXT` segment size from a mapped Mach-O header.
///
/// # Safety
/// `header` points to a mapped 64-bit Mach-O header with its load commands.
unsafe fn parse_load_commands(header: *const u8) -> (Option<String>, usize) {
    const MH_MAGIC_64: u32 = 0xfeed_facf;
    const LC_SEGMENT_64: u32 = 0x19;
    const LC_UUID: u32 = 0x1b;
    // SAFETY (for every `rd`): the caller vouches for the load commands.
    let rd = |p: *const u8| unsafe { (p as *const u32).read_unaligned() };
    if rd(header) != MH_MAGIC_64 {
        return (None, 0);
    }
    let ncmds = rd(unsafe { header.add(16) });
    let mut p = unsafe { header.add(32) };
    let (mut uuid, mut text) = (None, 0usize);
    for _ in 0..ncmds {
        let cmd = rd(p);
        let size = rd(unsafe { p.add(4) }) as usize;
        if cmd == LC_UUID {
            let b = unsafe { std::slice::from_raw_parts(p.add(8), 16) };
            uuid = Some(format_uuid(b));
        } else if cmd == LC_SEGMENT_64 {
            let name = unsafe { std::slice::from_raw_parts(p.add(8), 16) };
            if name.starts_with(b"__TEXT\0") {
                text = unsafe { (p.add(32) as *const u64).read_unaligned() } as usize;
            }
        }
        if size == 0 {
            break;
        }
        p = unsafe { p.add(size) };
    }
    (uuid, text)
}

/// How to symbolicate the frames, for the signal handler's report.
pub(super) fn push_symbolicate_hint(b: &mut SigBuf, img: &Image) {
    b.push(b"\nSymbolicate the ");
    b.push(img.name.as_bytes());
    b.push(b" frames with the dSYM of this release (same UUID):\n  atos -arch ");
    b.push(atos_arch().as_bytes());
    b.push(b" -o ");
    b.push(img.name.as_bytes());
    b.push(b".dSYM/Contents/Resources/DWARF/");
    b.push(img.name.as_bytes());
    b.push(b" -l ");
    b.hex(img.base);
    b.push(b" <address> ...\n");
}
