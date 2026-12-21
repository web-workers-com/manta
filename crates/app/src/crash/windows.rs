//! Windows: the stack through `RtlCaptureStackBackTrace`, frames as
//! offsets into their modules, and a filter for unhandled exceptions in
//! the place of the signal handler.

use std::sync::atomic::Ordering;

use super::{
    exception_name, exe_name, now_secs, report_text, utc_stamp, Crash, Frame, Image, CONFIG,
    MAX_FRAMES, PREFIX,
};

/// Raw return addresses of the current stack.
pub(super) fn capture_addrs(buf: &mut [*mut libc::c_void; MAX_FRAMES]) -> usize {
    use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
    // SAFETY: `buf` holds MAX_FRAMES pointers.
    let n = unsafe {
        RtlCaptureStackBackTrace(
            0,
            MAX_FRAMES as u32,
            buf.as_mut_ptr().cast(),
            std::ptr::null_mut(),
        )
    };
    n as usize
}

/// Windows: the module `addr` lies in (its file name and base address).
fn module_of(addr: usize) -> Option<(String, usize)> {
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    let mut module = std::ptr::null_mut();
    let mut name = [0u16; 512];
    // SAFETY: the address is only looked up; the buffer is as long as said.
    let len = unsafe {
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            addr as *const u16,
            &mut module,
        ) == 0
        {
            return None;
        }
        GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) as usize
    };
    let path = String::from_utf16_lossy(&name[..len.min(name.len())]);
    let file = path.rsplit(['\\', '/']).next().unwrap_or("").to_string();
    (!file.is_empty()).then_some((file, module as usize))
}

/// Image and offset of each address (a stripped build has no symbols).
pub(super) fn resolve(
    addrs: &[*mut libc::c_void],
    _home: Option<&str>,
    _sens: &[String],
) -> Vec<Frame> {
    addrs
        .iter()
        .map(|&a| {
            let mut f = Frame {
                addr: a as usize,
                image: None,
                offset: None,
                symbol: None,
            };
            if let Some((file, base)) = module_of(a as usize) {
                f.image = Some(file);
                f.offset = Some((a as usize).wrapping_sub(base));
            }
            f
        })
        .collect()
}

/// The main executable's name, load address and the size of the whole
/// image in memory.
pub(super) fn main_image() -> Option<Image> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    // SAFETY: null asks for the executable itself.
    let base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    if base == 0 {
        return None;
    }
    // SAFETY: the mapped PE header of this executable: `e_lfanew` at
    // 0x3c leads to "PE\0\0", the optional header's SizeOfImage lies
    // 0x50 after it.
    let text_size = unsafe {
        let at = |off: usize| ((base + off) as *const u32).read_unaligned();
        let nt = at(0x3c) as usize;
        if at(nt) != 0x0000_4550 {
            return None;
        }
        at(nt + 0x50) as usize
    };
    Some(Image {
        name: exe_name(),
        uuid: None,
        base,
        text_size,
    })
}

/// A number for the calling thread (never 0).
pub(super) fn thread_id() -> usize {
    // SAFETY: always safe.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() as usize }
}

/// Installs the filter for unhandled exceptions.
pub(super) fn install_fault_handlers() {
    // SAFETY: the filter is a plain function that lives as long as the
    // program.
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(
            on_exception,
        ));
    }
}

/// Windows: an exception nobody handled (an access violation, an illegal
/// instruction, …) is about to end the program. Write the report, then
/// let Windows go on with it.
unsafe extern "system" fn on_exception(
    info: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS,
) -> i32 {
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    /// `EXCEPTION_CONTINUE_SEARCH`.
    const GO_ON: i32 = 0;
    if ONCE.swap(true, Ordering::SeqCst) {
        return GO_ON;
    }
    let Some(cfg) = CONFIG.get() else {
        return GO_ON;
    };
    // SAFETY: Windows hands over a valid record (or nothing).
    let (code, at) = unsafe {
        match info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) {
            Some(r) => (r.ExceptionCode as u32, r.ExceptionAddress as usize),
            None => (0, 0),
        }
    };
    let kind = format!("exception {}", exception_name(code));
    let mut addrs = [std::ptr::null_mut(); MAX_FRAMES];
    let n = capture_addrs(&mut addrs);
    // Where it happened first, then the stack that led to this function.
    let mut all: Vec<*mut libc::c_void> = Vec::with_capacity(n + 1);
    if at != 0 {
        all.push(at as *mut libc::c_void);
    }
    all.extend_from_slice(&addrs[..n]);
    let frames = resolve(&all, cfg.home.as_deref(), &[]);
    let text = report_text(
        &cfg.info,
        cfg.image.as_ref(),
        now_secs(),
        &Crash {
            kind: &kind,
            thread: "(exception)",
            message: &format!("fatal {kind}"),
            location: None,
            frames: &frames,
        },
    );
    let name = format!("{PREFIX}{}-signal.txt", utc_stamp(now_secs(), false));
    let _ = std::fs::write(cfg.dir.join(name), text);
    GO_ON
}
