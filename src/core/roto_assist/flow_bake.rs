#[cfg(test)]
pub(super) use super::motion_prior::{
    constrain_matte_to_dilated_boundary, roto_motion_prior_margin,
};
use super::warp_helpers::{
    downsample_rgba, is_plausible_resegment_area_with_limit, latest_foreground_seed,
    resegment_propagated_boundary, seed_strokes_from_palette, warp_roto_strokes,
};
use crate::core::keyframe::{InterpolationType, Keyframe};
use crate::core::mask::Mask;
use crate::core::property::Animatable;
use crate::core::timeline::TrackerPoint;

// 160px collapsed pedestrians and narrow boundaries into only a handful of
// flow cells on HD footage. 320px keeps more subject detail while retaining a
// bounded analysis size for 4K and larger compositions.
const ROTO_FLOW_MAX_DIMENSION: f32 = 320.0;
const ROTO_FLOW_SEARCH_RADIUS: i32 = 8;

/// Enables `[roto-flow-diag]` instrumentation for optical-flow propagation
/// diagnostics (same pattern as `KAGARI_ECHO_DIAG`).
fn roto_flow_diag_enabled() -> bool {
    std::env::var("KAGARI_ROTO_FLOW_DIAG").is_ok()
}
// A single-frame color re-segmentation can absorb nearby people or background
// regions. Keep those jumps from replacing the motion-warped matte wholesale.
pub(super) const ROTO_MAX_RESEGMENT_AREA_RATIO: f32 = 1.35;
// Corrections may intentionally reshape the matte, while still requiring a
// finite limit so one ambiguous set of strokes cannot select the whole scene.
pub(super) const ROTO_MAX_CORRECTED_AREA_RATIO: f32 = 2.0;

pub fn bake_tracked_mask(
    base_mask: &Mask,
    tracker: &TrackerPoint,
    start_frame: u32,
    end_frame: u32,
) -> Result<Animatable<Vec<[f32; 2]>>, String> {
    if end_frame < start_frame {
        return Err("end frame must not precede start frame".into());
    }
    let base_poly = base_mask.path.to_polygon(start_frame, 16);
    if base_poly.is_empty() {
        return Err("base mask has no vertices".into());
    }
    if base_poly
        .iter()
        .flatten()
        .any(|coordinate| !coordinate.is_finite())
    {
        return Err("base mask contains non-finite vertices".into());
    }
    let origin = tracker.position.evaluate(start_frame);
    if origin.iter().any(|coordinate| !coordinate.is_finite()) {
        return Err("tracker position is not finite".into());
    }
    let mut kfs: Vec<Keyframe<Vec<[f32; 2]>>> = Vec::new();
    let step = (end_frame.saturating_sub(start_frame) / 60).max(1); // ≤ ~61 samples
    let mut f = start_frame;
    loop {
        let cur = tracker.position.evaluate(f);
        if cur.iter().any(|coordinate| !coordinate.is_finite()) {
            return Err(format!("tracker position is not finite at frame {f}"));
        }
        let dx = cur[0] - origin[0];
        let dy = cur[1] - origin[1];
        if !dx.is_finite() || !dy.is_finite() {
            return Err(format!("tracker displacement is not finite at frame {f}"));
        }
        let moved: Vec<[f32; 2]> = base_poly.iter().map(|p| [p[0] + dx, p[1] + dy]).collect();
        if moved
            .iter()
            .flatten()
            .any(|coordinate| !coordinate.is_finite())
        {
            return Err(format!("baked mask position is not finite at frame {f}"));
        }
        kfs.push(Keyframe::new(f, moved, InterpolationType::Linear));
        if f >= end_frame {
            break;
        }
        f = f.saturating_add(step).min(end_frame);
    }
    if kfs.is_empty() {
        return Err("no frames to bake".into());
    }
    Ok(Animatable::Animated(kfs))
}

