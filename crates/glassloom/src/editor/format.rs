//! Sparse UTF-8 styles. Plain bytes need no storage. Each edit shares its
//! old and new formatting with adjacent history entries.
use super::Editor;
use crate::CheckState;
use gpui::{FontStyle, FontWeight, TextAlign, TextRun, UnderlineStyle, px};
use std::{ops::Range, rc::Rc};

/// An attribute command targets the current selection. Alignment applies
/// to the whole document. A mixed selection becomes fully enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassTextFormattingCommand {
    Bold,
    Italic,
    Underline,
    Clear,
    Align(TextAlign),
}
use GlassTextFormattingCommand as Command;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlassTextAttributes {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// A non-plain run. The half-open UTF-8 range indexes GlassTextEditor::text().
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlassTextSpan {
    pub bytes: Range<usize>,
    pub attributes: GlassTextAttributes,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Formats {
    pub(crate) spans: Rc<Vec<GlassTextSpan>>,
    pub(crate) align: TextAlign,
}

fn push(out: &mut Vec<GlassTextSpan>, bytes: Range<usize>, attributes: GlassTextAttributes) {
    if bytes.is_empty() || attributes == Default::default() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.bytes.end == bytes.start
        && last.attributes == attributes
    {
        last.bytes.end = bytes.end;
    } else {
        out.push(GlassTextSpan { bytes, attributes });
    }
}

impl Formats {
    pub(super) fn memory(&self) -> usize {
        self.spans.len() * std::mem::size_of::<GlassTextSpan>()
    }
    fn visit(&self, range: Range<usize>, mut f: impl FnMut(Range<usize>, GlassTextAttributes)) {
        let mut at = range.start;
        let i = self.spans.partition_point(|s| s.bytes.end <= at);
        for span in &self.spans[i..] {
            if span.bytes.start >= range.end {
                break;
            }
            if at < span.bytes.start {
                f(at..span.bytes.start, Default::default());
                at = span.bytes.start;
            }
            let end = range.end.min(span.bytes.end);
            if at < end {
                f(at..end, span.attributes);
            }
            at = end;
        }
        if at < range.end {
            f(at..range.end, Default::default());
        }
    }
    fn at(&self, byte: usize) -> GlassTextAttributes {
        let i = self.spans.partition_point(|s| s.bytes.end <= byte);
        self.spans
            .get(i)
            .filter(|s| s.bytes.start <= byte)
            .map(|s| s.attributes)
            .unwrap_or_default()
    }
    pub(crate) fn state(&self, range: Range<usize>, command: Command) -> CheckState {
        if let Command::Align(align) = command {
            return (self.align == align).into();
        }
        let (mut yes, mut no) = (false, false);
        self.visit(range, |_, attr| {
            let on = match command {
                Command::Bold => attr.bold,
                Command::Italic => attr.italic,
                Command::Underline => attr.underline,
                Command::Clear => attr == Default::default(),
                Command::Align(_) => unreachable!(),
            };
            yes |= on;
            no |= !on;
        });
        if yes && no {
            CheckState::Mixed
        } else {
            yes.into()
        }
    }
    fn changed(&self, len: usize, range: Range<usize>, command: Command) -> Self {
        if let Command::Align(align) = command {
            return Self {
                align,
                ..self.clone()
            };
        }
        let enabled = self.state(range.clone(), command) != CheckState::On;
        let mut out = Vec::new();
        self.visit(0..range.start, |r, a| push(&mut out, r, a));
        self.visit(range.clone(), |r, mut a| {
            match command {
                Command::Bold => a.bold = enabled,
                Command::Italic => a.italic = enabled,
                Command::Underline => a.underline = enabled,
                Command::Clear => a = Default::default(),
                Command::Align(_) => unreachable!(),
            }
            push(&mut out, r, a)
        });
        self.visit(range.end..len, |r, a| push(&mut out, r, a));
        Self {
            align: self.align,
            spans: Rc::new(out),
        }
    }
    // Replacements are ordered and disjoint. Preserve every untouched run
    // between matches. Insertions inherit the preceding character on this line.
    pub(super) fn replacing(
        &self,
        text: &str,
        edits: impl IntoIterator<Item = Range<usize>>,
        len: usize,
    ) -> Self {
        if self.spans.is_empty() {
            return self.clone();
        }
        let mut out = Vec::new();
        let (mut src, mut dst) = (0, 0);
        for range in edits {
            self.visit(src..range.start, |r, a| {
                push(&mut out, dst + (r.start - src)..dst + (r.end - src), a)
            });
            dst += range.start - src;
            let at =
                if range.is_empty() && range.start > 0 && text.as_bytes()[range.start - 1] != b'\n'
                {
                    range.start - 1
                } else {
                    range.start
                };
            push(&mut out, dst..dst + len, self.at(at));
            src = range.end;
            dst += len;
        }
        self.visit(src..text.len(), |r, a| {
            push(&mut out, dst + (r.start - src)..dst + (r.end - src), a)
        });
        Self {
            align: self.align,
            spans: Rc::new(out),
        }
    }
    pub(super) fn runs(&self, range: Range<usize>, style: &TextRun) -> Vec<TextRun> {
        let mut out = Vec::new();
        self.visit(range, |r, a| {
            let mut run = style.clone();
            run.len = r.len();
            if a.bold {
                run.font.weight = FontWeight::BOLD;
            }
            if a.italic {
                run.font.style = FontStyle::Italic;
            }
            if a.underline {
                run.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: None,
                    wavy: false,
                });
            }
            out.push(run);
        });
        if out.is_empty() {
            let mut empty = style.clone();
            empty.len = 0;
            out.push(empty);
        }
        out
    }
}

impl Editor {
    pub(crate) fn format(&mut self, command: Command) -> bool {
        if self.marked.is_some() || self.document.is_none() {
            return false;
        }
        let range = self.selection();
        let next = self
            .formats
            .changed(self.text.len(), range.clone(), command);
        if next == self.formats {
            return false;
        }
        if let Some(history) = &mut self.history {
            history.format(range, self.formats.clone(), next.clone());
        }
        self.formats = next;
        true
    }
}
