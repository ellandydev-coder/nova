//! Win32 parent for the VST3 view. Only the sandbox main thread touches HWNDs.
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Ole::OleInitialize},
    UI::WindowsAndMessaging::*,
};

const CLASS: *const u16 = windows_sys::w!("ProWaveVst3Editor");
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;

pub(crate) fn initialize() {
    // SAFETY: the sandbox main thread owns this apartment until process exit.
    unsafe { OleInitialize(null_mut()); }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Windows dispatches this callback for our class. Defer destruction until
    // the server has detached the view, including when close arrives in a modal loop.
    unsafe {
        if msg == WM_CLOSE {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 1);
            return 0;
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}

pub(crate) fn pump() {
    // SAFETY: dispatch messages on their owning thread, including plug-in timers.
    unsafe {
        let mut msg = MSG::default();
        for _ in 0..128 {
            if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 { break; }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub(crate) struct Window(HWND);

impl Window {
    pub(crate) fn new(name: &str) -> Option<Self> {
        // SAFETY: the class name and callback are static. Reopening uses the same class.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let class = WNDCLASSW {
                hInstance: module,
                lpfnWndProc: Some(procedure),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            RegisterClassW(&class);
            let hwnd = CreateWindowExW(0, CLASS, CLASS, STYLE, CW_USEDEFAULT, CW_USEDEFAULT,
                480, 320, null_mut(), null_mut(), module, std::ptr::null());
            if hwnd.is_null() { return None; }
            let window = Self(hwnd);
            window.set_title(name);
            Some(window)
        }
    }

    pub(crate) fn editor_parent(&self) -> crate::EditorParent {
        crate::EditorParent::Win32(self.0)
    }

    pub(crate) fn set_title(&self, title: &str) {
        let title: Vec<_> = title.encode_utf16().chain([0]).collect();
        // SAFETY: the title remains NUL-terminated through the synchronous call.
        unsafe { SetWindowTextW(self.0, title.as_ptr()); }
    }

    pub(crate) fn set_plugin_size(&self, width: u32, height: u32) {
        let mut rect = RECT { right: width.clamp(1, 32768) as i32,
            bottom: height.clamp(1, 32768) as i32, ..Default::default() };
        // SAFETY: adjust the client area for our fixed frame without moving or activating it.
        unsafe {
            if AdjustWindowRectEx(&mut rect, STYLE, 0, 0) != 0 {
                SetWindowPos(self.0, null_mut(), 0, 0, rect.right - rect.left,
                    rect.bottom - rect.top, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }

    pub(crate) fn show(&self) {
        // SAFETY: only called on the owner thread while the view is attached.
        unsafe { ShowWindow(self.0, SW_RESTORE); SetForegroundWindow(self.0); }
    }

    pub(crate) fn hide(&self) {
        // SAFETY: the server still owns the window.
        unsafe { ShowWindow(self.0, SW_HIDE); }
    }

    pub(crate) fn take_closed(&self) -> bool {
        // SAFETY: the user data is our close flag. A closed window is dropped this tick.
        unsafe { GetWindowLongPtrW(self.0, GWLP_USERDATA) != 0 || IsWindow(self.0) == 0 }
    }

    pub(crate) fn take_power_click(&self) -> bool { false }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the view has been removed or failed to attach, and we own this HWND.
        unsafe { DestroyWindow(self.0); }
    }
}

#[cfg(test)]
#[test]
fn close_is_deferred_until_the_view_can_detach() {
    let window = Window::new("Pro Wave test").expect("Win32 editor parent");
    window.set_plugin_size(480, 300);
    let mut rect = RECT::default();
    // SAFETY: the test owns this hidden window and pumps its messages on this thread.
    unsafe {
        assert_ne!(GetClientRect(window.0, &mut rect), 0);
        assert_eq!((rect.right, rect.bottom), (480, 300));
        assert_ne!(PostMessageW(window.0, WM_CLOSE, 0, 0), 0);
        pump();
        assert!(window.take_closed());
        assert_ne!(IsWindow(window.0), 0);
        let hwnd = window.0;
        drop(window);
        assert_eq!(IsWindow(hwnd), 0);
    }
}
