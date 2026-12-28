//! What the app does for the programmer and converter modes, the currency rates, the drawer, and the actions
//! that depend on the mode: copy, clear, history entries.

use cairn_core::keys::Action;
use cairn_core::{BaseChoice, Mode, WordChoice, rates};
use calc_engine::{Context, Options, Rates};
use cosmic::app::Task;
use cosmic::widget;

use crate::app::{App, Drawer, Message, RatesState};
use crate::rates_net;

impl App {
    pub(crate) fn set_drawer(&mut self, drawer: Option<Drawer>) {
        self.drawer = drawer;
    }

    pub(crate) fn toggle_drawer(&mut self, drawer: Drawer) -> Task<Message> {
        let next = (self.drawer != Some(drawer)).then_some(drawer);
        self.set_drawer(next);
        Task::none()
    }

    pub(crate) fn press_programmer(&mut self, action: Action) {
        let before = self.calc.history.entries().len();
        self.prog
            .apply(action, &mut self.calc.history, crate::now());
        if self.calc.history.entries().len() != before {
            self.save_history();
        }
    }

    pub(crate) fn on_programmer(&mut self, message: Message) {
        match message {
            Message::ProgEntry(t) => self.prog.set_entry(&t),
            Message::ProgFlip(bit) => self.prog.flip(bit),
            Message::ProgBase(base) => self.set_base(base),
            Message::ProgWord(word) => self.set_word(word, self.calc.settings().signed),
            Message::ProgWordAt(i) => {
                let words = [
                    WordChoice::Byte,
                    WordChoice::Word,
                    WordChoice::DWord,
                    WordChoice::QWord,
                ];
                if let Some(w) = words.get(i) {
                    self.set_word(*w, self.calc.settings().signed);
                }
            }
            Message::ProgSigned(signed) => self.set_word(self.calc.settings().word, signed),
            _ => {}
        }
    }

    fn set_base(&mut self, base: BaseChoice) {
        self.prog.set_base(base.engine());
        self.change_settings(|s| s.base = base);
    }

    fn set_word(&mut self, word: WordChoice, signed: bool) {
        self.change_settings(|s| {
            s.word = word;
            s.signed = signed;
        });
        self.prog.set_word(self.calc.settings().engine_word());
    }

    /// What the converter's conversions are worked out with: the digits, the locale and the rates.
    pub(crate) fn conv_context(&self) -> Context {
        let s = self.calc.settings();
        let mut ctx = Context::with_options(Options {
            angle: s.angle.engine(),
            digits: s.digits,
            locale: self.locale.clone(),
            ..Options::default()
        });
        if let Some(r) = &self.rates {
            ctx.set_rates(r.clone());
        }
        ctx
    }

    pub(crate) fn on_converter(&mut self, message: Message) {
        if let Message::ConvSubmit = message {
            return self.keep_conversion();
        }
        self.change_settings(|s| match message {
            Message::ConvLine(t) => s.converter.set_line(&t),
            Message::ConvCategory(id) => s.converter.set_category(id),
            Message::ConvAmount(t) => s.converter.set_amount(&t),
            Message::ConvFrom(code) => s.converter.set_from(code),
            Message::ConvTo(code) => s.converter.set_to(code),
            Message::ConvSwap => s.converter.swap(),
            _ => {}
        });
    }

    /// Enter in the converter puts the line and its result in the history.
    fn keep_conversion(&mut self) {
        let conv = &self.calc.settings().converter;
        let Some(Ok(value)) = conv.line_result(&self.conv_context()) else {
            return;
        };
        let line = conv.line.clone();
        self.calc.history.push(cairn_core::HistoryEntry {
            expr: line,
            result: value.text,
            copy: value.copy,
            at: crate::now(),
        });
        self.save_history();
    }

    /// Text typed with no field focused.
    pub(crate) fn type_anywhere(&mut self, text: &str) {
        match self.mode() {
            Mode::Programmer => self.prog.type_text(text),
            Mode::Converter => {
                let line = format!("{}{text}", self.calc.settings().converter.line);
                self.on_converter(Message::ConvLine(line));
            }
            _ => self.calc.type_text(text),
        }
    }

