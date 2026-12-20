//! The sandbox for external plugins on Windows. There is no tool like
//! `sandbox-exec` or bubblewrap to start a program through; the plugin's
//! process is created suspended, confined, and only then let run:
//!
//! - **always**: the process is in a job of its own. It ends when Manta
//!   ends, and it can't reach the clipboard, the desktop or other
//!   programs' windows;
//! - without `write_files`: the process runs at low integrity. Windows
//!   then refuses every write to the user's files and settings; only the
//!   plugin's data folder (also its `TEMP`), which Manta marks for that,
//!   can be written;
//! - without `run_programs`: the job allows one process, so the plugin
//!   can't start another program.
//!
//! Two differences to macOS and Linux, because Windows has no rule for
//! them short of an app container (which the usual interpreters don't
//! run in): a plugin without `read_files` can still read the files the
//! user can read, and a plugin without `network` can still reach the
//! network. Settings and the plugin's log say so.
//!
//! Node, Python and scripts for the command prompt run like this. Windows
//! PowerShell doesn't start at low integrity or with one process: a
//! plugin written in it has to declare `write_files` and `run_programs`.

use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::path::Path;
use std::process::Child;

use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
    SetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    GetSecurityDescriptorSacl, SetTokenInformation, TokenIntegrityLevel, ACL,
    LABEL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SID_AND_ATTRIBUTES, TOKEN_ADJUST_DEFAULT,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicUIRestrictions,
    JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_BASIC_UI_RESTRICTIONS,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_UILIMIT_DESKTOP,
    JOB_OBJECT_UILIMIT_DISPLAYSETTINGS, JOB_OBJECT_UILIMIT_EXITWINDOWS,
    JOB_OBJECT_UILIMIT_GLOBALATOMS, JOB_OBJECT_UILIMIT_HANDLES, JOB_OBJECT_UILIMIT_READCLIPBOARD,
    JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS, JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
};
use windows_sys::Win32::System::Threading::{
    OpenProcessToken, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
};

use super::Policy;

/// `CREATE_SUSPENDED`: the process waits until [`confine`] lets it run.
pub const CREATE_SUSPENDED: u32 = 0x0000_0004;
/// `SE_GROUP_INTEGRITY`: the SID in a token's label is its integrity level.
const SE_GROUP_INTEGRITY: u32 = 0x0000_0020;
const SDDL_REVISION_1: u32 = 1;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How the plugin's process is created: suspended, and with a console
/// that has no window.
pub const CREATION_FLAGS: u32 = CREATE_SUSPENDED | CREATE_NO_WINDOW;

/// What holds a plugin's process in its sandbox: the job. Dropping it ends
/// the process if it still runs.
pub struct Job(HANDLE);

// SAFETY: a job handle can be used and closed from any thread.
unsafe impl Send for Job {}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle is ours.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn last_error(what: &str) -> String {
    format!("{what}: {}", std::io::Error::last_os_error())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// What the sandbox does for `policy`, for the plugin's log.
pub fn describe(policy: Policy) -> String {
    let mut lines =
        vec!["job: ends with Manta; no clipboard, desktop or other programs' windows".to_string()];
    lines.push(if policy.write_files {
        "write_files: declared, files can be written".into()
    } else {
        "integrity: low, only the data folder can be written".into()
    });
    lines.push(if policy.run_programs {
        "run_programs: declared, programs can be started".into()
    } else {
        "job: one process, no other program can be started".into()
    });
    if !policy.read_files {
        lines.push("read_files: not declared, but Windows can't keep a plugin from reading the user's files".into());
    }
    if !policy.network {
        lines
            .push("network: not declared, but Windows can't keep a plugin from the network".into());
    }
    lines.join("\n")
}

/// Let processes of low integrity write into `dir` (the plugin's data
/// folder) and everything in it.
pub fn allow_low_integrity_writes(dir: &Path) -> Result<(), String> {
    let path: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    // A label: low integrity, inherited by files and folders inside.
    let sddl = wide("S:(ML;OICI;NW;;;LW)");
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: the descriptor is freed below; the ACL points into it and is
    // only used before that.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(last_error("no integrity label"));
        }
        let (mut present, mut defaulted) = (0, 0);
        let mut sacl: *mut ACL = std::ptr::null_mut();
        let ok = GetSecurityDescriptorSacl(descriptor, &mut present, &mut sacl, &mut defaulted)
            != 0
            && present != 0;
        let status = if ok {
            SetNamedSecurityInfoW(
                path.as_ptr(),
                SE_FILE_OBJECT,
                LABEL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
                sacl,
            )
        } else {
            1
        };
        LocalFree(descriptor);
        if status != 0 {
            return Err(format!(
                "the data folder can't be marked as writable for the plugin (error {status})"
            ));
        }
    }
    Ok(())
}

