//! After Effects-style Auto Bezier keyframes.
//!
//! Auto Bezier smooths the *speed* through a keyframe instead of easing the
//! value to a stop. The instantaneous tangent is the central difference across
//! the neighbouring keys, projected onto each adjoining segment's travel
//! direction. Kagari stores an incoming handle on the preceding segment, so
//! applying Auto Bezier to a key edits both adjacent segments while preserving
//! the opposite side of each segment.

use super::{compute_ae_bezier_control_points, BezierControlPoint, InterpolationType, Keyframe};

/// Value shapes that Auto Bezier can smooth. Components must be in a stable
/// order shared by both neighbouring keys and the property evaluator.
pub trait AutoBezierValue {
    fn auto_bezier_components(&self, out: &mut Vec<f32>);

    /// Scalar distance for the AE speed-based curve solver. Vector properties
    /// return `None` and use the generic component curve instead.
    fn auto_bezier_scalar_delta(&self, _to: &Self) -> Option<f32> {
        None
    }
}

impl AutoBezierValue for f32 {
    fn auto_bezier_components(&self, out: &mut Vec<f32>) {
        out.push(*self);
    }

    fn auto_bezier_scalar_delta(&self, to: &Self) -> Option<f32> {
        Some(*to - *self)
    }
}

impl<const N: usize> AutoBezierValue for [f32; N] {
    fn auto_bezier_components(&self, out: &mut Vec<f32>) {
        out.extend_from_slice(self);
    }
}

