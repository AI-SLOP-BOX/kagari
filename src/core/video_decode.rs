//! On-demand video decoder with streaming sessions and memory-bounded seek batches.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::core::external_tools::ffmpeg_command;
use crate::core::image_cache::CachedImage;
use crate::core::video_import::{
    audio_fits_decode_limit, available_disk_space, create_unique_import_dir,
    dimensions_within_import_budget, discard_partial_audio, probe_dimensions,
    probe_duration_seconds, probe_has_audio, run_cancellable_probe, run_ffmpeg,
    write_frame_cache_rate, ImportDirectoryGuard, ImportSafety, VideoAsset,
    MAX_IMPORT_DURATION_SECONDS, MAX_IMPORT_FPS, MAX_IMPORT_FRAMES,
};

pub const ONDEMAND_MANIFEST_FILE: &str = ".kagari-ondemand-video-v1.json";
const GOP_BATCH_FRAMES: u32 = 16;
const MAX_ONDEMAND_RAM_BYTES: usize = 256 * 1024 * 1024;
const MAX_STREAM_SESSIONS: usize = 2;
const MAX_STREAM_SKIP_FRAMES: u32 = 4;

static STREAM_SPAWN_COUNT: AtomicU64 = AtomicU64::new(0);

/// Returns total number of persistent streaming `ffmpeg` decoder processes spawned.
pub fn stream_spawn_count() -> u64 {
    STREAM_SPAWN_COUNT.load(Ordering::Relaxed)
}

