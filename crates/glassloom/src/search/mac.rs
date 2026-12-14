//! AppKit accessibility for the pinned GPUI view. Text input stays on its
//! NSTextInputClient. These non-intercepting views mirror painted controls.
use super::{Choice, GlassSearch};
use gpui::{App, AsyncWindowContext, Context, SharedString, Window, canvas, prelude::*};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{ffi::c_void, ptr::NonNull, rc::Rc};

#[repr(C)]
struct State {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    start: usize,
    end: usize,
    kind: u8,
    selected: bool,
    focused: bool,
}

unsafe extern "C" {
    fn glass_search_new(
        host: *mut c_void,
        context: *mut c_void,
        action: extern "C" fn(*mut c_void, u8, *const u8, usize, usize),
    ) -> *mut c_void;
    fn glass_search_update(
        view: *mut c_void,
        state: *const State,
        label: *const u8,
        length: usize,
        value: *const u8,
        bytes: usize,
    );
    fn glass_search_drop(view: *mut c_void);
}

enum Request {
    Focus,
    Press,
    Replace(String),
    Select(std::ops::Range<usize>),
}

type Handler = Rc<dyn Fn(Request, &mut Window, &mut App)>;
struct Action {
    window: AsyncWindowContext,
    handler: Handler,
}

extern "C" fn perform(context: *mut c_void, kind: u8, text: *const u8, a: usize, b: usize) {
    // An AX action may dismiss its own popup. Copy everything we need first.
    let action = unsafe { &*context.cast::<Action>() };
    let (mut window, handler) = (action.window.clone(), action.handler.clone());
    let request = match kind {
        0 => Request::Focus,
        1 => Request::Press,
        2 if !text.is_null() => {
            let bytes = unsafe { std::slice::from_raw_parts(text, a) };
            let Ok(value) = std::str::from_utf8(bytes) else {
                return;
            };
            Request::Replace(value.to_owned())
        }
        3 => Request::Select(a..b),
        _ => return,
    };
    let _ = window.update(|w, cx| handler(request, w, cx));
}

struct Peer {
    view: NonNull<c_void>,
    action: Box<Action>,
}

impl Peer {
    fn new(w: &Window, cx: &App, handler: Handler) -> Option<Self> {
        let RawWindowHandle::AppKit(host) = HasWindowHandle::window_handle(w).ok()?.as_raw() else {
            return None;
        };
        let mut action = Box::new(Action {
            window: w.to_async(cx),
            handler,
        });
        let view = unsafe {
            glass_search_new(
                host.ns_view.as_ptr(),
                (&mut *action as *mut Action).cast(),
                perform,
            )
        };
        Some(Self {
            view: NonNull::new(view)?,
            action,
        })
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        unsafe { glass_search_drop(self.view.as_ptr()) }
    }
}

pub(super) fn element(
    search: &GlassSearch,
    choice: Option<Choice>,
    label: SharedString,
    cx: &Context<GlassSearch>,
) -> impl IntoElement + use<> {
    let owner = cx.weak_entity();
    let expected = label.clone();
    let value = if choice.is_none() {
        search.query().to_owned()
    } else {
        String::new()
    };
    let selection = search.selection_utf16();
    let cursor = search.cursor;
    let focus = search.focus.clone();
    let (kind, selected) = match choice {
        None => (0, false),
        Some(Choice::Scope(i)) => (1, i == search.scope),
        Some(Choice::Completion(_)) => (2, cursor == choice),
    };
    let handler: Handler = Rc::new(move |request, w, cx| {
        let _ = owner.update(cx, |s, cx| {
            if s.editor.marked.is_some() {
                return;
            }
            if let Some(item) = choice {
                if matches!(request, Request::Press) {
                    s.activate(item, &expected, w, cx);
                } else if matches!(request, Request::Focus) && s.current(item, &expected) {
                    s.cursor = choice;
                    s.present(w, cx);
                }
                return;
            }
            s.cursor = None;
            s.present(w, cx);
            match request {
                Request::Select(range) => s.editor.select(s.editor.bytes(range)),
                Request::Replace(value) => {
                    s.editor.replace(Some(0..usize::MAX), &value, false, None);
                    s.refresh(cx);
                }
                _ => {}
            }
        });
    });
    canvas(
        |_, _, _| (),
        move |bounds, _, w, cx| {
            let visible = bounds.intersect(&w.content_mask().bounds);
            let state = State {
                x: f32::from(visible.left()).into(),
                y: f32::from(visible.top()).into(),
                width: f32::from(visible.size.width).into(),
                height: f32::from(visible.size.height).into(),
                start: selection.start,
                end: selection.end,
                kind,
                selected,
                focused: focus.is_focused(w) && cursor == choice,
            };
            let peer = w.use_keyed_state("glass-search-ax", cx, |w, cx| {
                Peer::new(w, cx, handler.clone())
            });
            peer.update(cx, |peer, _| {
                if let Some(peer) = peer {
                    peer.action.handler = handler;
                    unsafe {
                        glass_search_update(
                            peer.view.as_ptr(),
                            &state,
                            label.as_ptr(),
                            label.len(),
                            value.as_ptr(),
                            value.len(),
                        );
                    }
                }
            });
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}
