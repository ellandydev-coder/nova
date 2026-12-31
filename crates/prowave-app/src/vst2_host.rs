//! Minimal VST2 (.dll) host: loading, audio processing and a native editor window.
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use prowave_engine::{Fx, FxKind};

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::*;
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::*;
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

#[repr(C)]
struct AEffect {
    magic: i32,
    dispatcher: Option<
        extern "system" fn(*mut AEffect, i32, i32, isize, *mut std::ffi::c_void, f32) -> isize,
    >,
    process: Option<
        extern "system" fn(*mut AEffect, *mut *mut f32, *mut *mut f32, i32),
    >,
    set_parameter: Option<extern "system" fn(*mut AEffect, i32, f32)>,
    get_parameter: Option<extern "system" fn(*mut AEffect, i32) -> f32>,
    num_programs: i32,
    num_params: i32,
    num_inputs: i32,
    num_outputs: i32,
    flags: i32,
    resvd1: isize,
    resvd2: isize,
    initial_delay: i32,
    real_qualities: i32,
    off_qualities: i32,
    io_ratio: f32,
    object: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
    unique_id: i32,
    version: i32,
    process_replacing:
        Option<extern "system" fn(*mut AEffect, *mut *mut f32, *mut *mut f32, i32)>,
    process_double_replacing:
        Option<extern "system" fn(*mut AEffect, *mut *mut f64, *mut *mut f64, i32)>,
    future: [u8; 56],
}

#[repr(C)]
struct ERect {
    left: i16,
    top: i16,
    right: i16,
    bottom: i16,
}

const EFF_OPEN: i32 = 0;
const EFF_CLOSE: i32 = 1;
const EFF_SET_SAMPLE_RATE: i32 = 10;
const EFF_SET_BLOCK_SIZE: i32 = 11;
const EFF_MAINS_CHANGED: i32 = 12;
const EFF_EDIT_GET_RECT: i32 = 13;
const EFF_EDIT_OPEN: i32 = 14;
const EFF_EDIT_CLOSE: i32 = 15;

const EFF_FLAGS_HAS_EDITOR: i32 = 1;

type PluginMain = extern "system" fn(
    host: extern "system" fn(
        *mut AEffect,
        i32,
        i32,
        isize,
        *mut std::ffi::c_void,
        f32,
    ) -> isize,
) -> *mut AEffect;

#[repr(C)]
struct VstTimeInfo {
    sample_pos: f64,
    sample_rate: f64,
    nano_seconds: f64,
    ppq_pos: f64,
    tempo: f64,
    bar_start_pos: f64,
    cycle_start_pos: f64,
    cycle_end_pos: f64,
    time_sig_numerator: i32,
    time_sig_denominator: i32,
    smpte_offset: i32,
    smpte_frame_rate: i32,
    samples_to_next_clock: i32,
    flags: i32,
}

static mut TIME_INFO: VstTimeInfo = VstTimeInfo {
    sample_pos: 0.0,
    sample_rate: 44100.0,
    nano_seconds: 0.0,
    ppq_pos: 0.0,
    tempo: 120.0,
    bar_start_pos: 0.0,
    cycle_start_pos: 0.0,
    cycle_end_pos: 0.0,
    time_sig_numerator: 4,
    time_sig_denominator: 4,
    smpte_offset: 0,
    smpte_frame_rate: 0,
    samples_to_next_clock: 0,
    flags: 0,
};

extern "system" fn host_callback(
    _effect: *mut AEffect,
    opcode: i32,
    _index: i32,
    _value: isize,
    _ptr: *mut std::ffi::c_void,
    _opt: f32,
) -> isize {
    match opcode {
        1 => 2400, // audioMasterVersion
        7 | 12 => unsafe { &TIME_INFO as *const _ as isize }, // audioMasterGetTime (best effort)
        _ => 0,
    }
}

unsafe fn dispatch(
    effect: *mut AEffect,
    opcode: i32,
    index: i32,
    value: isize,
    ptr: *mut std::ffi::c_void,
    opt: f32,
) -> isize {
    if effect.is_null() {
        return 0;
    }
    if let Some(d) = (*effect).dispatcher {
        d(effect, opcode, index, value, ptr, opt)
    } else {
        0
    }
}

pub struct Vst2Instance {
    _lib: libloading::Library,
    effect: *mut AEffect,
    #[cfg(target_os = "windows")]
    editor_hwnd: Option<isize>,
    #[cfg(target_os = "windows")]
    editor_thread: Option<std::thread::JoinHandle<()>>,
    #[cfg(not(target_os = "windows"))]
    _editor: (),
}

