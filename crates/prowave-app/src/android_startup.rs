use crate::model::{Project, Track, TrackKind};
use std::sync::atomic::{AtomicI32, Ordering};

static REQUEST: AtomicI32 = AtomicI32::new(0);

pub(super) fn project() -> Project {
    let mut p = Project::empty();
    p.tracks = vec![Track::new("Mic", TrackKind::Audio)];
    p.count_in = false;
    p
}

// NativeActivity posts transport requests. Only the UI thread changes the project.
#[cfg(target_os = "android")]
#[no_mangle]
extern "system" fn Java_com_prowave_studio_ProWaveActivity_transport(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    request: i32,
) {
    REQUEST.store(request, Ordering::Release);
}

pub(super) fn poll(p: &mut Project, ctx: &egui::Context) {
    match REQUEST.swap(0, Ordering::AcqRel) {
        1 => {
            p.playing = true;
            p.recording = true;
        }
        -1 if p.recording => {
            p.recording = false;
            p.playing = false;
        }
        _ => {}
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(150));
}

#[test]
fn permission_starts_a_single_audio_take() {
    let mut p = project();
    let ctx = egui::Context::default();
    poll(&mut p, &ctx);
    assert!(!p.recording);
    REQUEST.store(1, Ordering::Release);
    poll(&mut p, &ctx);
    assert!(p.playing && !p.count_in && crate::audio_rec::takes_over(&p));
    REQUEST.store(-1, Ordering::Release);
    poll(&mut p, &ctx);
    poll(&mut p, &ctx);
    assert!(!p.playing && !p.recording);
}
