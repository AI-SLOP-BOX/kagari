//! Bridge between Kagari audio tracks and Hirari's isolated plugin host (`hirari-plugin-protocol`).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[path = "hirari_plugin_bridge/worker_ipc.rs"]
mod worker_ipc;

pub const HIRARI_STATE_PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioPluginFormat {
    Clap,
    Vst3,
    AudioUnit,
}

impl AudioPluginFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clap => "CLAP",
            Self::Vst3 => "VST3",
            Self::AudioUnit => "AU",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedAudioPlugin {
    pub name: String,
    pub format: AudioPluginFormat,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioPluginSlot {
    pub id: String,
    pub name: String,
    pub format: AudioPluginFormat,
    pub path: PathBuf,
    pub bypassed: bool,
    pub state_checksum: u64,
}

/// Computes the FNV-1a checksum compatible with `hirari_plugin_protocol::state_checksum`.
pub fn compute_plugin_state_checksum(data: &[u8]) -> u64 {
    #[cfg(feature = "hirari-plugins")]
    {
        hirari_plugin_protocol::state_checksum(data)
    }
    #[cfg(not(feature = "hirari-plugins"))]
    {
        data.iter()
            .fold(14_695_981_039_346_656_037_u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211)
            })
    }
}

/// Validates serialized plugin state against Hirari's protocol version and checksum.
pub fn validate_plugin_state(data: &[u8], version: u32, expected_checksum: u64) -> bool {
    #[cfg(feature = "hirari-plugins")]
    {
        hirari_plugin_protocol::validate_state(data, version, expected_checksum)
            == hirari_plugin_protocol::STATE_ERROR_NONE
    }
    #[cfg(not(feature = "hirari-plugins"))]
    {
        version == HIRARI_STATE_PROTOCOL_VERSION
            && data.len() <= 4 * 1024 * 1024
            && compute_plugin_state_checksum(data) == expected_checksum
    }
}

#[cfg(feature = "hirari-plugins")]
pub fn protocol_ring_storage_bytes() -> usize {
    hirari_plugin_protocol::RING_STORAGE_BYTES
}

/// Locates Hirari's isolated plugin host worker binary (`hirari-plugin-host-worker`) if built or in PATH.
pub fn find_hirari_worker_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("HIRARI_PLUGIN_WORKER") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    let bin_name = if cfg!(windows) {
        "hirari-plugin-host-worker.exe"
    } else {
        "hirari-plugin-host-worker"
    };
    let candidates = [
        PathBuf::from("../Hirari/target/release").join(bin_name),
        PathBuf::from("../Hirari/target/debug").join(bin_name),
    ];
    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn push_plugins_in_dir(
    dir: &Path,
    ext: &str,
    format: AudioPluginFormat,
    out: &mut Vec<DetectedAudioPlugin>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Plugin")
                .to_owned();
            out.push(DetectedAudioPlugin { name, format, path });
        }
    }
}