pub fn bake_tracked_mask_from_trackers(
    base_mask: &Mask,
    trackers: &[TrackerPoint],
    tracker_index: usize,
    start_frame: u32,
    end_frame: u32,
) -> Result<Animatable<Vec<[f32; 2]>>, String> {
    let tracker = trackers
        .get(tracker_index)
        .ok_or_else(|| format!("tracker point {} does not exist", tracker_index + 1))?;
    bake_tracked_mask(base_mask, tracker, start_frame, end_frame)
}

/// Propagates a roto boundary through every frame using local dense motion
/// between adjacent source images. The frame provider must return the
/// selected layer rendered into composition-sized RGBA pixels.
pub fn bake_optical_flow_mask<F>(
    base_mask: &Mask,
    anchor_frame: u32,
    start_frame: u32,
    end_frame: u32,
    width: u32,
    height: u32,
    frame_provider: F,
) -> Result<Animatable<Vec<[f32; 2]>>, String>
where
    F: FnMut(u32) -> Option<Vec<u8>>,
{
    bake_optical_flow_roto_matte(
        base_mask,
        &[],
        &crate::core::roto_brush_engine::RotoBrushSettings::default(),
        anchor_frame,
        start_frame,
        end_frame,
        width,
        height,
        frame_provider,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn bake_optical_flow_roto_matte<F>(
    base_mask: &Mask,
    source_strokes: &[crate::core::roto_brush_engine::RotoStroke],
    settings: &crate::core::roto_brush_engine::RotoBrushSettings,
    anchor_frame: u32,
    start_frame: u32,
    end_frame: u32,
    width: u32,
    height: u32,
    frame_provider: F,
) -> Result<Animatable<Vec<[f32; 2]>>, String>
where
    F: FnMut(u32) -> Option<Vec<u8>>,
{
    bake_optical_flow_roto_matte_cancellable(
        base_mask,
        source_strokes,
        settings,
        anchor_frame,
        start_frame,
        end_frame,
        width,
        height,
        frame_provider,
        || false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn bake_optical_flow_roto_matte_cancellable<F, C>(
    base_mask: &Mask,
    source_strokes: &[crate::core::roto_brush_engine::RotoStroke],
    settings: &crate::core::roto_brush_engine::RotoBrushSettings,
    anchor_frame: u32,
    start_frame: u32,
    end_frame: u32,
    width: u32,
    height: u32,
    mut frame_provider: F,
    mut is_cancelled: C,
) -> Result<Animatable<Vec<[f32; 2]>>, String>
where
    F: FnMut(u32) -> Option<Vec<u8>>,
    C: FnMut() -> bool,
{
    if end_frame < start_frame || anchor_frame < start_frame || anchor_frame > end_frame {
        return Err("roto propagation range must contain the anchor frame".into());
    }
    if is_cancelled() {
        return Err("Roto optical-flow propagation cancelled".into());
    }
    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .filter(|pixels| *pixels <= crate::core::roto_brush_engine::MAX_ROTO_FRAME_PIXELS)
        .ok_or_else(|| "Roto propagation frame exceeds the supported pixel limit".to_owned())?;
    let expected_len = pixel_count
        .checked_mul(4)
        .filter(|_| width > 0 && height > 0)
        .ok_or_else(|| "invalid composition dimensions for roto propagation".to_owned())?;
    let anchor_boundary = base_mask.path.to_polygon(anchor_frame, 16);
    if anchor_boundary.len() < 3 {
        return Err("Roto Brush Matte has no closed boundary to propagate".into());
    }
    if anchor_boundary
        .iter()
        .flatten()
        .any(|coordinate| !coordinate.is_finite())
    {
        return Err("Roto Brush Matte boundary contains non-finite vertices".into());
    }
    let mut boundary = anchor_boundary.clone();

    let anchor_pixels = match frame_provider(anchor_frame) {
        Some(pixels) => pixels,
        None if is_cancelled() => {
            return Err("Roto optical-flow propagation cancelled".into());
        }
        None => return Err(format!("Could not render source frame {anchor_frame}")),
    };
    if is_cancelled() {
        return Err("Roto optical-flow propagation cancelled".into());
    }
    if anchor_pixels.len() != expected_len {
        return Err(format!(
            "Source frame {anchor_frame} has invalid dimensions"
        ));
    }

    let flow_scale = (ROTO_FLOW_MAX_DIMENSION / width.max(height) as f32).min(1.0);
    let flow_width = ((width as f32 * flow_scale).round() as u32).max(1);
    let flow_height = ((height as f32 * flow_scale).round() as u32).max(1);
    let flow_buffer_len = (flow_width as usize)
        .checked_mul(flow_height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "invalid downsampled Roto dimensions".to_owned())?;
    let Some(anchor_small) = downsample_rgba(
        &anchor_pixels,
        width,
        height,
        flow_width,
        flow_height,
        &mut is_cancelled,
    ) else {
        if is_cancelled() {
            return Err("Roto optical-flow propagation cancelled".into());
        }
        return Err("Could not allocate downsampled Roto source frame".into());
    };
    if anchor_small.len() != flow_buffer_len {
        return Err("Could not allocate downsampled Roto source frame".into());
    }
    let anchor_strokes =
        crate::core::roto_brush_engine::strokes_for_frame(source_strokes, anchor_frame);
    let anchor_palette = super::motion_prior::sample_anchor_foreground_palette(
        &anchor_pixels,
        width,
        height,
        &anchor_boundary,
        &anchor_strokes,
    );
    drop(anchor_pixels);
    let mut keyframes = vec![Keyframe::new(
        anchor_frame,
        boundary.clone(),
        InterpolationType::Linear,
    )];

    for direction in [-1i64, 1i64] {
        let mut previous_frame = anchor_frame;
        let mut previous_small = anchor_small.clone();
        boundary = anchor_boundary.clone();
        let mut propagated_strokes = anchor_strokes.clone();
        let mut last_subject_velocity: Option<[f32; 2]> = None;
        // Short window of recent interior-consensus samples. Block-matching
        // flow quantizes sub-pixel motion to the neighbouring integer offsets
        // (true 2.4px/frame alternates between 2.0 and 3.0), so the raw
        // per-frame consensus makes the velocity guard lock onto whichever
        // integer the anchor frame happened to produce. Averaging the window
        // recovers the sub-pixel mean without letting a brief occlusion
        // mixture dominate (robust for <=2 outlier frames in 5).
        let mut consensus_history: Vec<[f32; 2]> = Vec::new();
        // Occlusion riding state: how many frames the matte has coasted on
        // the subject velocity without an accepted refinement, and whether a
        // widened-margin acquisition attempt has been made since the last
        // accepted refinement.
        let mut riding_frames = 0usize;
        loop {
            if is_cancelled() {
                return Err("Roto optical-flow propagation cancelled".into());
            }
            let next_frame = previous_frame as i64 + direction;
            if next_frame < start_frame as i64 || next_frame > end_frame as i64 {
                break;
            }
            let next_frame = next_frame as u32;
            let pixels = match frame_provider(next_frame) {
                Some(pixels) => pixels,
                None if is_cancelled() => {
                    return Err("Roto optical-flow propagation cancelled".into());
                }
                None => return Err(format!("Could not render source frame {next_frame}")),
            };
            if is_cancelled() {
                return Err("Roto optical-flow propagation cancelled".into());
            }
            if pixels.len() != expected_len {
                return Err(format!("Source frame {next_frame} has invalid dimensions"));
            }
            let Some(current_small) = downsample_rgba(
                &pixels,
                width,
                height,
                flow_width,
                flow_height,
                &mut is_cancelled,
            ) else {
                if is_cancelled() {
                    return Err("Roto optical-flow propagation cancelled".into());
                }
                return Err(format!(
                    "Could not allocate downsampled Roto source frame {next_frame}"
                ));
            };
            if current_small.len() != flow_buffer_len {
                return Err(format!(
                    "Could not allocate downsampled Roto source frame {next_frame}"
                ));
            }
            let Some(flow) =
                crate::core::optical_flow_timewarp::compute_dense_optical_flow_cancellable(
                    &previous_small,
                    &current_small,
                    flow_width,
                    flow_height,
                    1,
                    ROTO_FLOW_SEARCH_RADIUS,
                    &mut is_cancelled,
                )
            else {
                return Err("Roto optical-flow propagation cancelled".into());
            };
            if !flow.is_complete() {
                return Err(format!(
                    "Could not allocate Roto optical-flow field at frame {next_frame}"
                ));
            }
            if is_cancelled() {
                return Err("Roto optical-flow propagation cancelled".into());
            }
            let Some(reverse_flow) =
                crate::core::optical_flow_timewarp::compute_dense_optical_flow_cancellable(
                    &current_small,
                    &previous_small,
                    flow_width,
                    flow_height,
                    1,
                    ROTO_FLOW_SEARCH_RADIUS,
                    &mut is_cancelled,
                )
            else {
                return Err("Roto optical-flow propagation cancelled".into());
            };
            if !reverse_flow.is_complete() {
                return Err(format!(
                    "Could not allocate reverse Roto optical-flow field at frame {next_frame}"
                ));
            }
            if is_cancelled() {
                return Err("Roto optical-flow propagation cancelled".into());
            }
            let pre_warp_boundary = boundary.clone();
            let (mut warped_boundary, boundary_consensus) =
                super::motion_prior::warp_points_with_flow_consensus(
                    &boundary,
                    &flow,
                    &reverse_flow,
                    width,
                    height,
                    last_subject_velocity,
                );
            // Window-smooth the raw consensus before the velocity guards see
            // it. A hijacked (opposite-moving occluder) sample never enters
            // the window, so the mean stays owned by the subject's motion.
            let smoothed_consensus: Option<[f32; 2]> = match boundary_consensus {
                Some(c) => {
                    let hijacked = match last_subject_velocity {
                        Some(v) => {
                            let speed_sq = v[0] * v[0] + v[1] * v[1];
                            speed_sq >= 0.25 && c[0] * v[0] + c[1] * v[1] < 0.0
                        }
                        None => false,
                    };
                    if !hijacked {
                        if consensus_history.len() >= 5 {
                            consensus_history.remove(0);
                        }
                        consensus_history.push(c);
                    }
                    if consensus_history.is_empty() {
                        Some(c)
                    } else {
                        let n = consensus_history.len() as f32;
                        let sum = consensus_history
                            .iter()
                            .fold([0.0f32; 2], |acc, s| [acc[0] + s[0], acc[1] + s[1]]);
                        Some([sum[0] / n, sum[1] / n])
                    }
                }
                None => None,
            };
            // If an opposite-moving occluder hijacked the consensus flow, fall back to
            // the subject's established velocity rather than dragging the matte backward.
            // Occlusion-safe velocity handling: while the subject has an
            // established velocity, a crossing occluder's motion must never
            // capture it. Consensus that opposes the established motion is a
            // hijack (ride the velocity); consensus that agrees but is far
            // weaker signals occlusion coverage of the boundary interior
            // (ride the velocity); only agreeing, comparable-strength
            // consensus updates the estimate. Without an established
            // velocity, adopt the consensus as the initial estimate.
            let mut rode_velocity = false;
            let effective_consensus = match (smoothed_consensus, last_subject_velocity) {
                (Some(c), Some(v)) => {
                    let speed_sq = v[0] * v[0] + v[1] * v[1];
                    let consensus_sq = c[0] * c[0] + c[1] * c[1];
                    let raw_hijacked = boundary_consensus
                        .map(|r| r[0] * v[0] + r[1] * v[1] < 0.0)
                        .unwrap_or(false);
                    if speed_sq >= 0.25 && raw_hijacked {
                        // Hijack: an opposite-moving occluder owns the raw
                        // interior consensus. Ride the established velocity.
                        warped_boundary = super::motion_prior::translate_polygon(
                            &pre_warp_boundary,
                            v,
                            width,
                            height,
                        );
                        rode_velocity = true;
                        Some(v)
                    } else if speed_sq >= 0.25 && consensus_sq < 0.75 * speed_sq {
                        // Occlusion stall (or heavily diluted consensus): keep
                        // translating by the established velocity so the
                        // boundary stays with the subject through the occlusion.
                        // Decay the stored velocity gently toward the smoothed
                        // consensus so a *sustained* stall (real deceleration,
                        // or a stale velocity left over from a crossing) can
                        // recover, while a brief occlusion barely moves it.
                        warped_boundary = super::motion_prior::translate_polygon(
                            &pre_warp_boundary,
                            v,
                            width,
                            height,
                        );
                        rode_velocity = true;
                        last_subject_velocity =
                            Some([0.8 * v[0] + 0.2 * c[0], 0.8 * v[1] + 0.2 * c[1]]);
                        Some(v)
                    } else if speed_sq >= 0.25 && consensus_sq > 1.25 * speed_sq {
                        // Sustained speed-up beyond the established velocity.
                        // Hold the established velocity for this frame but
                        // blend toward the smoothed consensus so real walking
                        // acceleration re-arms the guard instead of locking
                        // the matte at the first frame's estimate.
                        warped_boundary = super::motion_prior::translate_polygon(
                            &pre_warp_boundary,
                            v,
                            width,
                            height,
                        );
                        rode_velocity = true;
                        last_subject_velocity =
                            Some([0.5 * v[0] + 0.5 * c[0], 0.5 * v[1] + 0.5 * c[1]]);
                        Some(v)
                    } else {
                        // Comparable consensus: trust the smoothed motion.
                        last_subject_velocity = Some(c);
                        warped_boundary = super::motion_prior::translate_polygon(
                            &pre_warp_boundary,
                            c,
                            width,
                            height,
                        );
                        Some(c)
                    }
                }
                (Some(c), None) => {
                    last_subject_velocity = Some(c);
                    warped_boundary = super::motion_prior::translate_polygon(
                        &pre_warp_boundary,
                        c,
                        width,
                        height,
                    );
                    Some(c)
                }
                (None, v) => v,
            };
            if roto_flow_diag_enabled() {
                let cdx = boundary_consensus.map(|c| c[0]).unwrap_or(f32::NAN);
                let wcx = warped_boundary.iter().map(|p| p[0]).sum::<f32>()
                    / warped_boundary.len().max(1) as f32;
                eprintln!(
                    "[roto-flow-diag] f={next_frame} consensus_dx={cdx:.3} rode={rode_velocity} warped_centroid_x={wcx:.2}",
                );
            }
            boundary = warped_boundary;
            if rode_velocity {
                riding_frames += 1;
            } else if boundary_consensus.is_some() {
                riding_frames = 0;
            }
            propagated_strokes = warp_roto_strokes(
                &propagated_strokes,
                &flow,
                &reverse_flow,
                width,
                height,
                effective_consensus,
            );
            let frame_corrections = source_strokes
                .iter()
                .filter(|stroke| stroke.frame == Some(next_frame))
                .cloned()
                .collect::<Vec<_>>();
            let mut active_strokes = super::motion_prior::filter_occluded_propagated_strokes(
                &propagated_strokes,
                &pixels,
                width,
                height,
                &boundary,
                &anchor_palette,
                85.0,
            );
            // If palette filtering dropped every foreground stroke (warp drift
            // can carry points off the subject), the re-segmentation loses its
            // seed and silently returns None forever. Reseed from the warped
            // boundary centroid so refinement can recover after occlusions.
            if latest_foreground_seed(&active_strokes).is_none() {
                if let Some([cx, cy]) = super::motion_prior::polygon_centroid(&boundary) {
                    active_strokes.push(crate::core::roto_brush_engine::RotoStroke {
                        stroke_type: crate::core::roto_brush_engine::RotoStrokeType::Foreground,
                        points: vec![[cx, cy]],
                        pressures: Vec::new(),
                        radius: 4.0,
                        frame: None,
                    });
                }
            }
            active_strokes.extend(frame_corrections.iter().cloned().map(|mut stroke| {
                stroke.frame = None;
                stroke
            }));
            propagated_strokes.extend(frame_corrections.iter().cloned().map(|mut stroke| {
                stroke.frame = None;
                stroke
            }));
            let has_user_correction = !frame_corrections.is_empty();
            let refined_boundary = resegment_propagated_boundary(
                &pixels,
                width,
                height,
                &boundary,
                &active_strokes,
                &frame_corrections,
                settings,
                &mut is_cancelled,
                1,
            );
            if is_cancelled() {
                return Err("Roto optical-flow propagation cancelled".into());
            }
            if let Some(refined_boundary) = refined_boundary {
                // Compare against the original anchor as well as the previous
                // frame: small segmentation errors can compound into a matte
                // that slowly absorbs the full scene without a single large jump.
                let max_area_ratio = if has_user_correction {
                    ROTO_MAX_CORRECTED_AREA_RATIO
                } else {
                    ROTO_MAX_RESEGMENT_AREA_RATIO
                };
                if roto_flow_diag_enabled() {
                    let rcx = refined_boundary.iter().map(|p| p[0]).sum::<f32>()
                        / refined_boundary.len().max(1) as f32;
                    eprintln!("[roto-flow-diag] f={next_frame} resegment_centroid_x={rcx:.2}");
                }
                if is_plausible_resegment_area_with_limit(
                    &anchor_boundary,
                    &refined_boundary,
                    max_area_ratio,
                    has_user_correction,
                ) {
                    // Subject velocity is maintained from the warp consensus
                    // above; accepted refinements no longer need to update it.
                    boundary = refined_boundary;
                    super::motion_prior::ensure_foreground_seed_in_boundary(
                        &mut propagated_strokes,
                        &boundary,
                        &pixels,
                        width,
                        height,
                        &anchor_palette,
                        85.0,
                    );
                } else {
                    if has_user_correction {
                        return Err(format!(
                            "Roto Brush correction at frame {next_frame} could not be applied safely"
                        ));
                    }
                    // After riding an occlusion on the subject velocity, the
                    // rigid boundary lags the subject and the normal
                    // dilation-constrained re-segmentation can never expand
                    // back onto it. Widen the constraint once to re-acquire.
                    if riding_frames >= 3 && riding_frames.is_multiple_of(4) {
                        // Rebuild the foreground seeds from the anchor palette
                        // over the drifted boundary: a single centroid seed no
                        // longer covers the full body after an occlusion.
                        let mut recovery_strokes = active_strokes
                            .iter()
                            .filter(|stroke| {
                                stroke.stroke_type
                                    != crate::core::roto_brush_engine::RotoStrokeType::Foreground
                            })
                            .cloned()
                            .collect::<Vec<_>>();
                        recovery_strokes.extend(seed_strokes_from_palette(
                            &boundary,
                            &pixels,
                            width,
                            height,
                            &anchor_palette,
                            85.0,
                        ));
                        let recovery_candidate = resegment_propagated_boundary(
                            &pixels,
                            width,
                            height,
                            &boundary,
                            &recovery_strokes,
                            &frame_corrections,
                            settings,
                            &mut is_cancelled,
                            8,
                        );
                        if let Some(candidate) = recovery_candidate {
                            let max_area_ratio = ROTO_MAX_RESEGMENT_AREA_RATIO;
                            if is_plausible_resegment_area_with_limit(
                                &anchor_boundary,
                                &candidate,
                                max_area_ratio,
                                false,
                            ) {
                                boundary = candidate;
                                super::motion_prior::ensure_foreground_seed_in_boundary(
                                    &mut propagated_strokes,
                                    &boundary,
                                    &pixels,
                                    width,
                                    height,
                                    &anchor_palette,
                                    85.0,
                                );
                                riding_frames = 0;
                            }
                        }
                    }
                }
            } else if has_user_correction {
                return Err(format!(
                    "Roto Brush correction at frame {next_frame} could not be segmented"
                ));
            }
            keyframes.push(Keyframe::new(
                next_frame,
                boundary.clone(),
                InterpolationType::Linear,
            ));
            previous_frame = next_frame;
            previous_small = current_small;
        }
    }

    keyframes.sort_by_key(|keyframe| keyframe.frame);
    Ok(Animatable::Animated(keyframes))
}
