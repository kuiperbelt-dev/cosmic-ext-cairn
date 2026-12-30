//! The window: header, modes, keys, and the saving of everything that must survive a reload.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use cairn_core::calc::sum_of_lines;
use cairn_core::graph::Graph;
use cairn_core::graph_edit::GraphEdit;
use cairn_core::keys::Action;
use cairn_core::sheets::{self, NameProblem, SheetInfo};
use cairn_core::store::{self, Paths};
use cairn_core::textlog::TextLog;
use cairn_core::undo;
use cairn_core::{AngleChoice, Calc, Mode, NotationChoice, Programmer, Settings, Sheet, rates};
use calc_engine::{Locale, Rates};
use cosmic::app::{Core, Task};
use cosmic::iced::Subscription;
use cosmic::iced::core::keyboard::{Key, Modifiers, key::Named};
use cosmic::iced::event::{self, Event as IcedEvent};
use cosmic::iced::keyboard;
use cosmic::iced::widget::text_editor;
use cosmic::widget::about::About;
use cosmic::widget::menu::KeyBind;
use cosmic::widget::{self, segmented_button};
use cosmic::{Application, Element};

use crate::app_sheets::open_sheets;
use crate::app_toast::Notice;
use crate::fl;
use crate::helpview;
use crate::keymap::{self, MenuAction};
pub use crate::message::{Dialog, Drawer, Message, RatesState};
use crate::padview::{self, Spans};
use crate::unsaved::Then;
use crate::view;
use cosmic_ext_parts::drawer;
use cosmic_ext_parts::menus::Menus;

/// What a second start can ask of the running window. Cairn takes none.
#[derive(Clone, Debug, Default)]
pub struct Flags;

impl cosmic::app::CosmicFlags for Flags {
    type SubCommand = String;
    type Args = Vec<String>;
}

/// The content's width that a drawer beside it leaves: the graph's and the notepad's lists stay at their side, and the
/// memory keys stay on one line beside the History pane.
const DRAWER_NEEDS: f32 = 720.0;
/// The window's first size.
pub const DEFAULT_SIZE: (f32, f32) = (1100.0, 720.0);
/// Two clicks this close together are one double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
pub(crate) const SHEET_SEARCH: &str = "cairn-sheet-search";
pub(crate) const HISTORY_SEARCH: &str = "cairn-history-search";
/// How long "Copied" stays.
const COPIED_FOR: Duration = Duration::from_secs(2);
/// How often a changed sheet is written out.
const SAVE_EVERY: Duration = Duration::from_millis(600);
/// How often the app looks at whether today's rates are due.
const RATES_EVERY: Duration = Duration::from_secs(3600);
/// Below this width the window is laid out for a phone-like column: modes in a list, panes as drawers.
pub const NARROW_W: f32 = 500.0;
/// The narrowest window that has room for a tab per mode beside the menus. A density with wider padding needs more.
fn tabs_w(space_m: u16) -> f32 {
    960.0 + 24.0 * f32::from(space_m.saturating_sub(24))
}
/// The narrowest window with room for the History pane beside the basic keypad.
const PANE_W: f32 = 720.0;
/// The same for the wider scientific and programmer keypads.
const WIDE_PANE_W: f32 = 900.0;

const ANGLES: [AngleChoice; 3] = [
    AngleChoice::Degrees,
    AngleChoice::Radians,
    AngleChoice::Gradians,
];

const NOTATIONS: [NotationChoice; 3] = [
    NotationChoice::Normal,
    NotationChoice::Scientific,
    NotationChoice::Engineering,
];

pub const DIGIT_CHOICES: [usize; 9] = [4, 5, 6, 7, 8, 9, 10, 11, 12];

