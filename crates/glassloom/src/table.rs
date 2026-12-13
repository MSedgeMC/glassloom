//! A virtualized desktop table with a fixed header and hierarchical rows.
mod model;
#[cfg(test)]
mod tests;
mod views;
use crate::{GlassScrollAnchor, GlassScrollReader, GlassScrollView, focus};
use gpui::{
    App, CursorStyle, ElementId, Entity, FocusHandle, FontWeight, KeyDownEvent, Modifiers,
    MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window,
    WindowAppearance, canvas, div, point, prelude::*, px, rgb, size,
};
use model::Slot;
pub use model::{
    GlassDisclosureTableRow, GlassTableColumn, GlassTableData, GlassTableRow, GlassTableState,
};
use std::rc::Rc;

const HEADER: f32 = 28.;
const TOP: f32 = 5.;
const ROW: f32 = 24.;
const LEFT: f32 = 10.;
const RIGHT: f32 = 27.;
const END: f32 = 10.;

type Change = Rc<dyn Fn(GlassTableState, &mut Window, &mut App)>;
type RowMenu = Rc<dyn Fn(usize, Point<Pixels>, &mut Window, &mut App)>;

/// Render a table backed by a persistent data snapshot and a host-owned state.
/// Store the changed state in the host and notify the view before the next frame.
/// Use a stable table ID. Only the visible rows build their cell contents.
#[derive(IntoElement)]
pub struct GlassTable {
    id: ElementId,
    label: SharedString,
    data: GlassTableData,
    state: GlassTableState,
    width: Pixels,
    height: Pixels,
    focus: Option<FocusHandle>,
    multiple: bool,
    menu: Option<RowMenu>,
    change: Change,
}

impl GlassTable {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        data: &GlassTableData,
        state: &GlassTableState,
        change: impl Fn(GlassTableState, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            data: data.clone(),
            state: state.clone(),
            width: px(560.),
            height: px(264.),
            focus: None,
            multiple: false,
            menu: None,
            change: Rc::new(change),
        }
    }

    pub fn size(mut self, width: Pixels, height: Pixels) -> Self {
        assert!(
            width > px(LEFT + RIGHT)
                && height > px(HEADER + TOP)
                && f32::from(width).is_finite()
                && f32::from(height).is_finite(),
            "invalid table dimensions"
        );
        self.width = width;
        self.height = height;
        self
    }

    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// Enable Shift ranges and Command (Control on Linux and Windows) toggles.
    pub fn multiple_selection(mut self, enabled: bool) -> Self {
        self.multiple = enabled;
        self
    }

    /// Open a host-supplied menu at the pointer or with Shift-F10 on a visible row.
    pub fn on_context_menu(
        mut self,
        show: impl Fn(usize, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu = Some(Rc::new(show));
        self
    }
}

struct Resize {
    original: std::collections::BTreeMap<SharedString, Pixels>,
    x: Pixels,
    index: usize,
    slots: Rc<Vec<Slot>>,
}

struct ThumbDrag {
    y: Pixels,
    offset: Pixels,
    travel: Pixels,
    limit: Pixels,
}

impl ThumbDrag {
    fn offset_at(&self, y: Pixels) -> Pixels {
        let delta = f32::from(y - self.y) / f32::from(self.travel);
        (self.offset + self.limit * delta).clamp(px(0.), self.limit)
    }
}

struct Interaction {
    thumb: Option<ThumbDrag>,
    focus: FocusHandle,
    reader: GlassScrollReader,
    drag: Option<Resize>,
    active_at: Option<(usize, Point<Pixels>)>,
    state: GlassTableState,
}

struct View {
    live: Entity<Interaction>,
    data: GlassTableData,
    change: Change,
    multiple: bool,
    menu: Option<RowMenu>,
    body: Pixels,
    slots: Rc<Vec<Slot>>,
    dark: bool,
    active: bool,
    #[cfg(target_os = "windows")]
    node: crate::windows_access::NodeId,
}