// Safety: we guard access with a Mutex in the registry.
unsafe impl Send for Vst2Instance {}

struct Slot {
    path: PathBuf,
    name: &'static str,
    shared: Option<Arc<Mutex<Vst2Instance>>>,
    rate: f32,
    error: Option<String>,
}

static REGISTRY: Mutex<Vec<Slot>> = Mutex::new(Vec::new());

fn ensure_slot(id: u32) -> usize {
    let _ = id;
    0
}

pub fn add(path: &Path) -> u32 {
    let mut reg = REGISTRY.lock().unwrap();
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("VST2")
        .to_string();
    let name_leaked: &'static str = Box::leak(name.into_boxed_str());
    reg.push(Slot {
        path: path.to_path_buf(),
        name: name_leaked,
        shared: None,
        rate: 0.0,
        error: None,
    });
    reg.len() as u32
}

pub fn name(id: u32) -> &'static str {
    let reg = REGISTRY.lock().unwrap();
    reg.get((id as usize).saturating_sub(1))
        .map(|s| s.name)
        .unwrap_or("VST2 Plugin")
}

pub fn path(id: u32) -> Option<PathBuf> {
    let reg = REGISTRY.lock().unwrap();
    reg.get((id as usize).saturating_sub(1))
        .map(|s| s.path.clone())
}

fn log(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("C:\\Users\\52462\\Downloads\\nova\\vst2.log")
    {
        let _ = writeln!(f, "{}", msg);
    }
}

fn dll_arch(path: &Path) -> Result<u16, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return Err("not a PE file".into());
    }
    let pe_offset = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if pe_offset + 6 > bytes.len() || &bytes[pe_offset..pe_offset + 4] != b"PE\0\0" {
        return Err("bad PE header".into());
    }
    let machine = u16::from_le_bytes([bytes[pe_offset + 4], bytes[pe_offset + 5]]);
    Ok(machine)
}

fn instantiate_inner(path: &Path, sample_rate: f32) -> Result<Vst2Instance, String> {
    log(&format!("instantiate start: {}", path.display()));
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (path, sample_rate);
        return Err("VST2 not supported on this platform".into());
    }
    #[cfg(target_os = "windows")]
    {
        // Reject 32-bit DLLs in this 64-bit process.
        match dll_arch(path) {
            Ok(0x014c) => {
                log("reject: 32-bit DLL");
                return Err("plugin de 32 bits no soportado".into());
            }
            Ok(0x8664) => {}
            Ok(m) => {
                log(&format!("unknown arch: {m:#x}"));
                return Err(format!("arquitectura no soportada ({m:#x})"));
            }
            Err(e) => {
                log(&format!("arch read error: {e}"));
                return Err(e);
            }
        }
        let lib = match unsafe { libloading::Library::new(path) } {
            Ok(l) => l,
            Err(e) => {
                log(&format!("load lib error: {e}"));
                return Err(e.to_string());
            }
        };
        let main_fn: libloading::Symbol<PluginMain> = match unsafe {
            lib.get(b"VSTPluginMain\0")
                .or_else(|_| lib.get(b"main\0"))
        } {
            Ok(s) => s,
            Err(e) => {
                log(&format!("entry point error: {e}"));
                return Err(e.to_string());
            }
        };
        let effect = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            main_fn(host_callback)
        })) {
            Ok(e) => e,
            Err(_) => {
                log("panic in main_fn");
                return Err("panic al inicializar el plugin".into());
            }
        };
        if effect.is_null() {
            log("plugin returned null effect");
            return Err("plugin returned no effect".into());
        }
        log("calling effOpen...");
        let r1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            dispatch(effect, EFF_OPEN, 0, 0, std::ptr::null_mut(), 0.0)
        }));
        log(&format!("effOpen result: {:?}", r1));
        let r2 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            dispatch(effect, EFF_SET_SAMPLE_RATE, 0, 0, std::ptr::null_mut(), sample_rate)
        }));
        log(&format!("effSetSampleRate result: {:?}", r2));
        let r3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            dispatch(effect, EFF_SET_BLOCK_SIZE, 0, 128, std::ptr::null_mut(), 0.0)
        }));
        log(&format!("effSetBlockSize result: {:?}", r3));
        let r4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            dispatch(effect, EFF_MAINS_CHANGED, 0, 1, std::ptr::null_mut(), 0.0)
        }));
        log(&format!("effMainsChanged result: {:?}", r4));
        if r1.is_err() || r2.is_err() || r3.is_err() || r4.is_err() {
            return Err("fallo al inicializar el plugin".into());
        }
        Ok(Vst2Instance {
            _lib: lib,
            effect,
            #[cfg(target_os = "windows")]
            editor_hwnd: None,
            #[cfg(target_os = "windows")]
            editor_thread: None,
            #[cfg(not(target_os = "windows"))]
            _editor: (),
        })
    }
}

