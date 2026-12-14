//! A nonmodal trailing pane with persistent width and focus return.
use super::{GlassSplitView, valid};
use crate::GlassLayoutDirection;
use crate::focus::{fallback, focus, snapshot};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, KeyDownEvent, Pixels, SharedString, WeakFocusHandle,
    Window, div, prelude::*, px,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct ReturnFocus {
    opener: FocusHandle,
    successors: Rc<[WeakFocusHandle]>,
}

/// Keep one inspector per window. Clones share presentation and the last
/// user-selected width. The main pane remains interactive while it is open.
#[derive(Clone)]
pub struct GlassInspector {
    presented: Rc<RefCell<Option<ReturnFocus>>>,
    width: Rc<Cell<Pixels>>,
    minimum: Pixels,
    maximum: Pixels,
    main_minimum: Pixels,
    direction: GlassLayoutDirection,
    label: SharedString,
}

impl Default for GlassInspector {
    fn default() -> Self {
        Self {
            presented: Default::default(),
            width: Rc::new(Cell::new(px(240.))),
            minimum: px(160.),
            maximum: px(400.),
            main_minimum: px(0.),
            direction: GlassLayoutDirection::default(),
            label: "Resize inspector".into(),
        }
    }
}

impl GlassInspector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the initial width and both limits when creating the inspector.
    pub fn column_width(mut self, min: Pixels, ideal: Pixels, max: Pixels) -> Self {
        self.minimum = valid(min);
        self.maximum = valid(max).max(self.minimum);
        self.width
            .set(valid(ideal).clamp(self.minimum, self.maximum));
        self
    }

    /// Reserve a minimum width for the main content. Below both minima
    /// the outer edge of the main content is clipped, as with GlassSplitView.
    pub fn content_minimum(mut self, width: Pixels) -> Self {
        self.main_minimum = valid(width);
        self
    }

    pub fn layout_direction(mut self, direction: GlassLayoutDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Give the resizable divider an accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn is_presented(&self) -> bool {
        self.presented.borrow().is_some()
    }

    /// Retained width before temporary constraints from the window.
    pub fn preferred_width(&self) -> Pixels {
        self.width.get()
    }

    /// Open the inspector and focus a control inside it. Repeated requests
    /// keep the original opener, even when another control calls this method.
    pub fn present(
        &self,
        opener: &FocusHandle,
        initial: &FocusHandle,
        w: &mut Window,
        cx: &mut App,
    ) {
        if !self.is_presented() {
            self.presented.replace(Some(ReturnFocus {
                opener: opener.clone(),
                successors: snapshot(opener, w),
            }));
            w.refresh();
        }
        focus(initial, w, cx);
    }

    /// Close the pane and return focus to the opener or a surviving tab stop.
    pub fn dismiss(&self, w: &mut Window, cx: &mut App) {
        let Some(ReturnFocus { opener, successors }) = self.presented.take() else {
            return;
        };
        w.refresh();
        focus(&opener, w, cx);
        w.defer(cx, move |w, cx| {
            if opener.is_focused(w) && !opener.is_rendered(w) {
                fallback(&successors, w, cx);
            }
        });
    }

    /// Fill a bounded parent. Only build the inspector contents while open.
    /// Unhandled Escape closes the inspector from either pane.
    pub fn view<E: IntoElement>(
        &self,
        id: impl Into<ElementId>,
        main: impl IntoElement,
        panel: impl FnOnce() -> E,
    ) -> AnyElement {
        let id = id.into();
        if !self.is_presented() {
            return div()
                .id(id)
                .size_full()
                .overflow_hidden()
                .child(main)
                .into_any_element();
        }
        let width = self.width.clone();
        let mut split = GlassSplitView::horizontal(id, panel(), main)
            .initial_size(width.get())
            .minimums(self.minimum, self.main_minimum)
            .label(self.label.clone())
            .on_resize(move |next, _, _| width.set(next));
        split.limits.maximum = Some(self.maximum);
        split.reverse = !self.direction.is_rtl();
        let inspector = self.clone();
        div()
            .size_full()
            .child(split)
            .on_key_down(move |e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && e.keystroke.modifiers == Default::default() {
                    inspector.dismiss(w, cx);
                    w.prevent_default();
                    cx.stop_propagation();
                }
            })
            .into_any_element()
    }
}
