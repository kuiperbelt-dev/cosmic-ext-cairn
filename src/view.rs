//! What the window draws: header, calculator display and keys, history pane and dialogs.

use cairn_core::calc::pretty_exponent;
use cairn_core::fit::short_date;
use cairn_core::keys;
use cairn_core::layout::{keypad_size, top_height, widest_aspect};
use cairn_core::{AngleChoice, Mode, NotationChoice};
use cosmic::cosmic_theme::Spacing;
use cosmic::iced::alignment::Vertical;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::menu::{Item, ItemHeight, ItemWidth};
use cosmic::widget::{self, button, column, container, icon, row, text};
use cosmic::{Element, theme};

use crate::app::{App, DIGIT_CHOICES, Dialog, MODES, Message};
use crate::keymap::{self, MenuAction};
use crate::long_date;
use crate::toastview::{self, Spot};
use crate::unsaved::DIALOG_PRIMARY;
use crate::{convview, fl, graphpanel, histview, keypad, measure, padview, progview};

/// A menu's width: wide enough for the longest label and its shortcut side by side.
const MENU_W: u16 = 260;
/// The history pane's width.
/// Narrowest the History pane gets; wider windows give it the room the keypad cannot use.
const HISTORY_W: f32 = 300.0;

pub fn header_start(app: &App) -> Vec<Element<'_, Message>> {
    let settings = app.calc.settings();
    let item = |a: MenuAction| {
        let label = match (a, settings.mode) {
            (MenuAction::New, Mode::Notepad) => fl!("menu-new-sheet"),
            (MenuAction::New, Mode::Graphing) => fl!("menu-new-function"),
            _ => a.label(),
        };
        if !app.enabled(a) {
            return Item::ButtonDisabled(label, None, a);
        }
        match keymap::checked(a, settings.mode, app.history_shown(), settings.exact) {
            Some(on) => Item::CheckBox(label, None, on, a),
            None => Item::Button(label, None, a),
        }
    };
    let file = vec![
        item(MenuAction::New),
        item(MenuAction::Rename),
        item(MenuAction::Pin),
        Item::Divider,
        item(MenuAction::Quit),
    ];
    let edit = vec![
        item(MenuAction::Undo),
        item(MenuAction::Redo),
        Item::Divider,
        item(MenuAction::CopyResult),
        item(MenuAction::CopyExpression),
        Item::Divider,
        item(MenuAction::Search),
        Item::Divider,
        item(MenuAction::Swap),
        item(MenuAction::Clear),
        item(MenuAction::ClearHistory),
        item(MenuAction::Delete),
    ];
    let mut view: Vec<_> = MODES.iter().map(|m| item(MenuAction::Mode(*m))).collect();
    view.extend([
        Item::Divider,
        item(MenuAction::ToggleHistory),
        item(MenuAction::ToggleExact),
        Item::Divider,
        item(MenuAction::Shortcuts),
        Item::Divider,
        item(MenuAction::About),
    ]);
    let menus = vec![
        (fl!("menu-file"), file),
        (fl!("menu-edit"), edit),
        (fl!("menu-view"), view),
    ];
    if app.narrow() {
        return vec![folded_menu(app, menus)];
    }
    vec![
        widget::responsive_menu_bar()
            .item_height(ItemHeight::Dynamic(40))
            .item_width(ItemWidth::Uniform(MENU_W))
            .into_element(
                app.core_ref(),
                app.menu_keybinds(),
                app.menus.id(),
                Message::Surface,
                menus,
            ),
    ]
}

/// Every menu's entries in one list behind one button: a submenu has no room to open beside its parent in a narrow
/// window. The modes are left out, as the header's mode list is there. The menu bar folds by itself only when the
/// header runs out of room for it, which leaves none for that list.
fn folded_menu<'a>(
    app: &'a App,
    menus: Vec<(String, Vec<Item<MenuAction, String>>)>,
) -> Element<'a, Message> {
    use cosmic::widget::menu::{self, Tree};
    let mut entries = Vec::new();
    for (_, items) in menus {
        let items: Vec<_> = items
            .into_iter()
            .filter(|i| !matches!(i, Item::CheckBox(_, _, _, MenuAction::Mode(_))))
            .skip_while(|i| matches!(i, Item::Divider))
            .collect();
        if !entries.is_empty() {
            entries.push(Item::Divider);
        }
        entries.extend(items);
    }
    let root = button::icon(icon::from_name("open-menu-symbolic"))
        .padding([4, 12])
        .class(theme::Button::MenuRoot);
    let bar = menu::bar(vec![Tree::with_children(
        Element::from(root),
        menu::items(app.menu_keybinds(), entries),
    )])
    .item_height(ItemHeight::Dynamic(36))
    .item_width(ItemWidth::Uniform(MENU_W))
    .on_surface_action(Message::Surface)
    .window_id_maybe(app.core_ref().main_window_id());
    // The bar's state belongs to this id, which changes when a menu is closed from outside it.
    widget::id_container(bar, app.menus.id()).into()
}

