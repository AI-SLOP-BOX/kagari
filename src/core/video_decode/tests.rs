use super::*;
use crate::core::external_tools::ffmpeg_command;
use crate::core::video_import::frame_path_in_dir;

#[test]
fn parse_frame_filename_extracts_zero_based_index() {
    assert_eq!(
        parse_frame_filename(Path::new("/tmp/a/frame_00000.png")),
        Some(0)
    );
    assert_eq!(
        parse_frame_filename(Path::new("/tmp/a/frame_00015.webp")),
        Some(15)
    );
    assert_eq!(parse_frame_filename(Path::new("/tmp/a/thumb.png")), None);
    assert_eq!(
        parse_frame_filename(Path::new("/tmp/a/frame_abc.png")),
        None
    );
}

#[test]
fn ondemand_import_and_random_seek_decode_real_mp4_without_disk_pngs() {
    if !crate::core::video_import::ffmpeg_available() {
        return;
    }
    let root = std::env::temp_dir().join(format!("kagari_ondemand_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mp4_path = root.join("sample.mp4");

    let status = ffmpeg_command()
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=160x90:rate=30",
            "-c:v",
            "mpeg4",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&mp4_path)
        .status()
        .expect("spawn ffmpeg testsrc");
    if !status.success() {
        let _ = std::fs::remove_dir_all(&root);
        return;
    }

    set_hardware_decode_config(true, "auto");
    let dest = root.join("imported");
    let asset = import_video_ondemand_with_cancel(
        &mp4_path.to_string_lossy(),
        &dest,
        30.0,
        &AtomicBool::new(false),
    )
    .expect("on-demand import should succeed");

    assert_eq!((asset.width, asset.height), (160, 90));
    assert!(asset.frame_count >= 28);

    // Zero extracted PNG/WebP files must be written to frames_dir!
    let extracted_images: Vec<_> = std::fs::read_dir(&asset.frames_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.ends_with(".png") || name.ends_with(".webp")
        })
        .collect();
    assert!(
        extracted_images.is_empty(),
        "on-demand video import must not unpack PNG/WebP frames to disk"
    );

    // Transparently load frames 0, 15, and 25 through core::image_cache::load_image_shared!
    let f0 = crate::core::image_cache::load_image_shared(
        &frame_path_in_dir(&asset.frames_dir, 0).to_string_lossy(),
    )
    .expect("frame 0 should decode on demand");
    let f15 = crate::core::image_cache::load_image_shared(
        &frame_path_in_dir(&asset.frames_dir, 15).to_string_lossy(),
    )
    .expect("frame 15 should hit GOP batch cache");
    let f25 = crate::core::image_cache::load_image_shared(
        &frame_path_in_dir(&asset.frames_dir, 25).to_string_lossy(),
    )
    .expect("frame 25 should seek-decode second GOP chunk");

    assert_eq!((f0.width, f0.height), (160, 90));
    assert_eq!((f15.width, f15.height), (160, 90));
    assert_eq!((f25.width, f25.height), (160, 90));
    assert_ne!(
        f0.pixels, f25.pixels,
        "random seek frames must differ visually"
    );

    let path = frame_path_in_dir(&asset.frames_dir, 25);
    let preview = load_video_frame(&path.to_string_lossy(), Some((80, 45))).unwrap();
    assert_eq!((preview.width, preview.height), (80, 45));
    let zoomed = load_video_frame(&path.to_string_lossy(), Some((81, 45))).unwrap();
    assert!(Arc::ptr_eq(&f25, &zoomed));
    let repeat = load_video_frame(&path.to_string_lossy(), Some((70, 40))).unwrap();
    assert!(Arc::ptr_eq(&preview, &repeat));

    // Repeat fetch hits RAM LRU cache
    let f25_cached = crate::core::image_cache::load_image_shared(
        &frame_path_in_dir(&asset.frames_dir, 25).to_string_lossy(),
    )
    .expect("cached frame 25");
    assert!(Arc::ptr_eq(&f25, &f25_cached));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sequential_playback_reuses_persistent_stream_session_without_respawn() {
    if !crate::core::video_import::ffmpeg_available() {
        return;
    }
    let root = std::env::temp_dir().join(format!("kagari_stream_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mp4_path = root.join("sequential.mp4");

    let status = ffmpeg_command()
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=160x90:rate=30",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&mp4_path)
        .status()
        .expect("spawn ffmpeg testsrc");
    if !status.success() {
        let _ = std::fs::remove_dir_all(&root);
        return;
    }

    set_hardware_decode_config(true, "auto");
    let dest = root.join("imported");
    let asset = import_video_ondemand_with_cancel(
        &mp4_path.to_string_lossy(),
        &dest,
        30.0,
        &AtomicBool::new(false),
    )
    .expect("on-demand import should succeed");
    let manifest_raw =
        std::fs::read_to_string(Path::new(&asset.frames_dir).join(ONDEMAND_MANIFEST_FILE)).unwrap();
    let manifest: OnDemandVideoManifest = serde_json::from_str(&manifest_raw).unwrap();

    let before_total = stream_spawn_count();
    let mut first_pixels = Vec::new();
    let mut last_pixels = Vec::new();
    for frame_idx in 0..25u32 {
        let frame_path = frame_path_in_dir(&asset.frames_dir, frame_idx);
        let img = crate::core::image_cache::load_image_shared(&frame_path.to_string_lossy())
            .unwrap_or_else(|| panic!("frame {frame_idx} should stream sequentially"));
        assert_eq!((img.width, img.height), (160, 90));
        if frame_idx == 0 {
            first_pixels = img.pixels.clone();
        } else if frame_idx == 24 {
            last_pixels = img.pixels.clone();
        }
    }

    assert_ne!(first_pixels, last_pixels);
    assert!(stream_spawn_count() > before_total);
    assert_eq!(
        stream_spawn_count_for(&manifest.source_path),
        1,
        "sequential playback across GOP boundary (0..25) must reuse a single ffmpeg pipe"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn seek_batches_fit_the_frame_cache_at_large_resolutions() {
    assert_eq!(seek_batch_frames(1920, 1080), 16);
    assert_eq!(seek_batch_frames(3840, 2160), 8);
    assert_eq!(seek_batch_frames(7680, 4320), 2);
    assert_eq!(seek_batch_frames(16384, 16384), 1);
}

#[cfg(unix)]
#[test]
fn truncated_stream_never_returns_the_previous_frame_for_a_seek() {
    let mut child = std::process::Command::new("sh")
        .args(["-c", "printf ABCDxy"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let key = DecodeKey {
        revision: 1,
        fps_bits: 24f32.to_bits(),
        width: 1,
        height: 1,
    };
    let mut session = StreamingVideoSession {
        key: ("truncated-stream-test".into(), key),
        next_frame: 0,
        frame_bytes: 4,
        width: 1,
        height: 1,
        stdout: child.stdout.take().unwrap(),
        child,
    };
    assert!(advance_streaming_session(&mut session, 1, key).is_none());
    assert_eq!(session.next_frame, 1);
}
