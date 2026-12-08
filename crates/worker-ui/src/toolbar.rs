//! A toolbar that wraps by groups. The bar has two blocks of groups (a group is a button, or a
//! label and its control): one on the left (e.g. the view and the filters) and one at the right
//! (the actions). Everything is on one row when it fits; otherwise the left block's rows, then the
//! right block's rows, each block on as few rows as it needs. A row never holds a lone group when
//! a cut without one exists.
//!
//! [`bar_rows`] lays the rows out from the groups' widths only; [`toolbar`] draws a bar with it,
//! from the sizes the groups had in the last frame.

use std::hash::Hash;
use std::ops::Range;

use egui::{Align, Id, Layout, Ui, Vec2};

/// Width of a separator between groups.
pub const BAR_SEP: f32 = 6.0;
/// Least room between the left and the right block on one row.
pub const BAR_BLOCK_GAP: f32 = 12.0;

/// Width of the groups `items` (width, separator before) on one row with `gap` between them.
pub fn row_width(items: &[(f32, bool)], gap: f32) -> f32 {
    items
        .iter()
        .enumerate()
        .map(|(i, &(w, sep))| {
            let before = if i == 0 {
                0.0
            } else if sep {
                gap + BAR_SEP + gap
            } else {
                gap
            };
            before + w
        })
        .sum()
}

/// The rows of one block: consecutive groups that fit in `avail`, as few rows as possible; among
/// those, as few rows with a single group as possible (no group alone on a row), then the most
/// even. A group wider than `avail` gets a row of its own.
pub fn block_rows(items: &[(f32, bool)], avail: f32, gap: f32) -> Vec<Range<usize>> {
    /// A way to cut the block into rows, and how good it is (lower is better).
    struct Cut {
        rows: Vec<Range<usize>>,
        lone: usize,
        widest: f32,
    }
    let n = items.len();
    // Every cut is tried, so a block is kept small.
    if n == 0 || n > 8 {
        return (0..n).map(|i| i..i + 1).collect();
    }
    let mut best: Option<Cut> = None;
    // Bit i of `cuts`: a new row starts after group i.
    for cuts in 0u32..(1 << (n - 1)) {
        let mut rows = Vec::new();
        let mut start = 0;
        for i in 0..n {
            if i + 1 == n || cuts & (1 << i) != 0 {
                rows.push(start..i + 1);
                start = i + 1;
            }
        }
        let widths: Vec<f32> = rows
            .iter()
            .map(|r| row_width(&items[r.clone()], gap))
            .collect();
        if widths.iter().any(|w| *w > avail + 0.5) {
            continue;
        }
        let cut = Cut {
            lone: rows.iter().filter(|r| r.len() == 1).count(),
            widest: widths.iter().copied().fold(0.0, f32::max),
            rows,
        };
        let better = best.as_ref().is_none_or(|b| {
            let (now, was) = ((cut.rows.len(), cut.lone), (b.rows.len(), b.lone));
            now < was || (now == was && cut.widest < b.widest)
        });
        if better {
            best = Some(cut);
        }
    }
    best.map_or_else(|| (0..n).map(|i| i..i + 1).collect(), |b| b.rows)
}

/// One row of the bar: groups of the left block, then (at the right end) groups of the right
/// block.
#[derive(Clone, Debug, PartialEq)]
pub struct BarRow {
    pub left: Range<usize>,
    pub right: Range<usize>,
}

/// The bar's rows: everything on one row when it fits, the right block at the right end;
/// otherwise the left block's rows, then the right block's rows.
pub fn bar_rows(left: &[(f32, bool)], right: &[(f32, bool)], avail: f32, gap: f32) -> Vec<BarRow> {
    let one_row = row_width(left, gap) + BAR_BLOCK_GAP + row_width(right, gap);
    if one_row <= avail + 0.5 {
        return vec![BarRow {
            left: 0..left.len(),
            right: 0..right.len(),
        }];
    }
    let lefts = block_rows(left, avail, gap).into_iter().map(|r| BarRow {
        left: r,
        right: 0..0,
    });
    let rights = block_rows(right, avail, gap).into_iter().map(|r| BarRow {
        left: 0..0,
        right: r,
    });
    lefts.chain(rights).collect()
}

/// The block a group is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    Left,
    Right,
}

/// A toolbar of two blocks of groups. `left` and `right` say, for each group of the block,
/// whether a separator goes before it (when another group is before it on its row). `draw` draws
/// one group, given its block and its index in the block, in a left-to-right row.
///
/// The bar is laid out from the groups' sizes of the last frame (egui memory). When a size changes
/// (first frame, another language, a longer text) the pass is discarded and laid out again with
/// the new size. Returns the rows drawn.
pub fn toolbar(
    ui: &mut Ui,
    id_salt: impl Hash + std::fmt::Debug,
    left: &[bool],
    right: &[bool],
    mut draw: impl FnMut(&mut Ui, Block, usize),
) -> Vec<BarRow> {
    let base = ui.make_persistent_id(("worker-ui-toolbar", id_salt));
    let group_id = |block: Block, i: usize| base.with((block, i));
    let known = |ui: &Ui, block: Block, i: usize| -> f32 {
        ui.data(|d| d.get_temp::<Vec2>(group_id(block, i)))
            .map_or(0.0, |v| v.x)
    };
    let left_items: Vec<(f32, bool)> = left
        .iter()
        .enumerate()
        .map(|(i, sep)| (known(ui, Block::Left, i), *sep))
        .collect();
    let right_items: Vec<(f32, bool)> = right
        .iter()
        .enumerate()
        .map(|(i, sep)| (known(ui, Block::Right, i), *sep))
        .collect();
    let avail = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let rows = bar_rows(&left_items, &right_items, avail, gap);
    for row in &rows {
        ui.horizontal(|ui| {
            for i in row.left.clone() {
                if left[i] && i > row.left.start {
                    ui.add(egui::Separator::default().spacing(BAR_SEP));
                }
                place_group(ui, group_id(Block::Left, i), |ui| draw(ui, Block::Left, i));
            }
            if row.right.is_empty() {
                return;
            }
            let left_w = row_width(&left_items[row.left.clone()], gap);
            let right_w = row_width(&right_items[row.right.clone()], gap);
            let used = if row.left.is_empty() {
                0.0
            } else {
                left_w + gap
            };
            ui.add_space((avail - used - right_w).max(0.0).floor());
            for i in row.right.clone() {
                if right[i] && i > row.right.start {
                    ui.add(egui::Separator::default().spacing(BAR_SEP));
                }
                place_group(ui, group_id(Block::Right, i), |ui| {
                    draw(ui, Block::Right, i)
                });
            }
        });
    }
    rows
}

