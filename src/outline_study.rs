//! Repeat the table and sidebar studies with AppKit actions for specific
//! steps. Missing targets fail the replay instead of falling back to input.
use gpui::Window;
use std::{
    ffi::{CString, c_char, c_void},
    path::Path,
};

unsafe extern "C" {
    fn probe_outline_record(
        view: *mut c_void,
        file: *const c_char,
        step: *const c_char,
        input: *const c_char,
    ) -> bool;
    fn probe_outline_action(view: *mut c_void, action: u8, name: *const c_char) -> bool;
}

#[derive(Clone, Copy)]
pub enum Action {
    Select,
    Expand,
    Collapse,
    Sort,
    Press,
    Menu,
}

impl Action {
    pub fn invoke(self, w: &Window, target: &str) {
        let name = CString::new(target).unwrap();
        assert!(
            unsafe { probe_outline_action(crate::mac::host(w), self as u8, name.as_ptr()) },
            "AppKit target {target}"
        );
    }
}

pub fn table(step: &str) -> Option<(Action, &'static str)> {
    use Action::*;
    Some(match step {
        "parent" => (Select, "Albums"),
        "numeric" => (Sort, "Tracks"),
        "reverse" => (Sort, "Tracks, ascending"),
        "restored" => (Sort, "Title"),
        "open-click" | "open" => (Expand, "Albums"),
        "choose" => (Select, "Blue Hour"),
        "close-click" => (Collapse, "Albums"),
        "selected" => (Select, "Cascade"),
        "hidden" => (Press, "Hide Genre"),
        "shown" => (Press, "Show Genre"),
        "manual" => (Press, "Move to top"),
        "command-top" | "command-middle" | "command-bottom" => (Menu, "Cascade"),
        "menu-down" => (Press, "Move down"),
        "menu-up" => (Press, "Move up"),
        _ => return None,
    })
}

pub fn sidebar(step: &str) -> Option<(Action, &'static str)> {
    use Action::*;
    Some(match step {
        "saved" => (Select, "Saved"),
        "expanded" => (Expand, "Local"),
        "hidden" => (Collapse, "Local"),
        "projects" | "reopened" => (Expand, "Projects"),
        "design" => (Expand, "Design"),
        "icons" => (Select, "Icons"),
        "folded" => (Collapse, "Projects"),
        _ => return None,
    })
}

pub fn record(w: &Window, dir: &Path, step: &str, action: Option<(Action, &str)>) {
    let path = CString::new(dir.join("outline.jsonl").as_os_str().as_encoded_bytes()).unwrap();
    let step = CString::new(step).unwrap();
    let action = CString::new(action.map_or("", |(_, name)| name)).unwrap();
    assert!(unsafe {
        probe_outline_record(
            crate::mac::host(w),
            path.as_ptr(),
            step.as_ptr(),
            action.as_ptr(),
        )
    });
}
