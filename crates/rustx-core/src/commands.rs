use crate::EventData;
use std::rc::Rc;

/// A single, exact logical keystroke. Tab remains reserved for focus traversal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shortcut {
    pub key: &'static str,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Shortcut {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            ..Self::default()
        }
    }

    pub(crate) fn matches(self, event: &EventData) -> bool {
        !self.key.is_empty()
            && !self.key.eq_ignore_ascii_case("Tab")
            && self.key.eq_ignore_ascii_case(&event.key)
            && self.shift == event.shift
            && self.ctrl == event.ctrl
            && self.alt == event.alt
            && self.meta == event.meta
    }
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (enabled, prefix) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.meta, "Meta+"),
        ] {
            if enabled {
                out.write_str(prefix)?;
            }
        }
        if self.key.len() == 1 {
            write!(out, "{}", self.key.to_ascii_uppercase())
        } else {
            out.write_str(self.key)
        }
    }
}

/// A named operation that can be shared by buttons, a palette, and a node's key bindings.
#[derive(Clone)]
pub struct Command {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: Option<Shortcut>,
    action: Rc<dyn Fn()>,
}

impl Command {
    pub fn new(id: &'static str, label: &'static str, action: impl Fn() + 'static) -> Self {
        Self {
            id,
            label,
            shortcut: None,
            action: Rc::new(action),
        }
    }

    pub fn with_shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn run(&self) {
        (self.action)();
    }
}
