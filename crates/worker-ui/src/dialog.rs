//! Dialog windows.
//!
//! - [`Dialog`]: the frame of a dialog window. Its width is fixed, its height is the content's; the
//!   body scrolls only when the app window is too small for it, under an optional header that
//!   does not scroll ([`Dialog::show_with_header`]). The left and right margins are the same,
//!   and the bottom row holds `[Cancel]` `[primary]` at the right; Escape is `[Cancel]`. The
//!   title is egui's own window title. A dialog whose changes apply at once (e.g. settings) has
//!   no bottom row ([`Dialog::show_plain`]): the close button of the title bar and Escape close
//!   it. A window that has to scroll its body leaves the same room above and below it, and a
//!   window keeps that margin on all sides when the app window gets smaller.
//! - [`confirm`]: a modal question before an action that loses the user's data: the text, then
//!   `[Cancel]` `[primary]`. Escape and a click outside it cancel.
//!
//! Toasts ([`crate::toast::Toasts::show`]) drawn after these windows in the same pass keep clear
//! of them; where there is no room, they keep clear of the windows' bottom rows first.
//!
//! Texts are arguments; the crate holds no wording.

use std::hash::Hash;

use egui::{
    Align, Context, Id, Key, Layout, Modifiers, Pos2, Rect, Response, RichText, Ui, WidgetText,
    vec2,
};

use crate::icons::{Glyph, ICON_SMALL, IconGlyph, icon_label};
use crate::widgets::primary_button;

/// Width of a confirmation window's content.
pub const CONFIRM_WIDTH: f32 = 360.0;
/// Room kept free above and below a dialog whose body has to scroll (a small app window).
pub const DIALOG_SCREEN_MARGIN: f32 = 12.0;
/// A dialog's height besides its body (title bar, margins, bottom row) until it is measured.
const CHROME_GUESS: f32 = 200.0;
/// The least height of a dialog's body, however small the app window.
const BODY_MIN_H: f32 = 60.0;

/// What the user answered in a dialog or a confirmation window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The primary button.
    Primary,
    /// `[Cancel]`, the close button of the title bar, Escape, or (in a confirmation window) a
    /// click outside it.
    Cancel,
}

/// A row of buttons at the right of the room, the first one added rightmost: add the primary
/// button, then `[Cancel]`, to get `[Cancel]` `[primary]`. Only one row high.
pub fn right_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), add)
            .inner
    })
    .inner
}

// ---------------------------------------------------------------------------------------------
// Confirmation window
// ---------------------------------------------------------------------------------------------

/// The texts of a confirmation window, in the product's language.
#[derive(Clone, Copy, Debug)]
pub struct ConfirmTexts<'a> {
    /// The question's title, in the heading size (e.g. "Restart as administrator").
    pub title: &'a str,
    /// What will happen (e.g. "3 tabs and their logs will be closed. Continue?").
    pub text: &'a str,
    /// The primary button (e.g. "Restart").
    pub primary: &'a str,
    pub cancel: &'a str,
}

/// What [`confirm`] drew and what the user answered.
#[derive(Clone, Copy, Debug)]
pub struct Confirm {
    /// `Some` in the frame the user answered; the caller then stops showing the window.
    pub answer: Option<Answer>,
    /// The window.
    pub window: Rect,
    /// The text.
    pub text: Rect,
    pub primary: Rect,
    pub cancel: Rect,
}

/// Which button of a confirmation window has the keyboard focus when it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConfirmFocus {
    /// No button: Enter does nothing until the user moves the focus ([`confirm`]).
    #[default]
    None,
    /// `[Cancel]`, so Enter or Space answers [`Answer::Cancel`]: for a question whose primary
    /// action cannot be undone (clearing, deleting, disconnecting).
    Cancel,
}

/// A modal confirmation window over the app: the title, the text (wrapped to
/// [`CONFIRM_WIDTH`]), then `[Cancel]` `[primary]` at the right. Escape and a click outside the
/// window are [`Answer::Cancel`]. Call it every frame while the question is open.
pub fn confirm(
    ctx: &Context,
    id_salt: impl Hash + std::fmt::Debug,
    texts: &ConfirmTexts<'_>,
) -> Confirm {
    confirm_with_focus(ctx, id_salt, texts, ConfirmFocus::None)
}

/// [`confirm`], with `focus` given the keyboard focus while no widget has it (so from the frame
/// the window opens; the user can still move the focus with Tab).
pub fn confirm_with_focus(
    ctx: &Context,
    id_salt: impl Hash + std::fmt::Debug,
    texts: &ConfirmTexts<'_>,
    focus: ConfirmFocus,
) -> Confirm {
    let modal = egui::Modal::new(Id::unique(("worker-ui-confirm", id_salt))).show(ctx, |ui| {
        ui.set_width(CONFIRM_WIDTH);
        ui.label(RichText::new(texts.title).heading());
        ui.add_space(6.0);
        let text = ui.add(egui::Label::new(texts.text).wrap()).rect;
        ui.add_space(10.0);
        let (primary, cancel) = right_row(ui, |ui| {
            let primary = primary_button(ui, None, texts.primary);
            let cancel = ui.button(texts.cancel);
            if focus == ConfirmFocus::Cancel && ui.memory(|m| m.focused().is_none()) {
                cancel.request_focus();
            }
            (primary, cancel)
        });
        (text, primary, cancel)
    });
    let (text, primary, cancel) = &modal.inner;
    note_window(ctx, modal.response.rect);
    let answer = if primary.clicked() {
        Some(Answer::Primary)
    } else if cancel.clicked() || modal.should_close() {
        Some(Answer::Cancel)
    } else {
        None
    };
    Confirm {
        answer,
        window: modal.response.rect,
        text: *text,
        primary: primary.rect,
        cancel: cancel.rect,
    }
}

// ---------------------------------------------------------------------------------------------
// Dialog frame
// ---------------------------------------------------------------------------------------------

/// The buttons of a dialog's bottom row. Build it with [`DialogButtons::new`] and the setters.
#[derive(Clone, Copy, Debug)]
pub struct DialogButtons<'a> {
    pub primary: &'a str,
    pub cancel: &'a str,
    /// An icon before the primary button's text, as its glyph ([`IconGlyph::glyph`]).
    pub icon: Option<char>,
    /// Why the primary action cannot be done now: the primary button is then disabled, with this
    /// as its tooltip.
    pub blocked: Option<&'a str>,
    /// A line of small, weak text at the left of the bottom row. It wraps when the room is
    /// narrow, and never moves the buttons.
    pub note: Option<&'a str>,
    /// The tooltip of the primary button while it is not blocked (when it is, `blocked` is the
    /// tooltip).
    pub tooltip: Option<&'a str>,
}

impl<'a> DialogButtons<'a> {
    pub fn new(primary: &'a str, cancel: &'a str) -> Self {
        DialogButtons {
            primary,
            cancel,
            icon: None,
            blocked: None,
            note: None,
            tooltip: None,
        }
    }

    pub fn icon(mut self, icon: impl IconGlyph) -> Self {
        self.icon = Some(icon.glyph());
        self
    }

    pub fn blocked(mut self, why: Option<&'a str>) -> Self {
        self.blocked = why;
        self
    }

    /// A line of small, weak text at the left of the bottom row ([`DialogButtons::note`] field).
    pub fn note(mut self, note: Option<&'a str>) -> Self {
        self.note = note;
        self
    }

    /// The tooltip of the primary button while it is not blocked.
    pub fn tooltip(mut self, tooltip: Option<&'a str>) -> Self {
        self.tooltip = tooltip;
        self
    }
}

