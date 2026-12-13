//! AppKit peers for virtualized outlines on the pre-AccessKit Metal backend.
//! Child canvases collect only painted, clipped geometry. The last canvas
//! publishes one coherent hierarchy and one action handler for the control.
use gpui::{
    App, AsyncWindowContext, Bounds, Pixels, Point, SharedString, Window, canvas, point,
    prelude::*, px,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::RefCell, ffi::c_void, ptr::NonNull, rc::Rc};

pub(crate) enum Request {
    Focus,
    Select(usize),
    Sort(usize),
    Disclose(usize, bool),
    Menu(usize, Point<Pixels>),
}

pub(crate) enum Part {
    Column {
        source: usize,
        index: usize,
        sortable: bool,
    },
    Cell {
        row: usize,
        source: usize,
        index: usize,
    },
    Row {
        id: usize,
        index: usize,
        level: usize,
        selected: bool,
        focused: bool,
        expanded: Option<bool>,
        menu: bool,
    },
    Heading(usize),
}

#[repr(C)]
#[derive(Default)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<Bounds<Pixels>> for Rect {
    fn from(b: Bounds<Pixels>) -> Self {
        let n = |p| f64::from(f32::from(p));
        Self {
            x: n(b.origin.x),
            y: n(b.origin.y),
            width: n(b.size.width),
            height: n(b.size.height),
        }
    }
}

// The receiving side copies UTF-8 strings during glass_outline_update.
#[repr(C)]
#[derive(Default)]
struct Record {
    bounds: Rect,
    text: *const u8,
    len: usize,
    row: usize,
    source: usize,
    index: usize,
    level: usize,
    kind: u8,
    selected: bool,
    focused: bool,
    branch: bool,
    expanded: bool,
    menu: bool,
    sortable: bool,
}

impl Part {
    fn record(&self, label: &str, bounds: Bounds<Pixels>) -> Record {
        let mut r = Record {
            bounds: bounds.into(),
            text: label.as_ptr(),
            len: label.len(),
            ..Record::default()
        };
        match *self {
            Self::Column {
                source,
                index,
                sortable,
            } => {
                r.kind = 1;
                r.source = source;
                r.index = index;
                r.sortable = sortable;
            }
            Self::Cell { row, source, index } => {
                r.kind = 2;
                r.row = row;
                r.source = source;
                r.index = index;
            }
            Self::Row {
                id,
                index,
                level,
                selected,
                focused,
                expanded,
                menu,
            } => {
                r.kind = 3;
                r.row = id;
                r.index = index;
                r.level = level;
                r.selected = selected;
                r.focused = focused;
                r.branch = expanded.is_some();
                r.expanded = expanded.unwrap_or(false);
                r.menu = menu;
            }
            Self::Heading(index) => {
                r.kind = 4;
                r.index = index;
            }
        }
        r
    }
}

type Handler = Rc<dyn Fn(Request, &mut Window, &mut App)>;
struct Actions {
    window: AsyncWindowContext,
    handle: Handler,
}

unsafe extern "C" {
    fn glass_outline_new(
        host: *mut c_void,
        context: *mut c_void,
        action: extern "C" fn(*mut c_void, u8, usize, f64, f64),
    ) -> *mut c_void;
    fn glass_outline_update(
        view: *mut c_void,
        name: *const u8,
        len: usize,
        bounds: Rect,
        count: usize,
        focused: bool,
        records: *const Record,
        len_records: usize,
    );
    fn glass_outline_drop(view: *mut c_void);
}

extern "C" fn perform(context: *mut c_void, kind: u8, id: usize, x: f64, y: f64) {
    let request = match kind {
        0 => Request::Focus,
        1 => Request::Select(id),
        2 => Request::Sort(id),
        3 | 4 => Request::Disclose(id, kind == 3),
        5 => Request::Menu(id, point(px(x as f32), px(y as f32))),
        _ => return,
    };
    // Selection can replace the entire table, including this peer.
    let actions = unsafe { &*context.cast::<Actions>() };
    let (mut window, handle) = (actions.window.clone(), actions.handle.clone());
    let _ = window.update(|w, cx| handle(request, w, cx));
}

struct Peer {
    view: NonNull<c_void>,
    actions: Box<Actions>,
}

impl Peer {
    fn new(w: &Window, cx: &App, handle: Handler) -> Option<Self> {
        let RawWindowHandle::AppKit(host) = HasWindowHandle::window_handle(w).ok()?.as_raw() else {
            return None;
        };
        let mut actions = Box::new(Actions {
            window: w.to_async(cx),
            handle,
        });
        let view = unsafe {
            glass_outline_new(
                host.ns_view.as_ptr(),
                (&mut *actions as *mut Actions).cast(),
                perform,
            )
        };
        Some(Self {
            view: NonNull::new(view)?,
            actions,
        })
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        unsafe { glass_outline_drop(self.view.as_ptr()) }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Outline(Rc<RefCell<Vec<(Part, SharedString, Bounds<Pixels>)>>>);

impl Outline {
    pub fn part(&self, part: Part, label: SharedString) -> impl IntoElement + use<> {
        let parts = self.0.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                let visible = bounds.intersect(&w.content_mask().bounds);
                if !visible.is_empty() {
                    parts.borrow_mut().push((part, label, visible));
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    pub fn publish<F: Fn(Request, &mut Window, &mut App) + 'static>(
        &self,
        label: SharedString,
        count: usize,
        focused: bool,
        action: F,
    ) -> impl IntoElement + use<F> {
        let parts = self.0.clone();
        let handle: Handler = Rc::new(action);
        canvas(
            |_, _, _| (),
            move |bounds, _, w, cx| {
                let peer = w.use_keyed_state("outline-access", cx, |w, cx| {
                    Peer::new(w, cx, handle.clone())
                });
                let visible = bounds.intersect(&w.content_mask().bounds);
                peer.update(cx, |peer, _| {
                    let Some(peer) = peer else { return };
                    peer.actions.handle = handle;
                    let items = parts.take();
                    let records: Vec<_> = items
                        .iter()
                        .map(|(part, name, b)| part.record(name, *b))
                        .collect();
                    unsafe {
                        glass_outline_update(
                            peer.view.as_ptr(),
                            label.as_ptr(),
                            label.len(),
                            visible.into(),
                            count,
                            focused,
                            records.as_ptr(),
                            records.len(),
                        );
                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}
