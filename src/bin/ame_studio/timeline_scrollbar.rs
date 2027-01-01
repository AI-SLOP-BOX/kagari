use super::*;

pub(crate) struct TimelineScrollbarGeometry {
    pub track: Rect,
    pub thumb: Rect,
    pub hit: Rect,
    pub max_scroll: f64,
    pub thumb_h: f64,
    pub track_h: f64,
}

pub(crate) fn timeline_scrollbar_geometry(
    width: f64,
    height: f64,
    max_scroll: f64,
    scroll: f64,
) -> Option<TimelineScrollbarGeometry> {
    if width <= 40.0 || height <= 40.0 || max_scroll <= 1.0 {
        return None;
    }
    let track_x = width - 7.0;
    let track_y0 = 22.0;
    let track_y1 = height - 4.0;
    let track_h = (track_y1 - track_y0).max(10.0);
    let thumb_h = (track_h * track_h / (track_h + max_scroll)).clamp(22.0, track_h);
    let fraction = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb_y0 = track_y0 + fraction * (track_h - thumb_h);
    Some(TimelineScrollbarGeometry {
        track: Rect::new(track_x, track_y0, track_x + 3.0, track_y0 + track_h),
        thumb: Rect::new(track_x - 0.5, thumb_y0, track_x + 3.5, thumb_y0 + thumb_h),
        hit: Rect::new(width - 12.0, track_y0, width, track_y0 + track_h),
        max_scroll,
        thumb_h,
        track_h,
    })
}

pub(crate) fn timeline_scrollbar_hit(
    width: f64,
    height: f64,
    max_scroll: f64,
    scroll: f64,
    x: f64,
    y: f64,
) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    timeline_scrollbar_geometry(width, height, max_scroll, scroll)
        .is_some_and(|g| g.hit.contains(Point::new(x, y)))
}

pub(crate) fn draw_timeline_scrollbar(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    max_scroll: f64,
    scroll: f64,
    hovered: bool,
    active: bool,
) {
    let Some(g) = timeline_scrollbar_geometry(width, height, max_scroll, scroll) else {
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

impl KagariStudio {
    pub(crate) fn timeline_max_scroll_for_scrollbar(&self, height: f64) -> f64 {
        if self.timeline_nle_mode {
            let lanes = pack_layers_into_nle_tracks(&self.timeline_layers());
            ((lanes.len() as f64) * nle_track_row_height() - (height - 22.0).max(0.0)).max(0.0)
        } else {
            self.timeline_max_vertical_scroll(height)
        }
    }

    pub(crate) fn timeline_scrollbar_cursor(&self, x: f64, y: f64) -> Option<ame_ui::CursorIcon> {
        if self.timeline_scrollbar_drag.is_some()
            || timeline_scrollbar_hit(
                self.timeline_width,
                self.timeline_canvas_height,
                self.timeline_max_scroll_for_scrollbar(self.timeline_canvas_height),
                self.timeline_vertical_scroll,
                x,
                y,
            )
        {
            Some(ame_ui::CursorIcon::NsResize)
        } else {
            None
        }
    }

    /// Returns `Some(consumed)` when the pointer is on the timeline scrollbar.
    pub(crate) fn handle_timeline_scrollbar_pointer(
        &mut self,
        event: &CanvasPointerEvent,
    ) -> Option<bool> {
        if self.timeline_width <= 0.0 {
            return None;
        }
        let max_scroll = self.timeline_max_scroll_for_scrollbar(self.timeline_canvas_height);
        if let Some((start_y, start_scroll)) = self.timeline_scrollbar_drag {
            match event.phase {
                CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled => {
                    self.timeline_scrollbar_drag = None;
                    self.timeline_scrollbar_hover = false;
                    return Some(true);
                }
                CanvasPointerPhase::Leave => {
                    self.timeline_scrollbar_drag = None;
                    self.timeline_scrollbar_hover = false;
                    return Some(false);
                }
                CanvasPointerPhase::Moved => {
                    if let Some(g) = timeline_scrollbar_geometry(
                        self.timeline_width,
                        self.timeline_canvas_height,
                        max_scroll,
                        start_scroll,
                    ) {
                        let scale = g.max_scroll / (g.track_h - g.thumb_h).max(1.0);
                        self.timeline_vertical_scroll = (start_scroll + (event.y - start_y) * scale)
                            .clamp(0.0, g.max_scroll);
                        self.timeline_hover_pos = None;
                        return Some(true);
                    }
                    self.timeline_scrollbar_drag = None;
                    return Some(false);
                }
                _ => return Some(false),
            }
        }
        let hit = !matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        ) && timeline_scrollbar_hit(
            self.timeline_width,
            self.timeline_canvas_height,
            max_scroll,
            self.timeline_vertical_scroll,
            event.x,
            event.y,
        );
        let hover_changed = hit != self.timeline_scrollbar_hover;
        self.timeline_scrollbar_hover = hit;
        if !hit {
            return if hover_changed { Some(false) } else { None };
        }
        self.timeline_hover_pos = None;
        if event.phase == CanvasPointerPhase::Down {
            self.timeline_scrollbar_drag = Some((event.y, self.timeline_vertical_scroll));
            return Some(true);
        }
        Some(
            hover_changed
                && matches!(
                    event.phase,
                    CanvasPointerPhase::Enter | CanvasPointerPhase::Moved
                ),
        )
    }
}