/// What a [`Dialog`] drew, in screen coordinates.
pub struct DialogResponse<R> {
    /// What the content returned.
    pub inner: R,
    /// `Some` in the frame the user answered; the dialog has then closed itself (`open` is
    /// false).
    pub answer: Option<Answer>,
    /// The whole window.
    pub window: Rect,
    /// The visible part of the body (the part that scrolls).
    pub body: Rect,
    /// Whether the body is taller than the room it has (the app window is too small).
    pub scrolls: bool,
    pub primary: Rect,
    pub cancel: Rect,
}

/// What a [`Dialog`] without buttons drew ([`Dialog::show_plain`]), in screen coordinates.
pub struct PlainDialogResponse<R> {
    /// What the content returned.
    pub inner: R,
    /// True in the frame the user closed the dialog (the close button of the title bar or
    /// Escape); the dialog has then closed itself (`open` is false).
    pub closed: bool,
    /// The whole window.
    pub window: Rect,
    /// The visible part of the body (the part that scrolls).
    pub body: Rect,
    /// Whether the body is taller than the room it has (the app window is too small).
    pub scrolls: bool,
}

/// What [`Dialog::frame`] drew: the bottom row's buttons when it has one.
struct Shown<R> {
    inner: R,
    window: Rect,
    body: Rect,
    scrolls: bool,
    /// `[primary]` and `[Cancel]`.
    buttons: Option<(Response, Response)>,
    /// The close button of the title bar, or Escape.
    closed: bool,
}

/// The frame of a dialog window. Build it with [`Dialog::new`], then call [`Dialog::show`] (or,
/// without a bottom row, [`Dialog::show_plain`]) every frame.
#[derive(Clone, Copy, Debug)]
pub struct Dialog<'a> {
    id: Id,
    title: &'a str,
    width: f32,
}

impl<'a> Dialog<'a> {
    /// A dialog titled `title` whose content is `width` wide, whatever the content (kind, language).
    pub fn new(id_salt: impl Hash + std::fmt::Debug, title: &'a str, width: f32) -> Self {
        Dialog {
            id: Id::unique(("worker-ui-dialog", id_salt)),
            title,
            width,
        }
    }

    /// The window's id (egui keeps its place and size under it).
    pub fn id(&self) -> Id {
        self.id
    }

    /// Shows the dialog while `open`: the body (scrolling only when the app window is too small
    /// for it), then `[Cancel]` `[primary]` at the right of the bottom row. `[Cancel]`, the close
    /// button of the title bar, Escape and the primary button close it (`open` becomes false)
    /// and say which in [`DialogResponse::answer`] (Escape as `[Cancel]`). Escape does so only
    /// when no popup (such as a combo box's list) is open, as it closes that first, and no modal
    /// window (such as a [`confirm`]) is open over the dialog. `None` while closed.
    ///
    /// The window opens in the middle of the app window. While it is open its top edge stays
    /// where it is as long as the content fits below it: its height follows the content, growing
    /// down. When the content wants more than the room down to the margin at the bottom of the
    /// app window, the window moves up as far as it has to, and stays there when the content
    /// gets shorter again. Only content taller than the app window leaves (with
    /// [`DIALOG_SCREEN_MARGIN`] free on all four sides) makes the body scroll (the buttons stay
    /// in view). An app window that gets smaller moves it in the same way.
    pub fn show<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        buttons: &DialogButtons<'_>,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> Option<DialogResponse<R>> {
        self.show_with_header(ctx, open, buttons, |ui, body| body.show(ui, add_body))
    }

    /// [`Dialog::show`] with a header that does not scroll: `add` draws the header (e.g. a
    /// choice of kind) in `ui`, then calls [`DialogBody::show`] once for the body under it.
    /// Only the body scrolls when the app window is too small; the header stays where it is. One
    /// closure draws both, so they can share what they change.
    pub fn show_with_header<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        buttons: &DialogButtons<'_>,
        add: impl FnOnce(&mut Ui, &mut DialogBody) -> R,
    ) -> Option<DialogResponse<R>> {
        let shown = self.frame(ctx, open, Some(buttons), add)?;
        let (primary, cancel) = shown.buttons.expect("a bottom row");
        let answer = if primary.clicked() {
            Some(Answer::Primary)
        } else if cancel.clicked() || shown.closed {
            Some(Answer::Cancel)
        } else {
            None
        };
        if answer.is_some() {
            self.close(ctx, open);
        }
        Some(DialogResponse {
            inner: shown.inner,
            answer,
            window: shown.window,
            body: shown.body,
            scrolls: shown.scrolls,
            primary: primary.rect,
            cancel: cancel.rect,
        })
    }

    /// Shows the dialog while `open`, without a bottom row: for a dialog whose changes apply at
    /// once. Otherwise as [`Dialog::show`]: the same width, height and margins. The close button
    /// of the title bar and Escape close it (`open` becomes false) and say so in
    /// [`PlainDialogResponse::closed`]; Escape only as in [`Dialog::show`]. `None` while
    /// closed.
    pub fn show_plain<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> Option<PlainDialogResponse<R>> {
        self.show_plain_with_header(ctx, open, |ui, body| body.show(ui, add_body))
    }

    /// [`Dialog::show_plain`] with a header that does not scroll, as in
    /// [`Dialog::show_with_header`].
    pub fn show_plain_with_header<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        add: impl FnOnce(&mut Ui, &mut DialogBody) -> R,
    ) -> Option<PlainDialogResponse<R>> {
        let shown = self.frame(ctx, open, None, add)?;
        if shown.closed {
            self.close(ctx, open);
        }
        Some(PlainDialogResponse {
            inner: shown.inner,
            closed: shown.closed,
            window: shown.window,
            body: shown.body,
            scrolls: shown.scrolls,
        })
    }

    /// Closes the dialog: the next opening starts in the middle of the app window again.
    fn close(&self, ctx: &Context, open: &mut bool) {
        *open = false;
        ctx.data_mut(|d| d.remove::<Pos2>(self.id.with("left_top")));
    }

    /// The window, with a bottom row of `buttons` when there are some.
    fn frame<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        buttons: Option<&DialogButtons<'_>>,
        add: impl FnOnce(&mut Ui, &mut DialogBody) -> R,
    ) -> Option<Shown<R>> {
        let place_id = self.id.with("left_top");
        if !*open {
            ctx.data_mut(|d| d.remove::<Pos2>(place_id));
            return None;
        }
        // The middle is right only when it was computed from the window's real size: the size
        // egui remembers (from its first pass) must still be the size the window has now.
        let size_before = egui::AreaState::load(ctx, self.id).and_then(|s| s.size);
        let left_top: Option<Pos2> = ctx.data(|d| d.get_temp(place_id));
        // The window's parts besides the body were measured in the last frame.
        let chrome_id = self.id.with("chrome");
        let chrome: f32 = ctx.data(|d| d.get_temp(chrome_id)).unwrap_or(CHROME_GUESS);
        // The height the window wanted in the last frame: its parts besides the body and the
        // whole body (also the part that had to scroll).
        let wanted_id = self.id.with("wanted");
        let wanted: f32 = ctx.data(|d| d.get_temp(wanted_id)).unwrap_or(0.0);
        let screen = ctx.content_rect();

        // Escape closes the dialog (as [Cancel] when it has buttons), unless it closes an open
        // popup first, or a modal window (such as a confirmation) is open over it.
        let popup_open = egui::Popup::is_any_open(ctx);
        let modal_open = ctx.memory(|m| m.top_modal_layer()).is_some();
        // egui takes a window's least and most width as its outer width (frame margins and
        // border included), while the content is `self.width` wide. Given the content's width,
        // the title bar (as wide as the room egui gives) was shorter than the window by the
        // margins (14 points with egui's margins). Give the outer width the content needs, so
        // the room, the title bar and the content agree.
        //
        // A body that scrolls gets the scroll bar's room on top of the content's width (the
        // content keeps its width, and a form as wide as the dialog still fits): the window is
        // that much wider while the body scrolls, and the title bar with it. Whether it scrolls
        // was measured in the last frame.
        let scrolled_id = self.id.with("scrolled");
        let scrolled: bool = ctx.data(|d| d.get_temp(scrolled_id)).unwrap_or(false);
        let content_width = self.width
            + if scrolled {
                ctx.global_style().spacing.scroll.allocated_width()
            } else {
                0.0
            };
        let outer_width = content_width
            + egui::Frame::window(&ctx.global_style())
                .total_margin()
                .sum()
                .x;
        // Once the window has a place, its top stays there while the content fits below it. When
        // the content wants more room than is left down to the margin, the window moves up as
        // far as it has to (no further than the margin at the top), and stays there when the
        // content gets shorter again. A smaller app window moves it in too. The new place is
        // kept. Only a window that wants more than the app window leaves (all four margins) has
        // a body that scrolls. Before it has a place the window is in the middle, and the body
        // may be as tall as the app window leaves room for.
        let left_top = left_top.map(|pos| {
            let moved = kept_place(pos, vec2(outer_width, wanted), screen);
            if moved != pos {
                ctx.data_mut(|d| d.insert_temp(place_id, moved));
            }
            moved
        });
        let room = match left_top {
            Some(pos) => screen.bottom() - DIALOG_SCREEN_MARGIN - pos.y,
            None => screen.height() - 2.0 * DIALOG_SCREEN_MARGIN,
        };
        let body_max_h = (room - chrome).max(BODY_MIN_H);
        let mut keep_open = true;
        let window = egui::Window::new(self.title)
            .id(self.id)
            .open(&mut keep_open)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .min_width(outer_width)
            .max_width(outer_width)
            // egui first gives a window the room of its default size (420 high) and then only
            // what its content took. A body that scrolls takes no more than it is given, so
            // without a bottom row under it the window would stay that high: give it the app
            // window's height to start with (the window is still as tall as its content).
            .default_height(screen.height());
        let window = match left_top {
            Some(pos) => window.current_pos(pos),
            None => window.anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]),
        };
        let shown = window.show(ctx, |ui| {
            ui.set_width(content_width);
            let mut body = DialogBody {
                max_height: body_max_h,
                drawn: None,
            };
            let inner = add(ui, &mut body);
            let (shown, scrolls, content_h) = body.drawn.unwrap_or_else(|| {
                (
                    Rect::from_min_size(ui.cursor().min, vec2(0.0, 0.0)),
                    false,
                    0.0,
                )
            });
            let row = buttons.map(|buttons| {
                ui.add_space(8.0);
                right_row(ui, |ui| {
                    let text: WidgetText = match buttons.icon {
                        Some(icon) => {
                            icon_label(ui, Glyph(icon), ICON_SMALL, buttons.primary).into()
                        }
                        None => buttons.primary.into(),
                    };
                    let mut primary = primary_button(ui, buttons.blocked, text);
                    if buttons.blocked.is_none()
                        && let Some(tip) = buttons.tooltip
                    {
                        primary = primary.on_hover_text(tip);
                    }
                    let cancel = ui.button(buttons.cancel);
                    if let Some(note) = buttons.note {
                        // What is left at the left of the buttons: the note wraps in it.
                        let room = ui.available_width().max(0.0);
                        ui.allocate_ui_with_layout(
                            vec2(room, cancel.rect.height()),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add(egui::Label::new(RichText::new(note).small().weak()).wrap());
                            },
                        );
                    }
                    (primary, cancel)
                })
            });
            (inner, shown, scrolls, content_h, row)
        });
        let shown = shown?;
        let window_rect = shown.response.rect;
        note_window(ctx, window_rect);
        let (inner, body, scrolls, content_h, row) = shown.inner?;
        let chrome = (window_rect.height() - body.height()).max(0.0);
        let wants = chrome + content_h.max(body.height());
        if (wants - wanted).abs() > 0.5 {
            // The place follows next frame.
            ctx.request_repaint();
        }
        ctx.data_mut(|d| {
            d.insert_temp(chrome_id, chrome);
            d.insert_temp(wanted_id, wants);
            d.insert_temp(scrolled_id, scrolls);
        });
        if left_top.is_none()
            && let Some(before) = size_before
            && (window_rect.size() - before).length() < 0.5
        {
            ctx.data_mut(|d| d.insert_temp(place_id, window_rect.min));
        }
        let escape = !popup_open
            && !modal_open
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        Some(Shown {
            inner,
            window: window_rect,
            body,
            scrolls,
            buttons: row,
            closed: !keep_open || escape,
        })
    }
}