pub struct App {
    core: Core,
    pub(crate) menus: Menus<Message>,
    pub(crate) paths: Paths,
    pub(crate) locale: Locale,
    /// Whether the desktop writes the month before the day.
    pub(crate) month_first: bool,
    pub(crate) calc: Calc,
    pub(crate) sheet: Sheet,
    pub(crate) content: text_editor::Content,
    /// Undo and Redo of each sheet's text, by sheet name.
    pub(crate) logs: HashMap<String, TextLog<text_editor::Cursor>>,
    /// When the app started: the clock that undo steps are timed by.
    pub(crate) started: Instant,
    /// Whether the sheet was edited since the toast that is up appeared.
    pub(crate) edited_since_toast: bool,
    pub(crate) spans: Spans,
    pub(crate) tabs: segmented_button::SingleSelectModel,
    keybinds: HashMap<KeyBind, MenuAction>,
    menu_keys: HashMap<KeyBind, MenuAction>,
    pub(crate) digit_labels: Vec<String>,
    pub(crate) entry_id: widget::Id,
    pub(crate) pad_id: widget::Id,
    pub(crate) scroll_id: widget::Id,
    pub(crate) history_query: String,
    pub(crate) search_open: bool,
    pub(crate) dialog: Option<Dialog>,
    pub(crate) rename_problem: Option<NameProblem>,
    pub(crate) sheet_list: Vec<SheetInfo>,
    pub(crate) sheet_query: String,
    /// The keyboard was last put in the search of the sheets.
    pub(crate) sheet_searching: bool,
    /// When a sheet was last deleted.
    deleted_at: Option<Instant>,
    pub(crate) graph: Graph,
    pub(crate) graph_problems: Vec<Option<String>>,
    pub(crate) graph_selected: usize,
    pub(crate) graph_dirty: bool,
    pub(crate) graph_edit: GraphEdit,
    pub(crate) rates: Option<Rates>,
    pub(crate) rates_state: RatesState,
    pub(crate) prog: Programmer,
    pub(crate) prog_id: widget::Id,
    pub(crate) conv_id: widget::Id,
    pub(crate) drawer: Option<Drawer>,
    pub(crate) second_page: bool,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) mode_labels: Vec<String>,
    pub(crate) notation_labels: Vec<String>,
    pub(crate) word_labels: Vec<String>,
    pub(crate) angle_labels: Vec<String>,
    pub(crate) sign_labels: Vec<String>,
    pub(crate) about: About,
    pub(crate) pad_dirty: bool,
    /// The open sheet's file is not text: it is neither shown nor written.
    pub(crate) pad_unreadable: bool,
    pub(crate) pad_flash: bool,
    /// Counts the copies, so that the timer of an earlier one does not take down a later "Copied".
    pub(crate) copies: u64,
    pub(crate) pad_save_failed: bool,
    pub(crate) graph_save_failed: bool,
    /// The toast that is up: its words and its button's.
    pub(crate) toast_words: Option<(String, Option<String>)>,
    /// What the toast that is up is about.
    pub(crate) notice: Option<Notice>,
    /// Counts the toasts, so that the timer of an earlier one does not take down a later one.
    pub(crate) said: u64,
    /// Scroll offset and visible height of the notepad.
    pub(crate) pad_view: (f32, f32),
    /// As last drawn: the width the notepad's text and results share, and the text's part, where its lines wrap.
    pub(crate) pad_widths: std::cell::Cell<(f32, f32)>,
}

/// The modes in the order the tabs show them.
pub const MODES: [Mode; 6] = [
    Mode::Basic,
    Mode::Scientific,
    Mode::Programmer,
    Mode::Graphing,
    Mode::Converter,
    Mode::Notepad,
];

pub fn mode_label(m: Mode) -> String {
    match m {
        Mode::Basic => fl!("mode-basic"),
        Mode::Scientific => fl!("mode-scientific"),
        Mode::Programmer => fl!("mode-programmer"),
        Mode::Graphing => fl!("mode-graphing"),
        Mode::Converter => fl!("mode-converter"),
        Mode::Notepad => fl!("mode-notepad"),
    }
}

