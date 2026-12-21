//! Unix (macOS, Linux): the stack through `backtrace` and `dladdr`, and a
//! handler for the fatal signals that writes its report with
//! async-signal-safe calls only.
//!
//! What macOS and the ELF systems do differently (the binary's identity,
//! the signal stack, how to symbolicate) is in `macos` and `elf`.

use std::ffi::CStr;
use std::path::Path;
use std::sync::atomic::Ordering;

use super::{scrub, write_stamp, Config, Frame, CONFIG, MAX_FRAMES, PANIC_THREAD};

#[cfg(not(target_os = "macos"))]
mod elf;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(not(target_os = "macos"))]
use elf as os;
#[cfg(target_os = "macos")]
use macos as os;

pub(super) use os::{capture_addrs, main_image};

/// Image, offset and symbol of each address (not signal-safe).
pub(super) fn resolve(
    addrs: &[*mut libc::c_void],
    home: Option<&str>,
    sens: &[String],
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
            let mut info = libc::Dl_info {
                dli_fname: std::ptr::null(),
                dli_fbase: std::ptr::null_mut(),
                dli_sname: std::ptr::null(),
                dli_saddr: std::ptr::null_mut(),
            };
            // SAFETY: dladdr only reads the loader's tables.
            if unsafe { libc::dladdr(a as *const libc::c_void, &mut info) } != 0 {
                if !info.dli_fname.is_null() {
                    // SAFETY: a C string owned by dyld.
                    let path = unsafe { CStr::from_ptr(info.dli_fname) }.to_string_lossy();
                    f.image = Some(
                        Path::new(path.as_ref())
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| scrub(&path, home, sens)),
                    );
                    f.offset = Some((a as usize).wrapping_sub(info.dli_fbase as usize));
                }
                if !info.dli_sname.is_null() {
                    // SAFETY: as above.
                    let sym = unsafe { CStr::from_ptr(info.dli_sname) }.to_string_lossy();
                    f.symbol = Some(scrub(&sym, home, sens));
                }
            }
            f
        })
        .collect()
}

/// A number for the calling thread (never 0).
pub(super) fn thread_id() -> usize {
    // SAFETY: always safe.
    unsafe { libc::pthread_self() as usize }
}

const SIGNALS: [(libc::c_int, &str); 5] = [
    (libc::SIGSEGV, "SIGSEGV"),
    (libc::SIGBUS, "SIGBUS"),
    (libc::SIGILL, "SIGILL"),
    (libc::SIGFPE, "SIGFPE"),
    (libc::SIGABRT, "SIGABRT"),
];

/// The handlers that were installed before ours (Rust's stack overflow
/// handler for SIGSEGV / SIGBUS), restored before the signal goes on.
static mut PREVIOUS: [std::mem::MaybeUninit<libc::sigaction>; 5] =
    [const { std::mem::MaybeUninit::uninit() }; 5];

/// Installs the handler for the fatal signals.
pub(super) fn install_fault_handlers() {
    // Load the unwinder now: its first use may allocate.
    let mut warm = [std::ptr::null_mut(); MAX_FRAMES];
    capture_addrs(&mut warm);
    os::prepare_signal_stack();
    for (i, (sig, _)) in SIGNALS.iter().enumerate() {
        // The signal stack is what a stack overflow needs (SIGSEGV,
        // SIGBUS). Linux's is small (8 kB on a thread Rust started):
        // the other signals stay on the thread's own stack there.
        let on_stack = os::ALWAYS_ON_SIGNAL_STACK || matches!(*sig, libc::SIGSEGV | libc::SIGBUS);
        // SAFETY: plain sigaction calls; PREVIOUS is written here, once,
        // before the handler can run.
        unsafe {
            let mut act: libc::sigaction = std::mem::zeroed();
            act.sa_sigaction = on_signal as *const () as usize;
            act.sa_flags = if on_stack { libc::SA_ONSTACK } else { 0 };
            libc::sigemptyset(&mut act.sa_mask);
            let prev = &raw mut PREVIOUS;
            libc::sigaction(*sig, &act, (*prev)[i].as_mut_ptr());
        }
    }
}

/// The handler's two buffers: not on its stack, which may be small.
static mut SIG_PATH: SigBuf = SigBuf {
    data: [0; 8192],
    len: 0,
};
static mut SIG_TEXT: SigBuf = SigBuf {
    data: [0; 8192],
    len: 0,
};

/// A fixed buffer the signal handler formats into (no allocation).
struct SigBuf {
    data: [u8; 8192],
    len: usize,
}

