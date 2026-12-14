//! Expose only operations that are legal on the current editor. GPUI
//! validates native menu items by looking for handlers on the focus path.
use super::Editor;
use crate::{GlassFieldClipboard, commands};
use gpui::{App, ClipboardItem, Context, prelude::*};

#[derive(Clone, Copy)]
pub(crate) enum EditCommand {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl Editor {
    fn allows(&self, command: EditCommand) -> bool {
        if self.marked.is_some() {
            return false;
        }
        match command {
            EditCommand::Undo => self.can_replay(false),
            EditCommand::Redo => self.can_replay(true),
            // Masked editors never own history or permit exports.
            EditCommand::Cut | EditCommand::Copy => {
                self.history.is_some() && !self.selection().is_empty()
            }
            // Avoid probing the system clipboard at every render. Check its
            // current contents on activation, including for a native menu.
            EditCommand::Paste => true,
            EditCommand::SelectAll => !self.text.is_empty(),
        }
    }

    pub(crate) fn with_commands<T: 'static, E: InteractiveElement>(
        &self,
        element: E,
        cx: &Context<T>,
        apply: fn(&mut T, EditCommand, &mut Context<T>),
    ) -> E {
        let mut element = element;
        macro_rules! bind {
            ($op:ident) => {
                if self.allows(EditCommand::$op) {
                    element =
                        element.on_action(cx.listener(move |view, _: &commands::$op, _, cx| {
                            apply(view, EditCommand::$op, cx)
                        }));
                }
            };
        }
        bind!(Undo);
        bind!(Redo);
        bind!(Cut);
        bind!(Copy);
        bind!(Paste);
        bind!(SelectAll);
        element
    }

    /// Recheck availability at dispatch, in case the selection or marked
    /// range changed after the last paint. Return whether to refresh suggestions.
    pub(crate) fn execute(
        &mut self,
        command: EditCommand,
        clipboard: Option<&GlassFieldClipboard>,
        cx: &mut App,
    ) -> bool {
        if !self.allows(command) {
            return false;
        }
        match command {
            EditCommand::Undo | EditCommand::Redo => {
                self.replay(matches!(command, EditCommand::Redo))
            }
            EditCommand::SelectAll => {
                self.select(0..self.text.len());
                return false;
            }
            EditCommand::Cut | EditCommand::Copy => {
                let text = self.text[self.selection()].to_owned();
                match clipboard {
                    Some(board) => board.set_text(Some(text)),
                    None => cx.write_to_clipboard(ClipboardItem::new_string(text)),
                }
                if matches!(command, EditCommand::Copy) {
                    return false;
                }
                self.replace_separately("");
            }
            EditCommand::Paste => {
                let value = match clipboard {
                    Some(board) => board.text(),
                    None => cx.read_from_clipboard().and_then(|item| item.text()),
                };
                let Some(value) = value else {
                    return false;
                };
                self.replace_separately(&value);
            }
        }
        true
    }
}