fn instantiate(path: &Path, sample_rate: f32) -> Result<Vst2Instance, String> {
    let path = path.to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(instantiate_inner(&path, sample_rate));
    });
    match rx.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(res) => res,
        Err(_) => {
            log("instantiate timeout");
            Err("el plugin tardó demasiado en responder".into())
        }
    }
}

fn ensure_instance(id: u32, sample_rate: f32) {
    if id == 0 {
        return;
    }
    let mut reg = REGISTRY.lock().unwrap();
    let idx = (id as usize).saturating_sub(1);
    if idx >= reg.len() {
        return;
    }
    let slot = &mut reg[idx];
    // The rate reserves this slot while the worker loads it, including failed attempts.
    if slot.rate == sample_rate {
        return;
    }
    slot.rate = sample_rate;
    slot.error = None;
    let old = slot.shared.take();
    let path = slot.path.clone();
    drop(reg);
    std::thread::spawn(move || {
        drop(old);
        let result = instantiate(&path, sample_rate);
        let mut reg = REGISTRY.lock().unwrap();
        let slot = &mut reg[idx];
        if slot.rate != sample_rate {
            return;
        }
        match result {
            Ok(inst) => slot.shared = Some(Arc::new(Mutex::new(inst))),
            Err(e) => slot.error = Some(e),
        }
        drop(reg);
        crate::hosted_plugins::vst2_ready();
    });
}

pub fn shared(id: u32) -> Option<Arc<Mutex<Vst2Instance>>> {
    if id == 0 {
        return None;
    }
    let reg = REGISTRY.lock().unwrap();
    let idx = (id as usize).saturating_sub(1);
    reg.get(idx).and_then(|s| s.shared.clone())
}

pub fn error(id: u32) -> Option<String> {
    let reg = REGISTRY.lock().unwrap();
    let idx = (id as usize).saturating_sub(1);
    reg.get(idx).and_then(|s| s.error.clone())
}

pub fn fx(id: u32, bypass: bool, sample_rate: f32) -> Fx {
    ensure_instance(id, sample_rate);
    let mut fx = Fx::new(FxKind::Plugin, [0.0; prowave_engine::MAX_FX_PARAMS], bypass, sample_rate);
    if let Some(sh) = shared(id) {
        fx.set_plugin(Box::new(Vst2BlockEffect { shared: sh }));
    }
    fx
}

