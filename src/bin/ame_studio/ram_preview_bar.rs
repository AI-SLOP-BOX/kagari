//! Background RAM preview scheduler & green timeline cache-bar renderer.

use super::*;
use vello::kurbo::{Affine, Rect};
use vello::peniko::Color;
use vello::Scene;

impl KagariStudio {
    pub(crate) fn cached_preview_frames_for_current_rev(&self) -> Vec<u32> {
        let rev = self.preview_revision;
        let mut frames: Vec<u32> = self
            .preview_cache
            .keys()
            .filter_map(|(r, _, _, f, _)| (*r == rev).then_some(*f))
            .collect();
        frames.sort_unstable();
        frames.dedup();
        frames
    }

    pub(crate) fn next_background_ram_preview_frame(&self) -> Option<u32> {
        if !self.background_render || self.viewport_preview_inflight {
            return None;
        }
        let comp = self.project_model.active_composition();
        let duration = comp.duration_frames.max(1);
        let (range_start, range_end) = self
            .playback_range
            .map(|(s, e)| (s.min(duration - 1), e.min(duration - 1)))
            .unwrap_or((0, duration - 1));
        if range_end < range_start {
            return None;
        }
        let cached: std::collections::HashSet<u32> = self
            .cached_preview_frames_for_current_rev()
            .into_iter()
            .collect();
        let start = self.current_frame.clamp(range_start, range_end);
        let lookahead_limit = 180u32;
        for offset in 1..=lookahead_limit {
            let f = start + offset;
            if f <= range_end && !cached.contains(&f) {
                return Some(f);
            }
        }
        if let Some(f) = (range_start..start).find(|&f| !cached.contains(&f)) {
            return Some(f);
        }
        None
    }

    pub(crate) fn ram_cache_status_label(&self) -> String {
        let count = self.cached_preview_frames_for_current_rev().len();
        let total = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1) as usize;
        if count == 0 {
            "RAM 0%".to_owned()
        } else {
            let pct = ((count * 100) / total).min(100);
            format!("RAM {count}f ({pct}%)")
        }
    }

    pub(crate) fn purge_ram_and_frame_cache(&mut self) {
        self.preview_cache.clear();
        kagari_vfx::core::frame_cache::bump_version();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.sync_bindings_logged();
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_ram_cache_bar(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    cached_frames: &[u32],
) {
    if cached_frames.is_empty() || width <= 0.0 || visible_frames <= 0.0 {
        return;
    }
    let bar_top = y + 19.0;
    let bar_bottom = y + 22.0;
    let dur = f64::from(duration_frames.max(1));
    let mut run_start = cached_frames[0];
    let mut run_end = cached_frames[0];
    let mut emit_run = |s: u32, e: u32| {
        let sx = x + width * (f64::from(s) - timeline_start) / visible_frames;
        let ex =
            x + width * (f64::from(e.saturating_add(1)).min(dur) - timeline_start) / visible_frames;
        let left = sx.max(x);
        let right = ex.min(x + width);
        if right > left {
            scene.fill(
                vello::peniko::Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(34, 197, 94),
                None,
                &Rect::new(left, bar_top, right, bar_bottom),
            );
        }
    };
    for &f in &cached_frames[1..] {
        if f <= run_end.saturating_add(1) {
            run_end = f;
        } else {
            emit_run(run_start, run_end);
            run_start = f;
            run_end = f;
        }
    }
    emit_run(run_start, run_end);
}
