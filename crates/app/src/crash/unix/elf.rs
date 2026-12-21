//! Linux and the other ELF systems: the binary is named by its GNU build
//! ID, and the signal stack of a thread is too small to walk the stack on.

use super::super::{exe_name, Image, MAX_FRAMES};
use super::SigBuf;

/// Only a stack overflow (SIGSEGV, SIGBUS) needs the signal stack, and
/// Linux's is small (8 kB on a thread Rust started): the other signals
/// stay on the thread's own stack.
pub(super) const ALWAYS_ON_SIGNAL_STACK: bool = false;

/// This many bytes of signal stack are enough to walk the stack on.
const ROOMY: usize = 64 * 1024;

/// Linux: a signal stack for the calling thread (the main thread, where
/// the app runs) with room to walk the stack on.
pub(super) fn prepare_signal_stack() {
    // SAFETY: a fresh mapping that is never freed becomes the thread's
    // signal stack.
    unsafe {
        let at = libc::mmap(
            std::ptr::null_mut(),
            2 * ROOMY,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        );
        if at == libc::MAP_FAILED {
            return;
        }
        let stack = libc::stack_t {
            ss_sp: at,
            ss_flags: 0,
            ss_size: 2 * ROOMY,
        };
        libc::sigaltstack(&stack, std::ptr::null_mut());
    }
}

/// Whether the handler runs where walking the stack is safe: on the
/// thread's own stack or on a roomy signal stack.
pub(super) fn room_to_unwind() -> bool {
    // SAFETY: only asks for the current signal stack (async-signal-safe).
    unsafe {
        let mut now: libc::stack_t = std::mem::zeroed();
        libc::sigaltstack(std::ptr::null(), &mut now) != 0
            || now.ss_flags & libc::SS_ONSTACK == 0
            || now.ss_size >= ROOMY
    }
}

/// Raw return addresses of the current stack (glibc; none elsewhere).
pub(in super::super) fn capture_addrs(buf: &mut [*mut libc::c_void; MAX_FRAMES]) -> usize {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: `buf` holds MAX_FRAMES pointers.
        let n = unsafe { libc::backtrace(buf.as_mut_ptr(), MAX_FRAMES as libc::c_int) };
        n.max(0) as usize
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        let _ = buf;
        0
    }
}

/// The main executable's name, build ID, load address and the size of the
/// whole image in memory.
pub(in super::super) fn main_image() -> Option<Image> {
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
    // SAFETY: the mapped ELF header of this executable.
    let (uuid, text_size) = unsafe { parse_elf(header) };
    Some(Image {
        name: exe_name(),
        uuid,
        base: header as usize,
        text_size,
    })
}

/// The GNU build ID (the `NT_GNU_BUILD_ID` note the linker writes) and
/// the size of the image in memory, from a mapped ELF header.
///
/// # Safety
/// `header` points to the mapped ELF header of a loaded image.
unsafe fn parse_elf(header: *const u8) -> (Option<String>, usize) {
    const PT_LOAD: u32 = 1;
    const PT_NOTE: u32 = 4;
    const ET_DYN: u16 = 3;
    const NT_GNU_BUILD_ID: u32 = 3;
    // SAFETY (for every read): the caller vouches for the image.
    let u16_at = |p: *const u8| unsafe { (p as *const u16).read_unaligned() };
    let u32_at = |p: *const u8| unsafe { (p as *const u32).read_unaligned() };
    let u64_at = |p: *const u8| unsafe { (p as *const u64).read_unaligned() as usize };
    let ident = unsafe { std::slice::from_raw_parts(header, 5) };
    // 64-bit, position independent (its addresses count from the header).
    if ident != [0x7f, b'E', b'L', b'F', 2] || u16_at(unsafe { header.add(0x10) }) != ET_DYN {
        return (None, 0);
    }
    let phoff = u64_at(unsafe { header.add(0x20) });
    let phentsize = u16_at(unsafe { header.add(0x36) }) as usize;
    let phnum = u16_at(unsafe { header.add(0x38) }) as usize;
    let mut id = None;
    let mut size = 0usize;
    for i in 0..phnum.min(64) {
        let ph = unsafe { header.add(phoff + i * phentsize) };
        let kind = u32_at(ph);
        let vaddr = u64_at(unsafe { ph.add(16) });
        let memsz = u64_at(unsafe { ph.add(40) });
        if kind == PT_LOAD {
            size = size.max(vaddr.saturating_add(memsz));
        }
        if kind != PT_NOTE || id.is_some() {
            continue;
        }
        // Notes: name size, description size, type, then both padded to 4.
        let mut off = 0usize;
        while off + 12 <= memsz {
            let note = unsafe { header.add(vaddr + off) };
            let namesz = u32_at(note) as usize;
            let descsz = u32_at(unsafe { note.add(4) }) as usize;
            let desc_at = 12 + namesz.next_multiple_of(4);
            if desc_at + descsz > memsz - off {
                break;
            }
            if u32_at(unsafe { note.add(8) }) == NT_GNU_BUILD_ID
                && namesz == 4
                && unsafe { std::slice::from_raw_parts(note.add(12), 4) } == b"GNU\0"
            {
                let desc = unsafe { std::slice::from_raw_parts(note.add(desc_at), descsz) };
                id = Some(desc.iter().map(|b| format!("{b:02x}")).collect());
                break;
            }
            off += desc_at + descsz.next_multiple_of(4);
        }
    }
    (id, size)
}

/// How to symbolicate the frames, for the signal handler's report.
pub(super) fn push_symbolicate_hint(b: &mut SigBuf, img: &Image) {
    b.push(b"\nSymbolicate the ");
    b.push(img.name.as_bytes());
    b.push(b" frames with an unstripped build of this release (same build ID):\n");
    b.push(b"  addr2line -f -C -e ");
    b.push(img.name.as_bytes());
    b.push(b" <offset> ...\n");
}