pub fn header_end(app: &App) -> Vec<Element<'_, Message>> {
    if app.mode() == Mode::Notepad {
        return vec![
            button::standard(fl!("new"))
                .leading_icon(icon::from_name("list-add-symbolic").size(16))
                .on_press(Message::SheetNew)
                .into(),
        ];
    }
    if !app.is_calculator() {
        return Vec::new();
    }
    let open = app.history_shown();
    vec![
        button::icon(icon::from_name("document-open-recent-symbolic"))
            .class(if open {
                theme::Button::Suggested
            } else {
                theme::Button::Standard
            })
            .on_press(Message::Menu(MenuAction::ToggleHistory))
            .tooltip(fl!("history"))
            .into(),
    ]
}

pub fn dialog(app: &App) -> Option<Element<'_, Message>> {
    let d = app.dialog.as_ref()?;
    Some(match d {
        Dialog::SaveFailed(_) => widget::dialog()
            .title(fl!("save-failed-title"))
            .body(fl!("save-failed-body"))
            .primary_action(
                button::suggested(fl!("save-retry"))
                    .id(DIALOG_PRIMARY.clone())
                    .on_press(Message::SaveRetry),
            )
            .secondary_action(button::standard(fl!("cancel")).on_press(Message::CancelDialog))
            .tertiary_action(button::standard(fl!("save-discard")).on_press(Message::SaveDiscard))
            .into(),
        Dialog::RenameSheet(name) => {
            let problem = app.rename_problem.map(|p| match p {
                cairn_core::sheets::NameProblem::Empty => fl!("rename-empty"),
                cairn_core::sheets::NameProblem::Holds(c) => {
                    fl!("rename-holds", sign = c.to_string())
                }
                cairn_core::sheets::NameProblem::Invalid => fl!("rename-invalid"),
                cairn_core::sheets::NameProblem::Taken => fl!("rename-taken"),
            });
            let input = widget::text_input(fl!("rename-placeholder"), name.as_str())
                .id(widget::Id::new("cairn-rename"))
                .on_input(Message::RenameInput)
                .on_submit(|_| Message::RenameApply);
            // The line for a problem is always there, so the dialog stays where it is.
            let line = text::caption(problem.unwrap_or_else(|| " ".to_string()))
                .class(theme::Text::Custom(error_text));
            let body = column::with_capacity(2)
                .spacing(theme::spacing().space_xs)
                .push(input)
                .push(line);
            widget::dialog()
                .title(fl!("rename-title"))
                .control(body)
                .primary_action(button::suggested(fl!("rename")).on_press(Message::RenameApply))
                .secondary_action(button::standard(fl!("cancel")).on_press(Message::CancelDialog))
                .into()
        }
    })
}

pub fn content(app: &App) -> Element<'_, Message> {
    match app.mode() {
        Mode::Notepad => padview::view(app),
        Mode::Graphing => graphpanel::view(app),
        Mode::Converter => convview::view(app),
        Mode::Programmer => beside_history(app, progview::view(app)),
        Mode::Basic | Mode::Scientific => calculator(app),
    }
}

// The views keep `space_xxs` at their sides: the window has a margin of its own around them, and the two together
// are the usual `space_s`.

/// Whether the History pane is shown beside the keys.
fn has_pane(app: &App) -> bool {
    app.calc.settings().history_open && !app.history_in_drawer()
}

fn history_pane(app: &App) -> Element<'_, Message> {
    toastview::over(app, Spot::Pane, Vertical::Bottom, histview::pane(app))
}