pub fn has_editor(id: u32) -> bool {
    let sh = match shared(id) {
        Some(s) => s,
        None => return false,
    };
    let inst = match sh.lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    #[cfg(target_os = "windows")]
    {
        unsafe { ((*inst.effect).flags & EFF_FLAGS_HAS_EDITOR) != 0 }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn open_editor(id: u32) -> Result<(), String> {
    log(&format!("open_editor id={id}"));
    let sh = shared(id).ok_or_else(|| "plugin not loaded".to_string())?;
    let mut inst = sh.lock().map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "windows"))]
    {
        let _ = &mut inst;
        return Err("VST2 editor not supported on this platform".into());
    }
    #[cfg(target_os = "windows")]
    {
        if inst.editor_hwnd.is_some() {
            return Ok(());
        }
        let effect = inst.effect;
        let has_ed = unsafe { ((*effect).flags & EFF_FLAGS_HAS_EDITOR) != 0 };
        if !has_ed {
            return Err("plugin has no editor".into());
        }
        // get rect
        let mut rect_ptr: *mut ERect = std::ptr::null_mut();
        unsafe {
            dispatch(effect, EFF_EDIT_GET_RECT, 0, 0, &mut rect_ptr as *mut _ as *mut _, 0.0);
        }
        let (w, h) = if !rect_ptr.is_null() {
            let r = unsafe { &*rect_ptr };
            (
                (r.right - r.left).max(100) as i32,
                (r.bottom - r.top).max(100) as i32,
            )
        } else {
            (400, 300)
        };
        // create window in a separate thread
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            unsafe {
                let class_name: Vec<u16> = "Vst2EditorHost\0".encode_utf16().collect();
                let wc = WNDCLASSW {
                    style: CS_HREDRAW | CS_VREDRAW,
                    lpfnWndProc: Some(wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: GetModuleHandleW(std::ptr::null()),
                    hIcon: 0,
                    hCursor: 0,
                    hbrBackground: 0,
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: class_name.as_ptr(),
                };
                RegisterClassW(&wc);
                let title: Vec<u16> = "VST2\0".encode_utf16().collect();
                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    w,
                    h,
                    0,
                    0,
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null_mut(),
                );
                let _ = tx.send(hwnd as isize);
                if hwnd == 0 {
                    return;
                }
                let mut msg: MSG = std::mem::zeroed();
                loop {
                    let r = GetMessageW(&mut msg, 0, 0, 0);
                    if r == 0 || r == -1 {
                        break;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
        let hwnd = rx.recv().map_err(|e| e.to_string())?;
        if hwnd == 0 {
            let _ = thread.join();
            return Err("failed to create editor window".into());
        }
        unsafe {
            dispatch(effect, EFF_EDIT_OPEN, 0, 0, hwnd as *mut _, 0.0);
        }
        inst.editor_hwnd = Some(hwnd);
        inst.editor_thread = Some(thread);
        Ok(())
    }
}

pub fn close_editor(id: u32) {
    if let Some(sh) = shared(id) {
        if let Ok(mut inst) = sh.lock() {
            #[cfg(target_os = "windows")]
            {
                if let Some(hwnd) = inst.editor_hwnd.take() {
                    unsafe {
                        dispatch(inst.effect, EFF_EDIT_CLOSE, 0, 0, std::ptr::null_mut(), 0.0);
                        DestroyWindow(hwnd as HWND);
                    }
                    if let Some(t) = inst.editor_thread.take() {
                        let _ = t.join();
                    }
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            unsafe { PostQuitMessage(0); }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

struct Vst2BlockEffect {
    shared: Arc<Mutex<Vst2Instance>>,
}

impl prowave_engine::plugin::BlockEffect for Vst2BlockEffect {
    fn set_param(&mut self, _index: usize, _norm: f32) {}

    fn process(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let n = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        if n == 0 {
            return;
        }
        out_l[..n].copy_from_slice(&in_l[..n]);
        out_r[..n].copy_from_slice(&in_r[..n]);
        let Ok(mut inst) = self.shared.try_lock() else {
            return;
        };
        let effect = inst.effect;
        if effect.is_null() {
            return;
        }
        // Mutable buffers so we never write through the input slices.
        if n > 128 {
            return;
        }
        let mut in_l_buf = [0.0; 128];
        let mut in_r_buf = [0.0; 128];
        in_l_buf[..n].copy_from_slice(&in_l[..n]);
        in_r_buf[..n].copy_from_slice(&in_r[..n]);
        let mut out_l_buf = [0.0; 128];
        let mut out_r_buf = [0.0; 128];
        // SAFETY: the instance is locked and the buffers cover the negotiated stereo block.
        unsafe {
            if (*effect).num_inputs > 2 || (*effect).num_outputs > 2 {
                return;
            }
            let mut in_ptrs = [in_l_buf.as_mut_ptr(), in_r_buf.as_mut_ptr()];
            let mut out_ptrs = [out_l_buf.as_mut_ptr(), out_r_buf.as_mut_ptr()];
            let call = || {
                if let Some(pr) = (*effect).process_replacing {
                    pr(effect, in_ptrs.as_mut_ptr(), out_ptrs.as_mut_ptr(), n as i32);
                } else if let Some(p) = (*effect).process {
                    p(effect, in_ptrs.as_mut_ptr(), out_ptrs.as_mut_ptr(), n as i32);
                }
            };
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).is_ok() {
                out_l[..n].copy_from_slice(&out_l_buf[..n]);
                out_r[..n].copy_from_slice(&out_r_buf[..n]);
            }
        }
    }

    fn reset(&mut self) {}

    fn latency_samples(&self) -> usize {
        0
    }

    fn boxed_clone(&self) -> Option<Box<dyn prowave_engine::plugin::BlockEffect>> {
        None
    }

    fn set_offline(&mut self, _offline: bool) {}

    fn takes_settings(&self) -> bool {
        false
    }
}

// keep ensure_slot unused warning away
#[allow(dead_code)]
fn _ensure_slot_unused() {
    let _ = ensure_slot(0);
}

#[cfg(all(test, windows))]
#[test]
fn missing_vst2_keeps_audio_flowing_and_reports_failure() {
    let id = add(Path::new("missing-prowave-test.dll"));
    let mut effect = fx(id, false, 48000.0);
    for _ in 0..200 {
        if error(id).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(error(id).is_some());
    let last = (0..=prowave_engine::PLUGIN_BLOCK).map(|_| effect.process(0.5, -0.5)).last();
    assert_eq!(last, Some((0.5, -0.5)));
}