impl AutoBezierValue for Vec<[f32; 2]> {
    fn auto_bezier_components(&self, out: &mut Vec<f32>) {
        for [x, y] in self {
            out.push(*x);
            out.push(*y);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoBezierSide {
    pub control: BezierControlPoint,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoBezierHandles {
    pub outgoing: Option<AutoBezierSide>,
    pub incoming: Option<AutoBezierSide>,
}

const INFLUENCE: f32 = 1.0 / 3.0;

fn components<T: AutoBezierValue>(value: &T) -> Vec<f32> {
    let mut out = Vec::new();
    value.auto_bezier_components(&mut out);
    out
}

fn subtract(lhs: &[f32], rhs: &[f32]) -> Vec<f32> {
    lhs.iter().zip(rhs).map(|(a, b)| a - b).collect()
}

fn dot(lhs: &[f32], rhs: &[f32]) -> f32 {
    lhs.iter().zip(rhs).map(|(a, b)| a * b).sum()
}

fn norm(values: &[f32]) -> f32 {
    dot(values, values).sqrt()
}

fn tangent_direction(from: &[f32], to: &[f32]) -> Option<(Vec<f32>, f32)> {
    let delta = subtract(to, from);
    let distance = norm(&delta);
    if distance <= 1e-6 {
        return None;
    }
    Some((delta.into_iter().map(|v| v / distance).collect(), distance))
}

/// Compute Auto Bezier handles for `current` from the surrounding keys.
pub fn compute_auto_bezier_handles<T: AutoBezierValue>(
    previous: Option<&Keyframe<T>>,
    current: &Keyframe<T>,
    next: Option<&Keyframe<T>>,
    fps: u32,
) -> AutoBezierHandles {
    let fps = fps.max(1) as f32;
    let current_components = components(&current.value);
    let previous_components = previous.map(|key| components(&key.value));
    let next_components = next.map(|key| components(&key.value));

    let (from, from_frame, to, to_frame) = match (&previous_components, &next_components) {
        (Some(previous_value), Some(next_value)) => (
            previous_value.as_slice(),
            previous.expect("previous exists").frame,
            next_value.as_slice(),
            next.expect("next exists").frame,
        ),
        (None, Some(next_value)) => (
            current_components.as_slice(),
            current.frame,
            next_value.as_slice(),
            next.expect("next exists").frame,
        ),
        (Some(previous_value), None) => (
            previous_value.as_slice(),
            previous.expect("previous exists").frame,
            current_components.as_slice(),
            current.frame,
        ),
        (None, None) => {
            return AutoBezierHandles {
                outgoing: None,
                incoming: None,
            }
        }
    };
    let seconds = ((to_frame.saturating_sub(from_frame)) as f32 / fps).max(1e-6);
    let derivative: Vec<f32> = subtract(to, from)
        .into_iter()
        .map(|v| v / seconds)
        .collect();

    let outgoing = next.and_then(|next_key| {
        let (unit, distance) =
            tangent_direction(&current_components, &components(&next_key.value))?;
        let seconds = ((next_key.frame.saturating_sub(current.frame)) as f32 / fps).max(1e-6);
        let speed = dot(&derivative, &unit);
        let y = (speed * seconds * INFLUENCE / distance).clamp(-2.0, 3.0);
        Some(AutoBezierSide {
            control: BezierControlPoint {
                influence: INFLUENCE,
                speed,
            },
            y,
        })
    });
    let incoming = previous.and_then(|previous_key| {
        let (unit, distance) =
            tangent_direction(&components(&previous_key.value), &current_components)?;
        let seconds = ((current.frame.saturating_sub(previous_key.frame)) as f32 / fps).max(1e-6);
        let speed = dot(&derivative, &unit);
        let y = (1.0 - speed * seconds * INFLUENCE / distance).clamp(-2.0, 3.0);
        Some(AutoBezierSide {
            control: BezierControlPoint {
                influence: INFLUENCE,
                speed,
            },
            y,
        })
    });

    AutoBezierHandles { outgoing, incoming }
}

fn segment_parts(
    interpolation: InterpolationType,
    delta_frames: u32,
    scalar_delta: Option<f32>,
    fps: u32,
) -> (BezierControlPoint, BezierControlPoint, [f32; 4]) {
    match interpolation {
        InterpolationType::Bezier {
            outgoing,
            incoming,
            custom_bezier,
        } => {
            let points = custom_bezier.unwrap_or_else(|| match scalar_delta {
                Some(delta) => compute_ae_bezier_control_points(
                    &outgoing,
                    &incoming,
                    delta_frames as f32,
                    delta,
                    fps.max(1) as f32,
                ),
                None if outgoing.speed.abs() <= f32::EPSILON
                    && incoming.speed.abs() <= f32::EPSILON =>
                {
                    [
                        outgoing.influence.clamp(0.0, 1.0),
                        0.0,
                        1.0 - incoming.influence.clamp(0.0, 1.0),
                        1.0,
                    ]
                }
                None => [0.25, 0.1, 0.25, 1.0],
            });
            (outgoing, incoming, points)
        }
        InterpolationType::Linear | InterpolationType::Hold => {
            let outgoing = BezierControlPoint {
                influence: INFLUENCE,
                speed: 0.0,
            };
            let incoming = outgoing;
            (
                outgoing,
                incoming,
                [INFLUENCE, INFLUENCE, 2.0 * INFLUENCE, 2.0 * INFLUENCE],
            )
        }
    }
}

/// Apply Auto Bezier to the key at `frame`, smoothing both its incoming and
/// outgoing sides. Returns whether the keyframe data changed.
pub fn set_keyframe_auto_bezier<T: AutoBezierValue>(
    keyframes: &mut [Keyframe<T>],
    frame: u32,
    fps: u32,
) -> bool {
    let Some(index) = keyframes.iter().position(|key| key.frame == frame) else {
        return false;
    };
    let handles = {
        let previous = index.checked_sub(1).map(|i| &keyframes[i]);
        let next = keyframes.get(index + 1);
        compute_auto_bezier_handles(previous, &keyframes[index], next, fps)
    };
    let mut changed = false;

    if let (Some(side), Some(next)) = (handles.outgoing, keyframes.get(index + 1)) {
        let (_, incoming, points) = segment_parts(
            keyframes[index].interpolation,
            next.frame.saturating_sub(keyframes[index].frame),
            keyframes[index].value.auto_bezier_scalar_delta(&next.value),
            fps,
        );
        keyframes[index].interpolation = InterpolationType::Bezier {
            outgoing: side.control,
            incoming,
            custom_bezier: Some([side.control.influence, side.y, points[2], points[3]]),
        };
        changed = true;
    }

    if index > 0 && !matches!(keyframes[index - 1].interpolation, InterpolationType::Hold) {
        if let Some(side) = handles.incoming {
            let span = keyframes[index]
                .frame
                .saturating_sub(keyframes[index - 1].frame);
            let scalar_delta = keyframes[index - 1]
                .value
                .auto_bezier_scalar_delta(&keyframes[index].value);
            let (outgoing, _, points) =
                segment_parts(keyframes[index - 1].interpolation, span, scalar_delta, fps);
            keyframes[index - 1].interpolation = InterpolationType::Bezier {
                outgoing,
                incoming: side.control,
                custom_bezier: Some([points[0], points[1], 1.0 - side.control.influence, side.y]),
            };
            changed = true;
        }
    }

    if index + 1 == keyframes.len()
        && !matches!(
            keyframes[index].interpolation,
            InterpolationType::Bezier { .. }
        )
    {
        keyframes[index].interpolation = InterpolationType::Bezier {
            outgoing: BezierControlPoint::default(),
            incoming: BezierControlPoint::default(),
            custom_bezier: None,
        };
        changed = true;
    }

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn evenly_spaced_linear_values_stay_linear() {
        let mut keys = vec![
            Keyframe::new(0, 0.0f32, InterpolationType::Linear),
            Keyframe::new(10, 100.0f32, InterpolationType::Linear),
            Keyframe::new(20, 200.0f32, InterpolationType::Linear),
        ];
        assert!(set_keyframe_auto_bezier(&mut keys, 10, 30));
        let InterpolationType::Bezier { custom_bezier, .. } = keys[0].interpolation else {
            panic!("incoming segment should become Bezier");
        };
        let [x1, y1, x2, y2] = custom_bezier.unwrap();
        approx(x1, 1.0 / 3.0);
        approx(y1, 1.0 / 3.0);
        approx(x2, 2.0 / 3.0);
        approx(y2, 2.0 / 3.0);
        let InterpolationType::Bezier { custom_bezier, .. } = keys[1].interpolation else {
            panic!("outgoing segment should become Bezier");
        };
        let [x1, y1, x2, y2] = custom_bezier.unwrap();
        approx(x1, 1.0 / 3.0);
        approx(y1, 1.0 / 3.0);
        approx(x2, 2.0 / 3.0);
        approx(y2, 2.0 / 3.0);
    }

    #[test]
    fn auto_bezier_uses_central_slope_through_middle_key() {
        let mut keys = vec![
            Keyframe::new(0, 0.0f32, InterpolationType::Linear),
            Keyframe::new(10, 100.0f32, InterpolationType::Linear),
            Keyframe::new(30, 400.0f32, InterpolationType::Linear),
        ];
        assert!(set_keyframe_auto_bezier(&mut keys, 10, 30));
        let InterpolationType::Bezier {
            incoming,
            custom_bezier,
            ..
        } = keys[0].interpolation
        else {
            panic!("arriving segment should be Bezier");
        };
        approx(incoming.speed, 400.0);
        let [_, _, _, y2] = custom_bezier.unwrap();
        approx(y2, 5.0 / 9.0);
        let InterpolationType::Bezier {
            outgoing,
            custom_bezier,
            ..
        } = keys[1].interpolation
        else {
            panic!("departing segment should be Bezier");
        };
        approx(outgoing.speed, 400.0);
        let [_, y1, _, _] = custom_bezier.unwrap();
        approx(y1, 8.0 / 27.0);
        assert_eq!(keys[2].interpolation, InterpolationType::Linear);
    }

    #[test]
    fn auto_bezier_preserves_the_opposite_manual_handle() {
        let mut keys = vec![
            Keyframe::new(0, 0.0f32, InterpolationType::Linear),
            Keyframe::new(10, 100.0f32, InterpolationType::Linear),
            Keyframe::new(20, 300.0f32, InterpolationType::Linear),
        ];
        keys[0].interpolation = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.5,
                speed: 50.0,
            },
            incoming: BezierControlPoint {
                influence: 0.8,
                speed: 20.0,
            },
            custom_bezier: Some([0.5, 0.2, 0.8, 0.9]),
        };
        keys[1].interpolation = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.6,
                speed: 10.0,
            },
            incoming: BezierControlPoint {
                influence: 0.4,
                speed: 70.0,
            },
            custom_bezier: Some([0.6, 0.1, 0.4, 0.7]),
        };
        assert!(set_keyframe_auto_bezier(&mut keys, 10, 30));
        let InterpolationType::Bezier { custom_bezier, .. } = keys[0].interpolation else {
            panic!("arriving segment should be Bezier");
        };
        let points = custom_bezier.unwrap();
        approx(points[0], 0.5);
        approx(points[1], 0.2);
        let InterpolationType::Bezier { custom_bezier, .. } = keys[1].interpolation else {
            panic!("departing segment should be Bezier");
        };
        let points = custom_bezier.unwrap();
        approx(points[2], 0.4);
        approx(points[3], 0.7);
    }