impl Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;
    const APP_ID: &'static str = crate::APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, _: Flags) -> (Self, Task<Message>) {
        crate::fl::init();
        core.set_header_title(String::new());
        // No navigation bar, so no margin is kept for one.
        core.nav_bar_set_toggled(false);
        let paths = Paths::from_env();
        // Before anything is read: what an earlier run deleted and never finished deleting comes back.
        let recovered = undo::recover(&paths);
        for kind in recovered.failed {
            cosmic_ext_log::warning!(
                "undo-recover-failed",
                "A deleted item could not be put back: {kind:?}"
            );
        }
        let mut set_aside = recovered.set_aside;
        let loaded = store::load_settings(&paths);
        set_aside.extend(loaded.set_aside);
        let settings = loaded.value;
        let locale = Locale::from_env();
        let loaded = store::load_history(&paths);
        set_aside.extend(loaded.set_aside);
        let calc = Calc::new(settings.clone(), locale.clone(), loaded.value);
        let (sheet_name, sheet_list) = open_sheets(&paths, &settings);
        let loaded_sheet = sheets::load(&paths.sheets, &sheet_name);
        let pad_unreadable = loaded_sheet.is_none();
        let text = loaded_sheet.unwrap_or_default();
        let mut settings = settings;
        settings.sheet = sheet_name;
        let mut calc = calc;
        let month_first = crate::month_first();
        calc.set_month_first(month_first);
        calc.update_settings(|s| s.sheet = settings.sheet.clone());
        let rates = rates::load(&paths);
        if let Some(r) = &rates {
            calc.set_rates(r.clone());
        }
        let mut sheet = Sheet::new(&settings, &locale);
        sheet.set_rates(rates.clone(), &settings, &locale);
        sheet.set_month_first(month_first);
        sheet.set_text(&text);
        let loaded = store::load_graph(&paths);
        set_aside.extend(loaded.set_aside);
        let graph = loaded.value;
        let mut tabs = segmented_button::SingleSelectModel::default();
        for m in MODES {
            tabs.insert().text(mode_label(m)).data(m);
        }
        let at = MODES.iter().position(|m| *m == settings.mode).unwrap_or(0);
        tabs.activate_position(at as u16);
        let problems = vec![None; graph.curves.len()];
        let prog = Programmer::new(settings.engine_word(), settings.base.engine());
        let (menus, menu_actions) = Menus::new("cairn-menu");
        let mut app = App {
            core,
            menus,
            paths,
            locale,
            month_first,
            calc,
            spans: Spans::default(),
            content: text_editor::Content::with_text(&sheet.text()),
            logs: HashMap::new(),
            started: Instant::now(),
            edited_since_toast: false,
            sheet,
            tabs,
            menu_keys: keymap::menu_keys(),
            keybinds: keymap::keybinds(),
            digit_labels: DIGIT_CHOICES
                .iter()
                .map(|d| fl!("digits", count = d.to_string()))
                .collect(),
            entry_id: widget::Id::new("cairn-entry"),
            pad_id: widget::Id::new("cairn-pad"),
            scroll_id: widget::Id::new("cairn-pad-scroll"),
            history_query: String::new(),
            search_open: false,
            dialog: None,
            rename_problem: None,
            sheet_list,
            sheet_query: String::new(),
            sheet_searching: false,
            deleted_at: None,
            graph,
            graph_problems: problems,
            graph_selected: 0,
            graph_dirty: false,
            graph_edit: GraphEdit::default(),
            rates,
            rates_state: RatesState::Idle,
            prog,
            prog_id: widget::Id::new("cairn-prog"),
            conv_id: widget::Id::new("cairn-conv"),
            drawer: None,
            second_page: false,
            width: DEFAULT_SIZE.0,
            height: DEFAULT_SIZE.1,
            mode_labels: MODES.iter().map(|m| mode_label(*m)).collect(),
            angle_labels: vec![fl!("angle-deg"), fl!("angle-rad"), fl!("angle-grad")],
            word_labels: vec![
                fl!("word-byte"),
                fl!("word-word"),
                fl!("word-dword"),
                fl!("word-qword"),
            ],
            sign_labels: vec![fl!("int-unsigned"), fl!("int-signed")],
            notation_labels: vec![
                fl!("notation-normal"),
                fl!("notation-scientific"),
                fl!("notation-engineering"),
            ],
            about: helpview::about(),
            pad_dirty: false,
            pad_unreadable,
            pad_flash: false,
            copies: 0,
            pad_save_failed: false,
            graph_save_failed: false,
            toast_words: None,
            notice: None,
            said: 0,
            pad_view: (0.0, 0.0),
            pad_widths: std::cell::Cell::new((f32::INFINITY, f32::INFINITY)),
        };
        let text = app.sheet.text();
        app.log().opened(&text);
        app.refresh_spans();
        app.sync_graph_params();
        app.check_graph();
        cosmic_ext_log::debug!("mode", "started in {:?} mode", settings.mode);
        // The window does not exist yet: focus the entry once it does.
        let focus = Task::future(async {
            tokio::time::sleep(Duration::from_millis(150)).await;
            cosmic::Action::App(Message::Focus)
        });
        let rates_now = app.rates_task(false);
        let unreadable = app.tell_unreadable(set_aside);
        (
            app,
            Task::batch([menu_actions, focus, rates_now, unreadable]),
        )
    }

    fn on_close_requested(&self, id: cosmic::iced::window::Id) -> Option<Message> {
        self.menus.closed(id);
        crate::closing_ends_app(id, self.core.main_window_id()).then_some(Message::CloseRequested)
    }

    fn dialog(&self) -> Option<Element<'_, Message>> {
        view::dialog(self)
    }

    fn header_start(&self) -> Vec<Element<'_, Message>> {
        view::header_start(self)
    }

    fn header_center(&self) -> Vec<Element<'_, Message>> {
        if self.width < tabs_w(cosmic::theme::spacing().space_m) {
            let at = MODES.iter().position(|m| *m == self.mode());
            return vec![widget::dropdown(&self.mode_labels, at, Message::ModeAt).into()];
        }
        vec![
            widget::tab_bar::horizontal(&self.tabs)
                .maximum_button_width(130)
                .on_activate(Message::Mode)
                .into(),
        ]
    }

    fn on_window_resize(&mut self, id: cosmic::iced::window::Id, width: f32, height: f32) {
        if self.core.main_window_id() == Some(id) {
            self.width = width;
            self.height = height;
        }
    }

    fn header_end(&self) -> Vec<Element<'_, Message>> {
        view::header_end(self)
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![event::listen_with(|e, status, _| match e {
            IcedEvent::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                text,
                repeat,
                ..
            }) => Some(Message::Pressed {
                repeat,
                key,
                physical: physical_key,
                modifiers,
                text: text.map(|t| t.to_string()),
                captured: status == event::Status::Captured,
            }),
            _ => None,
        })];
        if self.pad_dirty || self.graph_dirty {
            subs.push(cosmic::iced::time::every(SAVE_EVERY).map(|_| Message::SaveTick));
        }
        subs.push(cosmic::iced::time::every(RATES_EVERY).map(|_| Message::RatesCheck));
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // Search and Rename put the keyboard in their own field.
        let own_field = matches!(
            message,
            Message::Menu(MenuAction::Search | MenuAction::Rename)
        );
        let refocus = !own_field
            && matches!(
                message,
                Message::Key(_)
                    | Message::Menu(_)
                    | Message::HistoryUseExpression(_)
                    | Message::HistoryUseResult(_)
                    | Message::SetNotation(_)
                    | Message::SetNotationAt(_)
                    | Message::SetAngle(_)
                    | Message::SetGraphAngle(_)
                    | Message::SetAngleAt(_)
                    | Message::SetDigits(_)
                    | Message::SetExact(_)
                    | Message::Mode(_)
                    | Message::ClearHistory
                    | Message::ToastAction
                    | Message::Focus
                    | Message::ProgFlip(_)
                    | Message::ProgBase(_)
                    | Message::ProgWord(_)
                    | Message::ProgWordAt(_)
                    | Message::ProgSigned(_)
                    | Message::ConvSwap
                    | Message::ConvCategory(_)
                    | Message::ModeAt(_)
                    | Message::CloseDrawer
                    | Message::SecondPage(_)
            );
        let asking = self.dialog.is_some();
        let failing = self.save_failing();
        let task = self.update_inner(message);
        let warning = self.follow_saves(failing);
        // A dialog that closed hands the keyboard back.
        if refocus || asking && self.dialog.is_none() {
            Task::batch([task, warning, self.focus_task()])
        } else {
            Task::batch([task, warning])
        }
    }

    fn view(&self) -> Element<'_, Message> {
        drawer::with(
            view::content(self),
            helpview::drawer(self),
            drawer::place(self.width, DRAWER_NEEDS),
        )
    }
}

