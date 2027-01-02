use super::*;

/// Shot-note color palette shared by composition and layer markers.
pub(crate) const MARKER_COLORS: &[(&str, [f32; 3])] = &[
    ("オレンジ", [1.0, 0.38, 0.08]),
    ("シアン", [0.20, 0.72, 1.0]),
    ("グリーン", [0.32, 0.90, 0.48]),
    ("イエロー", [1.0, 0.82, 0.24]),
    ("ピンク", [0.92, 0.32, 0.52]),
    ("パープル", [0.68, 0.48, 1.0]),
];

pub(crate) fn next_marker_color(current: [f32; 3]) -> (&'static str, [f32; 3]) {
    let index = MARKER_COLORS
        .iter()
        .position(|(_, rgb)| *rgb == current)
        .map(|index| (index + 1) % MARKER_COLORS.len())
        .unwrap_or(0);
    MARKER_COLORS[index]
}

pub(crate) fn marker_color_label(color: [f32; 3]) -> &'static str {
    MARKER_COLORS
        .iter()
        .find(|(_, rgb)| *rgb == color)
        .map(|(name, _)| *name)
        .unwrap_or(MARKER_COLORS[0].0)
}