    #[test]
    fn auto_bezier_keeps_a_hold_on_the_previous_segment() {
        let mut keys = vec![
            Keyframe::new(0, 0.0f32, InterpolationType::Hold),
            Keyframe::new(10, 100.0f32, InterpolationType::Hold),
            Keyframe::new(20, 200.0f32, InterpolationType::Linear),
        ];
        assert!(set_keyframe_auto_bezier(&mut keys, 10, 30));
        assert_eq!(keys[0].interpolation, InterpolationType::Hold);
        assert!(matches!(
            keys[1].interpolation,
            InterpolationType::Bezier { .. }
        ));
    }

    #[test]
    fn auto_bezier_smooths_two_dimensional_position_speed() {
        let mut keys = vec![
            Keyframe::new(0, [0.0f32, 0.0], InterpolationType::Linear),
            Keyframe::new(10, [100.0, 0.0], InterpolationType::Linear),
            Keyframe::new(30, [100.0, 100.0], InterpolationType::Linear),
        ];
        assert!(set_keyframe_auto_bezier(&mut keys, 10, 30));
        let InterpolationType::Bezier {
            incoming,
            custom_bezier,
            ..
        } = keys[0].interpolation
        else {
            panic!("arriving segment should be Bezier");
        };
        approx(incoming.speed, 100.0);
        let [_, _, _, y2] = custom_bezier.unwrap();
        approx(y2, 8.0 / 9.0);
        let InterpolationType::Bezier {
            outgoing,
            custom_bezier,
            ..
        } = keys[1].interpolation
        else {
            panic!("departing segment should be Bezier");
        };
        approx(outgoing.speed, 100.0);
        let [_, y1, _, _] = custom_bezier.unwrap();
        approx(y1, 2.0 / 9.0);
    }