/// Returns total number of streaming `ffmpeg` processes spawned for a given source file path.
pub fn stream_spawn_count_for(source_path: &str) -> u64 {
    let guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
    guard
        .stream_spawns_by_source
        .get(source_path)
        .copied()
        .unwrap_or(0)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OnDemandVideoManifest {
    pub version: u32,
    pub source_path: String,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub frame_count: u32,
}

#[derive(Clone)]
struct DecoderConfig {
    hardware_decode: bool,
    preferred_decoder: String,
}

impl Default for DecoderConfig {
    fn default() -> Self {
        Self {
            hardware_decode: true,
            preferred_decoder: "auto".to_owned(),
        }
    }
}

static DECODER_CONFIG: OnceLock<Mutex<DecoderConfig>> = OnceLock::new();

pub fn set_hardware_decode_config(enabled: bool, preferred_decoder: &str) {
    let lock = DECODER_CONFIG.get_or_init(|| Mutex::new(DecoderConfig::default()));
    if let Ok(mut cfg) = lock.lock() {
        cfg.hardware_decode = enabled;
        cfg.preferred_decoder = preferred_decoder.trim().to_ascii_lowercase();
    }
}

pub fn hardware_decode_config() -> (bool, String) {
    let lock = DECODER_CONFIG.get_or_init(|| Mutex::new(DecoderConfig::default()));
    lock.lock()
        .map(|cfg| (cfg.hardware_decode, cfg.preferred_decoder.clone()))
        .unwrap_or((true, "auto".to_owned()))
}

struct CachedFrameEntry {
    image: Arc<CachedImage>,
    bytes: usize,
    stamp: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct DecodeKey {
    revision: u64,
    fps_bits: u32,
    width: u32,
    height: u32,
}

impl DecodeKey {
    fn new(revision: u64, source: &OnDemandVideoManifest, target: Option<(u32, u32)>) -> Self {
        let (mut width, mut height) = (source.width, source.height);
        if let Some((w, h)) = target {
            // Stable resolution steps let adjacent zoom levels reuse the same stream.
            while width / 2 >= w.max(1) && height / 2 >= h.max(1) {
                width /= 2;
                height /= 2;
            }
        }
        Self {
            revision,
            fps_bits: source.fps.to_bits(),
            width,
            height,
        }
    }
}

struct StreamingVideoSession {
    key: (String, DecodeKey),
    next_frame: u32,
    frame_bytes: usize,
    width: u32,
    height: u32,
    child: Child,
    stdout: ChildStdout,
}

impl Drop for StreamingVideoSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
struct OnDemandState {
    frames: HashMap<(String, u32, DecodeKey), CachedFrameEntry>,
    manifests: HashMap<PathBuf, Option<(u64, OnDemandVideoManifest)>>,
    sessions: Vec<StreamingVideoSession>,
    stream_spawns_by_source: HashMap<String, u64>,
    current_bytes: usize,
    lru_clock: u64,
}

static ONDEMAND_STATE: OnceLock<Mutex<OnDemandState>> = OnceLock::new();

fn ondemand_state() -> &'static Mutex<OnDemandState> {
    ONDEMAND_STATE.get_or_init(|| Mutex::new(OnDemandState::default()))
}

/// Registers an on-demand video project dir without unpacking video frames to disk PNGs.
pub fn import_video_ondemand_with_cancel(
    src_path: &str,
    dest_dir: &Path,
    fps: f32,
    cancel: &AtomicBool,
) -> Result<VideoAsset, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("video import cancelled".into());
    }
    let ffmpeg_status = run_cancellable_probe(ffmpeg_command().arg("-version"), cancel)
        .map_err(|error| format!("could not check FFmpeg availability: {error}"))?;
    if !ffmpeg_status.status.success() {
        return Err("ffmpeg not found on PATH — install it to import video".into());
    }
    let src = Path::new(src_path);
    if !src.is_file() {
        return Err(format!("source file not found: {src_path}"));
    }
    if !fps.is_finite() || !(1.0..=MAX_IMPORT_FPS).contains(&fps) {
        return Err(format!(
            "fps must be finite and between 1 and {MAX_IMPORT_FPS}"
        ));
    }
    let duration = probe_duration_seconds(src, cancel)?;
    if !duration.is_finite() || duration <= 0.0 || duration > MAX_IMPORT_DURATION_SECONDS {
        return Err(format!(
            "video duration must be between 0 and {} hours",
            MAX_IMPORT_DURATION_SECONDS / 3600.0
        ));
    }
    let (width, height) = probe_dimensions(src, cancel)?;
    if !dimensions_within_import_budget(width, height) {
        return Err("video dimensions exceed the import decode limit".to_owned());
    }
    let frame_count_u64 = (duration * f64::from(fps)).ceil().max(1.0) as u64;
    if frame_count_u64 > MAX_IMPORT_FRAMES {
        return Err("video would produce too many frames".to_owned());
    }
    let frame_count = frame_count_u64.min(u64::from(u32::MAX)) as u32;
    let has_audio = probe_has_audio(src, cancel)?;
    let extract_audio = has_audio && audio_fits_decode_limit(duration);
    let min_free_bytes = 64 * 1024 * 1024u64;
    let available = available_disk_space(dest_dir)
        .ok_or_else(|| "could not determine available disk space for video import".to_owned())?;
    if available < min_free_bytes {
        return Err("insufficient free disk space for on-demand video import".to_owned());
    }

    let import_dir = create_unique_import_dir(dest_dir)?;
    let mut import_dir_guard = ImportDirectoryGuard {
        path: import_dir.clone(),
        keep: false,
    };
    let frames_dir = import_dir.join("frames");
    std::fs::create_dir_all(&frames_dir)
        .map_err(|err| format!("failed to create frames dir: {err}"))?;

    let manifest = OnDemandVideoManifest {
        version: 1,
        source_path: src
            .canonicalize()
            .unwrap_or_else(|_| src.to_path_buf())
            .to_string_lossy()
            .into_owned(),
        width,
        height,
        fps,
        frame_count,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|err| format!("failed to serialize ondemand manifest: {err}"))?;
    std::fs::write(frames_dir.join(ONDEMAND_MANIFEST_FILE), manifest_bytes)
        .map_err(|err| format!("failed to write ondemand manifest: {err}"))?;
    write_frame_cache_rate(&frames_dir.to_string_lossy(), fps)
        .map_err(|err| format!("failed to write frame cache rate: {err}"))?;

    let mut audio_wav = None;
    let mut audio_warning = None;
    if has_audio {
        if !extract_audio {
            audio_warning = Some(
                "source audio exceeds Kagari's 512 MiB decoded-audio limit and was not extracted"
                    .to_owned(),
            );
        } else {
            let wav = import_dir.join("audio.wav");
            let safety = ImportSafety {
                cancel,
                disk_path: dest_dir,
                minimum_free_bytes: min_free_bytes,
            };
            let mut audio_cmd = ffmpeg_command();
            audio_cmd
                .arg("-y")
                .args(["-v", "error"])
                .arg("-i")
                .arg(src)
                .args(["-vn", "-acodec", "pcm_s16le", "-ar", "44100", "-ac", "2"])
                .arg("--")
                .arg(&wav);
            match run_ffmpeg(&mut audio_cmd, Some(&safety)) {
                Ok(out)
                    if out.status.success() && wav.metadata().is_ok_and(|meta| meta.len() > 44) =>
                {
                    audio_wav = Some(wav.to_string_lossy().to_string());
                }
                Ok(out) => {
                    let cleanup = discard_partial_audio(&wav).unwrap_or_default();
                    audio_warning = Some(format!(
                        "source audio was not extracted: {}{cleanup}",
                        out.stderr.trim()
                    ));
                }
                Err(err) => {
                    let cleanup = discard_partial_audio(&wav).unwrap_or_default();
                    audio_warning = Some(format!(
                        "FFmpeg could not extract the source audio: {err}{cleanup}"
                    ));
                }
            }
        }
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("video import cancelled".into());
    }
    import_dir_guard.keep = true;
    Ok(VideoAsset {
        source_path: src_path.to_owned(),
        frames_dir: frames_dir.to_string_lossy().to_string(),
        frame_count,
        fps,
        width,
        height,
        audio_wav,
        audio_warning,
    })
}

