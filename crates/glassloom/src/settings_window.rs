//! One native window per shared presenter, including during asynchronous
//! construction. Never keep a RefCell borrow across a call into GPUI.
use crate::GlassButton;
#[cfg(gpui_accesskit)]
use gpui::TaskExt;
use gpui::{
    App, ElementId, Entity, Render, Subscription, Window, WindowHandle, WindowKind, WindowOptions,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct Slot<V> {
    handle: Cell<Option<WindowHandle<V>>>,
    opening: Cell<bool>,
    wanted: Cell<bool>,
    observer: RefCell<Option<Subscription>>,
}

/// Share one presenter between app commands and settings links. Repeated requests
/// activate the existing window. Closing it allows the next request to build a
/// fresh view. Keep preferences in app-owned state to retain them across windows.
pub struct GlassSettingsWindow<V>(Rc<Slot<V>>);

impl<V> Default for GlassSettingsWindow<V> {
    fn default() -> Self {
        Self(Rc::new(Slot {
            handle: Cell::new(None),
            opening: Cell::new(false),
            wanted: Cell::new(false),
            observer: RefCell::new(None),
        }))
    }
}

impl<V> Clone for GlassSettingsWindow<V> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<V: Render + 'static> GlassSettingsWindow<V> {
    pub(crate) fn is_open(&self) -> bool {
        self.0.wanted.get()
    }

    fn observe_close(&self, cx: &App) {
        if self.0.observer.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(&self.0);
        let closed = move |cx: &mut App| {
            if let Some(slot) = weak.upgrade()
                && let Some(handle) = slot.handle.get()
                && !cx.windows().contains(&handle.into())
            {
                slot.handle.set(None);
                if !slot.opening.get() {
                    slot.wanted.set(false);
                }
                cx.refresh_windows();
            }
        };
        #[cfg(gpui_accesskit)]
        let observer = cx.on_window_closed(move |cx, _| closed(cx));
        #[cfg(not(gpui_accesskit))]
        let observer = cx.on_window_closed(closed);
        self.0.observer.replace(Some(observer));
    }

    /// The options and view factories run only when a new window is needed.
    /// Deferring activation also permits a request from the settings window itself.
    pub fn show(
        &self,
        cx: &mut App,
        options: impl FnOnce(&App) -> WindowOptions + 'static,
        view: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) {
        self.observe_close(cx);
        self.0.wanted.set(true);
        if self.0.opening.replace(true) {
            return;
        }
        let slot = self.0.clone();
        // Return to the native event loop first, including on an AX action.
        cx.spawn(async move |cx| {
            if !slot.wanted.get() {
                slot.opening.set(false);
                return Ok(());
            }
            if let Some(handle) = slot.handle.get() {
                if handle.update(cx, |_, w, _| w.activate_window()).is_ok() {
                    slot.opening.set(false);
                    return Ok(());
                }
                slot.handle.set(None);
            }
            let opened = cx.update(|cx| cx.open_window(options(cx), view));
            #[cfg(not(gpui_accesskit))]
            let result = opened.and_then(|window| window);
            #[cfg(gpui_accesskit)]
            let result = opened.await;
            slot.opening.set(false);
            if let Ok(handle) = &result {
                slot.handle.set(Some(*handle));
                if !slot.wanted.get() {
                    let _ = handle.update(cx, |_, w, _| w.remove_window());
                }
            } else {
                slot.wanted.set(false);
            }
            let _ = cx.update(|cx| cx.refresh_windows());
            result.map(|_| ())
        })
        .detach_and_log_err(cx);
    }

    pub(crate) fn dismiss(&self, cx: &mut App) {
        self.0.wanted.set(false);
        if let Some(handle) = self.0.handle.get() {
            let slot = self.0.clone();
            cx.defer(move |cx| {
                if !slot.wanted.get() && slot.handle.get() == Some(handle) {
                    let _ = handle.update(cx, |_, w, _| w.remove_window());
                }
            });
        }
    }
}

type Build<V> = dyn Fn(&mut Window, &mut App) -> Entity<V>;

/// A reusable single-instance scene. Clones address the same window.
/// Keep this definition in app state, outside the render path.
pub struct GlassWindow<V> {
    presenter: GlassSettingsWindow<V>,
    options: Rc<dyn Fn(&App) -> WindowOptions>,
    view: Rc<Build<V>>,
}

impl<V> Clone for GlassWindow<V> {
    fn clone(&self) -> Self {
        Self {
            presenter: self.presenter.clone(),
            options: self.options.clone(),
            view: self.view.clone(),
        }
    }
}

impl<V: Render + 'static> GlassWindow<V> {
    pub fn new(
        options: impl Fn(&App) -> WindowOptions + 'static,
        view: impl Fn(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        Self {
            presenter: Default::default(),
            options: Rc::new(options),
            view: Rc::new(view),
        }
    }

    /// A floating utility scene. The host window manager controls stacking.
    pub fn utility(
        options: impl Fn(&App) -> WindowOptions + 'static,
        view: impl Fn(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        Self::new(
            move |cx| WindowOptions {
                kind: WindowKind::Floating,
                ..options(cx)
            },
            view,
        )
    }

    /// Open a new instance or bring the existing instance to the front.
    pub fn show(&self, cx: &mut App) {
        let options = self.options.clone();
        let view = self.view.clone();
        self.presenter
            .show(cx, move |cx| options(cx), move |w, cx| view(w, cx));
    }

    /// Dismiss even during opening. This removes the view. Keep persistent
    /// data outside it and ask about unsaved changes before calling this.
    pub fn dismiss(&self, cx: &mut App) {
        self.presenter.dismiss(cx);
    }

    /// Includes a pending open and excludes a pending dismissal. Minimizing
    /// a live native window does not close the scene.
    pub fn is_open(&self) -> bool {
        self.presenter.0.wanted.get()
    }

    pub(crate) fn handle_in_use(&self) -> bool {
        self.presenter.0.opening.get() || self.presenter.0.handle.get().is_some()
    }

    /// The current root window, once constructed.
    pub fn handle(&self) -> Option<WindowHandle<V>> {
        self.presenter.0.handle.get().filter(|_| self.is_open())
    }

    pub fn toggle(&self, cx: &mut App) {
        if self.is_open() {
            self.dismiss(cx);
        } else {
            self.show(cx);
        }
    }

    /// Construct the control on each render so a native close also updates its title.
    pub fn visibility_toggle(&self, id: impl Into<ElementId>, title: &str) -> GlassButton {
        let verb = if self.is_open() { "Hide" } else { "Show" };
        let scene = self.clone();
        GlassButton::new(id, format!("{verb} {title}"), move |_, cx| scene.toggle(cx))
    }
}