    #[test]
    fn auto_bezier_smooths_mask_path_vertices() {
        let mut keys = vec![
            Keyframe::new(
                0,
                vec![[0.0f32, 0.0], [0.0, 0.0]],
                InterpolationType::Linear,
            ),
            Keyframe::new(
                10,
                vec![[100.0, 0.0], [100.0, 0.0]],
                InterpolationType::Linear,
            ),
            Keyframe::new(
                20,
                vec![[300.0, 0.0], [300.0, 0.0]],
                InterpolationType::Linear,
            ),
        ];
        assert!(set_keyframe_auto_bezier(&mut keys, 10, 30));
        let InterpolationType::Bezier {
            incoming,
            custom_bezier,
            ..
        } = keys[0].interpolation
        else {
            panic!("arriving mask segment should be Bezier");
        };
        // Both vertices move, so the stored speed is the norm of the whole
        // flattened path vector rather than one vertex's component speed.
        approx(incoming.speed, 450.0 * std::f32::consts::SQRT_2);
        let [_, _, _, y2] = custom_bezier.unwrap();
        approx(y2, 0.5);
        let InterpolationType::Bezier {
            outgoing,
            custom_bezier,
            ..
        } = keys[1].interpolation
        else {
            panic!("departing mask segment should be Bezier");
        };
        approx(outgoing.speed, 450.0 * std::f32::consts::SQRT_2);
        let [_, y1, _, _] = custom_bezier.unwrap();
        approx(y1, 0.25);
    }
}