/// Parses 0-based `frame_00012.png` or `frame_00012.webp` file names cleanly.
pub fn parse_frame_filename(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_prefix("frame_")?;
    let digits = rest
        .strip_suffix(".png")
        .or_else(|| rest.strip_suffix(".webp"))?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

fn manifest_for_dir(dir: &Path) -> Option<(u64, OnDemandVideoManifest)> {
    {
        let guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cached) = guard.manifests.get(dir) {
            return cached.clone();
        }
    }
    let manifest_path = dir.join(ONDEMAND_MANIFEST_FILE);
    let loaded = if manifest_path.is_file() {
        let rev = std::fs::metadata(&manifest_path)
            .ok()
            .map(|m| m.len())
            .unwrap_or(1);
        std::fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|txt| serde_json::from_str::<OnDemandVideoManifest>(&txt).ok())
            .filter(|m| {
                m.version == 1
                    && m.frame_count > 0
                    && dimensions_within_import_budget(m.width, m.height)
            })
            .map(|m| (rev, m))
    } else {
        None
    };
    let mut guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
    if guard.manifests.len() >= 512 {
        guard.manifests.clear();
    }
    guard.manifests.insert(dir.to_path_buf(), loaded.clone());
    loaded
}

/// Read geometry without decoding frame zero or displacing the current stream.
pub fn ondemand_dimensions(dir: &str) -> Option<(u32, u32)> {
    let (_, manifest) = manifest_for_dir(Path::new(dir))?;
    Some((manifest.width, manifest.height))
}

// On a random seek, decoding a 16-frame batch of 8K RGBA would transfer
// nearly 2 GiB through the pipe. Bound the batch by the actual cache budget.
fn seek_batch_frames(width: u32, height: u32) -> u32 {
    let bytes = u64::from(width)
        .saturating_mul(u64::from(height))
        .saturating_mul(4);
    (MAX_ONDEMAND_RAM_BYTES as u64 / bytes.max(1)).clamp(1, u64::from(GOP_BATCH_FRAMES)) as u32
}

/// Transparently decodes an on-demand video frame on cache miss, reusing persistent streaming `ffmpeg` pipes for sequential playback.
pub fn load_ondemand_video_frame_for_path(path: &str) -> Option<Arc<CachedImage>> {
    load_video_frame(path, None)
}

