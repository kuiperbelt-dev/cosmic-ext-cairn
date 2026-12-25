//! The window: header, modes, keys, and the saving of everything that must survive a reload.

use std::collections::HashMap;
use std::time::Duration;

use cairn_core::graph::Graph;
use cairn_core::graph_edit::GraphEdit;
use cairn_core::keys::Action;
use cairn_core::sheets::{self, NameProblem, SheetInfo};
use cairn_core::store::{self, Paths};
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
use crate::menus::Menus;
pub use crate::message::{Dialog, Drawer, Message, RatesState};
use crate::padview::Spans;
use crate::unsaved::Then;
use crate::view;

/// What a second start can ask of the running window. Cairn takes none.
#[derive(Clone, Debug, Default)]
pub struct Flags;

impl cosmic::app::CosmicFlags for Flags {
    type SubCommand = String;
    type Args = Vec<String>;
}

/// The window's first size.
pub const DEFAULT_SIZE: (f32, f32) = (1100.0, 720.0);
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
const PANE_W: f32 = 640.0;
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
    pub(crate) menus: Menus,
    pub(crate) paths: Paths,
    pub(crate) locale: Locale,
    pub(crate) calc: Calc,
    pub(crate) sheet: Sheet,
    pub(crate) content: text_editor::Content,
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
    pub(crate) pad_flash: bool,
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
        let paths = Paths::from_env();
        // Before anything is read: what an earlier run deleted and never finished deleting comes back.
        let recovered = undo::recover(&paths);
        for kind in recovered.failed {
            eprintln!(
                "{} could not put a deleted item back: {kind:?}",
                crate::clock()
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
        let text = sheets::read(&paths.sheets, &sheet_name);
        let mut settings = settings;
        settings.sheet = sheet_name;
        let mut calc = calc;
        calc.update_settings(|s| s.sheet = settings.sheet.clone());
        let rates = rates::load(&paths);
        if let Some(r) = &rates {
            calc.set_rates(r.clone());
        }
        let mut sheet = Sheet::new(&settings, &locale);
        sheet.set_rates(rates.clone(), &settings, &locale);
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
            calc,
            spans: Spans::default(),
            content: text_editor::Content::with_text(&sheet.text()),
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
            pad_flash: false,
            pad_save_failed: false,
            graph_save_failed: false,
            toast_words: None,
            notice: None,
            said: 0,
            pad_view: (0.0, 0.0),
            pad_widths: std::cell::Cell::new((f32::INFINITY, f32::INFINITY)),
        };
        app.refresh_spans();
        app.sync_graph_params();
        app.check_graph();
        eprintln!("{} started in {:?} mode", crate::clock(), settings.mode);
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

    fn context_drawer(&self) -> Option<cosmic::app::context_drawer::ContextDrawer<'_, Message>> {
        helpview::drawer(self)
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
                ..
            }) => Some(Message::Pressed {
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
        let refocus = matches!(
            message,
            Message::Key(_)
                | Message::Menu(_)
                | Message::HistoryUseExpression(_)
                | Message::HistoryUseResult(_)
                | Message::SetNotation(_)
                | Message::SetNotationAt(_)
                | Message::SetAngle(_)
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
        view::content(self)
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

    /// Whether History opens as a drawer, the window being too narrow for a pane beside the keys.
    pub(crate) fn history_in_drawer(&self) -> bool {
        let least = match self.mode() {
            Mode::Scientific | Mode::Programmer => WIDE_PANE_W,
            _ => PANE_W,
        };
        self.width < least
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
            Mode::Graphing => Task::none(),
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
            eprintln!("{} could not save settings: {:?}", crate::clock(), e.kind());
        }
    }

    /// False when the file could not be written.
    pub(crate) fn save_history(&self) -> bool {
        store::save_history(&self.paths, &self.calc.history)
            .inspect_err(|e| {
                eprintln!("{} could not save history: {:?}", crate::clock(), e.kind());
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
        cosmic::iced::clipboard::write(text)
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
            Message::SetNotation(n) => self.change_settings(|s| s.notation = n),
            Message::SetNotationAt(i) => {
                if let Some(n) = NOTATIONS.get(i) {
                    self.change_settings(|s| s.notation = *n);
                }
            }
            Message::SetAngle(a) => self.change_settings(|s| s.angle = a),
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
                    return widget::text_input::focus(widget::Id::new("cairn-history-search"));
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
            Message::Pad(action) => {
                let edit = action.is_edit();
                self.content.perform(action);
                if edit {
                    self.pad_flash = false;
                    self.sheet.set_text(&self.content.text());
                    self.refresh_spans();
                    self.pad_dirty = true;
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
            Message::Menu(a) => return self.on_menu(a),
            Message::Pressed {
                key,
                physical,
                modifiers,
                text,
                captured,
            } => {
                if key == Key::Named(Named::Escape) && self.menus.close() {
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
                if key == Key::Named(Named::Escape) && self.drawer.is_some() {
                    self.set_drawer(None);
                    return self.focus_task();
                }
                if let Some(a) = self
                    .keybinds
                    .iter()
                    .find(|(kb, _)| kb.matches(modifiers, &key, Some(&physical)))
                    .map(|(_, a)| *a)
                {
                    return self.on_menu(a);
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
                if name != self.calc.settings().sheet {
                    return self.go(Then::OpenSheet(name));
                }
            }
            Message::SheetNew => return self.go(Then::NewSheet),
            Message::SheetQuery(q) => self.sheet_query = q,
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
            Message::DeleteSheet => return self.go(Then::DeleteSheet),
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

    fn on_menu(&mut self, a: MenuAction) -> Task<Message> {
        match a {
            MenuAction::CopyResult => return self.copy_shown_result(),
            MenuAction::CopyExpression => return self.copy_shown_expression(),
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
        Err(e) => eprintln!("{} could not open the link: {:?}", crate::clock(), e.kind()),
    }
}
