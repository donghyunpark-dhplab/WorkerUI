// GENERATED FILE — do not edit by hand. Regenerate with:
//   node tools/gen-icon-font.mjs --source <lucide-static package folder>
//
// source-package: lucide-static 1.82.0 (npm), font/lucide.ttf
// source-sha256: ea5e58bc0c46660e3cb17be23634aa1289d376196d1ee20d596e070d4a435a40
// output: crates/worker-ui/assets/lucide-subset.ttf
// output-sha256: 3ba3b5611b5458b0a2e18b6aea41d57730a31bf4a95c169b3806df789634aa3e
// output-bytes: 3368
// licence: ISC, some icons MIT (Feather); crates/worker-ui/assets/LICENSE-lucide.txt
// icons (9; variant = lucide name, codepoint):
//   ChevronDown = chevron-down U+E06D
//   ChevronLeft = chevron-left U+E06E
//   ChevronRight = chevron-right U+E06F
//   CircleAlert = circle-alert U+E077
//   Info = info U+E0F9
//   TriangleAlert = triangle-alert U+E193
//   X = x U+E1B2
//   CircleCheck = circle-check U+E226
//   FolderOpen = folder-open U+E247

/// Lucide icons in the embedded subset font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    CircleAlert,
    Info,
    TriangleAlert,
    X,
    CircleCheck,
    FolderOpen,
}

impl Icon {
    pub const ALL: [Icon; 9] = [
        Icon::ChevronDown,
        Icon::ChevronLeft,
        Icon::ChevronRight,
        Icon::CircleAlert,
        Icon::Info,
        Icon::TriangleAlert,
        Icon::X,
        Icon::CircleCheck,
        Icon::FolderOpen,
    ];

    /// Codepoint of the glyph in the subset font (lucide's own codepoint).
    pub const fn char(self) -> char {
        match self {
            Icon::ChevronDown => '\u{E06D}',
            Icon::ChevronLeft => '\u{E06E}',
            Icon::ChevronRight => '\u{E06F}',
            Icon::CircleAlert => '\u{E077}',
            Icon::Info => '\u{E0F9}',
            Icon::TriangleAlert => '\u{E193}',
            Icon::X => '\u{E1B2}',
            Icon::CircleCheck => '\u{E226}',
            Icon::FolderOpen => '\u{E247}',
        }
    }

    /// lucide icon name (glyph name in the font).
    pub const fn lucide_name(self) -> &'static str {
        match self {
            Icon::ChevronDown => "chevron-down",
            Icon::ChevronLeft => "chevron-left",
            Icon::ChevronRight => "chevron-right",
            Icon::CircleAlert => "circle-alert",
            Icon::Info => "info",
            Icon::TriangleAlert => "triangle-alert",
            Icon::X => "x",
            Icon::CircleCheck => "circle-check",
            Icon::FolderOpen => "folder-open",
        }
    }
}

/// Lets the worker-ui parts draw these icons.
impl crate::icons::IconGlyph for Icon {
    fn glyph(self) -> char {
        self.char()
    }
}