/// Discovers installed CLAP, VST3, and macOS AudioUnit plugins from standard OS directories.
pub fn discover_installed_audio_plugins() -> Vec<DetectedAudioPlugin> {
    let mut out = Vec::new();
    let home = std::env::var("HOME").ok().map(PathBuf::from);

    #[cfg(target_os = "macos")]
    {
        for dir in [
            PathBuf::from("/Library/Audio/Plug-Ins/CLAP"),
            PathBuf::from("/Library/Audio/Plug-Ins/VST3"),
            PathBuf::from("/Library/Audio/Plug-Ins/Components"),
        ] {
            let (ext, fmt) = if dir.ends_with("CLAP") {
                ("clap", AudioPluginFormat::Clap)
            } else if dir.ends_with("VST3") {
                ("vst3", AudioPluginFormat::Vst3)
            } else {
                ("component", AudioPluginFormat::AudioUnit)
            };
            push_plugins_in_dir(&dir, ext, fmt, &mut out);
        }
        if let Some(h) = &home {
            push_plugins_in_dir(
                &h.join("Library/Audio/Plug-Ins/CLAP"),
                "clap",
                AudioPluginFormat::Clap,
                &mut out,
            );
            push_plugins_in_dir(
                &h.join("Library/Audio/Plug-Ins/VST3"),
                "vst3",
                AudioPluginFormat::Vst3,
                &mut out,
            );
            push_plugins_in_dir(
                &h.join("Library/Audio/Plug-Ins/Components"),
                "component",
                AudioPluginFormat::AudioUnit,
                &mut out,
            );
        }
    }

    #[cfg(target_os = "linux")]
    {
        push_plugins_in_dir(
            Path::new("/usr/lib/clap"),
            "clap",
            AudioPluginFormat::Clap,
            &mut out,
        );
        push_plugins_in_dir(
            Path::new("/usr/local/lib/clap"),
            "clap",
            AudioPluginFormat::Clap,
            &mut out,
        );
        push_plugins_in_dir(
            Path::new("/usr/lib/vst3"),
            "vst3",
            AudioPluginFormat::Vst3,
            &mut out,
        );
        if let Some(h) = &home {
            push_plugins_in_dir(&h.join(".clap"), "clap", AudioPluginFormat::Clap, &mut out);
            push_plugins_in_dir(&h.join(".vst3"), "vst3", AudioPluginFormat::Vst3, &mut out);
        }
    }

    #[cfg(target_os = "windows")]
    {
        push_plugins_in_dir(
            Path::new("C:\\Program Files\\Common Files\\CLAP"),
            "clap",
            AudioPluginFormat::Clap,
            &mut out,
        );
        push_plugins_in_dir(
            Path::new("C:\\Program Files\\Common Files\\VST3"),
            "vst3",
            AudioPluginFormat::Vst3,
            &mut out,
        );
    }

    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.path.cmp(&b.path)));
    out.dedup_by(|a, b| a.path == b.path);
    out
}

/// Manages an isolated `hirari-plugin-host-worker` child process if available.
pub struct HirariWorkerSession {
    child: std::process::Child,
}

