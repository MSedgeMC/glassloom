//! A single gesture owns pointer capture. Never commit a release against
//! a replacement snapshot or a newly sorted/expanded projection.
use super::*;
use gpui::{Bounds, fill};

pub(super) struct Resize {
    pub(super) original: std::collections::BTreeMap<SharedString, Pixels>,
    pub(super) x: Pixels,
    pub(super) index: usize,
    pub(super) slots: Rc<Vec<Slot>>,
}

pub(super) struct ThumbDrag {
    pub(super) y: Pixels,
    pub(super) offset: Pixels,
    pub(super) travel: Pixels,
    pub(super) limit: Pixels,
}

impl ThumbDrag {
    fn offset_at(&self, y: Pixels) -> Pixels {
        let delta = f32::from(y - self.y) / f32::from(self.travel);
        (self.offset + self.limit * delta).clamp(px(0.), self.limit)
    }
}

pub(super) struct RowDrag {
    pub(super) data: GlassTableData,
    pub(super) ids: Rc<Vec<usize>>,
    pub(super) row: usize,
    pub(super) start: Pixels,
    pub(super) marker: Option<Pixels>,
}

pub(super) enum Drag {
    Column(Resize),
    Scroll(ThumbDrag),
    Row(RowDrag),
}

impl Drag {
    pub(super) fn valid(
        &self,
        data: &GlassTableData,
        ids: &Rc<Vec<usize>>,
        slots: &[Slot],
        movable: bool,
    ) -> bool {
        match self {
            Self::Column(g) => {
                g.slots.len() == slots.len()
                    && g.slots.iter().zip(slots).all(|(a, b)| a.index == b.index)
            }
            Self::Scroll(_) => true,
            // Another view can replace the cached projection between frames.
            // Rc equality keeps the fast path for an unchanged allocation and
            // compares IDs when the same order was computed again.
            Self::Row(g) => movable && g.data.same_snapshot(data) && &g.ids == ids,
        }
    }
}

impl RowDrag {
    fn destination(
        &self,
        pos: Point<Pixels>,
        bounds: Bounds<Pixels>,
        offset: Pixels,
    ) -> Option<(GlassTableMove, Pixels)> {
        if (pos.y - self.start).abs() < px(4.) || !bounds.contains(&pos) {
            return None;
        }
        let local = pos - bounds.origin;
        if local.x < px(LEFT) || local.x >= bounds.size.width - px(RIGHT) || local.y < px(HEADER) {
            return None;
        }
        let origin = px(HEADER + TOP) - offset;
        let y = f32::from(local.y - origin);
        if y < 0. {
            return None;
        }
        let i = (y / ROW).floor() as usize;
        let target = *self.ids.get(i)?;
        let after = y % ROW >= ROW / 2.;
        let request = self.data.drop_at(self.row, target, after)?;
        // A branch moves with all its children. The insertion line after
        // an open branch belongs below the entire visible subtree.
        let mut line = i;
        if after {
            let depth = self.data.item(target).depth;
            line += 1;
            while line < self.ids.len() && self.data.item(self.ids[line]).depth > depth {
                line += 1;
            }
        }
        let marker = origin + px(ROW * line as f32);
        Some((
            request,
            marker.clamp(px(HEADER + 1.), bounds.size.height - px(1.)),
        ))
    }
}

impl View {
    pub(super) fn cancel_drag(&self, w: &mut Window, cx: &mut App) {
        self.edit(w, cx, |live| {
            if let Some(Drag::Column(grab)) = live.drag.take() {
                live.state.widths = grab.original;
            }
        });
        w.refresh();
    }

    fn drag(
        &self,
        pos: Point<Pixels>,
        bounds: Bounds<Pixels>,
        end: bool,
        w: &mut Window,
        cx: &mut App,
    ) {
        let Some(drag) = &self.live.read(cx).drag else {
            return;
        };
        if matches!(drag, Drag::Column(_)) {
            self.edit(w, cx, |live| {
                if let Some(Drag::Column(grab)) = &live.drag {
                    if pos.x == grab.x {
                        live.state.widths.clone_from(&grab.original);
                    } else {
                        live.state
                            .resize(&self.data, &grab.slots, grab.index, pos.x - grab.x);
                    }
                }
                if end {
                    live.drag = None;
                }
            });
            return;
        }
        let request = self.live.update(cx, |live, _| {
            let mut request = None;
            match &mut live.drag {
                Some(Drag::Scroll(g)) => live.reader.set_vertical_offset(g.offset_at(pos.y)),
                Some(Drag::Row(g)) => {
                    let destination = g.destination(pos, bounds, live.reader.vertical_offset());
                    g.marker = destination.map(|(_, line)| line);
                    if end {
                        request = destination.map(|(op, _)| op);
                    }
                }
                _ => {}
            }
            if end {
                live.drag = None;
            }
            request
        });
        if let (Some(handler), Some(op)) = (&self.on_move, request) {
            handler(op, w, cx);
        }
        w.refresh();
    }

    pub(super) fn tracking(self: &Rc<Self>) -> impl IntoElement + use<> {
        let tracking = self.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, w, cx| {
                if let Some(Drag::Row(RowDrag {
                    marker: Some(y), ..
                })) = &tracking.live.read(cx).drag
                {
                    let at = bounds.origin + point(px(LEFT), *y - px(1.));
                    w.paint_quad(fill(
                        Bounds::new(at, size(bounds.size.width - px(LEFT + RIGHT), px(2.))),
                        rgb(0x007aff),
                    ));
                }
                let moving = tracking.clone();
                w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                    if phase.capture() && moving.live.read(cx).drag.is_some() {
                        if e.pressed_button == Some(MouseButton::Left) {
                            moving.drag(e.position, bounds, false, w, cx);
                        } else {
                            moving.cancel_drag(w, cx);
                        }
                    }
                });
                w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                    if phase.capture() && e.button == MouseButton::Left {
                        tracking.drag(e.position, bounds, true, w, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}
