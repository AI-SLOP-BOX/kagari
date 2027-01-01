use super::*;

pub(crate) struct AssetGridScrollbarGeometry {
    pub track: Rect,
    pub thumb: Rect,
    pub hit: Rect,
    pub max_scroll: f64,
    pub thumb_h: f64,
    pub track_h: f64,
}

pub(crate) fn asset_grid_scrollbar_geometry(
    width: f64,
    height: f64,
    total_h: f64,
    scroll: f64,
) -> Option<AssetGridScrollbarGeometry> {
    if width <= 0.0 || height <= 20.0 || total_h <= height + 1.0 {
        return None;
    }
    let track_x = width - 7.0;
    let track_y0 = 4.0;
    let track_y1 = height - 4.0;
    let track_h = (track_y1 - track_y0).max(10.0);
    let thumb_h = (track_h * height / total_h.max(1.0)).clamp(22.0, track_h);
    let max_scroll = (total_h - height).max(0.0);
    let fraction = if max_scroll > 0.0 {
        (scroll / max_scroll).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let thumb_y0 = track_y0 + fraction * (track_h - thumb_h);
    Some(AssetGridScrollbarGeometry {
        track: Rect::new(track_x, track_y0, track_x + 3.0, track_y0 + track_h),
        thumb: Rect::new(track_x - 0.5, thumb_y0, track_x + 3.5, thumb_y0 + thumb_h),
        hit: Rect::new(width - 12.0, track_y0, width, track_y0 + track_h),
        max_scroll,
        thumb_h,
        track_h,
    })
}

pub(crate) fn asset_grid_scrollbar_hit(
    width: f64,
    height: f64,
    total_h: f64,
    scroll: f64,
    x: f64,
    y: f64,
) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    asset_grid_scrollbar_geometry(width, height, total_h, scroll)
        .is_some_and(|g| g.hit.contains(Point::new(x, y)))
}

pub(crate) fn draw_asset_grid_scrollbar(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    total_h: f64,
    scroll: f64,
    hovered: bool,
    active: bool,
) {
    let Some(g) = asset_grid_scrollbar_geometry(width, height, total_h, scroll) else {
        return;
    };
    let track = Rect::new(x + g.track.x0, y + g.track.y0, x + g.track.x1, y + g.track.y1);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(28, 33, 42), None, &track);
    let thumb = Rect::new(x + g.thumb.x0, y + g.thumb.y0, x + g.thumb.x1, y + g.thumb.y1);
    let hovered = hovered || active;
    let rrect = RoundedRect::from_rect(thumb, 1.5);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        if active { Color::from_rgb8(122, 174, 245) }
        else if hovered { Color::from_rgb8(96, 146, 216) }
        else { Color::from_rgb8(66, 78, 98) },
        None,
        &rrect,
    );
}