pub(crate) fn load_video_frame(path: &str, target: Option<(u32, u32)>) -> Option<Arc<CachedImage>> {
    let path_obj = Path::new(path);
    let raw_frame_idx = parse_frame_filename(path_obj)?;
    let parent = path_obj.parent()?;
    let (rev, manifest) = manifest_for_dir(parent)?;
    let rev = DecodeKey::new(rev, &manifest, target);
    let frame_idx = raw_frame_idx.min(manifest.frame_count.saturating_sub(1));

    if let Some(hit) = lookup_cached_frame(&manifest.source_path, frame_idx, rev) {
        return Some(hit);
    }

    let batch = seek_batch_frames(manifest.width, manifest.height);
    // With large frames, copying the skipped RGBA frames through the pipe
    // costs more than letting FFmpeg discard them during accurate seeking.
    let chunk_start = if batch < GOP_BATCH_FRAMES {
        frame_idx
    } else {
        (frame_idx / batch) * batch
    };
    if let Some(mut session) =
        take_matching_session(&manifest.source_path, rev, frame_idx, chunk_start)
    {
        if let Some(img) = advance_streaming_session(&mut session, frame_idx, rev) {
            park_streaming_session(session);
            return Some(img);
        }
    }

    let hw_flag = preferred_hwaccel_flag();
    if let Some((img, session)) = spawn_and_advance(&manifest, chunk_start, frame_idx, rev, hw_flag)
        .or_else(|| {
            hw_flag.and_then(|_| spawn_and_advance(&manifest, chunk_start, frame_idx, rev, None))
        })
    {
        park_streaming_session(session);
        return Some(img);
    }

    lookup_cached_frame(&manifest.source_path, frame_idx, rev)
}

fn lookup_cached_frame(
    source_path: &str,
    frame_idx: u32,
    rev: DecodeKey,
) -> Option<Arc<CachedImage>> {
    let mut guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
    guard.lru_clock = guard.lru_clock.saturating_add(1);
    let stamp = guard.lru_clock;
    let key = (source_path.to_owned(), frame_idx, rev);
    if let Some(entry) = guard.frames.get_mut(&key) {
        entry.stamp = stamp;
        return Some(Arc::clone(&entry.image));
    }
    None
}

fn preferred_hwaccel_flag() -> Option<&'static str> {
    let (hw_enabled, preferred) = hardware_decode_config();
    if !hw_enabled {
        return None;
    }
    match preferred.as_str() {
        "videotoolbox" => Some("videotoolbox"),
        "vaapi" => Some("vaapi"),
        "cuda" | "nvdec" => Some("cuda"),
        "d3d11va" => Some("d3d11va"),
        "software" => None,
        _ => Some("auto"),
    }
}

fn take_matching_session(
    source_path: &str,
    rev: DecodeKey,
    frame_idx: u32,
    chunk_start: u32,
) -> Option<StreamingVideoSession> {
    let mut guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
    let pos = guard.sessions.iter().rposition(|session| {
        session.key.0 == source_path
            && session.key.1 == rev
            && frame_idx >= session.next_frame
            && (frame_idx
                <= session.next_frame.saturating_add(
                    MAX_STREAM_SKIP_FRAMES
                        .min(seek_batch_frames(session.width, session.height) - 1),
                )
                || chunk_start <= session.next_frame)
    })?;
    Some(guard.sessions.remove(pos))
}

fn park_streaming_session(session: StreamingVideoSession) {
    let mut guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
    guard
        .sessions
        .retain(|existing| existing.key != session.key);
    while guard.sessions.len() >= MAX_STREAM_SESSIONS {
        guard.sessions.remove(0);
    }
    guard.sessions.push(session);
}

fn spawn_and_advance(
    manifest: &OnDemandVideoManifest,
    chunk_start: u32,
    target_frame: u32,
    rev: DecodeKey,
    hwaccel: Option<&str>,
) -> Option<(Arc<CachedImage>, StreamingVideoSession)> {
    let mut session = spawn_streaming_session(manifest, chunk_start, rev, hwaccel)?;
    let img = advance_streaming_session(&mut session, target_frame, rev)?;
    Some((img, session))
}

