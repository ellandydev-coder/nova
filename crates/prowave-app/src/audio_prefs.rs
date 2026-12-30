//! The audio output the user chose in Project Settings > Audio (Logic Pro: Settings > Audio):
//! the output device and the I/O buffer size. Kept in `audio.txt`, next to the recent
//! projects, so the next start opens the same output.
use std::path::PathBuf;

/// The smallest and largest buffer size a saved preference may ask for, in frames.
pub const MIN_BUFFER: u32 = 16;
pub const MAX_BUFFER: u32 = 8192;

/// What the user asked for. `None` means the system's default output device, and the device's
/// own default buffer size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioPrefs {
    /// The output device's id (see `prowave_engine::OutputDevice::id`).
    pub device: Option<String>,
    /// The input device's id (see `prowave_engine::InputInfo::id`), for reference.
    pub input_device: Option<String>,
    /// The I/O buffer size in frames.
    pub buffer: Option<u32>,
    /// Preferred sample rate in Hz (applied when the device supports it).
    pub sample_rate: Option<u32>,
    /// Preferred bit depth in bits (stored; the device's own format is used).
    pub bit_depth: Option<u32>,
    /// Monitor through Slipstream (one audio thread for the default output and its input; macOS,
    /// Windows and Linux). Off unless asked for.
    pub slipstream: bool,
}

impl AudioPrefs {
    /// The saved choice, or the defaults when nothing is saved (or the file cannot be read).
    pub fn load() -> Self {
        let text = file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .unwrap_or_default();
        Self::parse(&text)
    }

    /// Best effort: a choice that cannot be saved is not worth interrupting the user for.
    pub fn save(&self) {
        let Some(file) = file() else { return };
        let result = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, self.to_text()));
        if let Err(e) = result {
            tracing::warn!("could not save the audio output choice: {e}");
        }
    }

    /// Reads `device=<id>` and `buffer=<frames>` lines. Other lines, and a number that is not
    /// one, are ignored; a buffer size is kept within [`MIN_BUFFER`] and [`MAX_BUFFER`].
    pub fn parse(text: &str) -> Self {
        let mut prefs = Self::default();
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if let Some(id) = line.strip_prefix("device=") {
                if !id.is_empty() {
                    prefs.device = Some(id.to_string());
                }
            } else if let Some(id) = line.strip_prefix("input=") {
                if !id.is_empty() {
                    prefs.input_device = Some(id.to_string());
                }
            } else if line.trim() == "slipstream=1" {
                prefs.slipstream = true;
            } else if let Some(n) = line.strip_prefix("buffer=") {
                if let Ok(n) = n.trim().parse::<u32>() {
                    prefs.buffer = Some(n.clamp(MIN_BUFFER, MAX_BUFFER));
                }
            } else if let Some(n) = line.strip_prefix("sample_rate=") {
                if let Ok(n) = n.trim().parse::<u32>() {
                    prefs.sample_rate = Some(n);
                }
            } else if let Some(n) = line.strip_prefix("bit_depth=") {
                if let Ok(n) = n.trim().parse::<u32>() {
                    prefs.bit_depth = Some(n);
                }
            }
        }
        prefs
    }

    /// The file's text: one line per setting that is not the default.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        if let Some(id) = self
            .device
            .as_deref()
            .filter(|id| !id.contains(['\n', '\r']))
        {
            text.push_str(&format!("device={id}\n"));
        }
        if let Some(id) = self
            .input_device
            .as_deref()
            .filter(|id| !id.contains(['\n', '\r']))
        {
            text.push_str(&format!("input={id}\n"));
        }
        if let Some(n) = self.buffer {
            text.push_str(&format!("buffer={n}\n"));
        }
        if let Some(n) = self.sample_rate {
            text.push_str(&format!("sample_rate={n}\n"));
        }
        if let Some(n) = self.bit_depth {
            text.push_str(&format!("bit_depth={n}\n"));
        }
        if self.slipstream {
            text.push_str("slipstream=1\n");
        }
        text
    }

    /// The same choice with another output device. The buffer size is kept when `device` can
    /// take it (`range` is the device's buffer range, `None` when it does not say), else it
    /// goes back to the device's default.
    pub fn with_device(&self, device: Option<String>, range: Option<(u32, u32)>) -> Self {
        let buffer = self
            .buffer
            .filter(|n| prowave_engine::buffer_choices(range).contains(n));
        Self {
            device,
            buffer,
            slipstream: self.slipstream,
            input_device: self.input_device.clone(),
            sample_rate: self.sample_rate,
            bit_depth: self.bit_depth,
        }
    }

    /// The same prefs with another input device.
    pub fn with_input_device(&self, device: Option<String>) -> Self {
        Self {
            input_device: device,
            ..self.clone()
        }
    }

    /// The same prefs with another preferred sample rate.
    pub fn with_sample_rate(&self, sample_rate: Option<u32>) -> Self {
        Self {
            sample_rate,
            ..self.clone()
        }
    }

    /// The same prefs with another preferred bit depth.
    pub fn with_bit_depth(&self, bit_depth: Option<u32>) -> Self {
        Self {
            bit_depth,
            ..self.clone()
        }
    }

    /// The same output with another buffer size (`None`: the device's default).
    pub fn with_buffer(&self, buffer: Option<u32>) -> Self {
        Self {
            device: self.device.clone(),
            buffer,
            slipstream: self.slipstream,
            input_device: self.input_device.clone(),
            sample_rate: self.sample_rate,
            bit_depth: self.bit_depth,
        }
    }

    /// The same output with Slipstream on or off.
    pub fn with_slipstream(&self, slipstream: bool) -> Self {
        Self {
            slipstream,
            ..self.clone()
        }
    }
}

