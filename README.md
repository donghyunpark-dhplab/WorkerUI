# WorkerUI

For DHPLab Worker series egui products only; not a general-purpose library.

`worker-ui` (in `crates/worker-ui`) holds the egui UI parts the Worker series products share, so
that a choice, a button, a form row, a notice and a toast look and behave the same in every
product:

- `theme`: the colours common to the series (state colours, warning and error text, the input
  border), the four text sizes, the corner radius, and the product's accent, which the product
  passes in.
- `fonts`: the OS fonts (egui's built-in fonts stay off) and the lucide icon subset.
- `icons`: lucide icons in four sizes.
- `test_support` (feature `test-support`): run one egui pass without a window, for screen tests,
  and check a product's lucide subset and the hue of its accent. Also the WCAG contrast of two
  colours (`contrast_ratio`) and a check of a product table's headings and column gaps
  (`assert_table_columns`).

The parts, one line each:

- `widgets::segmented`, `widgets::segmented_grid`: "pick one" as framed cells of equal width.
- `widgets::primary_button`: the accent-filled button of a window; a blocked one says why.
- `widgets::icon_only_button`: an icon without a frame at rest, named by its tooltip.
- `widgets::term_label`: a label with a dotted underline that explains a term on hover.
- `widgets::FormGrid`: labels and inputs on fixed columns, with a unit column and the errors and
  hints under the inputs. A form with units must turn the unit column on (`unit_column`), so
  that inputs with and without a unit end on one line.
- `widgets::text_input`: a one-line field with the error border when wrong.
- `widgets::FactsGrid`: read-only names and values; the values start on one line and wrap in
  their column.
- `widgets::checkbox_group`: a check box with a text label and the fields that depend on it,
  dimmed while it is off.
- `widgets::notice_band`: a warning band, or an information band folded to one line.
- `widgets::state_color`, `widgets::paint_dot`, `widgets::selected_row_bg`: state colours, the
  state dot and the selected row background.
- `dialog::Dialog`: a dialog window of fixed width, as tall as its content, with [Cancel]
  [primary] at the right; an optional header stays while only the body scrolls.
- `dialog::Dialog::show_plain`: the dialog frame without the bottom row, for changes that apply at
  once (e.g. settings); the title bar's close button and Escape close it.
- `dialog::confirm`: a modal question with [Cancel] [primary]; Escape and a click outside cancel.
  `dialog::confirm_with_focus` with `ConfirmFocus::Cancel` opens it with [Cancel] focused.
- `tabs::tab_strip`: tabs with one mark each, cut with "…", scrolled by whole tabs.
- `toggle_button::toggle_button`: a toolbar view state that is on or off; accent while on, always
  with a tooltip.
- `toolbar::toolbar`: a toolbar that wraps by groups and leaves no group alone on a row.
- `status_bar::status_bar`, `status_bar::status_line`: parts joined with " · " and cut with "…",
  and a word at the right.
- `table::Columns`, `table::ColumnHeadings`: column widths from the values and small headings
  aligned like them.
- `table::COLUMN_GAP`, `table::Columns::with_default_gap`, `table::shown_value_width`: columns 14
  apart, from the end of the widest text to the next column's text, as wide as the values shown
  up to an upper end.
- `table::BuilderColumns`: the first column widths and the column spacing that keep an
  `egui_extras::TableBuilder` table's texts 14 apart.
- `table::ColumnHeadings::new_sortable`: headings that sort the table on a click, with an arrow
  for the direction; `ColumnHeadings::cell` draws one in a table cell.
- `table::RowSelection`, `table::paint_selected_row`: a selected row's faint accent background
  and the accent bar at its left; the text colours stay.
- `value::unbroken_value`, `value::fit_value`: identifiers, dates and addresses on one line, cut
  with "…", whole in a tooltip only when cut.
- `value::fingerprint`: the first characters of a long fingerprint and a copy button.
- `panel::SidePanel`: a resizable side panel at the left (`show`) or the right (`show_right`)
  that starts folded in a narrow window.
- `fold::Fold`: a header with a lucide chevron that folds what is under it.
- `path::path_label`: a path broken only after folder separators, with the file name on its own
  line.
- `toast::Toasts`: short messages stacked in a corner of the window, clear of the areas given.

The crate holds no wording and no product colour: texts are arguments, and the accent is given to
`theme::apply`. Its API follows the needs of the series and changes when they do.

## Use

A product depends on the crate as a git dependency pinned to a full commit hash with `rev`, never
a branch, and commits the matching `Cargo.lock`:

```toml
[dependencies]
worker-ui = { git = "https://github.com/donghyunpark-dhplab/WorkerUI", rev = "<full commit hash>" }
```

The crate depends on `egui` 0.37 without default features; the product uses the same egui version.
Raising the pinned `rev` means running the product's screen tests again on Windows and Linux.

## Icon font

Icons are lucide glyphs drawn from subset fonts, never from a text font. There are two subsets:

- The crate's own, `crates/worker-ui/assets/lucide-subset.ttf`, holds the icons the crate's parts
  draw (listed in `icon-font.json`), so the parts draw and test without a product.
- Each product makes its own subset for the icons only it draws, and passes the bytes to
  `fonts::install(ctx, Some(bytes))`. A product without icons of its own passes `None`.

The icon family is the crate's subset, then the product's; no system font is in it. Both subsets
are cut from the same lucide package, so an icon that is in both is the same glyph at the same
codepoint.

`tools/gen-icon-font.mjs` makes both. It needs only Node. Download the lucide package named in its
header into a folder outside the repository and unpack it:

```sh
npm pack lucide-static@1.82.0 && tar xzf lucide-static-1.82.0.tgz    # -> package/
node tools/gen-icon-font.mjs --source <path>/package                   # regenerate the crate's subset
node tools/gen-icon-font.mjs --check                                   # verify the committed files
node tools/gen-icon-font.mjs --check --source <path>/package           # also rebuild and compare
```

A product writes its own config (paths are relative to the config file) and runs the generator
of a local clone of WorkerUI with `--config`:

```json
{
  "font": "crates/app/assets/lucide-product.ttf",
  "table": "crates/app/src/lucide_product.gen.rs",
  "licence": "crates/app/assets/LICENSE-lucide.txt",
  "glyph_trait": "worker_ui::icons::IconGlyph",
  "icons": [["Plus", "plus"], ["Send", "send"]]
}
```

```sh
node <WorkerUI clone>/tools/gen-icon-font.mjs --config icon-font.json --source <path>/package
```

The parts take any `impl worker_ui::icons::IconGlyph` as their icon. With `glyph_trait` set, the
generated table implements that trait for the product's `Icon` enum, so the product's icons go
into the parts as they are.

The generator checks the SHA-256 of the package's font, and records the package in the
`source-package` line of each generated table. To keep the two subsets on one lucide version, a
product test calls (feature `test-support`):

```rust
worker_ui::test_support::assert_same_lucide_source(include_str!("lucide_product.gen.rs"));
```

When the crate moves to another lucide version, every product regenerates its subset with the
same package before it raises its pinned `rev`.

## Tests

```sh
cargo test --locked --workspace --all-features
```

The screen tests draw with the OS fonts. A Linux test PC needs the packages `fonts-noto-cjk` and
`fonts-dejavu-core`; on Windows the system fonts (Segoe UI, Malgun Gothic, Consolas) are used.
Without a Korean font the Hangul tests fail rather than skip.

## Changes

### 0.3.4

No breaking changes: every 0.3.3 public item is unchanged.

Fixed:

- `Dialog`: 0.3.3 kept the top edge of an open dialog fixed even when its content grew past
  the room below, so a dialog opened short scrolled while the app window still had room for all
  of it. Now the top stays only while the content fits below it; content that wants more moves
  the window up as far as it has to (never into the top margin), and it does not move back down
  when the content gets shorter. The body scrolls only when the dialog needs more than the app
  window leaves with `DIALOG_SCREEN_MARGIN` free on all four sides.

### 0.3.3

One change can break code: `DialogButtons` has two more public fields (`note`, `tooltip`), so code
that builds it as a struct literal must add them (or use `DialogButtons::new` and the setters,
as every Worker app does). Every other 0.3.2 public item is unchanged.

Added:

- `path::path_line`: a path as one text, on one line when it fits and otherwise broken only
  after folder separators, the file name kept with its folder while it fits (`path_label` still
  gives the file name a line of its own).
- `DialogButtons::note` (a small weak line at the left of the bottom row; it wraps and never
  moves the buttons) and `DialogButtons::tooltip` (the primary button's tooltip while it is not
  blocked).

Fixed:

- Weak text (hints such as `FormGrid::hint`, `RichText::weak`) is 4.5:1 or more against the
  window and panel backgrounds in both themes (WCAG 1.4.3); egui's own was about 2.9:1 (light)
  and 2.7:1 (dark). `apply` sets `Visuals::weak_text_color` (`#6B7280` light, `#9CA3AF` dark).
- `Dialog`: while a dialog is open its top edge does not move when its content gets taller.
  It grows down to the margin at the bottom of the app window, and then the body scrolls (the
  buttons stay). It still opens in the middle, and still moves in when the app window gets
  smaller.

### 0.3.2

No breaking changes: every 0.3.1 public item is unchanged.

Fixed:

- `Dialog`: while the body scrolls, the window is wider by the scroll bar's room, so content as
  wide as the dialog (a `FormGrid` of the dialog's width) still fits and the title bar spans the
  window frame. Before, the frame grew by the scroll bar and the title bar ended short of it.

### 0.3.1

No breaking changes: every 0.3.0 public item is unchanged.

Added:

- `SidePanel::show_right`: the side panel at the right of the window, mirrored (the hide chevron
  points right, the show chevron left), for details of what is selected in the central panel.
- `TEXT_DISPLAY` (56) and `TEXT_DISPLAY_SECONDARY` (36), and `DISPLAY_SIZES`: the key figure and
  the state word of a screen built around a large number (U-28). No part uses them, and they are
  not in `TEXT_SIZES`.
- `dialog::confirm_with_focus` and `ConfirmFocus`: a confirmation window that opens with
  [Cancel] focused, so Enter cancels a question whose action cannot be undone.

Fixed:

- `toolbar::toolbar`: a group measured for the first time is given the window's width instead of
  no room, so a text field in it keeps the width it asks for (it measured one character wide and
  kept that width).

### 0.3.0

No breaking changes: every 0.2.x public item is unchanged, so a product on 0.2.x builds with
0.3.0 as it is (checked with RouteWorker 0.4.0 and SockWorker 0.2.0 on Windows and Linux).

Added parts:

- `about`: the about window the products share (`About`, `AboutTexts`), its head centred: optional app icon,
  version, description, the company logo for the theme and a facts grid the product fills. Also
  `COMPANY_LOGO_PNG`, `COMPANY_LOGO_ON_DARK_PNG`, `company_logo_png`, `company_logo`,
  `notices_candidates`, `open_file` and `third_party_row`. The crate holds no wording. New
  dependency: `png` 0.18 (decoding the logo); the example `about` needs `eframe` (dev-dependency).
- `SidePanel::is_open_for`: whether the panel shown with an id salt is open in an app window of a
  given width (its fold state, public).
- `SidePanel::folded_width`: the width of the folded panel's strip.
- `SEGMENT_SIDE_PADDING`: the least room between a segment cell's widest label and the cell's
  left and right borders (SEG-3).

Changed defaults:

- A segment cell keeps at least 8 pixels (`SEGMENT_SIDE_PADDING`) between its widest label and its
  left and right borders; the theme's button padding left only 3 to 4 pixels beside a mark at the
  end of the label.

### 0.2.2

Changed defaults:

- An off toggle button looks like a secondary button: the same fill and the same border at rest
  (the theme's input border, at least 3:1 against the panel), where it used to show only its
  text. An on toggle button is unchanged.

### 0.2.1

Changed defaults:

- `theme::apply` gives both themes solid scroll bars (`egui::style::ScrollStyle::solid()`): a
  bar takes its own room and is always drawn while the content overflows, so a screen shows that
  there is more to scroll to. egui's default bars float over the content and show only under the
  mouse. Without overflow there is still no bar.

### 0.2.0

Breaking changes:

- `icons::Icon` is `#[non_exhaustive]`: a `match` on it outside the crate needs a wildcard arm.
  Icons added later then break no product.
- `icons::Icon::ALL` is a slice, `&'static [Icon]`, no longer an array of a fixed length.
- Three icons more in the crate's subset: `Icon::ArrowUp` and `Icon::ArrowDown` (the arrow of a
  heading that sorts a table) and `Icon::Copy` (the copy button of a fingerprint).

Changed defaults:

- `theme::Accent::default()`, used when the product gives no accent: its faint tint (`soft`) and
  its hover fill (`hover`) are no longer egui's selection fill. They are that fill mixed towards
  the panel background: the tint mostly, so that a selected row stays faint (COL-2), and the hover
  fill a little.
- `widgets::icon_only_button` is as tall as a text button (1 px taller than before), so the
  buttons of a toolbar line up.

Added parts:

- Tables: `table::COLUMN_GAP`, `table::Columns::with_default_gap`, `table::shown_value_width`,
  `table::BuilderColumns` for `egui_extras::TableBuilder`, `table::RowSelection` and
  `table::paint_selected_row` for a selected row, and headings that sort the table
  (`table::ColumnHeadings::new_sortable`, `table::SortOrder`).
- `value`: values that never break inside a word (`value::unbroken_value`, `value::fit_value`,
  `value::fingerprint`).
- `toggle_button`: the toolbar toggle button (`toggle_button::toggle_button`).
- `test_support` helpers: `test_support::contrast_ratio`, and `test_support::assert_table_columns`
  with `test_support::DrawnColumn` to check a product table's headings and column gaps.

## Licence

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Copyright (c) DHPLab Consulting.

The embedded icon font `crates/worker-ui/assets/lucide-subset.ttf` is a subset of
[Lucide](https://lucide.dev) (lucide-static 1.82.0), ISC License, some icons MIT (Feather); its
licence is in `crates/worker-ui/assets/LICENSE-lucide.txt`. `tools/gen-icon-font.mjs` regenerates
the subset and its Rust table; `node tools/gen-icon-font.mjs --check` verifies them.