fn advance_streaming_session(
    session: &mut StreamingVideoSession,
    target_frame: u32,
    rev: DecodeKey,
) -> Option<Arc<CachedImage>> {
    while session.next_frame <= target_frame {
        let mut buf = vec![0u8; session.frame_bytes];
        // A truncated stream must never substitute the last complete frame.
        session.stdout.read_exact(&mut buf).ok()?;
        let f_idx = session.next_frame;
        session.next_frame = session.next_frame.saturating_add(1);
        let img = Arc::new(CachedImage {
            width: session.width,
            height: session.height,
            pixels: buf,
        });
        let mut guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
        insert_lru_frame(
            &mut guard,
            (session.key.0.clone(), f_idx, rev),
            Arc::clone(&img),
            session.frame_bytes,
        );
        if f_idx == target_frame {
            return Some(img);
        }
    }
    None
}

fn insert_lru_frame(
    guard: &mut OnDemandState,
    key: (String, u32, DecodeKey),
    image: Arc<CachedImage>,
    bytes: usize,
) {
    while guard.current_bytes + bytes > MAX_ONDEMAND_RAM_BYTES && !guard.frames.is_empty() {
        let oldest = guard
            .frames
            .iter()
            .min_by_key(|(_, entry)| entry.stamp)
            .map(|(k, entry)| (k.clone(), entry.bytes));
        if let Some((evict_key, evict_bytes)) = oldest {
            guard.frames.remove(&evict_key);
            guard.current_bytes = guard.current_bytes.saturating_sub(evict_bytes);
        } else {
            break;
        }
    }
    guard.lru_clock = guard.lru_clock.saturating_add(1);
    let stamp = guard.lru_clock;
    if let Some(prev) = guard.frames.insert(
        key,
        CachedFrameEntry {
            image,
            bytes,
            stamp,
        },
    ) {
        guard.current_bytes = guard.current_bytes.saturating_sub(prev.bytes);
    }
    guard.current_bytes = guard.current_bytes.saturating_add(bytes);
}

fn spawn_streaming_session(
    manifest: &OnDemandVideoManifest,
    start_frame: u32,
    rev: DecodeKey,
    hwaccel: Option<&str>,
) -> Option<StreamingVideoSession> {
    let frame_bytes = (rev.width as usize)
        .checked_mul(rev.height as usize)?
        .checked_mul(4)?;
    if frame_bytes == 0 || rev.width == 0 || rev.height == 0 {
        return None;
    }
    let seek_secs = f64::from(start_frame) / f64::from(manifest.fps.max(1.0));
    let mut cmd = ffmpeg_command();
    cmd.args(["-v", "error"]);
    if let Some(accel) = hwaccel {
        cmd.args(["-hwaccel", accel]);
    }
    if matches!(hwaccel, None | Some("auto"))
        && u64::from(manifest.width) * u64::from(manifest.height) >= 7680 * 4320
    {
        // Limit decoder frame buffering and startup latency for 8K seeks.
        cmd.args(["-threads", "2"]);
    }
    cmd.args([
        "-ss",
        &format!("{seek_secs:.6}"),
        "-i",
        &manifest.source_path,
    ])
    .args([
        "-vf",
        &format!("fps={},scale={}:{}", manifest.fps, rev.width, rev.height),
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    STREAM_SPAWN_COUNT.fetch_add(1, Ordering::Relaxed);
    {
        let mut guard = ondemand_state().lock().unwrap_or_else(|e| e.into_inner());
        *guard
            .stream_spawns_by_source
            .entry(manifest.source_path.clone())
            .or_insert(0) += 1;
    }
    Some(StreamingVideoSession {
        key: (manifest.source_path.clone(), rev),
        next_frame: start_frame,
        frame_bytes,
        width: rev.width,
        height: rev.height,
        child,
        stdout,
    })
}

#[cfg(test)]
#[path = "video_decode/tests.rs"]
mod tests;