impl HirariWorkerSession {
    pub fn spawn_if_available() -> Option<Self> {
        let bin = find_hirari_worker_binary()?;
        let child = std::process::Command::new(bin)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok()?;
        Some(Self { child })
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for HirariWorkerSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Applies active (non-bypassed) audio plugin slots to interleaved f32 PCM samples.
/// Built-in `hirari-limiter` slots perform soft-knee peak limiting; external CLAP/VST3/AU
/// slots route stereo blocks through Hirari's isolated worker when `hirari-plugin-host-worker`
/// is available.
pub fn process_audio_slots_in_place(samples: &mut [f32], slots: &[AudioPluginSlot]) {
    process_audio_slots_in_place_with_rate(samples, slots, 48_000);
}

/// Applies active audio plugin slots at the composition's real audio sample rate.
pub fn process_audio_slots_in_place_with_rate(
    samples: &mut [f32],
    slots: &[AudioPluginSlot],
    sample_rate: u32,
) {
    let worker_bin = find_hirari_worker_binary();
    for slot in slots {
        if slot.bypassed {
            continue;
        }
        if slot.path.to_string_lossy().contains("hirari-limiter") {
            let ceiling = 0.92_f32;
            for s in samples.iter_mut() {
                if s.abs() > ceiling {
                    *s = s.signum() * (ceiling + (s.abs() - ceiling).tanh() * (1.0 - ceiling));
                }
            }
            continue;
        }
        #[cfg(unix)]
        if let Some(ref bin) = worker_bin {
            let format_flag = match slot.format {
                AudioPluginFormat::Clap => "clap",
                AudioPluginFormat::Vst3 => "vst3",
                AudioPluginFormat::AudioUnit => "au",
            };
            let _ = worker_ipc::process_external_slot_via_worker(
                bin,
                &slot.path,
                format_flag,
                sample_rate,
                samples,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_and_validation_match_hirari_protocol() {
        let payload = b"kagari-audio-plugin-state-v1";
        let sum = compute_plugin_state_checksum(payload);
        assert!(validate_plugin_state(
            payload,
            HIRARI_STATE_PROTOCOL_VERSION,
            sum
        ));
        assert!(!validate_plugin_state(
            payload,
            HIRARI_STATE_PROTOCOL_VERSION,
            sum ^ 1
        ));
        assert!(!validate_plugin_state(payload, 99, sum));
    }

    #[test]
    fn process_audio_slots_respects_bypass_and_limits_peaks() {
        let mut active = [0.5_f32, 1.5, -1.8];
        let slot = AudioPluginSlot {
            id: "fx_1".into(),
            name: "Hirari Limiter 1".into(),
            format: AudioPluginFormat::Clap,
            path: PathBuf::from("builtin://hirari-limiter.clap"),
            bypassed: false,
            state_checksum: compute_plugin_state_checksum(b"Hirari Limiter 1"),
        };
        process_audio_slots_in_place(&mut active, std::slice::from_ref(&slot));
        assert!(active[1] < 1.0 && active[2] > -1.0);

        let mut bypassed = [0.5_f32, 1.5, -1.8];
        let mut off = slot;
        off.bypassed = true;
        process_audio_slots_in_place(&mut bypassed, &[off]);
        assert_eq!(bypassed, [0.5, 1.5, -1.8]);
    }

    #[cfg(unix)]
    #[test]
    fn worker_ipc_processes_stereo_samples_over_shared_memory() {
        use std::os::unix::fs::PermissionsExt;

        let dir =
            std::env::temp_dir().join(format!("kagari_hirari_ipc_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        struct CacheAndDirGuard(std::path::PathBuf);
        impl Drop for CacheAndDirGuard {
            fn drop(&mut self) {
                worker_ipc::clear_worker_cache();
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup_guard = CacheAndDirGuard(dir.clone());
        let mock_worker = dir.join("mock_worker.py");
        let py = r#"#!/usr/bin/env python3
import mmap, os, struct, sys

args = sys.argv[1:]
kv = {args[i]: args[i+1] for i in range(0, len(args), 2)}
ctrl_fd = int(kv["--control-fd"])
stat_fd = int(kv["--status-fd"])
shm_fd = int(kv["--shared-fd"])
mm = mmap.mmap(shm_fd, 9_208_256, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
os.write(stat_fd, b"\xA1")
OFF_REQ, OFF_COMP, OFF_FRAMES, OFF_IN, OFF_OUT = 8, 16, 32, 4_194_688, 4_194_688 + 65_536
while True:
    req = struct.unpack_from("<Q", mm, OFF_REQ)[0]
    comp = struct.unpack_from("<Q", mm, OFF_COMP)[0]
    if req != 0 and req != comp:
        frames = struct.unpack_from("<I", mm, OFF_FRAMES)[0]
        for i in range(frames):
            l = struct.unpack_from("<f", mm, OFF_IN + i * 4)[0]
            r = struct.unpack_from("<f", mm, OFF_IN + 8192 * 4 + i * 4)[0]
            struct.pack_into("<f", mm, OFF_OUT + i * 4, l * 0.5)
            struct.pack_into("<f", mm, OFF_OUT + 8192 * 4 + i * 4, r * 0.25)
        struct.pack_into("<Q", mm, OFF_COMP, req)
    try:
        import select
        r, _, _ = select.select([ctrl_fd], [], [], 0.002)
        if r:
            b = os.read(ctrl_fd, 1)
            if not b or b[0] == 0xA2:
                break
    except Exception:
        break
"#;
        std::fs::write(&mock_worker, py).unwrap();
        let mut perms = std::fs::metadata(&mock_worker).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&mock_worker, perms).unwrap();

        let plugin_path = dir.join("dummy.clap");
        std::fs::write(&plugin_path, b"clap").unwrap();

        let mut samples = vec![1.0_f32, 0.8, -0.6, 0.4];
        let ok = worker_ipc::process_external_slot_via_worker(
            &mock_worker,
            &plugin_path,
            "clap",
            48_000,
            &mut samples,
        );
        assert!(ok, "mock Hirari worker IPC should process stereo buffer");
        assert!((samples[0] - 0.5).abs() < 1e-6);
        assert!((samples[1] - 0.2).abs() < 1e-6);
        assert!((samples[2] - (-0.3)).abs() < 1e-6);
        assert!((samples[3] - 0.1).abs() < 1e-6);

        let mut odd_samples = vec![1.0_f32, 0.8, -0.6];
        let ok_odd = worker_ipc::process_external_slot_via_worker(
            &mock_worker,
            &plugin_path,
            "clap",
            48_000,
            &mut odd_samples,
        );
        assert!(
            ok_odd,
            "odd-length buffer should process without dropping tail"
        );
        assert!((odd_samples[0] - 0.5).abs() < 1e-6);
        assert!((odd_samples[1] - 0.2).abs() < 1e-6);
        assert!((odd_samples[2] - (-0.3)).abs() < 1e-6);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