    pub(crate) fn use_history(&mut self, index: usize, result: bool) {
        if self.mode() == Mode::Programmer {
            if let Some(e) = self.calc.history.entries().get(index) {
                if result {
                    self.prog.use_result(&e.copy);
                } else {
                    self.prog.use_expression(&e.expr);
                }
            }
        } else if result {
            self.calc.use_result(index);
        } else {
            self.calc.use_expression(index);
        }
        if self.drawer == Some(Drawer::History) {
            self.set_drawer(None);
        }
    }

    pub(crate) fn copy_shown_result(&mut self) -> Task<Message> {
        let text = match self.mode() {
            Mode::Basic | Mode::Scientific => self.calc.copy_result(),
            Mode::Programmer => Some(self.prog.copy_result()),
            Mode::Converter => {
                let conv = &self.calc.settings().converter;
                conv.line_result(&self.conv_context())
                    .and_then(Result::ok)
                    .map(|v| v.copy)
            }
            Mode::Notepad => self.line_row().and_then(|r| r.copy.clone()),
            // In the graph these keys belong to the text fields.
            Mode::Graphing => None,
        };
        text.map_or_else(Task::none, |t| self.copy(t))
    }

    pub(crate) fn copy_shown_expression(&mut self) -> Task<Message> {
        let text = match self.mode() {
            Mode::Basic | Mode::Scientific => self.calc.copy_expression(),
            Mode::Programmer => self.prog.copy_expression(),
            Mode::Converter => Some(self.calc.settings().converter.line.clone()),
            Mode::Notepad => {
                let line = self.content.cursor().position.line;
                self.content
                    .line(line)
                    .map(|l| l.text.to_string())
                    .filter(|t| !t.is_empty())
            }
            Mode::Graphing => None,
        };
        text.map_or_else(Task::none, |t| self.copy(t))
    }

    /// The row of the line the cursor is on.
    fn line_row(&self) -> Option<&cairn_core::Row> {
        self.sheet.rows().get(self.content.cursor().position.line)
    }

    pub(crate) fn clear_line(&mut self) {
        match self.mode() {
            Mode::Basic | Mode::Scientific => self.press(Action::Clear),
            Mode::Programmer => self.press_programmer(Action::Clear),
            Mode::Converter => self.change_settings(|s| {
                s.converter.set_amount("");
                s.converter.line.clear();
            }),
            Mode::Notepad | Mode::Graphing => {}
        }
    }

    /// Downloads the rates when due, or now when asked.
    pub(crate) fn rates_task(&mut self, asked: bool) -> Task<Message> {
        if rates_net::offline() {
            if asked {
                self.rates_state = RatesState::Failed;
            }
            return Task::none();
        }
        let paths = self.paths.clone();
        let now = crate::now();
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if !asked && !rates::due(&rates::load_meta(&paths), &today, now) {
            return Task::none();
        }
        self.rates_state = RatesState::Loading;
        Task::future(async move {
            let found = tokio::task::spawn_blocking(move || {
                rates_net::refresh_blocking(&paths, &today, now, asked)
            })
            .await
            .unwrap_or(Err(rates_net::Failed));
            cosmic::Action::App(Message::RatesDone(found))
        })
    }

    pub(crate) fn rates_done(&mut self, found: Result<Option<Rates>, rates_net::Failed>) {
        match found {
            Ok(new) => {
                self.rates_state = RatesState::Idle;
                if let Some(r) = new {
                    self.set_rates(r);
                }
            }
            Err(rates_net::Failed) => self.rates_state = RatesState::Failed,
        }
    }

    fn set_rates(&mut self, r: Rates) {
        self.calc.set_rates(r.clone());
        self.rates = Some(r.clone());
        self.sheet
            .set_rates(Some(r), self.calc.settings(), &self.locale);
        self.refresh_spans();
    }

    pub(crate) fn sheets_drawer_button(&self) -> widget::button::TextButton<'_, Message> {
        widget::button::standard(crate::fl!("sheets")).on_press(Message::OpenDrawer(Drawer::Sheets))
    }
}