/// Lower the integrity of the (suspended) process to low.
fn lower_integrity(process: HANDLE) -> Result<(), String> {
    // SAFETY: token and SID are released; the label only points at the
    // SID while it lives.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(process, TOKEN_ADJUST_DEFAULT | TOKEN_QUERY, &mut token) == 0 {
            return Err(last_error("the plugin's token can't be opened"));
        }
        let mut sid = std::ptr::null_mut();
        let low = wide("S-1-16-4096");
        if ConvertStringSidToSidW(low.as_ptr(), &mut sid) == 0 {
            CloseHandle(token);
            return Err(last_error("no low integrity level"));
        }
        let label = TOKEN_MANDATORY_LABEL {
            Label: SID_AND_ATTRIBUTES {
                Sid: sid,
                Attributes: SE_GROUP_INTEGRITY,
            },
        };
        let ok = SetTokenInformation(
            token,
            TokenIntegrityLevel,
            (&label as *const TOKEN_MANDATORY_LABEL).cast(),
            std::mem::size_of::<TOKEN_MANDATORY_LABEL>() as u32,
        );
        let err = last_error("the plugin's integrity can't be lowered");
        LocalFree(sid);
        CloseHandle(token);
        if ok == 0 {
            return Err(err);
        }
    }
    Ok(())
}

/// A job for one plugin process.
fn job_for(policy: Policy, process: HANDLE) -> Result<Job, String> {
    // SAFETY: plain calls with structures of the right size; the job is
    // closed again when something fails (by `Job`).
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return Err(last_error("no job"));
        }
        let job = Job(job);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if !policy.run_programs {
            limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
            limits.BasicLimitInformation.ActiveProcessLimit = 1;
        }
        if SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
        {
            return Err(last_error("the job's limits can't be set"));
        }
        let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP
                | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
                | JOB_OBJECT_UILIMIT_EXITWINDOWS
                | JOB_OBJECT_UILIMIT_GLOBALATOMS
                | JOB_OBJECT_UILIMIT_HANDLES
                | JOB_OBJECT_UILIMIT_READCLIPBOARD
                | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                | JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
        };
        if SetInformationJobObject(
            job.0,
            JobObjectBasicUIRestrictions,
            (&ui as *const JOBOBJECT_BASIC_UI_RESTRICTIONS).cast(),
            std::mem::size_of::<JOBOBJECT_BASIC_UI_RESTRICTIONS>() as u32,
        ) == 0
        {
            return Err(last_error("the job's limits can't be set"));
        }
        if AssignProcessToJobObject(job.0, process) == 0 {
            return Err(last_error("the plugin can't be put into its job"));
        }
        Ok(job)
    }
}

/// Let the suspended process run: resume its threads (one, at this point).
pub fn resume(pid: u32) -> Result<(), String> {
    // SAFETY: the snapshot and every thread handle are closed again.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(last_error("the plugin's threads can't be listed"));
        }
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut resumed = 0;
        let mut more = Thread32First(snapshot, &mut entry);
        while more != 0 {
            if entry.th32OwnerProcessID == pid {
                let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                if !thread.is_null() {
                    if ResumeThread(thread) != u32::MAX {
                        resumed += 1;
                    }
                    CloseHandle(thread);
                }
            }
            more = Thread32Next(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        if resumed == 0 {
            return Err("the plugin's process can't be resumed".into());
        }
    }
    Ok(())
}

/// Confine the suspended `child` as `policy` says, then let it run. On an
/// error the process has not run a single instruction; the caller ends it.
pub fn confine(child: &Child, policy: Policy) -> Result<Job, String> {
    let process = child.as_raw_handle() as HANDLE;
    if !policy.write_files {
        lower_integrity(process)?;
    }
    let job = job_for(policy, process)?;
    resume(child.id())?;
    Ok(job)
}
