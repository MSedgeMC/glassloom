//! Restore keyboard traversal when a focused control leaves the window.
use gpui::{App, FocusHandle, WeakFocusHandle, Window};
use std::rc::Rc;

// Snapshot one circuit before a host removes controls from
// traversal. A programmatically focused opener may itself be outside the ring.
fn successors<T: Clone + Eq>(
    opener: &T,
    mut next: impl FnMut(&T) -> Option<T>,
) -> impl Iterator<Item = T> {
    let first = next(opener).filter(|stop| stop != opener);
    std::iter::successors(first.clone(), move |stop| {
        next(stop).filter(|candidate| candidate != opener && Some(candidate) != first.as_ref())
    })
}

pub(crate) fn snapshot(opener: &FocusHandle, window: &mut Window) -> Rc<[WeakFocusHandle]> {
    successors(opener, |stop| stop.next_tab_stop(window))
        .map(|stop| stop.downgrade())
        .collect()
}

/// Remember the traversal order before an overlay changes the focus tree.
#[derive(Clone)]
pub(crate) struct ReturnFocus {
    opener: FocusHandle,
    successors: Rc<[WeakFocusHandle]>,
}

impl ReturnFocus {
    pub(crate) fn capture(opener: &FocusHandle, w: &mut Window) -> Self {
        Self {
            opener: opener.clone(),
            successors: snapshot(opener, w),
        }
    }

    pub(crate) fn restore(self, w: &mut Window, cx: &mut App) {
        focus(&self.opener, w, cx);
        w.defer(cx, move |w, cx| {
            if self.opener.is_focused(w) && !self.opener.is_rendered(w) {
                fallback(&self.successors, w, cx);
            }
        });
    }
}

// Rendering a disabled control removes its tab stop. The previous frame still
// contains it, so save its successors now and resolve them after layout. An
// explicit focus change (e.g. from the editing callback) takes precedence.
pub(crate) fn leave_disabled(handle: &FocusHandle, window: &mut Window, cx: &mut App) {
    if !handle.is_focused(window) {
        return;
    }
    let stops = snapshot(handle, window);
    #[cfg(gpui_accesskit)]
    window.blur(cx);
    #[cfg(not(gpui_accesskit))]
    window.blur();
    window.defer(cx, move |window, cx| {
        if window.focused(cx).is_none() {
            fallback(&stops, window, cx);
        }
    });
}

pub(crate) fn fallback(successors: &[WeakFocusHandle], w: &mut Window, cx: &mut App) {
    if let Some(next) = successors
        .iter()
        .filter_map(WeakFocusHandle::upgrade)
        .find(|handle| handle.tab_stop && handle.is_rendered(w))
    {
        focus(&next, w, cx);
        return;
    }
    #[cfg(gpui_accesskit)]
    {
        w.blur(cx);
        w.focus_next(cx);
    }
    #[cfg(not(gpui_accesskit))]
    {
        w.blur();
        w.focus_next();
    }
}

pub(crate) fn focus(handle: &FocusHandle, window: &mut Window, _cx: &mut App) {
    #[cfg(gpui_accesskit)]
    window.focus(handle, _cx);
    #[cfg(not(gpui_accesskit))]
    window.focus(handle);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_uses_surviving_stops_in_original_order_across_wrap() {
        let order = || successors(&1, |n| Some((n + 1) % 5));
        assert_eq!(order().collect::<Vec<_>>(), [2, 3, 4, 0]);
        assert_eq!(order().find(|n| [0, 3].contains(n)), Some(3));
        assert_eq!(order().find(|n| *n == 0), Some(0));
        assert_eq!(successors(&1, |_| Some(1)).next(), None);
        assert_eq!(successors(&1, |_| None).next(), None);
    }

    #[test]
    fn non_tab_opener_stops_when_the_first_candidate_repeats() {
        let order = successors(&9, |n| Some((n + 1) % 2));
        assert_eq!(order.take(4).collect::<Vec<_>>(), [0, 1]);
    }
}