impl View {
    fn focus(&self, w: &mut Window, cx: &mut App) {
        let handle = self.live.read(cx).focus.clone();
        focus::focus(&handle, w, cx);
    }

    // Consecutive inputs can arrive before a host redraw. Apply them to the
    // latest request and accept host corrections on the next render.
    fn edit(&self, w: &mut Window, cx: &mut App, f: impl FnOnce(&mut Interaction)) {
        let changed = self.live.update(cx, |live, _| {
            let before = live.state.clone();
            f(live);
            (live.state != before).then(|| live.state.clone())
        });
        if let Some(next) = changed {
            (self.change)(next, w, cx);
        }
    }

    fn select(&self, id: usize, mods: Modifiers, w: &mut Window, cx: &mut App) {
        self.focus(w, cx);
        let toggle = if cfg!(target_os = "macos") {
            mods.platform
        } else {
            mods.control
        };
        self.edit(w, cx, |live| {
            let ids = self.data.visible_rows(&live.state);
            live.state.pick(
                &ids,
                id,
                self.multiple && mods.shift,
                self.multiple && toggle,
            );
        });
    }

    fn disclose(&self, id: usize, w: &mut Window, cx: &mut App) {
        self.focus(w, cx);
        self.edit(w, cx, |live| {
            live.state.set_expanded(id, !live.state.is_expanded(id));
        });
    }

    fn sort(&self, key: &SharedString, w: &mut Window, cx: &mut App) {
        self.focus(w, cx);
        self.edit(w, cx, |live| {
            let descending = live.state.sort() == Some((key.as_ref(), false));
            live.state.sort_by(key.clone(), descending);
        });
    }

    fn drag(&self, pos: Point<Pixels>, end: bool, w: &mut Window, cx: &mut App) {
        if self.live.read(cx).thumb.is_some() {
            self.live.update(cx, |live, _| {
                if let Some(grab) = &live.thumb {
                    live.reader.set_vertical_offset(grab.offset_at(pos.y));
                }
                if end {
                    live.thumb = None;
                }
            });
            w.refresh();
            return;
        }
        let x = pos.x;
        if self.live.read(cx).drag.is_none() {
            return;
        }
        self.edit(w, cx, |live| {
            if let Some(grab) = &live.drag {
                if x == grab.x {
                    live.state.widths.clone_from(&grab.original);
                } else {
                    live.state
                        .resize(&self.data, &grab.slots, grab.index, x - grab.x);
                }
            }
            if end {
                live.drag = None;
            }
        });
    }

    fn key(&self, e: &KeyDownEvent, w: &mut Window, cx: &mut App) {
        let key = e.keystroke.key.as_str();
        let mods = e.keystroke.modifiers;
        if key == "f10" && mods == Modifiers::shift() {
            let Some(open) = &self.menu else { return };
            let Some((id, at)) = self.live.read(cx).active_at else {
                return;
            };
            if !e.is_held {
                open(id, at, w, cx);
            }
        } else if key == "escape" && self.live.read(cx).drag.is_some() {
            self.edit(w, cx, |live| {
                let grab = live.drag.take().unwrap();
                live.state.widths = grab.original;
            });
        } else {
            let extend = self.multiple && mods == Modifiers::shift();
            if !extend && mods != Modifiers::default() {
                return;
            }
            if !matches!(
                key,
                "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
            ) {
                return;
            }
            self.edit(w, cx, |live| {
                let ids = self.data.visible_rows(&live.state);
                let page = (f32::from(self.body) / ROW).floor().max(1.) as usize;
                let Some(index) = live.state.navigate(&self.data, &ids, key, extend, page) else {
                    return;
                };
                let top = live.reader.vertical_offset();
                let y = px(index as f32 * ROW);
                if y < top {
                    live.reader.scroll_to(index, GlassScrollAnchor::Start);
                } else if y + px(ROW) > top + self.body {
                    live.reader.scroll_to(index, GlassScrollAnchor::End);
                }
            });
        }
        w.prevent_default();
        cx.stop_propagation();
    }
}

