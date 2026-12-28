//! The drawer at the side: History and the sheet list in a narrow window, the keyboard shortcuts and About.

use cosmic::iced::Length;
use cosmic::widget::about::About;
use cosmic::widget::{self, column, container, settings, text};
use cosmic::{Element, theme};
use cosmic_ext_parts::drawer::{self, Drawer};
use cosmic_ext_parts::feedback::feedback_link;

use crate::app::{App, Drawer as Drawer_, Message};
use crate::keymap::{self, GROUPS, Group};
use crate::toastview;
use crate::{fl, histview, sheetview};

const REPOSITORY: &str = "https://github.com/kuiperbelt-dev/cosmic-ext-cairn";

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
            (fl!("about-repository"), REPOSITORY.to_string()),
            (
                fl!("about-feedback"),
                feedback_link("cairn", env!("CARGO_PKG_VERSION")),
            ),
        ])
}

/// What the open drawer shows, with the toast below it.
pub fn drawer(app: &App) -> Option<Drawer<'_, Message>> {
    let which = app.drawer?;
    let content: Element<'_, Message> = match which {
        Drawer_::History => histview::list(app, false),
        Drawer_::Sheets => sheetview::view(app, true),
        Drawer_::Keys => shortcuts(),
        Drawer_::About => widget::about(&app.about, |url| Message::OpenUrl(url.to_string())),
    };
    let mut d = drawer::drawer(content, fl!("close"), Message::CloseDrawer);
    match which {
        Drawer_::Keys => d = d.title(fl!("shortcuts-title")),
        Drawer_::Sheets => d = d.title(fl!("sheets")),
        Drawer_::History | Drawer_::About => {}
    }
    Some(match toastview::toast(app) {
        Some(t) => d.footer(container(t).center_x(Length::Fill)),
        None => d,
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

/// One box of keys for each group.
fn shortcuts<'a>() -> Element<'a, Message> {
    let mut col = column::with_capacity(GROUPS.len()).spacing(theme::spacing().space_s);
    for g in GROUPS {
        let mut section = settings::section().title(g.title());
        for (label, key) in rows(g) {
            section = section.add(settings::item_row(vec![
                text::body(label).width(Length::Fill).into(),
                text::body(key).into(),
            ]));
        }
        col = col.push(section);
    }
    col.into()
}
