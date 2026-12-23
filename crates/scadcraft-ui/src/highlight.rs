//! Lightweight OpenSCAD syntax highlighting for egui's `TextEdit::layouter`.

use egui::epaint::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
use egui::{Color32, FontId};

use crate::theme;

const KEYWORDS: &[&str] = &[
    "module", "function", "if", "else", "for", "let", "include", "use", "true", "false", "undef",
    "each", "assert", "echo",
];

const MODULES: &[&str] = &[
    "cube",
    "sphere",
    "cylinder",
    "polyhedron",
    "square",
    "circle",
    "polygon",
    "text",
    "linear_extrude",
    "rotate_extrude",
    "roof",
    "offset",
    "hull",
    "minkowski",
    "union",
    "difference",
    "intersection",
    "translate",
    "rotate",
    "scale",
    "mirror",
    "multmatrix",
    "resize",
    "color",
    "projection",
    "import",
    "surface",
    "render",
    "children",
    "group",
    "assign",
];

const FUNCTIONS: &[&str] = &[
    "abs",
    "sign",
    "sin",
    "cos",
    "tan",
    "acos",
    "asin",
    "atan",
    "atan2",
    "floor",
    "round",
    "ceil",
    "ln",
    "len",
    "let",
    "log",
    "pow",
    "sqrt",
    "exp",
    "rands",
    "min",
    "max",
    "concat",
    "lookup",
    "str",
    "chr",
    "ord",
    "search",
    "version",
    "version_num",
    "norm",
    "cross",
    "parent_module",
    "is_undef",
    "is_bool",
    "is_num",
    "is_string",
    "is_list",
    "is_function",
    "object",
    "textmetrics",
    "fontmetrics",
    "object",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Comment,
    String,
    Number,
    Keyword,
    Module,
    Function,
    Special,
    Punct,
}