/// The dialog and confirmation windows drawn in one pass, for the toasts.
#[derive(Clone, Debug, Default)]
struct DrawnWindows {
    /// The pass ([`Context::cumulative_pass_nr`]) they were drawn in.
    pass: u64,
    rects: Vec<Rect>,
}

fn drawn_windows_id() -> Id {
    Id::unique("worker-ui-drawn-dialogs")
}

/// Notes a dialog or confirmation window drawn in this pass at `rect`, for the toasts.
fn note_window(ctx: &Context, rect: Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let drawn = d.get_temp_mut_or_default::<DrawnWindows>(drawn_windows_id());
        if drawn.pass != pass {
            drawn.pass = pass;
            drawn.rects.clear();
        }
        drawn.rects.push(rect);
    });
}

/// The dialog and confirmation windows drawn so far in this pass (none once they close).
pub(crate) fn drawn_windows(ctx: &Context) -> Vec<Rect> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<DrawnWindows>(drawn_windows_id()))
        .filter(|drawn| drawn.pass == pass)
        .map(|drawn| drawn.rects)
        .unwrap_or_default()
}

/// Where a dialog window kept at `place` (its left top) in `screen` goes when it wants to be
/// `size` big (the height its content wants): `place`, unless the window would then reach into
/// the margin ([`DIALOG_SCREEN_MARGIN`]) at an edge of the app window; then moved in as far as
/// it has to, but not into the margin at the other side. A window that grows or that a smaller
/// app window moves in thus keeps the margin on all four sides, and its top moves only when it
/// has to.
fn kept_place(place: Pos2, size: egui::Vec2, screen: Rect) -> Pos2 {
    let along = |at: f32, len: f32, start: f32, end: f32| {
        let len = len.min(end - start - 2.0 * DIALOG_SCREEN_MARGIN);
        let (first, last) = (start + DIALOG_SCREEN_MARGIN, end - DIALOG_SCREEN_MARGIN);
        if at + len > last {
            (last - len).max(first)
        } else {
            at.max(first)
        }
    };
    Pos2::new(
        along(place.x, size.x, screen.left(), screen.right()),
        along(place.y, size.y, screen.top(), screen.bottom()),
    )
}

/// The body of a dialog drawn with [`Dialog::show_with_header`]: the part under the header that
/// scrolls when the app window is too small for the whole dialog.
pub struct DialogBody {
    max_height: f32,
    /// The visible part of the body, whether it scrolls and the height of its content, once
    /// drawn.
    drawn: Option<(Rect, bool, f32)>,
}

