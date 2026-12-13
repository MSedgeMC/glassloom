//! A virtualized desktop table with a fixed header and hierarchical rows.
mod gesture;
mod model;
use gesture::{Drag, Resize, RowDrag, ThumbDrag};
#[cfg(test)]
mod tests;
mod views;
use crate::{GlassScrollReader, GlassScrollView, focus};
use gpui::{
    App, CursorStyle, ElementId, Entity, FocusHandle, FontWeight, KeyDownEvent, Modifiers,
    MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window,
    WindowAppearance, canvas, div, point, prelude::*, px, rgb, size,
};
use model::Slot;
pub use model::{
    GlassDisclosureTableRow, GlassTableColumn, GlassTableData, GlassTableMove,
    GlassTableMoveDirection, GlassTableRow, GlassTableState,
};
use std::rc::Rc;

const HEADER: f32 = 28.;
const TOP: f32 = 5.;
const ROW: f32 = 24.;
const LEFT: f32 = 10.;
const RIGHT: f32 = 27.;
const END: f32 = 10.;

fn scroll_limit(count: usize, body: Pixels) -> Pixels {
    let rows = px(ROW * count as f32);
    if rows <= body {
        px(0.)
    } else {
        rows + px(END) - body
    }
}

type Change = Rc<dyn Fn(GlassTableState, &mut Window, &mut App)>;
type MoveRow = Rc<dyn Fn(GlassTableMove, &mut Window, &mut App)>;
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
    on_move: Option<MoveRow>,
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
            on_move: None,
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

    /// Current widths of visible columns in display order, after fitting to this table.
    pub fn column_widths(&self) -> Vec<Pixels> {
        self.data
            .fit(&self.state, self.width - px(LEFT + RIGHT))
            .iter()
            .map(|s| s.width)
            .collect()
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

    /// Enable single-row reordering within one sibling group. Drag a row
    /// or use Alt-Up/Down with one selected row. Reordering is suspended
    /// while sorted. Apply the request to the host data and notify the view.
    pub fn on_move(
        mut self,
        handler: impl Fn(GlassTableMove, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_move = Some(Rc::new(handler));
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

struct Interaction {
    focus: FocusHandle,
    reader: GlassScrollReader,
    drag: Option<Drag>,
    reveal_after_move: Option<usize>,
    active_at: Option<(usize, Point<Pixels>)>,
    state: GlassTableState,
}

impl Interaction {
    // The scroll preview belongs to the drag. Only an explicit cancellation
    // can also ask the host to undo a column resize.
    fn interrupt_drag(&mut self) -> Option<Resize> {
        match self.drag.take() {
            Some(Drag::Column(grab)) => return Some(grab),
            Some(Drag::Row(grab)) => self.reader.set_vertical_offset(grab.origin),
            _ => {}
        }
        None
    }

    fn reveal(&self, index: usize, body: Pixels) {
        self.reader.reveal_row(index, px(ROW), body);
    }
}

struct View {
    live: Entity<Interaction>,
    data: GlassTableData,
    change: Change,
    multiple: bool,
    menu: Option<RowMenu>,
    on_move: Option<MoveRow>,
    body: Pixels,
    slots: Rc<Vec<Slot>>,
    dark: bool,
    active: bool,
    #[cfg(all(target_os = "macos", not(gpui_accesskit)))]
    outline: crate::outline_access::Outline,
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
            self.cancel_drag(w, cx);
        } else if matches!(key, "up" | "down") && mods == Modifiers::alt() {
            let Some(change) = &self.on_move else { return };
            let live = self.live.read(cx);
            let Some(id) = live.state.current() else {
                return;
            };
            if live.state.selection().len() != 1
                || !live.state.selection().contains(&id)
                || live.active_at.is_none()
                || live.drag.is_some()
            {
                return;
            }
            let direction = if key == "down" {
                GlassTableMoveDirection::Down
            } else {
                GlassTableMoveDirection::Up
            };
            if let Some(request) = self.data.adjacent_move(&live.state, id, direction) {
                self.live
                    .update(cx, |live, _| live.reveal_after_move = Some(id));
                change(request, w, cx);
            }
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
                live.reveal(index, self.body);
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
            cx.on_blur(&focus, w, |live: &mut Interaction, w, _| {
                if live.drag.is_some() {
                    live.interrupt_drag();
                    w.refresh();
                }
            })
            .detach();
            Interaction {
                reader: GlassScrollReader::new(),
                drag: None,
                focus,
                reveal_after_move: None,
                active_at: None,
                state: GlassTableState::default(),
            }
        });
        let on_move = self.on_move.filter(|_| self.state.sort().is_none());
        let (focus, reader) = live.update(cx, |live, _| {
            live.state = self.state;
            if let Some(id) = live.reveal_after_move.take()
                && live.state.current() == Some(id)
                && let Some(index) = ids.iter().position(|&r| r == id)
            {
                live.reveal(index, body);
            }
            live.active_at = None;
            if live.drag.as_ref().is_some_and(|drag| {
                !w.is_window_active() || !drag.valid(&self.data, &ids, &slots, on_move.is_some())
            }) {
                live.interrupt_drag();
            } else if let Some(Drag::Row(grab)) = &mut live.drag
                && grab.advance(&live.reader, body, std::time::Instant::now())
            {
                w.request_animation_frame();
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
            on_move,
            body,
            slots,
            dark,
            active: focus.is_focused(w) && w.is_window_active(),
            #[cfg(all(target_os = "macos", not(gpui_accesskit)))]
            outline: Default::default(),
            #[cfg(target_os = "windows")]
            node: crate::windows_access::node_id(self.id.clone(), w, cx),
        });
        let rows = view.clone();
        #[cfg(all(target_os = "macos", not(gpui_accesskit)))]
        let order = ids.clone();
        let keys = ids.clone();
        let scroll = GlassScrollView::vertical("body", &reader, body + px(TOP)).keyed_items(
            count,
            size(width, px(ROW)),
            (px(TOP), px(END)),
            move |i| keys[i],
            move |i, w, cx| rows.row(ids[i], i, w, cx),
        );
        let input = view.tracking();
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
        #[cfg(all(target_os = "macos", not(gpui_accesskit)))]
        let table = {
            use crate::outline_access::{Request, Row, Rows};
            let state = view.live.read(cx).state.clone();
            let model = view.clone();
            let ids = order.clone();
            let rows = Rows::new(order, move |index| {
                let id = ids[index];
                let item = model.data.item(id);
                Row {
                    title: model.row_title(id),
                    level: item.depth,
                    selected: state.selection().contains(&id),
                    focused: state.current() == Some(id),
                    expanded: item.branch.then_some(state.is_expanded(id)),
                }
            });
            let target = view.clone();
            table.child(view.outline.publish(
                self.label,
                rows,
                view.active,
                move |request, w, cx| match request {
                    Request::Focus => target.focus(w, cx),
                    Request::Reveal(id) | Request::Select(id) => {
                        let live = target.live.read(cx);
                        let ids = target.data.visible_rows(&live.state);
                        let Some(index) = ids.iter().position(|&key| key == id) else {
                            return;
                        };
                        live.reveal(index, target.body);
                        w.refresh();
                        if matches!(request, Request::Select(_)) {
                            target.select(id, Modifiers::default(), w, cx);
                        }
                    }
                    Request::Disclose(id, open) => {
                        if target.live.read(cx).state.is_expanded(id) != open {
                            target.disclose(id, w, cx);
                        }
                    }
                    Request::Sort(source) => {
                        let column = &target.data.columns()[source];
                        if column.sortable {
                            target.sort(&column.key, w, cx);
                        }
                    }
                    Request::Menu(id, at) => {
                        if let Some(menu) = &target.menu {
                            target.focus(w, cx);
                            menu(id, at, w, cx);
                        }
                    }
                },
            ))
        };
        #[cfg(not(any(target_os = "windows", target_os = "macos", gpui_accesskit)))]
        let _ = self.label;
        table.on_key_down(move |e, w, cx| view.key(e, w, cx))
    }
}
