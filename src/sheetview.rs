//! The notepad's list of sheets: search, pinned and recent sheets, and what can be done to the open one.

use cairn_core::sheets::{self, SheetInfo};
use chrono::TimeZone;
use cosmic::iced::Length;
use cosmic::widget::{self, button, column, container, icon, menu, row, text};
use cosmic::{Element, theme};
use cosmic_ext_parts::{list_head, sidebar};

use crate::app::{App, Message, SHEET_SEARCH};
use crate::keymap::MenuAction;
use crate::{fl, measure};

/// The sidebar's width.
const WIDTH: f32 = 240.0;
/// The room for rows in the drawer of a narrow window.
const DRAWER_W: f32 = 300.0;

/// "Today 14:05", or "Dec 17" ("17 Dec" where the day comes first).
fn when(secs: u64, month_first: bool) -> String {
    let Some(t) = chrono::Local.timestamp_opt(secs as i64, 0).single() else {
        return String::new();
    };
    if t.date_naive() == chrono::Local::now().date_naive() {
        fl!("sheet-updated-today", time = t.format("%H:%M").to_string())
    } else {
        let order = if month_first { "%b %-d" } else { "%-d %b" };
        t.format(order).to_string()
    }
}

fn item<'a>(app: &'a App, s: &SheetInfo, open: bool, width: f32) -> Element<'a, Message> {
    let time = when(s.modified, app.month_first);
    let sp = theme::spacing();
    let body = |t: &str| measure::width(t, measure::BODY, cosmic::font::default());
    // The panel's and the row's sides.
    let room = width - 2.0 * f32::from(sp.space_xxs) - 2.0 * f32::from(sp.space_s);
    let with_time = room
        - f32::from(sp.space_xxs)
        - measure::width(&time, measure::CAPTION, cosmic::font::default());
    // A long name takes the time's place, and loses its middle before its end.
    let timed = body(&s.name) <= with_time;
    let name = fit_middle(&s.name, room, body);
    let mut row = sidebar::row(name, Message::SheetOpen(s.name.clone())).open(open);
    if timed {
        row = row.trail(text::caption(time));
    }
    // A right click opens the sheet, so the menu that follows acts on the one clicked.
    let row =
        widget::mouse_area(Element::from(row)).on_right_press(Message::SheetOpen(s.name.clone()));
    let entry = |a: MenuAction, label: String| menu::Item::Button(label, None, a);
    let pin = if app.calc.settings().pinned.contains(&s.name) {
        fl!("sheet-unpin")
    } else {
        fl!("sheet-pin")
    };
    let entries = vec![
        entry(MenuAction::Rename, fl!("menu-rename")),
        entry(MenuAction::Pin, pin),
        entry(MenuAction::Delete, fl!("sheet-delete")),
    ];
    let row = widget::context_menu(row, Some(menu::items(app.menu_keybinds(), entries)))
        .window_id(
            app.core_ref()
                .main_window_id()
                .unwrap_or(cosmic::iced::window::Id::RESERVED),
        )
        .on_surface_action(Message::Surface);
    // The whole of a name the row may cut short.
    widget::tooltip(
        row,
        text::body(s.name.clone()),
        widget::tooltip::Position::Bottom,
    )
    .into()
}

/// `name` within `room` as `width` measures it: whole, or its start and end around an ellipsis.
fn fit_middle(name: &str, room: f32, width: impl Fn(&str) -> f32) -> String {
    if width(name) <= room {
        return name.to_string();
    }
    let chars: Vec<char> = name.chars().collect();
    let cut = |keep: usize| -> String {
        let head: String = chars[..keep.div_ceil(2)].iter().collect();
        let tail: String = chars[chars.len() - keep / 2..].iter().collect();
        format!("{}…{}", head.trim_end(), tail.trim_start())
    };
    let keep = (2..chars.len())
        .rev()
        .find(|&keep| width(&cut(keep)) <= room)
        .unwrap_or(2);
    cut(keep)
}

/// The list as a sidebar beside the text under its title, or, in a drawer, as rows that scroll with it. The drawer
/// has a title of its own, so its first row is the New button alone.
pub fn view(app: &App, in_drawer: bool) -> Element<'_, Message> {
    let sp = theme::spacing();
    let current = app.calc.settings().sheet.as_str();
    let pinned_names = &app.calc.settings().pinned;
    let shown = sheets::search(&app.paths.sheets, app.sheet_list.clone(), &app.sheet_query);
    let (top, rest) = sheets::arrange(shown, pinned_names);
    let is_pinned = pinned_names.iter().any(|p| p == current);

    let width = if in_drawer { DRAWER_W } else { WIDTH };
    let item = |s: &SheetInfo| item(app, s, s.name == current, width);
    let mut search = widget::search_input(fl!("sheet-search"), app.sheet_query.as_str())
        .id(widget::Id::new(SHEET_SEARCH))
        .on_input(Message::SheetQuery);
    if !app.sheet_query.is_empty() {
        search = search.on_clear(Message::SheetQuery(String::new()));
    }
    let mut rows: Vec<Element<'_, Message>> = vec![search.into()];
    if !top.is_empty() {
        rows.push(sidebar::heading(fl!("sheet-pinned")));
        rows.extend(top.iter().map(item));
        if !rest.is_empty() {
            rows.push(sidebar::heading(fl!("sheet-recent")));
        }
    }
    rows.extend(rest.iter().map(item));
    if top.is_empty() && rest.is_empty() {
        rows.push(
            container(text::body(fl!("no-results")))
                .padding([sp.space_xxs, sp.space_s])
                .into(),
        );
    }
    let actions = row::with_capacity(3)
        .spacing(sp.space_xxs)
        .push(
            button::icon(icon::from_name(if is_pinned {
                "starred-symbolic"
            } else {
                "non-starred-symbolic"
            }))
            .on_press(Message::SheetPin)
            .tooltip(if is_pinned {
                fl!("sheet-unpin")
            } else {
                fl!("sheet-pin")
            }),
        )
        .push(
            button::icon(icon::from_name("edit-symbolic"))
                .on_press(Message::AskRenameSheet)
                .tooltip(fl!("sheet-rename")),
        )
        .push(
            button::icon(icon::from_name("edit-delete-symbolic"))
                .on_press(Message::DeleteSheet)
                .tooltip(fl!("sheet-delete")),
        );
    let new = list_head::new_button(fl!("new"), Some(Message::SheetNew));
    if in_drawer {
        rows.insert(0, list_head::view("", Some(new)));
        return column::with_children(rows)
            .spacing(sp.space_xxs)
            .push(actions)
            .into();
    }
    let head = container(list_head::view(fl!("sheets"), Some(new))).padding([0, 0, 0, sp.space_s]);
    sidebar::panel_under(
        Some(head.into()),
        rows,
        Some(actions.into()),
        Length::Fixed(WIDTH),
        false,
    )
}