impl App {
    pub fn mode(&self) -> Mode {
        self.calc.settings().mode
    }

    /// The modes with a keypad, an entry line and the history.
    pub fn is_calculator(&self) -> bool {
        matches!(
            self.mode(),
            Mode::Basic | Mode::Scientific | Mode::Programmer
        )
    }

    pub(crate) fn narrow(&self) -> bool {
        self.width < NARROW_W
    }

    /// The width the content has: the window's, less a drawer beside it.
    pub(crate) fn content_w(&self) -> f32 {
        drawer::content_room(self.width, DRAWER_NEEDS, self.drawer.is_some())
    }

    /// Whether History opens as a drawer, the content being too narrow for a pane beside the keys.
    pub(crate) fn history_in_drawer(&self) -> bool {
        let least = match self.mode() {
            Mode::Scientific | Mode::Programmer => WIDE_PANE_W,
            _ => PANE_W,
        };
        self.content_w() < least
    }

    /// The bindings as the menus print them.
    pub(crate) fn menu_keybinds(&self) -> &HashMap<KeyBind, MenuAction> {
        &self.menu_keys
    }

    pub(crate) fn core_ref(&self) -> &Core {
        &self.core
    }

    /// Where typing goes: the entry line of the calculator, or the notepad's editor.
    fn focus_task(&self) -> Task<Message> {
        match self.mode() {
            Mode::Notepad => widget::text_input::focus(self.pad_id.clone()),
            Mode::Graphing => widget::text_input::focus(widget::Id::new(format!(
                "cairn-fn-{}",
                self.graph_selected
            ))),
            Mode::Programmer => Task::batch([
                widget::text_input::focus(self.prog_id.clone()),
                widget::text_input::move_cursor_to_end(self.prog_id.clone()),
            ]),
            Mode::Converter => widget::text_input::focus(self.conv_id.clone()),
            Mode::Basic | Mode::Scientific => Task::batch([
                widget::text_input::focus(self.entry_id.clone()),
                widget::text_input::move_cursor_to_end(self.entry_id.clone()),
            ]),
        }
    }