impl SigBuf {
    fn push(&mut self, b: &[u8]) {
        let n = b.len().min(self.data.len() - self.len);
        self.data[self.len..self.len + n].copy_from_slice(&b[..n]);
        self.len += n;
    }
    fn hex(&mut self, v: usize) {
        let mut tmp = [0u8; 18];
        tmp[0] = b'0';
        tmp[1] = b'x';
        let mut n = 2;
        let mut started = false;
        for shift in (0..16).rev() {
            let d = (v >> (shift * 4)) & 0xf;
            if d != 0 || started || shift == 0 {
                started = true;
                tmp[n] = b"0123456789abcdef"[d];
                n += 1;
            }
        }
        self.push(&tmp[..n]);
    }
    /// 16 hex digits, no prefix.
    fn hex16(&mut self, v: usize) {
        let mut tmp = [0u8; 16];
        for (k, t) in tmp.iter_mut().enumerate() {
            *t = b"0123456789abcdef"[(v >> ((15 - k) * 4)) & 0xf];
        }
        self.push(&tmp);
    }
    fn dec(&mut self, v: usize) {
        let mut tmp = [0u8; 20];
        let mut n = tmp.len();
        let mut v = v;
        loop {
            n -= 1;
            tmp[n] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.push(&tmp[n..]);
    }
}

/// Write a minimal report with only async-signal-safe calls, then let the
/// signal go on to the previous handler (or the default: the process ends).
extern "C" fn on_signal(sig: libc::c_int) {
    let idx = SIGNALS.iter().position(|(s, _)| *s == sig);
    // SAFETY: async-signal-safe calls only (time, open, write, close,
    // backtrace after the warm-up, sigaction, raise, pthread_self).
    unsafe {
        let after_panic = sig == libc::SIGABRT
            && PANIC_THREAD.load(Ordering::SeqCst) == libc::pthread_self() as usize;
        if let (Some(cfg), Some(i), false) = (CONFIG.get(), idx, after_panic) {
            write_signal_report(cfg, SIGNALS[i].1);
        }
        if let Some(i) = idx {
            let prev = &raw const PREVIOUS;
            libc::sigaction(sig, (*prev)[i].as_ptr(), std::ptr::null_mut());
        }
        // A fault repeats when the handler returns and then reaches the
        // previous handler; an abort has to be raised again.
        if sig == libc::SIGABRT {
            libc::raise(sig);
        }
    }
}

unsafe fn write_signal_report(cfg: &Config, name: &str) {
    let secs = unsafe { libc::time(std::ptr::null_mut()) } as i64;
    let mut stamp = [0u8; 19];
    // SAFETY: a fatal signal is handled once; nothing else uses these.
    let (path, b) = unsafe {
        let (path, text) = (&raw mut SIG_PATH, &raw mut SIG_TEXT);
        (&mut *path, &mut *text)
    };
    path.len = 0;
    b.len = 0;
    path.push(&cfg.sig_prefix);
    let n = write_stamp(&mut stamp, secs, false);
    path.push(&stamp[..n]);
    path.push(b"-signal.txt\0");
    let fd = unsafe {
        libc::open(
            path.data.as_ptr() as *const libc::c_char,
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            0o600,
        )
    };
    if fd < 0 {
        return;
    }
    b.push(&cfg.sig_header);
    b.push(b"Time: ");
    let n = write_stamp(&mut stamp, secs, true);
    b.push(&stamp[..n]);
    b.push(b" UTC\nKind: signal ");
    b.push(name.as_bytes());
    b.push(b"\nThread: (signal)\nMessage: fatal signal ");
    b.push(name.as_bytes());
    b.push(b"\n");
    b.push(&cfg.sig_binary);
    let mut addrs = [std::ptr::null_mut(); MAX_FRAMES];
    let count = if os::room_to_unwind() {
        capture_addrs(&mut addrs)
    } else {
        0
    };
    b.push(b"\nBacktrace:\n");
    if count == 0 {
        // Some systems can't unwind from a signal handler.
        b.push(b"  (no frames available)\n");
    }
    for (i, a) in addrs[..count].iter().enumerate() {
        let a = *a as usize;
        // Like `format_frame`: "  3  0x0000000100004f20".
        b.push(if i < 10 {
            b"  "
        } else if i < 100 {
            b" "
        } else {
            b""
        });
        b.dec(i);
        b.push(b"  0x");
        b.hex16(a);
        if let Some(img) = &cfg.image {
            if a >= img.base && a < img.base + img.text_size {
                b.push(b"  ");
                b.push(img.name.as_bytes());
                b.push(b" + ");
                b.hex(a - img.base);
            }
        }
        b.push(b"\n");
    }
    if let Some(img) = &cfg.image {
        os::push_symbolicate_hint(b, img);
    }
    unsafe {
        libc::write(fd, b.data.as_ptr() as *const libc::c_void, b.len);
        libc::close(fd);
    }
}