impl Kind {
    fn color(self) -> Color32 {
        match self {
            Kind::Plain => Color32::from_rgb(220, 231, 245),
            Kind::Comment => Color32::from_rgb(104, 122, 148),
            Kind::String => Color32::from_rgb(165, 214, 167),
            Kind::Number => theme::ACCENT,
            Kind::Keyword => theme::PURPLE,
            Kind::Module => theme::TEAL,
            Kind::Function => theme::BLUE,
            Kind::Special => Color32::from_rgb(255, 159, 110),
            Kind::Punct => Color32::from_rgb(143, 161, 184),
        }
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn classify_ident(word: &str) -> Kind {
    if KEYWORDS.contains(&word) {
        Kind::Keyword
    } else if MODULES.contains(&word) {
        Kind::Module
    } else if FUNCTIONS.contains(&word) {
        Kind::Function
    } else {
        Kind::Plain
    }
}

/// Build a `LayoutJob` with OpenSCAD token colors.
pub fn highlight(source: &str, wrap_width: f32) -> LayoutJob {
    let bytes = source.as_bytes();
    let mut sections: Vec<LayoutSection> = Vec::new();
    let mut push = |start: usize, end: usize, kind: Kind| {
        if start >= end {
            return;
        }
        // Coalesce adjacent spans of the same color.
        if let Some(last) = sections.last_mut()
            && last.format.color == kind.color()
            && last.byte_range.end == ByteIndex(start)
        {
            last.byte_range.end = ByteIndex(end);
            return;
        }
        let mut format = TextFormat::simple(FontId::monospace(theme::MONO_SIZE), kind.color());
        if kind == Kind::Comment {
            format.italics = true;
        }
        sections.push(LayoutSection {
            leading_space: 0.0,
            byte_range: ByteIndex(start)..ByteIndex(end),
            format,
        });
    };

    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        // Line comment
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            push(start, i, Kind::Comment);
            continue;
        }
        // Block comment
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let start = i;
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            push(start, i, Kind::Comment);
            continue;
        }
        // String
        if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                match bytes[i] {
                    b'\\' => i = (i + 2).min(bytes.len()),
                    b'"' => {
                        i += 1;
                        break;
                    }
                    b'\n' => break,
                    _ => i += 1,
                }
            }
            push(start, i, Kind::String);
            continue;
        }
        // Number
        if b.is_ascii_digit() || (b == b'.' && bytes.get(i + 1).is_some_and(|c| c.is_ascii_digit()))
        {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'.' {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                let save = i;
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                if i < bytes.len() && bytes[i].is_ascii_digit() {
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    i = save;
                }
            }
            push(start, i, Kind::Number);
            continue;
        }
        // Special variable ($fn, $fa, $t, ...)
        if b == b'$' {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident(bytes[i]) {
                i += 1;
            }
            push(start, i, Kind::Special);
            continue;
        }
        // Identifier / keyword / builtin
        if is_ident_start(b) {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident(bytes[i]) {
                i += 1;
            }
            let word = &source[start..i];
            let mut kind = classify_ident(word);
            // An unknown identifier immediately called as a function gets the
            // function tint so user functions stand out from plain variables.
            if kind == Kind::Plain {
                let mut j = i;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if bytes.get(j) == Some(&b'(') {
                    kind = Kind::Function;
                }
            }
            push(start, i, kind);
            continue;
        }
        // Punctuation / operators
        if b"{}()[];,=+-*/%<>!?:.#&|^~".contains(&b) {
            push(i, i + 1, Kind::Punct);
            i += 1;
            continue;
        }
        // Whitespace and anything else stays plain; consume a full UTF-8 sequence.
        let start = i;
        if b < 0x80 {
            i += 1;
        } else {
            i += 1;
            while i < bytes.len() && (bytes[i] & 0xC0) == 0x80 {
                i += 1;
            }
        }
        push(start, i, Kind::Plain);
    }

    let mut job = LayoutJob::default();
    job.text = source.to_string();
    job.sections = sections;
    job.wrap.max_width = wrap_width;
    job.break_on_newline = true;
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color_at(job: &LayoutJob, byte: usize) -> Color32 {
        job.sections
            .iter()
            .find(|s| s.byte_range.start.0 <= byte && byte < s.byte_range.end.0)
            .unwrap_or_else(|| panic!("no section covers byte {byte}"))
            .format
            .color
    }

    #[test]
    fn spans_cover_the_source_contiguously() {
        let src = "module foo(x) {\n  // a comment\n  cube(x);\n  $fn = 12.5;\n  s = \"hi\";\n}\n";
        let job = highlight(src, 320.0);
        assert_eq!(job.text, src);
        assert!(!job.sections.is_empty());
        assert_eq!(job.sections[0].byte_range.start.0, 0);
        assert_eq!(job.sections.last().unwrap().byte_range.end.0, src.len());
        for pair in job.sections.windows(2) {
            assert_eq!(pair[0].byte_range.end.0, pair[1].byte_range.start.0);
        }
    }

    #[test]
    fn token_categories_get_distinct_colors() {
        let src = "module foo(x) {\n  // note\n  cube(x);\n  $fn = 12.5;\n  s = \"hi\";\n  if (x) echo(1);\n}\n";
        let job = highlight(src, 320.0);
        let at = |needle: &str| color_at(&job, src.find(needle).unwrap());
        assert_eq!(at("module"), theme::PURPLE);
        assert_eq!(at("cube"), theme::TEAL);
        assert_eq!(at("// note"), Color32::from_rgb(104, 122, 148));
        assert_eq!(at("$fn"), Color32::from_rgb(255, 159, 110));
        assert_eq!(at("12.5"), theme::ACCENT);
        assert_eq!(at("\"hi\""), Color32::from_rgb(165, 214, 167));
        assert_eq!(at("if"), theme::PURPLE);
        // User function calls and plain identifiers are distinct from keywords.
        assert_eq!(at("foo"), theme::BLUE);
        assert_ne!(at("module"), at("foo"));
    }
}