    pub(crate) fn refresh_spans(&mut self) {
        self.spans = Spans::new(
            self.sheet.version(),
            self.sheet.rows().iter().map(|r| r.spans.clone()).collect(),
        );
    }

    pub(crate) fn save_settings(&self) {
        if let Err(e) = store::save_settings(&self.paths, self.calc.settings()) {
            cosmic_ext_log::error!(
                "settings-save-failed",
                "The settings could not be saved: {:?}",
                e.kind()
            );
        }
    }

    /// False when the file could not be written.
    pub(crate) fn save_history(&self) -> bool {
        store::save_history(&self.paths, &self.calc.history)
            .inspect_err(|e| {
                cosmic_ext_log::error!(
                    "history-save-failed",
                    "The history could not be saved: {:?}",
                    e.kind()
                );
            })
            .is_ok()
    }

    /// Whether History is on show, as a pane or as a drawer.
    pub(crate) fn history_shown(&self) -> bool {
        self.is_calculator()
            && if self.history_in_drawer() {
                self.drawer == Some(Drawer::History)
            } else {
                self.calc.settings().history_open
            }
    }

    pub(crate) fn change_settings(&mut self, f: impl FnOnce(&mut Settings)) {
        self.calc.update_settings(f);
        self.sheet.set_settings(self.calc.settings(), &self.locale);
        self.refresh_spans();
        self.save_settings();
    }

    fn set_mode(&mut self, mode: Mode) {
        self.second_page = false;
        if self.drawer.is_some() {
            self.set_drawer(None);
        }
        let at = MODES.iter().position(|m| *m == mode).unwrap_or(0);
        self.tabs.activate_position(at as u16);
        self.change_settings(|s| s.mode = mode);
    }

    pub(crate) fn copy(&mut self, text: String) -> Task<Message> {
        self.pad_flash = true;
        self.copies += 1;
        let copy = self.copies;
        let over = Task::future(async move {
            tokio::time::sleep(COPIED_FOR).await;
            cosmic::Action::App(Message::CopiedShown(copy))
        });
        Task::batch([cosmic::iced::clipboard::write(text), over])
    }

