#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "android")]
use android_activity::AndroidApp;

fn main() -> eframe::Result {
    #[cfg(not(target_os = "android"))]
    {
        prowave_app::run_desktop()
    }
    #[cfg(target_os = "android")]
    {
        Ok(())
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    let _ = prowave_app::run_android(app);
}