/// `main` with the History pane at its right when there is one, inside the window's padding.
fn beside_history<'a>(app: &'a App, main: Element<'a, Message>) -> Element<'a, Message> {
    let sp = theme::spacing();
    let mut line = row::with_capacity(2).spacing(sp.space_s).push(main);
    if has_pane(app) {
        line = line.push(container(history_pane(app)).width(Length::Fixed(HISTORY_W)));
    }
    // A narrow window gives the programmer's eight columns its margins.
    let (side, below) = if app.narrow() {
        (sp.space_none, sp.space_xxs)
    } else {
        (sp.space_xxs, sp.space_s)
    };
    container(line).padding([0, side, below, side]).into()
}

fn calculator(app: &App) -> Element<'_, Message> {
    let sp = fitted(app);
    let s = app.calc.settings();
    let scientific = s.mode == Mode::Scientific;
    let history = has_pane(app);
    let narrow = app.narrow();
    let mut pad = if scientific {
        keys::scientific(s.second, s.angle, app.locale.decimal)
    } else {
        keys::basic(app.locale.decimal)
    };
    if scientific && narrow {
        pad = keys::scientific_page(pad, app.second_page);
    }
    let cols: usize = pad[0].iter().map(|k| k.span as usize).sum();
    let line = cosmic::iced::widget::responsive(move |bounds| {
        let gap = f32::from(sp.space_xs);
        // The display and the keypad are one column. It takes what the keys can use; the rest goes to History, or,
        // with History hidden, to the margins on both sides.
        let avail_w = if history {
            bounds.width - HISTORY_W - f32::from(sp.space_s)
        } else {
            bounds.width
        };
        let options_w = options_one_line_w(sp);
        let line_h = f32::from(sp.space_l);
        // Full: the notation and angle choices as buttons, which wrap onto a second line in a column too small for
        // one. Compact: one line of lists, as a narrow window has.
        let (options_full, options_small) = match (scientific, narrow) {
            (false, _) => (0.0, 0.0),
            (true, true) => (
                line_h + f32::from(sp.space_s),
                line_h + f32::from(sp.space_xxs),
            ),
            (true, false) => {
                let lines = if avail_w < options_w { 2.0 } else { 1.0 };
                (
                    (line_h + f32::from(sp.space_s)) * lines,
                    line_h + f32::from(sp.space_xxs),
                )
            }
        };
        let shown = display_reserve(sp, narrow);
        let tape = if narrow {
            TAPE_H + f32::from(sp.space_s)
        } else {
            0.0
        };
        let full = shown + tape + options_full;
        // The keys come first in a short window: the display, then the tape, then the option buttons have their
        // full form only where the keys are left comfortable.
        let top = top_height(
            bounds.height,
            display_reserve_compact(sp) + options_small,
            full,
            pad.len(),
            gap,
        );
        let roomy = top >= shown + options_small;
        let taped = narrow && top >= shown + options_small + tape;
        // The display is at least wide enough for its row of memory keys, however small the keys are.
        let aspect = widest_aspect(app.height);
        let size = keypad_size(avail_w, bounds.height - top, pad.len(), cols, gap, aspect);
        let spacing = if roomy { sp.space_s } else { sp.space_xxs };
        let mut col = column::with_capacity(4).spacing(spacing);
        if scientific {
            col = col.push(options_row(app, narrow || top < full));
        }
        if taped {
            col = col.push(histview::tape(app));
        }
        col = col.push(display(app, roomy));
        col = col.push(keypad::grid(&pad, size, sp));
        let width = if narrow {
            avail_w
        } else {
            // The scientific options want a wider column than the keys may take.
            let least = if scientific { options_w } else { DISPLAY_MIN_W };
            size.width.max(avail_w.min(least))
        };
        let col = col
            .align_x(Alignment::Center)
            .width(Length::Fixed(width))
            .height(Length::Fill);
        if history {
            row::with_capacity(2)
                .spacing(sp.space_s)
                .push(col)
                .push(history_pane(app))
                .into()
        } else {
            container(col).center_x(Length::Fill).into()
        }
    });
    container(line)
        .padding([0, sp.space_xxs, sp.space_s, sp.space_xxs])
        .into()
}

/// Room the display card and the gap under it take, so the keypad is sized from what is left. Whatever the keypad
/// does not use stays with the display. The entry's and the buttons' heights follow the density as libcosmic's do.
fn display_reserve(sp: Spacing, narrow: bool) -> f32 {
    const ENTRY_LINE: u16 = 23;
    const LAST_LINE: u16 = 21;
    const RESULT_LINE: u16 = 44;
    const FACTS_LINE: u16 = 16;
    let last = if narrow { 0 } else { LAST_LINE };
    let entry = ENTRY_LINE + 2 * sp.space_xxs;
    let foot = FACTS_LINE + sp.space_xxs + sp.space_l;
    let card = 2 * sp.space_s + entry + last + RESULT_LINE + foot + 2 * sp.space_xs;
    f32::from(card + sp.space_s)
}