    fn update_inner(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Mode(entity) => {
                if let Some(m) = self.tabs.data::<Mode>(entity).copied() {
                    self.set_mode(m);
                }
            }
            Message::ModeAt(i) => {
                if let Some(m) = MODES.get(i) {
                    self.set_mode(*m);
                }
            }
            Message::Key(action) => self.press(action),
            Message::Entry(text) => self.calc.set_entry(&text),
            Message::EntryPasted(text) => {
                self.calc.set_entry(&text);
                return cosmic::iced::clipboard::read()
                    .map(move |clip| cosmic::Action::App(Message::PasteRead(text.clone(), clip)));
            }
            Message::PasteRead(entry, clip) => self.add_up_paste(&entry, clip.as_deref()),
            Message::SetNotation(n) => self.change_settings(|s| s.notation = n),
            Message::SetNotationAt(i) => {
                if let Some(n) = NOTATIONS.get(i) {
                    self.change_settings(|s| s.notation = *n);
                }
            }
            Message::SetAngle(a) => self.change_settings(|s| s.angle = a),
            Message::SetGraphAngle(a) => {
                self.change_settings(|s| s.graph_angle = a);
                self.check_graph();
            }
            Message::SetAngleAt(i) => {
                if let Some(a) = ANGLES.get(i) {
                    self.change_settings(|s| s.angle = *a);
                }
            }
            Message::SetDigits(i) => {
                if let Some(d) = DIGIT_CHOICES.get(i) {
                    self.change_settings(|s| s.digits = *d);
                }
            }
            Message::SetExact(on) => self.change_settings(|s| s.exact = on),
            Message::HistoryUseExpression(i) => self.use_history(i, false),
            Message::HistoryUseResult(i) => self.use_history(i, true),
            Message::HistoryQuery(q) => self.history_query = q,
            Message::HistorySearchToggle => {
                self.search_open = !self.search_open;
                self.history_query.clear();
                if self.search_open {
                    return widget::text_input::focus(widget::Id::new(HISTORY_SEARCH));
                }
            }
            Message::CancelDialog => self.dialog = None,
            Message::SaveRetry => return self.save_retry(),
            Message::SaveDiscard => return self.save_discard(),
            Message::ClearHistory => return self.clear_history(),
            Message::ToastAction => return self.toast_action(),
            Message::ToastClose => self.close_toast(),
            Message::ToastExpired(said) => self.toast_expired(said),
            // The editor keeps the keyboard behind a dialog; nothing is typed into it meanwhile.
            Message::Pad(action) if self.dialog.is_some() && action.is_edit() => {}
            Message::Pad(action) if self.pad_unreadable && action.is_edit() => {}
            Message::ShowSheetFile => open_url(&self.paths.sheets.display().to_string()),
            Message::Pad(action) => {
                self.sheet_searching = false;
                if action.is_edit() {
                    self.edit_sheet(action);
                } else {
                    self.content.perform(action);
                }
                return self.follow_cursor();
            }
            Message::PadScrolled(v) => {
                self.pad_view = (v.absolute_offset().y, v.bounds().height);
            }
            Message::CopyLine(i) => {
                if let Some(text) = self.sheet.rows().get(i).and_then(|r| r.copy.clone()) {
                    return self.copy(text);
                }
            }
            Message::ProgEntry(_)
            | Message::ProgFlip(_)
            | Message::ProgBase(_)
            | Message::ProgWord(_)
            | Message::ProgWordAt(_)
            | Message::ProgSigned(_) => self.on_programmer(message),
            Message::ConvLine(_)
            | Message::ConvSubmit
            | Message::ConvCategory(_)
            | Message::ConvAmount(_)
            | Message::ConvFrom(_)
            | Message::ConvTo(_)
            | Message::ConvSwap => self.on_converter(message),
            Message::ConvCopy(text) => return self.copy(text),
            Message::SecondPage(on) => self.second_page = on,
            Message::OpenDrawer(d) => return self.toggle_drawer(d),
            Message::CloseDrawer => self.set_drawer(None),
            Message::OpenUrl(url) => open_url(&url),
            Message::Resized(w, h) => {
                self.width = w;
                self.height = h;
            }
            Message::SaveTick => {
                if self.pad_dirty {
                    self.save_pad();
                }
                if self.graph_dirty {
                    self.save_graph();
                }
            }
            Message::Focus => {}
            Message::FocusDialog => {
                return widget::button::focus(crate::unsaved::DIALOG_PRIMARY.clone());
            }
            Message::CopiedShown(copy) => self.pad_flash &= copy != self.copies,
            Message::Menu(a) => return self.on_menu(a),
            Message::Pressed {
                key,
                physical,
                modifiers,
                text,
                captured,
                repeat,
            } => {
                if key == Key::Named(Named::Escape) && self.menus.escape(captured) {
                    return Task::none();
                }
                // With a dialog up, only its own keys do anything.
                if self.dialog.is_some() {
                    if key == Key::Named(Named::Escape) {
                        self.dialog = None;
                    } else if key == Key::Named(Named::Enter)
                        && !captured
                        && matches!(self.dialog, Some(Dialog::SaveFailed(_)))
                    {
                        return self.save_retry();
                    }
                    return Task::none();
                }
                if key == Key::Named(Named::Escape)
                    && let Some(task) = self.escape_search()
                {
                    return task;
                }
                if key == Key::Named(Named::Escape) && self.drawer.is_some() {
                    self.set_drawer(None);
                    return self.focus_task();
                }
                if let Some(a) = self
                    .keybinds
                    .iter()
                    .find(|(kb, _)| kb.matches(modifiers, &key, Some(&physical)))
                    .map(|(_, a)| *a)
                    .filter(|a| *a != MenuAction::Delete || !captured && !repeat)
                {
                    let editors = self.mode() == Mode::Notepad
                        && captured
                        && self.content.selection().is_some()
                        && matches!(a, MenuAction::CopyResult | MenuAction::CopyExpression);
                    if editors {
                        return Task::none();
                    }
                    let task = self.on_menu(a);
                    // A new mode takes the keyboard to where it is typed in, and Escape leaves it there.
                    if matches!(a, MenuAction::Mode(_) | MenuAction::Clear) {
                        return Task::batch([task, self.focus_task()]);
                    }
                    return task;
                }
                // Typing anywhere in the window goes to the entry line when nothing else took the key.
                if !captured
                    && (self.is_calculator() || self.mode() == Mode::Converter)
                    && self.drawer.is_none()
                {
                    return self.typed_anywhere(&key, modifiers, text);
                }
            }
            Message::SheetOpen(name) => {
                self.sheet_searching = false;
                if name != self.calc.settings().sheet {
                    return self.go(Then::OpenSheet(name));
                }
            }
            Message::SheetNew => return self.go(Then::NewSheet),
            Message::SheetQuery(q) => {
                self.sheet_searching = true;
                self.sheet_query = q;
            }
            Message::SheetPin => {
                let name = self.calc.settings().sheet.clone();
                self.change_settings(|s| {
                    if let Some(i) = s.pinned.iter().position(|p| *p == name) {
                        s.pinned.remove(i);
                    } else {
                        s.pinned.push(name);
                    }
                });
            }
            Message::AskRenameSheet => {
                self.rename_problem = None;
                self.dialog = Some(Dialog::RenameSheet(self.calc.settings().sheet.clone()));
                let id = widget::Id::new("cairn-rename");
                return Task::batch([
                    widget::text_input::focus(id.clone()),
                    widget::text_input::select_all(id),
                ]);
            }
            Message::RenameInput(t) => {
                self.rename_problem = None;
                self.dialog = Some(Dialog::RenameSheet(t));
            }
            Message::RenameApply => return self.apply_rename(),
            // The next sheet is under the pointer at once: the second click of a double click is not for it.
            Message::DeleteSheet if self.deleted_at.is_some_and(|t| t.elapsed() < DOUBLE_CLICK) => {
            }
            Message::DeleteSheet => {
                self.deleted_at = Some(Instant::now());
                return self.go(Then::DeleteSheet);
            }
            Message::GraphRemove(i) => return self.remove_function(i),
            Message::GraphExpr(..)
            | Message::GraphToggle(_)
            | Message::GraphSelect(_)
            | Message::Graph(_)
            | Message::GraphPicked(..)
            | Message::GraphPan(..)
            | Message::GraphZoom { .. }
            | Message::GraphZoomCenter(_)
            | Message::GraphReset => self.on_graph(message),
            Message::RatesCheck => return self.rates_task(false),
            Message::RatesUpdate => return self.rates_task(true),
            Message::RatesDone(found) => self.rates_done(found),
            Message::Surface(a) => self.menus.send(a),
            Message::CloseRequested => return self.go(Then::Quit),
        }
        Task::none()
    }

    fn typed_anywhere(
        &mut self,
        key: &Key,
        modifiers: Modifiers,
        text: Option<String>,
    ) -> Task<Message> {
        if modifiers.control() || modifiers.alt() || modifiers.logo() {
            return Task::none();
        }
        let typed = text.filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()));
        match key {
            Key::Named(Named::Enter) if self.mode() == Mode::Converter => {
                self.on_converter(Message::ConvSubmit)
            }
            Key::Named(Named::Enter) => self.press(Action::Equals),
            Key::Named(Named::Backspace) if self.is_calculator() => self.press(Action::Backspace),
            _ => match typed {
                Some(t) => self.type_anywhere(&t),
                None => return Task::none(),
            },
        }
        self.focus_task()
    }

    /// Several pasted lines become a sum in place of the run-together digits the field made of them.
    fn add_up_paste(&mut self, entry: &str, clipboard: Option<&str>) {
        let Some(clipboard) = clipboard else {
            return;
        };
        let Some(sum) = sum_of_lines(clipboard) else {
            return;
        };
        let run_together: String = clipboard.chars().filter(|c| !c.is_control()).collect();
        if let Some(at) = entry.rfind(&run_together) {
            let mut joined = entry.to_string();
            joined.replace_range(at..at + run_together.len(), &sum);
            self.calc.set_entry(&joined);
        }
    }

    pub(crate) fn press(&mut self, action: Action) {
        if self.mode() == Mode::Programmer {
            return self.press_programmer(action);
        }
        let before = self.calc.history.entries().len();
        let now = crate::now();
        let settings_before = self.calc.settings().clone();
        self.calc.apply(action, now);
        if self.calc.history.entries().len() != before {
            self.save_history();
        }
        if *self.calc.settings() != settings_before {
            self.sheet.set_settings(self.calc.settings(), &self.locale);
            self.refresh_spans();
            self.save_settings();
        }
    }

    /// Ctrl+N: a new function in the graph, a new sheet in the notepad.
    fn new_item(&mut self) -> Task<Message> {
        match self.mode() {
            Mode::Graphing => {
                if let Some(i) = self.graph.add() {
                    self.graph_selected = i;
                    self.graph_changed();
                    return widget::text_input::focus(widget::Id::new(format!("cairn-fn-{i}")));
                }
                Task::none()
            }
            Mode::Notepad => self.go(Then::NewSheet),
            _ => Task::none(),
        }
    }

    /// Whether a menu entry can be used now.
    pub(crate) fn enabled(&self, a: MenuAction) -> bool {
        let mode = self.mode();
        let sheets = mode == Mode::Notepad;
        match a {
            MenuAction::Undo => self.can_undo(),
            MenuAction::Redo => self.can_redo(),
            MenuAction::CopyResult | MenuAction::CopyExpression => mode != Mode::Graphing,
            MenuAction::Swap => mode == Mode::Converter,
            MenuAction::Clear => self.is_calculator() || mode == Mode::Converter,
            MenuAction::ClearHistory => {
                self.is_calculator() && !self.calc.history.entries().is_empty()
            }
            MenuAction::Search => sheets || self.is_calculator(),
            MenuAction::Rename | MenuAction::Pin | MenuAction::Delete => sheets,
            MenuAction::New => sheets || mode == Mode::Graphing,
            MenuAction::ToggleHistory | MenuAction::ToggleExact => self.is_calculator(),
            MenuAction::Mode(_)
            | MenuAction::Shortcuts
            | MenuAction::About
            | MenuAction::CloseWindow
            | MenuAction::Quit => true,
        }
    }

    /// Ctrl+F: the list of sheets in the notepad, the history beside a keypad.
    fn search(&mut self) -> Task<Message> {
        if self.mode() == Mode::Notepad {
            if self.content_w() < padview::SHEETS_W {
                self.set_drawer(Some(Drawer::Sheets));
            }
            self.sheet_searching = true;
            return widget::text_input::focus(widget::Id::new(SHEET_SEARCH));
        }
        if !self.history_shown() {
            let shown = self.on_menu(MenuAction::ToggleHistory);
            let focus = self.search();
            return Task::batch([shown, focus]);
        }
        self.search_open = true;
        widget::text_input::focus(widget::Id::new(HISTORY_SEARCH))
    }

    /// Escape in a search: the first press empties it, the next closes it. None when there is no search.
    fn escape_search(&mut self) -> Option<Task<Message>> {
        let focus = |id: &'static str| widget::text_input::focus(widget::Id::new(id));
        if self.mode() == Mode::Notepad {
            if !self.sheet_query.is_empty() {
                self.sheet_query.clear();
                return Some(focus(SHEET_SEARCH));
            }
            if std::mem::take(&mut self.sheet_searching) && self.drawer.is_none() {
                return Some(self.focus_task());
            }
        } else if self.search_open && self.history_shown() {
            if !self.history_query.is_empty() {
                self.history_query.clear();
                return Some(focus(HISTORY_SEARCH));
            }
            self.search_open = false;
            return Some(self.focus_task());
        }
        None
    }

    fn on_menu(&mut self, a: MenuAction) -> Task<Message> {
        match a {
            MenuAction::CopyResult => return self.copy_shown_result(),
            MenuAction::CopyExpression => return self.copy_shown_expression(),
            MenuAction::Undo => return self.undo(),
            MenuAction::Redo => return self.redo(),
            // These are for the sheets and for what can be searched.
            a if !self.enabled(a) => {}
            MenuAction::Search => return self.search(),
            MenuAction::Rename => return self.update_inner(Message::AskRenameSheet),
            MenuAction::Pin => return self.update_inner(Message::SheetPin),
            MenuAction::Delete => return self.update_inner(Message::DeleteSheet),
            MenuAction::Clear => self.clear_line(),
            MenuAction::ClearHistory => return self.clear_history(),
            MenuAction::Swap if self.mode() == Mode::Converter => {
                self.on_converter(Message::ConvSwap)
            }
            MenuAction::Swap => {}
            MenuAction::New => return self.new_item(),
            // The other modes have no history to show.
            MenuAction::ToggleHistory if !self.is_calculator() => {}
            MenuAction::ToggleHistory if self.history_in_drawer() => {
                return self.toggle_drawer(Drawer::History);
            }
            MenuAction::ToggleHistory => {
                self.change_settings(|s| s.history_open = !s.history_open);
            }
            MenuAction::ToggleExact => self.change_settings(|s| s.exact = !s.exact),
            MenuAction::Mode(m) => self.set_mode(m),
            MenuAction::Shortcuts => return self.toggle_drawer(Drawer::Keys),
            MenuAction::About => return self.toggle_drawer(Drawer::About),
            MenuAction::CloseWindow | MenuAction::Quit => return self.go(Then::Quit),
        }
        Task::none()
    }
}

/// Opens a web page with the desktop's handler.
pub(crate) fn open_url(url: &str) {
    match std::process::Command::new("xdg-open").arg(url).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => cosmic_ext_log::error!(
            "link-failed",
            "The link could not be opened: {:?}",
            e.kind()
        ),
    }
}
