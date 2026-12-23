//! What Melora asks of the operating system's window: the dark title bar (as in 2.x), hiding to
//! and coming back from the tray, the Recycle Bin and pictures on the clipboard. Windows only for now; elsewhere these do nothing.
//! 3.0 uses solid colours only, so there's no Mica (see Design in rust/README.md).

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The native window behind a Slint window, once it exists.
pub fn hwnd(window: &slint::Window) -> Option<isize> {
    let slint_handle = window.window_handle();
    let handle = slint_handle.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

pub fn apply(window: &slint::Window) {
    if let Some(h) = hwnd(window) {
        win::dark_title_bar(h);
    }
}

/// Minimized to the taskbar (and so due to go to the tray).
pub fn is_minimized(window: &slint::Window) -> bool {
    hwnd(window).is_some_and(win::is_minimized)
}

/// On screen, not minimized, and the window in front: what a click on the tray icon hides.
pub fn is_in_front(window: &slint::Window) -> bool {
    hwnd(window)
        .is_some_and(|h| win::is_visible(h) && !win::is_minimized(h) && win::is_foreground(h))
}

pub fn is_visible(window: &slint::Window) -> bool {
    hwnd(window).is_some_and(win::is_visible)
}

/// Writes a line to the log if Melora dies from something a panic hook can't see (a fault in a
/// native library, say), so a crash isn't silent.
pub fn log_crashes() {
    win::log_crashes();
}

/// Hides the window, leaving only the tray icon.
pub fn hide(window: &slint::Window) {
    if let Some(h) = hwnd(window) {
        win::hide(h);
    }
}

/// Shows a balloon on Melora's tray icon: the one in this process whose hidden window has class
/// `class`, with icon number `id`. False if it couldn't be found.
pub fn tray_balloon(class: &str, id: u32, title: &str, text: &str) -> bool {
    win::tray_balloon(class, id, title, text)
}

/// Opens a web page in the default browser.
pub fn open_url(url: &str) {
    // shortcut: Windows only (explorer hands it to the browser); macOS and Linux would use open and xdg-open.
    let _ = std::process::Command::new("explorer").arg(url).spawn();
}

/// Where the window is and whether it's maximized, as "left,top,right,bottom,maximized"
/// (screen pixels; the size it has when not maximized), to save between runs.
pub fn placement(window: &slint::Window) -> Option<String> {
    hwnd(window).and_then(win::placement)
}

/// Puts the window back where `placement` found it. Windows moves it onto a screen if that one
/// is gone.
pub fn set_placement(window: &slint::Window, saved: &str) {
    let n: Vec<i32> = saved
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    if let (Some(h), &[l, t, r, b, max]) = (hwnd(window), &n[..])
        && r - l >= 200
        && b - t >= 150
    {
        win::set_placement(h, [l, t, r, b], max != 0);
    }
}

/// One Melora per folder, as 2.x: true for the first. A second one asks the first to come to
/// the front (it notices in `show_requested`) and should then quit.
pub fn first_instance(id: &str) -> bool {
    win::first_instance(id)
}

/// Whether another launch asked this Melora to come to the front since the last call.
pub fn show_requested() -> bool {
    win::show_requested()
}

/// Moves a file to the Recycle Bin. Where there's no Recycle Bin (some USB drives), Windows asks
/// first whether to delete it for good. False if it's still there.
pub fn recycle(path: &std::path::Path) -> bool {
    win::recycle(path) && !path.exists()
}

/// A picture on the clipboard, as JPEG or PNG bytes: a picture file copied in Explorer, or a
/// picture copied from a browser or an editor. None if there's none.
pub fn clipboard_picture() -> Option<Vec<u8>> {
    match win::clipboard()? {
        Clip::File(path) => {
            let ext = path.extension()?.to_string_lossy().to_lowercase();
            ["jpg", "jpeg", "png"]
                .contains(&ext.as_str())
                .then(|| std::fs::read(&path).ok())
                .flatten()
        }
        Clip::Png(bytes) => Some(bytes),
        Clip::Dib(bytes) => crate::covers::dib_to_png(&bytes),
    }
}

/// What the clipboard holds that could be a picture.
pub enum Clip {
    File(std::path::PathBuf),
    Png(Vec<u8>),
    /// A Windows bitmap (BITMAPINFOHEADER and its pixels).
    Dib(Vec<u8>),
}

/// Brings the window back from the tray (or the taskbar) and to the front.
pub fn show(window: &slint::Window) {
    if let Some(h) = hwnd(window) {
        win::show(h);
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    #[link(name = "dwmapi", kind = "raw-dylib")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    #[link(name = "user32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn IsIconic(hwnd: isize) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn GetForegroundWindow() -> isize;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn FindWindowExW(
            parent: isize,
            after: isize,
            class: *const u16,
            title: *const u16,
        ) -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn GetWindowPlacement(hwnd: isize, wp: *mut WindowPlacement) -> i32;
        fn SetWindowPlacement(hwnd: isize, wp: *const WindowPlacement) -> i32;
        fn AllowSetForegroundWindow(pid: u32) -> i32;
    }

    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn CreateMutexW(attributes: *const c_void, owned: i32, name: *const u16) -> isize;
        fn CreateEventW(
            attributes: *const c_void,
            manual: i32,
            initial: i32,
            name: *const u16,
        ) -> isize;
        fn SetEvent(event: isize) -> i32;
        fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
        fn GetLastError() -> u32;
    }

    /// Windows' WINDOWPLACEMENT.
    #[repr(C)]
    #[derive(Default)]
    struct WindowPlacement {
        length: u32,
        flags: u32,
        show_cmd: u32,
        min_position: [i32; 2],
        max_position: [i32; 2],
        normal: [i32; 4],
    }

    const SW_SHOWNORMAL: u32 = 1;
    const SW_SHOWMAXIMIZED: u32 = 3;
    const WPF_RESTORETOMAXIMIZED: u32 = 2;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const ASFW_ANY: u32 = u32::MAX;

    pub fn placement(hwnd: isize) -> Option<String> {
        let mut wp = WindowPlacement {
            length: size_of::<WindowPlacement>() as u32,
            ..Default::default()
        };
        if unsafe { GetWindowPlacement(hwnd, &mut wp) } == 0 {
            return None;
        }
        // Minimized (or in the tray) from maximized still counts as maximized.
        let max = wp.show_cmd == SW_SHOWMAXIMIZED || wp.flags & WPF_RESTORETOMAXIMIZED != 0;
        let [l, t, r, b] = wp.normal;
        Some(format!("{l},{t},{r},{b},{}", u8::from(max)))
    }

    pub fn set_placement(hwnd: isize, normal: [i32; 4], max: bool) {
        let wp = WindowPlacement {
            length: size_of::<WindowPlacement>() as u32,
            show_cmd: if max { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL },
            normal,
            ..Default::default()
        };
        unsafe { SetWindowPlacement(hwnd, &wp) };
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    // The "come to the front" signal, made by the first Melora (0 in any other).
    static SHOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

    pub fn first_instance(id: &str) -> bool {
        // The mutex is never closed: Windows lets go of it when Melora exits.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, wide(id).as_ptr()) };
        let first = mutex == 0 || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS;
        let event =
            unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(&format!("{id}-show")).as_ptr()) };
        if first {
            SHOW.store(event, std::sync::atomic::Ordering::Relaxed);
        } else if event != 0 {
            unsafe {
                AllowSetForegroundWindow(ASFW_ANY); // let the running copy come to the front
                SetEvent(event);
            }
        }
        first
    }

    pub fn show_requested() -> bool {
        let event = SHOW.load(std::sync::atomic::Ordering::Relaxed);
        event != 0 && unsafe { WaitForSingleObject(event, 0) } == 0
    }

    #[cfg(test)]
    #[test]
    fn window_placement_has_windows_layout() {
        assert_eq!(size_of::<WindowPlacement>(), 44);
    }

    #[link(name = "shell32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIconData) -> i32;
    }

    /// Windows' NOTIFYICONDATAW (the full, current layout).
    #[repr(C)]
    struct NotifyIconData {
        size: u32,
        hwnd: isize,
        id: u32,
        flags: u32,
        callback_message: u32,
        icon: isize,
        tip: [u16; 128],
        state: u32,
        state_mask: u32,
        info: [u16; 256],
        timeout_or_version: u32,
        info_title: [u16; 64],
        info_flags: u32,
        guid: [u8; 16],
        balloon_icon: isize,
    }

    const NIM_MODIFY: u32 = 1;
    const NIF_INFO: u32 = 0x10;

    fn copy_into(dst: &mut [u16], text: &str) {
        let room = dst.len() - 1; // keep the last one as the end marker
        for (d, c) in dst.iter_mut().take(room).zip(text.encode_utf16()) {
            *d = c;
        }
    }

    pub fn tray_balloon(class: &str, id: u32, title: &str, text: &str) -> bool {
        let class: Vec<u16> = class.encode_utf16().chain([0]).collect();
        let me = std::process::id();
        let mut hwnd = 0;
        loop {
            // Several apps can use the same tray library, so take the window that's ours.
            hwnd = unsafe { FindWindowExW(0, hwnd, class.as_ptr(), std::ptr::null()) };
            if hwnd == 0 {
                return false;
            }
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == me {
                break;
            }
        }
        let mut data = NotifyIconData {
            size: size_of::<NotifyIconData>() as u32,
            hwnd,
            id,
            flags: NIF_INFO,
            callback_message: 0,
            icon: 0,
            tip: [0; 128],
            state: 0,
            state_mask: 0,
            info: [0; 256],
            timeout_or_version: 4000,
            info_title: [0; 64],
            info_flags: 0, // no icon in the balloon, as 2.x
            guid: [0; 16],
            balloon_icon: 0,
        };
        copy_into(&mut data.info, text);
        copy_into(&mut data.info_title, title);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) != 0 }
    }

    #[cfg(test)]
    #[test]
    fn notify_icon_data_has_windows_layout() {
        // NOTIFYICONDATAW is 976 bytes on 64-bit Windows; anything else and Windows ignores the call.
        assert_eq!(size_of::<NotifyIconData>(), 976);
    }

    // SAFETY (all below): plain calls on our own live window handle.

    pub fn dark_title_bar(hwnd: isize) {
        let dark: i32 = 1;
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark).cast(),
                4,
            )
        };
    }

    pub fn is_minimized(hwnd: isize) -> bool {
        unsafe { IsIconic(hwnd) != 0 }
    }

    pub fn is_visible(hwnd: isize) -> bool {
        unsafe { IsWindowVisible(hwnd) != 0 }
    }

    pub fn is_foreground(hwnd: isize) -> bool {
        unsafe { GetForegroundWindow() == hwnd }
    }

    pub fn hide(hwnd: isize) {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
            // Hidden in the tray, nothing needs the memory: let Windows take back what's idle.
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        chained: *const ExceptionRecord,
        address: *const c_void,
    }

    #[repr(C)]
    struct ExceptionPointers {
        record: *const ExceptionRecord,
        context: *const c_void,
    }

    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(
            filter: unsafe extern "system" fn(*const ExceptionPointers) -> i32,
        ) -> *const c_void;
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut isize) -> i32;
        fn GetModuleFileNameW(module: isize, name: *mut u16, size: u32) -> u32;
        fn GetCurrentProcess() -> isize;
        fn SetProcessWorkingSetSize(process: isize, min: usize, max: usize) -> i32;
    }

    /// Logs the exception code and which file the crash was in, then lets Windows finish the job.
    // shortcut: takes the log's lock, so a crash while the log itself is being written would hang.
    unsafe extern "system" fn crashed(info: *const ExceptionPointers) -> i32 {
        const FROM_ADDRESS_NO_REF: u32 = 0x4 | 0x2;
        unsafe {
            let record = &*(*info).record;
            let mut module = 0isize;
            let mut name = [0u16; 260];
            let mut file = String::from("?");
            if GetModuleHandleExW(FROM_ADDRESS_NO_REF, record.address, &mut module) != 0 {
                let n = GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32);
                file = String::from_utf16_lossy(&name[..n as usize]);
            }
            crate::log::write(&format!(
                "Crash: exception {:#010x} at {:#x} in {file} (+{:#x})",
                record.code,
                record.address as usize,
                (record.address as usize).wrapping_sub(module as usize)
            ));
        }
        0 // EXCEPTION_CONTINUE_SEARCH
    }

    pub fn log_crashes() {
        unsafe { SetUnhandledExceptionFilter(crashed) };
    }

    #[repr(C)]
    struct FileOp {
        hwnd: isize,
        func: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        aborted: i32,
        mappings: *mut c_void,
        title: *const u16,
    }

    #[link(name = "shell32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn SHFileOperationW(op: *mut FileOp) -> i32;
        fn DragQueryFileW(drop: isize, index: u32, file: *mut u16, size: u32) -> u32;
    }

    #[link(name = "user32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn OpenClipboard(owner: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardData(format: u32) -> isize;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
    }

    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn GlobalLock(mem: isize) -> *const u8;
        fn GlobalUnlock(mem: isize) -> i32;
        fn GlobalSize(mem: isize) -> usize;
    }

    pub fn recycle(path: &std::path::Path) -> bool {
        const FO_DELETE: u32 = 3;
        // Silent, no "are you sure", to the Recycle Bin, but warn before deleting for good.
        const FLAGS: u16 = 0x4 | 0x10 | 0x40 | 0x400 | 0x4000;
        // A list of paths, each ended by a 0, and the list by another.
        let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
        let mut op = FileOp {
            hwnd: 0,
            func: FO_DELETE,
            from: from.as_ptr(),
            to: std::ptr::null(),
            flags: FLAGS,
            aborted: 0,
            mappings: std::ptr::null_mut(),
            title: std::ptr::null(),
        };
        // SAFETY: `op` and the path it points to live through the call.
        unsafe { SHFileOperationW(&mut op) == 0 && op.aborted == 0 }
    }

    /// The bytes of a clipboard format's memory block.
    fn global_bytes(mem: isize) -> Option<Vec<u8>> {
        if mem == 0 {
            return None;
        }
        // SAFETY: the clipboard owns the block while it's open; it's copied out before closing.
        unsafe {
            let p = GlobalLock(mem);
            if p.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(p, GlobalSize(mem)).to_vec();
            GlobalUnlock(mem);
            Some(bytes)
        }
    }

    pub fn clipboard() -> Option<super::Clip> {
        const CF_DIB: u32 = 8;
        const CF_HDROP: u32 = 15;
        // SAFETY: plain clipboard calls; every path out of the open block closes it.
        unsafe {
            if OpenClipboard(0) == 0 {
                return None;
            }
            let png = RegisterClipboardFormatW(wide("PNG").as_ptr());
            let found = if IsClipboardFormatAvailable(CF_HDROP) != 0 {
                let drop = GetClipboardData(CF_HDROP);
                let mut name = [0u16; 1024];
                let n = DragQueryFileW(drop, 0, name.as_mut_ptr(), name.len() as u32) as usize;
                (n > 0).then(|| {
                    super::Clip::File(std::path::PathBuf::from(String::from_utf16_lossy(
                        &name[..n],
                    )))
                })
            } else if png != 0 && IsClipboardFormatAvailable(png) != 0 {
                global_bytes(GetClipboardData(png)).map(super::Clip::Png)
            } else if IsClipboardFormatAvailable(CF_DIB) != 0 {
                global_bytes(GetClipboardData(CF_DIB)).map(super::Clip::Dib)
            } else {
                None
            };
            CloseClipboard();
            found
        }
    }

    pub fn show(hwnd: isize) {
        unsafe {
            // Restore a minimized window to how it was (maximized or not); otherwise just show it.
            ShowWindow(
                hwnd,
                if IsIconic(hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn dark_title_bar(_: isize) {}
    pub fn is_minimized(_: isize) -> bool {
        false
    }
    pub fn is_visible(_: isize) -> bool {
        true
    }
    pub fn is_foreground(_: isize) -> bool {
        true
    }
    pub fn log_crashes() {}
    pub fn hide(_: isize) {}
    pub fn show(_: isize) {}
    pub fn placement(_: isize) -> Option<String> {
        None
    }
    pub fn set_placement(_: isize, _: [i32; 4], _: bool) {}
    pub fn first_instance(_: &str) -> bool {
        true
    }
    pub fn show_requested() -> bool {
        false
    }
    pub fn tray_balloon(_: &str, _: u32, _: &str, _: &str) -> bool {
        false
    }
    pub fn recycle(_: &std::path::Path) -> bool {
        false
    }
    pub fn clipboard() -> Option<super::Clip> {
        None
    }
}