/// The height of a short window's display, and the gap under it: the entry, room for the result (and the toast over
/// it), and the memory keys.
fn display_reserve_compact(sp: Spacing) -> f32 {
    let entry = 23 + 2 * sp.space_xxs;
    let card = 2 * sp.space_xxs + entry + sp.space_m + 2 * sp.space_xxxs;
    f32::from(card + sp.space_xxs) + READOUT_H
}

/// The least height of a short window's readout: a result line, and a toast whose words take two lines.
const READOUT_H: f32 = 58.0;

/// The height of the two-line tape above a narrow window's display.
const TAPE_H: f32 = 36.0;

/// The narrowest column that takes the scientific options on one line: the labels, the sides of six buttons and the
/// gaps.
fn options_one_line_w(sp: Spacing) -> f32 {
    468.0 + f32::from(12 * sp.space_s + 10 * sp.space_xxs)
}

/// The display's smallest width where the window has it.
const DISPLAY_MIN_W: f32 = 400.0;

/// The theme's spacing, or the standard density's where that is smaller and the window has no room for more: at the
/// spacious density the controls would leave the keys none.
pub(crate) fn fitted(app: &App) -> Spacing {
    let sp = theme::spacing();
    if app.content_w() >= ROOMY.0 && app.height >= ROOMY.1 {
        return sp;
    }
    let most = Spacing::default();
    Spacing {
        space_none: sp.space_none.min(most.space_none),
        space_xxxs: sp.space_xxxs.min(most.space_xxxs),
        space_xxs: sp.space_xxs.min(most.space_xxs),
        space_xs: sp.space_xs.min(most.space_xs),
        space_s: sp.space_s.min(most.space_s),
        space_m: sp.space_m.min(most.space_m),
        space_l: sp.space_l.min(most.space_l),
        ..sp
    }
}

/// The smallest window whose keypads have room at every density.
const ROOMY: (f32, f32) = (1400.0, 860.0);

/// A text button at the size `sp` gives it.
pub(crate) fn sized<'a>(
    b: button::TextButton<'a, Message>,
    sp: Spacing,
) -> button::TextButton<'a, Message> {
    b.height(Length::Fixed(f32::from(sp.space_l)))
        .padding([0, sp.space_s])
}

pub(crate) fn choice<'a>(
    label: String,
    active: bool,
    msg: Message,
    sp: Spacing,
) -> Element<'a, Message> {
    let b = if active {
        button::suggested(label)
    } else {
        button::standard(label)
    };
    sized(b, sp).on_press(msg).into()
}

/// The scientific options: buttons, or with `compact` one line of lists.
fn options_row(app: &App, compact: bool) -> Element<'_, Message> {
    let sp = fitted(app);
    let s = app.calc.settings();
    let digits_at = DIGIT_CHOICES.iter().position(|d| *d == s.digits);
    let digits = widget::dropdown(&app.digit_labels, digits_at, Message::SetDigits);
    let notations = [
        (NotationChoice::Normal, fl!("notation-normal")),
        (NotationChoice::Scientific, fl!("notation-scientific")),
        (NotationChoice::Engineering, fl!("notation-engineering")),
    ];
    let angles = [
        (AngleChoice::Degrees, fl!("angle-deg")),
        (AngleChoice::Radians, fl!("angle-rad")),
        (AngleChoice::Gradians, fl!("angle-grad")),
    ];
    let group = |label: String, choices: Vec<Element<'static, Message>>| {
        let mut line = row::with_capacity(4)
            .spacing(sp.space_xxs)
            .align_y(Alignment::Center)
            .push(text::body(label));
        for c in choices {
            line = line.push(c);
        }
        Element::from(line)
    };
    if compact {
        // One line of lists, and in a narrow window a button for the other page of keys.
        let notation_at = notations.iter().position(|(n, _)| *n == s.notation);
        let angle_at = angles.iter().position(|(a, _)| *a == s.angle);
        let page = if app.second_page {
            fl!("page-numbers")
        } else {
            fl!("page-functions")
        };
        let line = row::with_capacity(5)
            .spacing(sp.space_xxxs)
            .align_y(Alignment::Center)
            .push(widget::dropdown(
                &app.notation_labels,
                notation_at,
                Message::SetNotationAt,
            ))
            .push(widget::dropdown(
                &app.angle_labels,
                angle_at,
                Message::SetAngleAt,
            ))
            .push(digits);
        if !app.narrow() {
            return line.into();
        }
        return line
            .push(widget::Space::new().width(Length::Fill))
            .push(
                sized(button::standard(page), sp)
                    .padding([0, sp.space_xs])
                    .on_press(Message::SecondPage(!app.second_page)),
            )
            .into();
    }
    widget::flex_row(vec![
        group(
            fl!("notation"),
            notations
                .into_iter()
                .map(|(n, l)| choice(l, s.notation == n, Message::SetNotation(n), sp))
                .collect(),
        ),
        group(
            fl!("angles"),
            angles
                .into_iter()
                .map(|(a, l)| choice(l, s.angle == a, Message::SetAngle(a), sp))
                .collect(),
        ),
        digits.into(),
    ])
    .spacing(sp.space_xs)
    .into()
}