impl RenderOnce for GlassTable {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = self.width - px(LEFT + RIGHT);
        let body = self.height - px(HEADER + TOP);
        let slots = Rc::new(self.data.fit(&self.state, width));
        let ids = self.data.visible_rows(&self.state);
        let count = ids.len();
        let live = w.use_keyed_state(self.id.clone(), cx, |w, cx| {
            let focus = self
                .focus
                .unwrap_or_else(|| cx.focus_handle())
                .tab_stop(true);
            cx.on_blur(&focus, w, |live: &mut Interaction, _, _| {
                live.drag = None;
                live.thumb = None;
            })
            .detach();
            Interaction {
                reader: GlassScrollReader::new(),
                drag: None,
                thumb: None,
                focus,
                active_at: None,
                state: GlassTableState::default(),
            }
        });
        let (focus, reader) = live.update(cx, |live, _| {
            live.state = self.state;
            live.active_at = None;
            if live.drag.as_ref().is_some_and(|g| {
                g.slots.len() != slots.len()
                    || g.slots
                        .iter()
                        .zip(slots.iter())
                        .any(|(a, b)| a.index != b.index)
            }) {
                live.drag = None;
            }
            (live.focus.clone(), live.reader.clone())
        });
        let dark = matches!(
            w.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let view = Rc::new(View {
            live,
            data: self.data,
            change: self.change,
            multiple: self.multiple,
            menu: self.menu,
            body,
            slots,
            dark,
            active: focus.is_focused(w) && w.is_window_active(),
            #[cfg(target_os = "windows")]
            node: crate::windows_access::node_id(self.id.clone(), w, cx),
        });
        let rows = view.clone();
        let keys = ids.clone();
        let scroll = GlassScrollView::vertical("body", &reader, body + px(TOP)).keyed_items(
            count,
            size(width, px(ROW)),
            (px(TOP), px(END)),
            move |i| keys[i],
            move |i, w, cx| rows.row(ids[i], i, w, cx),
        );
        let tracking = view.clone();
        let input = canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                let moving = tracking.clone();
                w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                    if phase.capture()
                        && (moving.live.read(cx).drag.is_some()
                            || moving.live.read(cx).thumb.is_some())
                    {
                        if e.pressed_button == Some(MouseButton::Left) {
                            moving.drag(e.position, false, w, cx);
                        } else {
                            moving.live.update(cx, |s, _| {
                                s.drag = None;
                                s.thumb = None;
                            });
                        }
                    }
                });
                w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                    if phase.capture() && e.button == MouseButton::Left {
                        tracking.drag(e.position, true, w, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full();
        let table = div()
            .id(self.id)
            .relative()
            .w(self.width)
            .h(self.height)
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(if dark { 0x1e1e1e } else { 0xffffff }))
            .text_color(rgb(if dark { 0xe5e5e5 } else { 0x222222 }))
            .text_size(px(13.))
            .line_height(px(16.))
            .track_focus(&focus)
            .tab_stop(true)
            .child(view.header(cx))
            .child(div().flex_none().ml(px(LEFT)).child(scroll))
            .children(view.scrollbar(count, &reader))
            .child(input);
        #[cfg(gpui_accesskit)]
        let table = table
            .role(gpui::Role::TreeGrid)
            .aria_label(self.label)
            .aria_row_count(count)
            .aria_column_count(view.slots.len());
        #[cfg(target_os = "windows")]
        let table = {
            use crate::windows_access::*;
            let mut node = Node::new(Role::TreeGrid);
            node.set_label(self.label.to_string());
            node.set_row_count(count);
            node.set_column_count(view.slots.len());
            node.add_action(Action::Focus);
            table.child(control(
                Some(view.node),
                None,
                node,
                Some(focus.clone()),
                move |_, w, cx| focus::focus(&focus, w, cx),
            ))
        };
        #[cfg(not(any(target_os = "windows", gpui_accesskit)))]
        let _ = self.label;
        table.on_key_down(move |e, w, cx| view.key(e, w, cx))
    }
}
