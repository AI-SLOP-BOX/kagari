//! Opt-in Studio frame-time benchmark (`--features studio-bench`).
//!
//! Hosts the real `KagariStudio` app in AmeUI's headless harness and times
//! `render_frame_no_readback` (persistent GPU pipeline, no CPU readback):
//! - steady: nothing changes, `canvas_scene_dirty == false` (cached-scene path)
//! - scrubbing: canvases forced dirty, tree unchanged (layout/prologue reuse)
//!
//! Run: `cargo test --release --bin kagari-studio --features studio-bench \
//!       studio_frame_bench -- --ignored --nocapture`
use super::*;
use ame_ui::app::Viewport;
use ame_ui::testing::UiTestHarness;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = ((p * sorted.len() as f64).ceil().max(1.0) as usize).min(sorted.len());
    sorted[rank - 1]
}

fn summarize(label: &str, samples: &[ame_ui::testing::FrameTimingSample]) {
    let mut record: Vec<f64> = samples.iter().map(|s| s.record_ms).collect();
    let mut gpu: Vec<f64> = samples.iter().map(|s| s.gpu_ms).collect();
    let mut total: Vec<f64> = samples.iter().map(|s| s.total_ms).collect();
    for v in [&mut record, &mut gpu, &mut total] {
        v.sort_by(|a, b| a.total_cmp(b));
    }
    println!(
        "[studio_frame_bench] {label}: frames={} record p50={:.3}ms p95={:.3}ms | gpu p50={:.3}ms | total p50={:.3}ms p95={:.3}ms (~{:.0} fps)",
        samples.len(),
        percentile(&record, 0.5),
        percentile(&record, 0.95),
        percentile(&gpu, 0.5),
        percentile(&total, 0.5),
        percentile(&total, 0.95),
        1000.0 / percentile(&total, 0.5)
    );
}

#[test]
#[ignore = "benchmark; run explicitly with --features studio-bench"]
fn studio_frame_bench() {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            invoke(&mut app, "back_to_editor", None);
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1600,
                    height: 1000,
                },
            )
            .expect("harness should build for KagariStudio");

            for _ in 0..10 {
                harness.render_frame_no_readback().expect("warmup frame");
            }
            let mut steady = Vec::new();
            for _ in 0..120 {
                steady.push(harness.render_frame_no_readback().expect("steady frame"));
            }
            summarize("steady (cached scene)", &steady);

            harness.app_mut().timeline_scrubbing = true;
            for _ in 0..10 {
                harness.render_frame_no_readback().expect("warmup frame");
            }
            let mut scrubbing = Vec::new();
            for _ in 0..120 {
                scrubbing.push(harness.render_frame_no_readback().expect("scrub frame"));
            }
            summarize("scrubbing (canvases dirty)", &scrubbing);
            harness.app_mut().timeline_scrubbing = false;
        })
        .unwrap()
        .join()
        .unwrap();
}