/// Whether the angle unit matters to an expression.
fn uses_angles(expr: &str) -> bool {
    ["sin", "cos", "tan"].iter().any(|f| expr.contains(f))
}

/// The entry, the result and the memory keys. Without `roomy` the lines between them share the result's line and the
/// memory keys' row.
fn display(app: &App, roomy: bool) -> Element<'_, Message> {
    let sp = fitted(app);
    let d = app.calc.display();
    let exact = app.calc.settings().exact;
    let entry = widget::text_input(fl!("entry-placeholder"), app.calc.entry())
        .id(app.entry_id.clone())
        .on_input(Message::Entry)
        .on_paste(Message::EntryPasted)
        .on_submit(|_| Message::Key(keys::Action::Equals))
        .width(Length::Fill);
    // With nothing typed, the line under the field shows the last expression. The line is always there, so the
    // keys do not move when it fills.
    let last = if app.calc.entry().is_empty() {
        d.expr.clone()
    } else {
        String::new()
    };
    let big = match &d.result {
        Some(r) => pretty_exponent(&r.text),
        // A large 0 would read as the answer to what has none.
        None if d.expr.is_empty() => "0".to_string(),
        None => " ".to_string(),
    };
    let shorter = short_date(&big);
    let result: Element<'_, Message> = match &d.why {
        // In ordinary size, in the room the answer takes, so the keys stay where they are.
        Some(why) => container(text::body(why.clone()))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::End)
            .into(),
        None => measure::title(
            big,
            shorter,
            measure::Title::One,
            cosmic::iced::advanced::text::Alignment::Right,
        ),
    };
    // What already stands in the answer's place is not said twice.
    let error = d.error.as_ref().filter(|e| d.why.as_ref() != Some(e));
    let note: String = match (error, &d.normal) {
        (Some(e), _) => e.clone(),
        (None, Some(n)) => fl!("display-normal", value = n.clone()),
        // The line is always there, so the keys do not move when it fills.
        _ => " ".to_string(),
    };
    let note = if error.is_some() {
        text::caption(note).class(theme::Text::Custom(error_text))
    } else {
        one_line(text::caption(note))
    };
    let tip = if exact {
        fl!("decimal-tip")
    } else {
        fl!("exact-tip")
    };
    // An error takes the whole line.
    let mut values = Vec::with_capacity(3);
    if let Some(a) = d.ans.as_ref().filter(|_| d.error.is_none()) {
        let a = short_date(a).unwrap_or_else(|| a.clone());
        values.push(fl!("display-ans", value = a));
    }
    // Basic has no angle buttons: it says so when the angle unit changes what an expression gives.
    let s = app.calc.settings();
    if s.mode == Mode::Basic && s.angle != AngleChoice::Degrees && uses_angles(&d.expr) {
        values.push(if s.angle == AngleChoice::Radians {
            fl!("angle-rad")
        } else {
            fl!("angle-grad")
        });
    }
    if let Some(date) = &d.rates_date {
        values.push(fl!("rates-from", date = long_date(date, app.month_first)));
    }
    if let Some(m) = app.calc.memory_text() {
        values.push(fl!("memory-value", value = m));
    }
    let mut memory: Vec<Element<'_, Message>> = Vec::with_capacity(5);
    for (label, tip, action) in [
        ("MC", fl!("memory-clear"), keys::Action::MemoryClear),
        ("MR", fl!("memory-recall"), keys::Action::MemoryRecall),
        ("M+", fl!("memory-add"), keys::Action::MemoryAdd),
        (
            "M\u{2212}",
            fl!("memory-subtract"),
            keys::Action::MemorySubtract,
        ),
    ] {
        memory.push(
            widget::tooltip(
                memory_key(button::text(label), sp, roomy).on_press(Message::Key(action)),
                text::caption(tip),
                widget::tooltip::Position::Top,
            )
            .into(),
        );
    }
    memory.push(
        widget::tooltip(
            memory_key(button::text(fl!("exact")), sp, roomy)
                .class(if exact {
                    theme::Button::Suggested
                } else {
                    theme::Button::Standard
                })
                .on_press(Message::SetExact(!exact)),
            text::caption(tip),
            widget::tooltip::Position::Top,
        )
        .into(),
    );
    let gap = || widget::Space::new().height(Length::Fixed(f32::from(sp.space_xs)));
    let card = column::with_capacity(4)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .push(entry);
    let card = if roomy {
        // All that is only read, between the entry and the memory keys.
        let mut readout = column::with_capacity(5);
        // A narrow window's tape already ends with the last expression.
        if !app.narrow() {
            readout = readout.push(one_line(text::body(if last.is_empty() {
                " ".to_string()
            } else {
                last
            })));
        }
        let mut facts = row::with_capacity(4)
            .spacing(sp.space_s)
            .align_y(Alignment::Center);
        // A narrow window has no room for the key hint; an error or the plain form of the result still shows.
        if !app.narrow() || d.error.is_some() || d.normal.is_some() {
            facts = facts.push(note.width(Length::Fill));
        } else {
            facts = facts.push(widget::Space::new().width(Length::Fill));
        }
        for v in values {
            facts = facts.push(text::caption(v));
        }
        // Wraps in a narrow window.
        let keys_line = widget::flex_row(memory)
            .spacing(if app.narrow() { 0 } else { sp.space_xxs })
            .justify_content(widget::JustifyContent::END);
        let readout = readout.push(gap()).push(result).push(gap()).push(facts);
        card
            // The toast lies at the top of the readout, clear of the number at its foot.
            .push(toastview::over(app, Spot::Readout, Vertical::Top, readout))
            .push(widget::Space::new().height(Length::Fixed(f32::from(sp.space_xxs))))
            .push(keys_line)
    } else {
        // The result's place says what went wrong; the plain form of the result goes above it.
        let mut readout = column::with_capacity(2);
        if error.is_some() {
            readout = readout.push(
                container(note.width(Length::Fill))
                    .align_y(Alignment::End)
                    .height(Length::Fill),
            );
        } else {
            if d.normal.is_some() {
                readout = readout.push(note.width(Length::Fill));
            }
            readout = readout.push(result);
        }
        let mut keys_line = row::with_capacity(6)
            .align_y(Alignment::Center)
            .push(one_line(text::caption(values.join("  "))).width(Length::Fill));
        for k in memory {
            keys_line = keys_line.push(k);
        }
        card.spacing(sp.space_xxxs)
            .push(toastview::over_with_margin(
                app,
                Spot::Readout,
                Vertical::Top,
                0,
                readout,
            ))
            .push(keys_line)
    };
    container(card)
        .padding(if roomy { sp.space_s } else { sp.space_xxs })
        .width(Length::Fill)
        .height(Length::Fill)
        .class(theme::Container::Card)
        .into()
}

/// A memory key: the usual text button, or a shorter and narrower one in a short window.
fn memory_key<'a>(
    b: button::TextButton<'a, Message>,
    sp: Spacing,
    roomy: bool,
) -> button::TextButton<'a, Message> {
    if roomy {
        sized(b, sp)
    } else {
        b.height(Length::Fixed(f32::from(sp.space_m)))
            .padding([0, sp.space_xxs])
    }
}

/// Text on one line, ending in an ellipsis where it does not fit.
pub(crate) fn one_line<'a>(
    t: cosmic::iced::widget::Text<'a, cosmic::Theme, cosmic::Renderer>,
) -> cosmic::iced::widget::Text<'a, cosmic::Theme, cosmic::Renderer> {
    use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit};
    t.ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
}

pub(crate) fn error_text(t: &cosmic::Theme) -> cosmic::iced::widget::text::Style {
    cosmic::iced::widget::text::Style {
        color: Some(t.cosmic().destructive_text_color().into()),
        ..Default::default()
    }
}
