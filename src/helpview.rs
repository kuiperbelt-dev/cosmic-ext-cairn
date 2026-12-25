//! The drawer at the side: History and the sheet list in a narrow window, the keyboard shortcuts and About.

use cosmic::app::context_drawer::{self, ContextDrawer};
use cosmic::iced::Length;
use cosmic::widget::about::About;
use cosmic::widget::{self, column, container, row, text};
use cosmic::{Element, theme};

use crate::app::{App, Drawer, Message};
use crate::keymap::{self, GROUPS, Group};
use crate::toastview;
use crate::{fl, histview, sheetview};

const REPOSITORY: &str = "https://github.com/prestonbrown/cosmic-ext-cairn";
const SUPPORT: &str = "https://github.com/prestonbrown/cosmic-ext-cairn/issues";

pub fn about() -> About {
    About::default()
        .name(crate::APP_NAME)
        .icon(widget::icon::from_name(crate::APP_ID))
        .version(env!("CARGO_PKG_VERSION"))
        .author("Preston Brown")
        .comments(fl!("about-comments"))
        .license("GPL-3.0-or-later")
        .license_url("https://spdx.org/licenses/GPL-3.0-or-later")
        .links([
            (fl!("about-repository"), REPOSITORY),
            (fl!("about-support"), SUPPORT),
        ])
}

pub fn drawer(app: &App) -> Option<ContextDrawer<'_, Message>> {
    let close = Message::CloseDrawer;
    let drawer = match app.drawer? {
        Drawer::History => context_drawer::context_drawer(histview::list(app, false), close),
        Drawer::Sheets => context_drawer::context_drawer(sheetview::view(app, true), close),
        Drawer::Keys => {
            context_drawer::context_drawer(shortcuts(), close).title(fl!("shortcuts-title"))
        }
        Drawer::About => {
            context_drawer::about(&app.about, |url| Message::OpenUrl(url.to_string()), close)
        }
    };
    Some(match toastview::toast(app) {
        Some(t) => drawer.footer(container(t).center_x(Length::Fill)),
        None => drawer,
    })
}

/// The keys of a group: what each does and how it is typed. The first binding of an action is the one shown.
pub fn rows(group: Group) -> Vec<(String, String)> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for (binding, action) in keymap::table() {
        if action.group() == group && !seen.contains(&action) {
            seen.push(action);
            out.push((action.label(), cosmic_keylabel::text(&binding)));
        }
    }
    // Keys the text fields and the window handle themselves.
    match group {
        Group::Editing => out.extend([
            (fl!("keys-evaluate"), "Enter".to_string()),
            (fl!("keys-delete"), "Backspace".to_string()),
        ]),
        Group::View => out.push((fl!("keys-focus"), "Tab, Shift+Tab".to_string())),
        Group::Modes | Group::Window => {}
    }
    out
}

fn shortcuts<'a>() -> Element<'a, Message> {
    let sp = theme::spacing();
    let mut col = column::with_capacity(32).spacing(sp.space_xxs);
    for g in GROUPS {
        col = col.push(text::heading(g.title()));
        for (label, key) in rows(g) {
            col = col.push(
                row::with_capacity(2)
                    .spacing(sp.space_s)
                    .push(text::body(label).width(Length::Fill))
                    .push(text::monotext(key)),
            );
        }
        col = col.push(widget::Space::new().height(Length::Fixed(f32::from(sp.space_xs))));
    }
    col.into()
}