impl DialogBody {
    /// Draws the body, as tall as its content up to the room the app window leaves. Call it
    /// once, after the header.
    pub fn show<R>(&mut self, ui: &mut Ui, add_body: impl FnOnce(&mut Ui) -> R) -> R {
        let body = egui::ScrollArea::vertical()
            .id_salt("body")
            .max_height(self.max_height)
            .auto_shrink([false, true])
            .show(ui, add_body);
        // The room the body had, and the part its content takes: the window is measured with
        // what the body really holds.
        let room = body.inner_rect;
        let shown = vec2(room.width(), room.height().min(body.content_size.y));
        let scrolls = body.content_size.y > room.height() + 0.5;
        self.drawn = Some((
            Rect::from_min_size(room.min, shown),
            scrolls,
            body.content_size.y,
        ));
        body.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::Icon;
    use crate::theme::{self, TEST_ACCENT, TEXT_HEADING};
    use egui::{Event, Modifiers, PointerButton, ThemePreference, pos2};

    fn ctx() -> Context {
        let ctx = Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, ThemePreference::Light, TEST_ACCENT);
        ctx
    }

    fn input(size: (f32, f32), events: Vec<Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1))),
            events,
            ..Default::default()
        }
    }

    fn click(at: Pos2) -> [Vec<Event>; 2] {
        [true, false].map(|pressed| {
            vec![
                Event::PointerMoved(at),
                Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        })
    }

    /// What the content of a test dialog drew: its header, when it has one, and the content of
    /// its body (which moves when the body scrolls).
    #[derive(Clone, Copy, Debug)]
    struct Drawn {
        header: Option<Rect>,
        body: Rect,
    }

    /// One pass of a dialog titled `title`, 420 wide, in an app window of `size`. With
    /// `header`, a header that does not scroll (a label and a full-width strip) comes first
    /// ([`Dialog::show_with_header`]); without, the dialog is drawn with [`Dialog::show`].
    /// Without `buttons` the dialog has no bottom row ([`Dialog::show_plain`],
    /// [`Dialog::show_plain_with_header`]): its closing is then [`Answer::Cancel`], and
    /// `primary` and `cancel` are [`Rect::NOTHING`].
    #[allow(clippy::too_many_arguments)]
    fn frame(
        ctx: &Context,
        size: (f32, f32),
        title: &str,
        header: bool,
        buttons: bool,
        open: &mut bool,
        events: Vec<Event>,
        body: &dyn Fn(&mut Ui),
    ) -> (Option<DialogResponse<Drawn>>, egui::FullOutput) {
        let mut got = None;
        let mut out = ctx.run_ui(input(size, events), |ui| {
            let row = DialogButtons::new("Open", "Cancel").icon(Icon::FolderOpen);
            let dialog = Dialog::new("test", title, 420.0);
            let add_body = |ui: &mut Ui| {
                body(ui);
                ui.min_rect()
            };
            let with_header = |ui: &mut Ui, part: &mut DialogBody| {
                let top = ui.cursor().min;
                ui.label("Kind");
                let w = ui.available_width();
                let (_, strip) = ui.allocate_space(vec2(w, 20.0));
                let header = Rect::from_min_max(top, strip.max);
                let body = part.show(ui, add_body);
                Drawn {
                    header: Some(header),
                    body,
                }
            };
            let without_header = |r: DialogResponse<Rect>| DialogResponse {
                inner: Drawn {
                    header: None,
                    body: r.inner,
                },
                answer: r.answer,
                window: r.window,
                body: r.body,
                scrolls: r.scrolls,
                primary: r.primary,
                cancel: r.cancel,
            };
            let plain = |r: PlainDialogResponse<Drawn>| DialogResponse {
                inner: r.inner,
                answer: r.closed.then_some(Answer::Cancel),
                window: r.window,
                body: r.body,
                scrolls: r.scrolls,
                primary: Rect::NOTHING,
                cancel: Rect::NOTHING,
            };
            let ctx = ui.ctx();
            got = match (header, buttons) {
                (true, true) => dialog.show_with_header(ctx, open, &row, with_header),
                (false, true) => dialog.show(ctx, open, &row, add_body).map(without_header),
                (true, false) => dialog
                    .show_plain_with_header(ctx, open, with_header)
                    .map(plain),
                (false, false) => dialog
                    .show_plain(ctx, open, |ui| Drawn {
                        header: None,
                        body: add_body(ui),
                    })
                    .map(plain),
            };
        });
        out.textures_delta.clear();
        (got, out)
    }

    /// Enough passes for the window to measure itself, settle and fade in.
    fn settled(
        ctx: &Context,
        size: (f32, f32),
        title: &str,
        header: bool,
        buttons: bool,
        body: &dyn Fn(&mut Ui),
    ) -> (DialogResponse<Drawn>, egui::FullOutput) {
        let mut open = true;
        let mut last = None;
        for _ in 0..12 {
            last = Some(frame(
                ctx,
                size,
                title,
                header,
                buttons,
                &mut open,
                Vec::new(),
                body,
            ));
        }
        let (r, out) = last.unwrap();
        (r.expect("open"), out)
    }

    fn lines(n: usize) -> impl Fn(&mut Ui) {
        move |ui: &mut Ui| {
            for i in 0..n {
                ui.label(format!("Line {i}"));
            }
        }
    }

    /// `[Cancel]` `[primary]` at the right of the bottom row, the primary button filled with the
    /// accent; `[Cancel]` closes the dialog and says so, the primary button too. With or without a
    /// header.
    #[test]
    fn cancel_then_primary_at_the_right() {
        for header in [false, true] {
            cancel_then_primary_with(header);
        }
    }

    fn cancel_then_primary_with(header: bool) {
        let ctx = ctx();
        let size = (1100.0, 720.0);
        let (l, out) = settled(&ctx, size, "New session", header, true, &lines(3));
        let (window, primary, cancel) = (l.window, l.primary, l.cancel);
        assert!(cancel.right() <= primary.left(), "cancel, then primary");
        assert!(
            (primary.center().y - cancel.center().y).abs() < 1.0,
            "one row"
        );
        assert!(
            window.right() - primary.right() < 12.0,
            "at the right: {primary:?} {window:?}"
        );
        assert!(primary.top() > l.body.bottom(), "under the body");
        let accent = theme::palette(&ctx.style_of(egui::Theme::Light).visuals, TEST_ACCENT);
        fn filled(s: &egui::Shape, fill: egui::Color32, at: Rect) -> bool {
            match s {
                egui::Shape::Vec(v) => v.iter().any(|s| filled(s, fill, at)),
                egui::Shape::Rect(r) => r.fill == fill && r.rect.intersects(at),
                _ => false,
            }
        }
        let filled = out
            .shapes
            .iter()
            .any(|c| filled(&c.shape, accent.accent_fill, primary));
        assert!(filled, "the primary button is filled with the accent");

        for (button, answer) in [(cancel, Answer::Cancel), (primary, Answer::Primary)] {
            let mut open = true;
            let mut answers = Vec::new();
            for events in click(button.center()) {
                let (r, _) = frame(
                    &ctx,
                    size,
                    "New session",
                    header,
                    true,
                    &mut open,
                    events,
                    &lines(3),
                );
                answers.extend(r.and_then(|r| r.answer));
            }
            assert_eq!(answers, [answer]);
            assert!(!open, "{answer:?} closes the dialog");
            // Open again for the next button.
            let _ = settled(&ctx, size, "New session", header, true, &lines(3));
        }
    }

    /// The margin between the window's left edge and the content equals the one between the
    /// content's right end and the window's right edge, with a short and a long title, with or
    /// without a header, with or without the bottom row.
    #[test]
    fn side_margins_are_equal() {
        let ctx = ctx();
        for buttons in [true, false] {
            for (title, header) in [
                ("Settings", false),
                (
                    "A rather long title for a dialog window of this width",
                    false,
                ),
                ("Settings", true),
            ] {
                side_margins_with(&ctx, title, header, buttons);
            }
        }
    }

    fn side_margins_with(ctx: &Context, title: &str, header: bool, buttons: bool) {
        let full = |ui: &mut Ui| {
            ui.label("Theme");
            let w = ui.available_width();
            let _ = ui.allocate_space(vec2(w, 4.0));
        };
        let (l, _) = settled(ctx, (1100.0, 720.0), title, header, buttons, &full);
        let left = l.inner.body.left() - l.window.left();
        let right_body = l.window.right() - l.inner.body.right();
        if let Some(h) = l.inner.header {
            assert!((h.left() - l.inner.body.left()).abs() < 0.5, "{h:?}");
            assert!((l.window.right() - h.right() - left).abs() < 0.5, "{h:?}");
        }
        assert!(left > 0.0, "{title}: {left}");
        assert!(
            (left - right_body).abs() < 0.5,
            "{title}: {left} vs {right_body}"
        );
        if buttons {
            let right_buttons = l.window.right() - l.primary.right();
            assert!(
                (left - right_buttons).abs() < 0.5,
                "{title}: {left} vs {right_buttons}"
            );
        }
    }

    /// The title bar's background spans the window: its left and right ends are the window
    /// frame's (the shape with the window's fill and border), with or without a header, with or
    /// without the bottom row, with a Korean and an English title.
    #[test]
    fn the_title_bar_spans_the_window() {
        let ctx = ctx();
        let visuals = ctx.style_of(egui::Theme::Light).visuals.clone();
        let (frame_fill, bar_fill) = (visuals.window_fill(), visuals.widgets.open.weak_bg_fill);
        assert_ne!(
            frame_fill, bar_fill,
            "the title bar is told apart by its fill"
        );
        fn rects(s: &egui::Shape, fill: egui::Color32, out: &mut Vec<Rect>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| rects(s, fill, out)),
                egui::Shape::Rect(r) if r.fill == fill => out.push(r.rect),
                _ => {}
            }
        }
        for buttons in [true, false] {
            for header in [false, true] {
                for title in ["새 세션", "New session"] {
                    let (l, out) =
                        settled(&ctx, (1100.0, 720.0), title, header, buttons, &lines(3));
                    let (mut frames, mut bars) = (Vec::new(), Vec::new());
                    for c in &out.shapes {
                        rects(&c.shape, frame_fill, &mut frames);
                        rects(&c.shape, bar_fill, &mut bars);
                    }
                    let case = format!("{title:?} header {header} buttons {buttons}");
                    // The window frame: the largest shape with the window's fill.
                    let frame = frames
                        .into_iter()
                        .filter(|r| l.window.expand(0.5).contains_rect(*r))
                        .max_by(|a, b| a.area().total_cmp(&b.area()))
                        .unwrap_or_else(|| panic!("{case}: window frame"));
                    // The title bar: the shape with the title bar's fill at the top of the frame.
                    let bar = bars
                        .into_iter()
                        .find(|r| (r.top() - frame.top()).abs() < 0.5)
                        .unwrap_or_else(|| panic!("{case}: title bar in {frame:?}"));
                    assert!(
                        (bar.left() - frame.left()).abs() < 0.5
                            && (bar.right() - frame.right()).abs() < 0.5,
                        "{case}: title bar {bar:?}, frame {frame:?}"
                    );
                }
            }
        }
    }

    /// A body that scrolls in a small app window, filled by a [`FormGrid`] as wide as the dialog
    /// (a product session form): the scroll bar takes its room, the content does not shrink, and
    /// the title bar still spans the window frame (it used to end short of the frame by the scroll
    /// bar's width).
    #[test]
    fn the_title_bar_spans_the_window_when_a_fixed_width_body_scrolls() {
        let ctx = ctx();
        let visuals = ctx.style_of(egui::Theme::Light).visuals.clone();
        let (frame_fill, bar_fill) = (visuals.window_fill(), visuals.widgets.open.weak_bg_fill);
        fn rects(s: &egui::Shape, fill: egui::Color32, out: &mut Vec<Rect>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| rects(s, fill, out)),
                egui::Shape::Rect(r) if r.fill == fill => out.push(r.rect),
                _ => {}
            }
        }
        let form = |ui: &mut Ui| {
            let label_w = crate::widgets::FormGrid::label_width_for(ui, &["Name"]);
            let offset = label_w + ui.spacing().item_spacing.x;
            // As wide as the dialog (420), whatever room the body leaves.
            let grid = crate::widgets::FormGrid::new(label_w, 420.0 - offset);
            for i in 0..40 {
                let mut v = format!("Field {i}");
                grid.row(ui, "Name", None, None, |ui| {
                    crate::widgets::text_input(ui, &mut v, "", false)
                });
            }
        };
        for buttons in [true, false] {
            for header in [false, true] {
                let (l, out) = settled(
                    &ctx,
                    (1200.0, 600.0),
                    "Edit session",
                    header,
                    buttons,
                    &form,
                );
                let case = format!("header {header} buttons {buttons}");
                assert!(l.scrolls, "{case}: the body scrolls");
                let (mut frames, mut bars) = (Vec::new(), Vec::new());
                for c in &out.shapes {
                    rects(&c.shape, frame_fill, &mut frames);
                    rects(&c.shape, bar_fill, &mut bars);
                }
                let frame = frames
                    .into_iter()
                    .filter(|r| l.window.expand(0.5).contains_rect(*r))
                    .max_by(|a, b| a.area().total_cmp(&b.area()))
                    .unwrap_or_else(|| panic!("{case}: window frame"));
                let bar = bars
                    .into_iter()
                    .find(|r| (r.top() - frame.top()).abs() < 0.5)
                    .unwrap_or_else(|| panic!("{case}: title bar in {frame:?}"));
                assert!(
                    (bar.left() - frame.left()).abs() < 0.5
                        && (bar.right() - frame.right()).abs() < 0.5,
                    "{case}: title bar {bar:?}, frame {frame:?}"
                );
            }
        }
    }

    /// The window is as tall as its content: no scrolling body in a large app window, and a
    /// longer content makes the window taller by just as much. Only a small app window makes the
    /// body scroll, and then the window and its buttons stay on the screen. With or without a
    /// header, with or without the bottom row.
    #[test]
    fn height_is_the_content() {
        for buttons in [true, false] {
            for header in [false, true] {
                height_is_the_content_with(header, buttons);
            }
        }
    }

    fn height_is_the_content_with(header: bool, buttons: bool) {
        let ctx = ctx();
        let size = (1100.0, 720.0);
        let (short, _) = settled(&ctx, size, "New session", header, buttons, &lines(2));
        let (long, _) = settled(&ctx, size, "New session", header, buttons, &lines(8));
        for l in [&short, &long] {
            assert!(!l.scrolls, "{:?}", l.window);
            assert!(
                (l.body.height() - l.inner.body.height()).abs() < 0.5,
                "the body is as tall as what it holds: {:?} {:?}",
                l.body,
                l.inner
            );
        }
        let grew = long.window.height() - short.window.height();
        let content = long.inner.body.height() - short.inner.body.height();
        assert!(content > 50.0, "{content}");
        assert!((grew - content).abs() < 0.5, "{grew} vs {content}");

        let small = (720.0, 480.0);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(small.0, small.1));
        let (l, _) = settled(&ctx, small, "New session", header, buttons, &lines(40));
        assert!(l.scrolls, "{:?}", l.window);
        assert!(screen.expand(0.5).contains_rect(l.window), "{:?}", l.window);
        if buttons {
            for r in [l.primary, l.cancel] {
                assert!(
                    l.window.expand(0.5).contains_rect(r),
                    "{r:?} in {:?}",
                    l.window
                );
            }
        }
    }

    /// A dialog whose body scrolls in a small app window leaves the same room above and below
    /// it, with or without a header, with or without the bottom row, in a few small sizes:
    /// whether it opened that tall or grew that tall after opening shorter (it then moved up to
    /// the margin).
    #[test]
    fn a_scrolling_dialog_leaves_the_same_room_above_and_below() {
        for size in [(720.0, 480.0), (800.0, 520.0), (720.0, 400.0)] {
            for buttons in [true, false] {
                for header in [false, true] {
                    for grown in [false, true] {
                        let ctx = ctx();
                        let case = format!("{size:?} header {header} buttons {buttons}");
                        let mut kept = None;
                        if grown {
                            let (short, _) =
                                settled(&ctx, size, "New session", header, buttons, &lines(4));
                            assert!(!short.scrolls, "{case}: {:?}", short.window);
                            kept = Some(short.window.top());
                        }
                        let (l, _) =
                            settled(&ctx, size, "New session", header, buttons, &lines(60));
                        let case = format!("{case} grown {grown}");
                        assert!(l.scrolls, "{case}: {:?}", l.window);
                        let above = l.window.top();
                        let below = size.1 - l.window.bottom();
                        if let Some(top) = kept {
                            assert!(above < top, "{case}: moved up from {top} to {above}");
                        }
                        assert!(above >= DIALOG_SCREEN_MARGIN - 0.5, "{case}: {above}");
                        assert!((above - below).abs() <= 1.0, "{case}: {above} vs {below}");
                    }
                }
            }
        }
    }

    /// Runs `n` frames of a dialog with `row` in an 800x600 app window, the pointer at `hover`
    /// when given, and returns the last response and the text drawn in the last frame.
    fn row_frames(
        ctx: &Context,
        row: &DialogButtons<'_>,
        hover: Option<Pos2>,
        n: usize,
    ) -> (DialogResponse<()>, Vec<(String, Rect)>) {
        let mut open = true;
        let mut last = None;
        for i in 0..n {
            let mut events = Vec::new();
            if let Some(p) = hover {
                events.push(Event::PointerMoved(p));
            }
            let mut raw = input((800.0, 600.0), events);
            raw.time = Some(i as f64 * 0.2);
            let mut out = ctx.run_ui(raw, |ui| {
                last = Dialog::new("note", "Note", 420.0).show(ui.ctx(), &mut open, row, |ui| {
                    ui.label("Body");
                });
            });
            out.textures_delta.clear();
            if i + 1 == n {
                let mut text = Vec::new();
                for clipped in &out.shapes {
                    collect_text(&clipped.shape, &mut text);
                }
                return (last.expect("open"), text);
            }
        }
        unreachable!()
    }

    fn collect_text(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
        match s {
            egui::Shape::Text(t) => out.push((
                t.galley.text().to_owned(),
                Rect::from_min_size(t.pos, t.galley.size()),
            )),
            egui::Shape::Vec(v) => v.iter().for_each(|s| collect_text(s, out)),
            _ => {}
        }
    }

    /// A note sits in the bottom row left of the buttons, in small weak text, and the buttons
    /// are where they are without it, even when it is long enough to wrap.
    #[test]
    fn a_note_sits_left_of_the_buttons_and_moves_none() {
        let plain = DialogButtons::new("Save", "Cancel");
        let long =
            "A rather long note that does not fit in the room left of the buttons, so it wraps";
        for note in ["Saved to the profile", long] {
            let ctx = ctx();
            let (base, _) = row_frames(&ctx, &plain, None, 12);
            let ctx = self::ctx();
            let (with, text) = row_frames(&ctx, &plain.note(Some(note)), None, 12);
            assert_eq!(base.primary.x_range(), with.primary.x_range(), "{note}");
            assert_eq!(base.cancel.x_range(), with.cancel.x_range(), "{note}");
            assert_eq!(base.window.width(), with.window.width(), "{note}");
            let drawn = text.iter().find(|(t, _)| t.starts_with(&note[..10]));
            let (_, at) = drawn.expect("the note is drawn");
            assert!(
                at.right() <= with.cancel.left(),
                "{note}: {at:?} {:?}",
                with.cancel
            );
            assert!(at.left() < with.cancel.left() - 100.0, "{note}: {at:?}");
            if note.len() < 30 {
                assert_eq!(base.primary, with.primary, "{note}");
                assert_eq!(base.cancel, with.cancel, "{note}");
                assert_eq!(base.window.height(), with.window.height(), "{note}");
            } else {
                assert!(at.height() > 20.0, "wrapped: {at:?}");
            }
        }
    }

    /// The primary button's tooltip shows only while it is not blocked; a blocked button shows
    /// the reason.
    #[test]
    fn the_tooltip_of_the_primary_button_shows_only_when_not_blocked() {
        let ctx = || {
            let ctx = ctx();
            ctx.all_styles_mut(|s| {
                s.interaction.tooltip_delay = 0.0;
                s.interaction.show_tooltips_only_when_still = false;
            });
            ctx
        };
        let probe = ctx();
        let (r, _) = row_frames(&probe, &DialogButtons::new("Save", "Cancel"), None, 12);
        let at = r.primary.center();
        let tip = "Saves and closes";
        let open = DialogButtons::new("Save", "Cancel").tooltip(Some(tip));
        let (_, text) = row_frames(&ctx(), &open, Some(at), 12);
        let text: String = text.into_iter().map(|(t, _)| t + "\n").collect();
        assert!(text.contains(tip), "{text:?}");
        let blocked = open.blocked(Some("Name is empty"));
        let (_, text) = row_frames(&ctx(), &blocked, Some(at), 12);
        let text: String = text.into_iter().map(|(t, _)| t + "\n").collect();
        assert!(!text.contains(tip), "{text:?}");
        assert!(text.contains("Name is empty"), "{text:?}");
    }

    /// While a dialog is open its top edge stays where it is as long as the content fits below
    /// it. Content that wants more moves the window up as far as it has to (never into the top
    /// margin), and a shorter content later does not move it back down. The body scrolls only
    /// once the window uses all the room the app window leaves.
    #[test]
    fn an_open_dialog_moves_up_only_as_far_as_its_content_needs() {
        for size in [(720.0, 480.0), (1100.0, 720.0)] {
            for buttons in [true, false] {
                for header in [false, true] {
                    let ctx = ctx();
                    let case = format!("{size:?} header {header} buttons {buttons}");
                    let screen = Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1));
                    let (short, _) = settled(&ctx, size, "New session", header, buttons, &lines(3));
                    let mut top = short.window.top();
                    assert!(!short.scrolls, "{case}");
                    let mut open = true;
                    for n in [4, 8, 20, 60, 5, 60] {
                        let mut last = None;
                        for _ in 0..12 {
                            last = frame(
                                &ctx,
                                size,
                                "New session",
                                header,
                                buttons,
                                &mut open,
                                vec![],
                                &lines(n),
                            )
                            .0;
                        }
                        let l = last.expect("open");
                        let case = format!("{case} lines {n}: {:?}", l.window);
                        // Never down; up only when the bottom margin is reached.
                        assert!(l.window.top() <= top + 0.5, "{case}: top was {top}");
                        let below = size.1 - l.window.bottom();
                        if l.window.top() < top - 0.5 {
                            assert!(
                                (below - DIALOG_SCREEN_MARGIN).abs() < 1.0,
                                "{case}: {below}"
                            );
                        }
                        assert!(l.window.top() >= DIALOG_SCREEN_MARGIN - 0.5, "{case}");
                        assert!(below >= DIALOG_SCREEN_MARGIN - 0.5, "{case}");
                        assert!(screen.expand(0.5).contains_rect(l.window), "{case}");
                        // Scrolls only with the whole room used.
                        if l.scrolls {
                            assert!(
                                (l.window.top() - DIALOG_SCREEN_MARGIN).abs() < 1.0,
                                "{case}"
                            );
                        }
                        if n == 60 {
                            assert!(l.scrolls, "{case}");
                        }
                        if n == 4 {
                            assert!(
                                (l.window.top() - top).abs() < 0.5,
                                "{case}: a little taller stays"
                            );
                        }
                        if buttons {
                            for r in [l.primary, l.cancel] {
                                assert!(l.window.expand(0.5).contains_rect(r), "{case}: {r:?}");
                            }
                        }
                        top = l.window.top();
                    }
                }
            }
        }
    }

    /// A dialog opened in a large app window keeps the margin on all four sides when the app
    /// window is made small: it moves in, at least `DIALOG_SCREEN_MARGIN` from every edge. With or
    /// without a header, with or without the bottom row, short and scrolling.
    #[test]
    fn a_dialog_moved_in_by_a_smaller_app_window_keeps_its_margins() {
        let (large, small) = ((1100.0, 720.0), (720.0, 480.0));
        for buttons in [true, false] {
            for header in [false, true] {
                for n in [3, 60] {
                    let ctx = ctx();
                    let body = lines(n);
                    let (before, _) = settled(&ctx, large, "New session", header, buttons, &body);
                    let mut open = true;
                    let mut last = None;
                    for _ in 0..12 {
                        last = frame(
                            &ctx,
                            small,
                            "New session",
                            header,
                            buttons,
                            &mut open,
                            vec![],
                            &body,
                        )
                        .0;
                    }
                    let w = last.expect("open").window;
                    let case = format!(
                        "header {header} buttons {buttons} lines {n}: {:?} then {w:?}",
                        before.window
                    );
                    let m = DIALOG_SCREEN_MARGIN - 0.5;
                    assert!(w.left() >= m && w.top() >= m, "{case}");
                    assert!(
                        small.0 - w.right() >= m && small.1 - w.bottom() >= m,
                        "{case}"
                    );
                }
            }
        }
    }

    /// The window has the width it was given, whatever its content, title and language, with or
    /// without the bottom row.
    #[test]
    fn width_does_not_follow_the_content() {
        let ctx = ctx();
        let long_en = "A long explanation that wraps over several lines of the dialog, because \
                       it is much wider than the window it is shown in. "
            .repeat(3);
        let long_ko = "대화 창보다 훨씬 긴 설명은 창 폭에서 여러 줄로 이어집니다. ".repeat(6);
        let bodies: [&dyn Fn(&mut Ui); 3] = [
            &|ui: &mut Ui| {
                ui.label("Short");
            },
            &|ui: &mut Ui| {
                ui.add(egui::Label::new(long_en.as_str()).wrap());
            },
            &|ui: &mut Ui| {
                ui.add(egui::Label::new(long_ko.as_str()).wrap());
            },
        ];
        let mut widths = Vec::new();
        for buttons in [true, false] {
            for title in ["New session", "새 세션"] {
                for header in [false, true] {
                    for body in bodies {
                        let (l, _) = settled(&ctx, (1100.0, 720.0), title, header, buttons, body);
                        widths.push(l.window.width());
                    }
                }
            }
        }
        for w in &widths {
            assert!((w - widths[0]).abs() < 0.5, "{widths:?}");
        }
        assert!(widths[0] > 420.0 && widths[0] < 460.0, "{widths:?}");
    }

    /// The title is egui's window title in the heading size, and nothing in the window is
    /// larger.
    #[test]
    fn nothing_larger_than_the_title() {
        let ctx = ctx();
        let body = |ui: &mut Ui| {
            ui.label("Body");
            ui.label(RichText::new("Small").small());
            ui.label(RichText::new("12345").monospace());
        };
        for header in [false, true] {
            nothing_larger_with(&ctx, header, &body);
        }
    }

    fn nothing_larger_with(ctx: &Context, header: bool, body: &dyn Fn(&mut Ui)) {
        let (l, out) = settled(ctx, (1100.0, 720.0), "Settings", header, true, body);
        let mut sizes = Vec::new();
        for c in &out.shapes {
            if let egui::Shape::Text(t) = &c.shape
                && l.window
                    .expand(0.5)
                    .contains_rect(t.galley.rect.translate(t.pos.to_vec2()))
            {
                for s in &t.galley.job.sections {
                    sizes.push((t.galley.text().to_owned(), s.format.font_id.size));
                }
            }
        }
        let title = sizes.iter().find(|(t, _)| t == "Settings").expect("title");
        assert_eq!(title.1, TEXT_HEADING);
        for (text, size) in &sizes {
            assert!(*size <= TEXT_HEADING, "{text:?}: {size}");
        }
        assert!(sizes.len() >= 6, "{sizes:?}");
    }

    /// In a small app window only the body scrolls: the header stays where it is, above the
    /// body, while the body's content moves under the wheel; the window and its buttons stay
    /// put.
    #[test]
    fn the_header_stays_while_the_body_scrolls() {
        let ctx = ctx();
        let small = (720.0, 480.0);
        let (before, _) = settled(&ctx, small, "New session", true, true, &lines(40));
        assert!(before.scrolls, "{:?}", before.window);
        let header = before.inner.header.unwrap();
        assert!(
            before.window.expand(0.5).contains_rect(header),
            "{header:?}"
        );
        assert!(header.bottom() <= before.body.top() + 0.5, "above the body");
        let wheel = vec![
            Event::PointerMoved(before.body.center()),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -120.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            },
        ];
        let mut open = true;
        frame(
            &ctx,
            small,
            "New session",
            true,
            true,
            &mut open,
            wheel,
            &lines(40),
        );
        let (after, _) = settled(&ctx, small, "New session", true, true, &lines(40));
        assert!(
            after.inner.body.top() < before.inner.body.top() - 20.0,
            "the body scrolled: {:?} then {:?}",
            before.inner.body,
            after.inner.body
        );
        let moved = after.inner.header.unwrap();
        assert!(
            (moved.min - header.min).length() < 0.5 && (moved.max - header.max).length() < 0.5,
            "the header stays: {header:?} then {moved:?}"
        );
        assert_eq!(after.window, before.window, "the window stays");
        assert_eq!(after.body, before.body, "the body's room stays");
        for r in [after.primary, after.cancel] {
            assert!(
                after.window.expand(0.5).contains_rect(r),
                "{r:?} in {:?}",
                after.window
            );
        }
    }

    /// Escape closes a dialog without buttons and says so, with or without a header; the next
    /// pass draws nothing.
    #[test]
    fn escape_closes_a_dialog_without_buttons() {
        let escape = Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let size = (1100.0, 720.0);
        for header in [false, true] {
            let ctx = ctx();
            let (l, _) = settled(&ctx, size, "Settings", header, false, &lines(3));
            assert_eq!(l.answer, None, "open until closed");
            let mut open = true;
            let (r, _) = frame(
                &ctx,
                size,
                "Settings",
                header,
                false,
                &mut open,
                vec![escape.clone()],
                &lines(3),
            );
            assert_eq!(r.expect("drawn").answer, Some(Answer::Cancel), "closed");
            assert!(!open, "Escape closes the dialog");
            let (r, _) = frame(
                &ctx,
                size,
                "Settings",
                header,
                false,
                &mut open,
                Vec::new(),
                &lines(3),
            );
            assert!(r.is_none());
        }
    }

    fn escape() -> Event {
        Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// Escape in a dialog with buttons is `[Cancel]`: it closes the dialog and answers
    /// [`Answer::Cancel`], with or without a header; the next pass draws nothing.
    #[test]
    fn escape_cancels_a_dialog_with_buttons() {
        let size = (1100.0, 720.0);
        for header in [false, true] {
            let ctx = ctx();
            let (l, _) = settled(&ctx, size, "New session", header, true, &lines(3));
            assert_eq!(l.answer, None, "open until answered");
            let mut open = true;
            let (r, _) = frame(
                &ctx,
                size,
                "New session",
                header,
                true,
                &mut open,
                vec![escape()],
                &lines(3),
            );
            assert_eq!(r.expect("drawn").answer, Some(Answer::Cancel), "{header}");
            assert!(!open, "Escape closes the dialog");
            let (r, _) = frame(
                &ctx,
                size,
                "New session",
                header,
                true,
                &mut open,
                Vec::new(),
                &lines(3),
            );
            assert!(r.is_none());
        }
    }

    /// While a popup of the dialog (a combo box's list) is open, Escape closes only the popup,
    /// with or without buttons; the next Escape closes the dialog.
    #[test]
    fn escape_closes_an_open_popup_first() {
        let size = (1100.0, 720.0);
        for buttons in [true, false] {
            let ctx = ctx();
            let combo = std::cell::Cell::new(Rect::NOTHING);
            let body = |ui: &mut Ui| {
                let r = egui::ComboBox::from_id_salt("pick")
                    .selected_text("One")
                    .show_ui(ui, |ui| {
                        ui.label("One");
                        ui.label("Two");
                    });
                combo.set(r.response.rect);
            };
            let _ = settled(&ctx, size, "Settings", false, buttons, &body);
            let mut open = true;
            for events in click(combo.get().center()) {
                frame(
                    &ctx, size, "Settings", false, buttons, &mut open, events, &body,
                );
            }
            frame(
                &ctx,
                size,
                "Settings",
                false,
                buttons,
                &mut open,
                vec![],
                &body,
            );
            assert!(
                egui::Popup::is_any_open(&ctx),
                "{buttons}: the list is open"
            );
            let (r, _) = frame(
                &ctx,
                size,
                "Settings",
                false,
                buttons,
                &mut open,
                vec![escape()],
                &body,
            );
            assert_eq!(
                r.expect("drawn").answer,
                None,
                "{buttons}: the dialog stays"
            );
            assert!(open, "{buttons}");
            frame(
                &ctx,
                size,
                "Settings",
                false,
                buttons,
                &mut open,
                vec![],
                &body,
            );
            assert!(
                !egui::Popup::is_any_open(&ctx),
                "{buttons}: the list closed"
            );
            let (r, _) = frame(
                &ctx,
                size,
                "Settings",
                false,
                buttons,
                &mut open,
                vec![escape()],
                &body,
            );
            assert_eq!(r.expect("drawn").answer, Some(Answer::Cancel), "{buttons}");
            assert!(!open, "{buttons}");
        }
    }

    /// While a confirmation window is open over a dialog, Escape cancels only the confirmation;
    /// the dialog stays open.
    #[test]
    fn escape_cancels_a_confirmation_over_a_dialog_and_not_the_dialog() {
        let ctx = ctx();
        let texts = ConfirmTexts {
            title: "Restart as administrator",
            text: "3 tabs and their logs will be closed. Continue?",
            primary: "Restart",
            cancel: "Cancel",
        };
        let mut open = true;
        let pass = |events: Vec<Event>, open: &mut bool| {
            let mut got = (None, None);
            let mut out = ctx.run_ui(input((1100.0, 720.0), events), |ui| {
                let row = DialogButtons::new("Open", "Cancel");
                let d =
                    Dialog::new("test", "New session", 420.0).show(ui.ctx(), open, &row, |ui| {
                        ui.label("Body");
                    });
                let c = confirm(ui.ctx(), "restart", &texts);
                got = (d.map(|d| d.answer), Some(c.answer));
            });
            out.textures_delta.clear();
            got
        };
        for _ in 0..12 {
            pass(Vec::new(), &mut open);
        }
        let (dialog, confirmation) = pass(vec![escape()], &mut open);
        assert_eq!(
            confirmation,
            Some(Some(Answer::Cancel)),
            "the confirmation cancels"
        );
        assert_eq!(dialog, Some(None), "the dialog does not answer");
        assert!(open, "the dialog stays open");
    }

    /// One pass of a confirmation window; its answer and rects.
    fn confirm_frame(ctx: &Context, events: Vec<Event>) -> Confirm {
        let texts = ConfirmTexts {
            title: "Restart as administrator",
            text: "3 tabs and their logs will be closed. Continue?",
            primary: "Restart",
            cancel: "Cancel",
        };
        let mut got = None;
        let mut out = ctx.run_ui(input((1100.0, 720.0), events), |ui| {
            got = Some(confirm(ui.ctx(), "restart", &texts));
        });
        out.textures_delta.clear();
        got.unwrap()
    }

    /// With `ConfirmFocus::Cancel` the window opens with `[Cancel]` focused, so Enter cancels;
    /// with no focus Enter answers nothing.
    #[test]
    fn cancel_can_take_the_focus_when_the_window_opens() {
        let texts = ConfirmTexts {
            title: "Clear the log",
            text: "All entries will be cleared.",
            primary: "Clear",
            cancel: "Cancel",
        };
        let enter = || {
            vec![Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]
        };
        for (focus, want) in [
            (ConfirmFocus::Cancel, Some(Answer::Cancel)),
            (ConfirmFocus::None, None),
        ] {
            let ctx = ctx();
            let pass = |events: Vec<Event>| {
                let mut got = None;
                let mut out = ctx.run_ui(input((1100.0, 720.0), events), |ui| {
                    got = Some(confirm_with_focus(ui.ctx(), "clear", &texts, focus));
                });
                out.textures_delta.clear();
                got.unwrap()
            };
            pass(Vec::new());
            pass(Vec::new());
            assert_eq!(pass(enter()).answer, want, "{focus:?}");
        }
    }

    /// Escape and a click outside the window cancel; `[Cancel]` `[primary]` at the right.
    #[test]
    fn escape_and_outside_click_cancel() {
        let ctx = ctx();
        // The first pass of a new window only measures it.
        confirm_frame(&ctx, Vec::new());
        let c = confirm_frame(&ctx, Vec::new());
        assert_eq!(c.answer, None);
        assert!(c.cancel.right() <= c.primary.left(), "cancel, then primary");
        assert!((c.primary.center().y - c.cancel.center().y).abs() < 1.0);
        assert!(c.window.right() - c.primary.right() < 12.0, "{c:?}");
        assert!(c.text.bottom() <= c.primary.top(), "{c:?}");

        let escape = Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(
            confirm_frame(&ctx, vec![escape]).answer,
            Some(Answer::Cancel)
        );

        let outside = pos2(5.0, 5.0);
        assert!(!c.window.contains(outside));
        let answers: Vec<_> = click(outside)
            .into_iter()
            .filter_map(|events| confirm_frame(&ctx, events).answer)
            .collect();
        assert_eq!(answers, [Answer::Cancel]);

        let answers: Vec<_> = click(c.primary.center())
            .into_iter()
            .filter_map(|events| confirm_frame(&ctx, events).answer)
            .collect();
        assert_eq!(answers, [Answer::Primary]);
    }
}