/// The ASIO drivers registered on this computer (Windows only), read from the registry.
/// Returns their names (for example "ASIO4ALL v2"). Empty on other systems or when none.
pub fn asio_drivers() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut out = Vec::new();
        for key in [r"HKLM\SOFTWARE\ASIO", r"HKLM\SOFTWARE\WOW6432Node\ASIO"] {
            if let Ok(o) = std::process::Command::new("reg")
                .args(["query", key])
                .output()
            {
                let text = String::from_utf8_lossy(&o.stdout);
                for line in text.lines() {
                    let line = line.trim();
                    if let Some(idx) = line.rfind("\\ASIO\\") {
                        let name = line[idx + "\\ASIO\\".len()..].trim();
                        if !name.is_empty() && !out.iter().any(|x| x == name) {
                            out.push(name.to_string());
                        }
                    }
                }
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// `<config folder>/prowave/audio.txt`.
fn file() -> Option<PathBuf> {
    Some(crate::recent_files::config_dir()?.join("audio.txt"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn prefs(device: Option<&str>, buffer: Option<u32>) -> AudioPrefs {
        AudioPrefs {
            device: device.map(str::to_string),
            input_device: None,
            buffer,
            sample_rate: None,
            bit_depth: None,
            slipstream: false,
        }
    }

    #[test]
    fn slipstream_is_off_unless_saved() {
        assert!(!AudioPrefs::parse("device=x\n").slipstream);
        let on = AudioPrefs::default().with_slipstream(true);
        assert_eq!(on.to_text(), "slipstream=1\n");
        assert!(AudioPrefs::parse(&on.to_text()).slipstream);
        assert!(on.with_buffer(Some(64)).slipstream);
        assert!(!on.with_slipstream(false).slipstream);
    }

    #[test]
    fn a_saved_choice_reads_back_the_same() {
        for p in [
            prefs(None, None),
            prefs(Some("coreaudio:BuiltInSpeakers"), None),
            prefs(None, Some(128)),
            prefs(Some("wasapi:{0.0.0.00000000}.{abc}|x=y"), Some(32)),
        ] {
            assert_eq!(AudioPrefs::parse(&p.to_text()), p);
        }
    }

    #[test]
    fn junk_lines_and_bad_numbers_are_ignored() {
        let text = "hello\n\
                    device=Speakers\n\
                    buffer=abc\n\
                    buffer=\n\
                    colour=blue\n\
                    =nothing\n\
                    device=\n";
        assert_eq!(AudioPrefs::parse(text), prefs(Some("Speakers"), None));
        assert_eq!(AudioPrefs::parse(""), prefs(None, None));
    }

    #[test]
    fn the_buffer_is_kept_within_the_saved_limits() {
        assert_eq!(AudioPrefs::parse("buffer=1").buffer, Some(MIN_BUFFER));
        assert_eq!(AudioPrefs::parse("buffer=999999").buffer, Some(MAX_BUFFER));
        assert_eq!(AudioPrefs::parse("buffer=99999999999999").buffer, None);
        assert_eq!(AudioPrefs::parse("buffer=64\r\n").buffer, Some(64));
    }

    #[test]
    fn a_new_device_keeps_the_buffer_only_when_it_supports_it() {
        let p = prefs(None, Some(256));
        assert_eq!(
            p.with_device(Some("b".into()), Some((32, 1024))).buffer,
            Some(256)
        );
        assert_eq!(
            p.with_device(Some("b".into()), Some((32, 128))).buffer,
            None,
            "256 is not in 32..=128"
        );
        assert_eq!(p.with_device(None, None).buffer, Some(256), "unknown range");
    }

    #[test]
    fn a_new_buffer_keeps_the_device() {
        let p = prefs(Some("a"), None).with_buffer(Some(512));
        assert_eq!(p, prefs(Some("a"), Some(512)));
        assert_eq!(p.with_buffer(None), prefs(Some("a"), None));
    }
}
