//! One running copy per user. Starting PDF Studio again brings the open window to the front and hands it the files.

use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static CONTEXT: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();
static REQUESTS: std::sync::Mutex<Option<Receiver<Vec<String>>>> = std::sync::Mutex::new(None);

/// The main window is there and can be brought to the front.
pub fn window(handle: isize, ctx: &egui::Context) {
    WINDOW.store(handle, Ordering::Release);
    let _ = CONTEXT.set(ctx.clone());
}

/// Command lines of copies that were started meanwhile.
pub fn requests() -> Vec<Vec<String>> {
    REQUESTS.lock().ok().and_then(|slot| slot.as_ref().map(|r| r.try_iter().collect())).unwrap_or_default()
}

fn inbox() -> PathBuf {
    crate::paths::data_dir().join("open-requests")
}

/// Hands over the command line. Relative paths would mean something else to the other copy.
fn send(args: &[String]) {
    let args: Vec<String> = args.iter().map(|a| if a.starts_with("--") { a.clone() } else { std::path::absolute(a).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| a.clone()) }).collect();
    let _ = std::fs::create_dir_all(inbox());
    if let Ok(json) = serde_json::to_vec(&args) {
        let _ = crate::paths::write_atomic(&inbox().join(format!("{}.json", std::process::id())), &json);
    }
}

fn receive(out: &Sender<Vec<String>>) {
    for path in std::fs::read_dir(inbox()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
        let args = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let _ = std::fs::remove_file(&path);
        if let Some(args) = args {
            let _ = out.send(args);
        }
    }
}

/// False when another copy is running: it has been told, and this one can end.
#[cfg(windows)]
pub fn claim() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, WAIT_ABANDONED, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForSingleObject};
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

    use sha2::Digest;
    let key = hex::encode(&sha2::Sha256::digest(crate::paths::data_dir().to_string_lossy().to_lowercase().as_bytes())[..8]);
    let wide = |kind: &str| format!("Local\\PDFStudio-{kind}-{key}\0").encode_utf16().collect::<Vec<u16>>();
    // Both handles stay open until the program ends.
    let (mutex, event, running) = unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 1, wide("running").as_ptr());
        let running = GetLastError() == ERROR_ALREADY_EXISTS;
        (mutex, CreateEventW(std::ptr::null(), 0, 0, wide("show").as_ptr()), running)
    };
    if mutex.is_null() || event.is_null() {
        return true;
    }
    if running {
        // After an update the previous version needs a moment to close.
        let owned = |ms: u32| matches!(unsafe { WaitForSingleObject(mutex, ms) }, WAIT_OBJECT_0 | WAIT_ABANDONED);
        let updated = std::env::var_os(crate::update::RESTARTED).is_some();
        if !(updated && owned(20_000)) {
            let args: Vec<String> = std::env::args().skip(1).collect();
            // Closing right now? Then this copy takes over.
            if !owned(300) {
                send(&args);
                unsafe {
                    AllowSetForegroundWindow(u32::MAX);
                    SetEvent(event);
                }
                return false;
            }
        }
    }
    let (sender, receiver) = channel();
    if let Ok(mut slot) = REQUESTS.lock() {
        *slot = Some(receiver);
    }
    let _ = std::fs::remove_dir_all(inbox());
    let event = event as isize;
    std::thread::spawn(move || {
        while unsafe { WaitForSingleObject(event as _, INFINITE) } == WAIT_OBJECT_0 {
            receive(&sender);
            show();
        }
    });
    true
}

#[cfg(windows)]
fn show() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};
    let window = WINDOW.load(Ordering::Acquire) as *mut core::ffi::c_void;
    if !window.is_null() {
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
    }
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

#[cfg(not(windows))]
pub fn claim() -> bool {
    let _ = (send, receive, channel::<Vec<String>>, &WINDOW, &CONTEXT);
    true
}

/// Windows groups windows and pinned icons by this name. It is the one version 3 used, so a pinned icon keeps working.
pub fn identify() {
    #[cfg(windows)]
    {
        let name: Vec<u16> = "com.regualos.pdfstudio\0".encode_utf16().collect();
        unsafe { windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(name.as_ptr()) };
    }
}