/// Draws a group in the size it had last frame and remembers its size now. A group not measured
/// yet gets the app window's width (that pass is discarded): given no room, a text field (which
/// takes at most the room it is given) measured one character wide and kept that width.
fn place_group(ui: &mut Ui, id: Id, draw: impl FnOnce(&mut Ui)) {
    let known: Option<Vec2> = ui.data(|d| d.get_temp(id));
    let inner = ui.allocate_ui_with_layout(
        known.unwrap_or_else(|| Vec2::new(ui.ctx().content_rect().width(), 0.0)),
        Layout::left_to_right(Align::Center),
        draw,
    );
    let used = inner.response.rect.size();
    if known.is_none_or(|k| (k - used).abs().max_elem() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_discard("toolbar group size changed");
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::run_frame;

    /// Everything on one row when it fits; a little narrower, the left block, then the right one;
    /// a block cut in rows never leaves a group alone when it need not; nothing is lost.
    #[test]
    fn no_row_holds_a_lone_item() {
        let gap = 8.0;
        assert_eq!(row_width(&[(10.0, false), (20.0, true)], gap), 52.0);
        let left = [(165.0, false), (150.0, true), (130.0, false)];
        let right = [(80.0, false), (90.0, false), (70.0, false), (60.0, false)];
        let one = row_width(&left, gap) + BAR_BLOCK_GAP + row_width(&right, gap);
        assert_eq!(
            bar_rows(&left, &right, one, gap),
            [BarRow {
                left: 0..3,
                right: 0..4
            }]
        );
        // A little narrower: the left block, then the right one.
        assert_eq!(
            bar_rows(&left, &right, one - 1.0, gap),
            [
                BarRow {
                    left: 0..3,
                    right: 0..0
                },
                BarRow {
                    left: 0..0,
                    right: 0..4
                }
            ]
        );
        // Room for three groups but not four: two and two, never three and a lone one.
        let three = row_width(&right[..3], gap);
        assert_eq!(block_rows(&right, three, gap), [0..2, 2..4]);
        let five = [
            (90.0, false),
            (170.0, false),
            (100.0, false),
            (70.0, false),
            (60.0, false),
        ];
        for rows in [block_rows(&five, 400.0, gap), block_rows(&five, 300.0, gap)] {
            assert!(rows.iter().all(|r| r.len() > 1), "{rows:?}");
        }
        // A group wider than the room gets its own row; nothing is lost.
        assert_eq!(
            block_rows(&[(500.0, false), (10.0, false)], 100.0, gap),
            [0..1, 1..2]
        );
        assert!(block_rows(&[], 100.0, gap).is_empty());
    }

    /// The drawn bar: each group once, one row when it fits, and the right block ends at the
    /// right edge.
    #[test]
    fn the_bar_draws_every_group_once() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut drawn = Vec::new();
        let mut rows = Vec::new();
        for _ in 0..3 {
            drawn.clear();
            let _ = run_frame(&ctx, |ui| {
                rows = toolbar(
                    ui,
                    "bar",
                    &[false, true],
                    &[false, false],
                    |ui, block, i| {
                        let r = ui.button(format!("{block:?} {i}"));
                        drawn.push((block, i, r.rect));
                    },
                );
            });
        }
        assert_eq!(drawn.len(), 4, "{drawn:?}");
        assert_eq!(rows.len(), 1, "{rows:?}");
        let right_end = drawn
            .iter()
            .filter(|(b, ..)| *b == Block::Right)
            .map(|(.., r)| r.right())
            .fold(0.0, f32::max);
        let screen = ctx.content_rect();
        assert!(
            screen.right() - right_end < 20.0,
            "{right_end} in {screen:?}"
        );
    }

    /// A text field in a group keeps the width it asks for, in either block: a group measured in
    /// no room kept a field one character wide.
    #[test]
    fn a_field_in_a_group_keeps_its_width() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut text = String::new();
        let mut fields = Vec::new();
        for _ in 0..4 {
            fields.clear();
            let _ = run_frame(&ctx, |ui| {
                toolbar(ui, "fields", &[false, false], &[false], |ui, block, i| {
                    if i == 0 {
                        let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0));
                        fields.push((block, r.rect.width()));
                    } else {
                        let _ = ui.button("Filter");
                    }
                });
            });
        }
        assert_eq!(fields.len(), 2, "{fields:?}");
        for (block, w) in &fields {
            assert!(*w >= 150.0, "{block:?}: {w}");
        }
    }
}
