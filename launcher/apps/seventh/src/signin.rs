//! The card of whoever is not logged in: entering an account, or making one.
//! Two forms that share the pseudo; [`crate::online`] sends what they hold.
use crate::{theme, world};
use eframe::egui::{self, Color32, CursorIcon, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, pos2, text_edit::TextEditState, vec2};
use egui_phosphor::regular as ph;

/// What the server takes (`online/server/src/db.rs`, `check_login` and `check_password`).
const LOGIN: std::ops::RangeInclusive<usize> = 3..=24;
const PASSWORD_LEAST: usize = 8;
const PASSWORD_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Login,
    Password,
    Again,
}

impl Field {
    fn id(self) -> Id {
        Id::unique(("signin", self as u8))
    }
}

#[derive(Default)]
pub struct Form {
    /// Making an account; else entering one.
    pub register: bool,
    pub login: String,
    password: String,
    again: String,
    /// Whether each password is shown as it is.
    shown: [bool; 2],
    /// Where to write next.
    focus: Option<Field>,
    send: bool,
    /// On the screen since it was last left.
    open: bool,
    /// What it took on the screen.
    pub height: f32,
}

/// How a field is doing, and what its line says.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    /// Not there yet.
    Todo,
    Good,
    /// Good, with something to know.
    Note,
    Wrong,
}

type Rule = (Mark, String);

fn login_rule(login: &str) -> Rule {
    let login = login.trim();
    let n = login.chars().count();
    if !login.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        (Mark::Wrong, "Que des lettres sans accent, des chiffres et _".into())
    } else if n > *LOGIN.end() {
        (Mark::Wrong, "24 caractères au plus".into())
    } else {
        (if LOGIN.contains(&n) { Mark::Good } else { Mark::Todo }, "3 à 24 lettres, chiffres ou _".into())
    }
}

fn password_rule(password: &str) -> Rule {
    let n = password.chars().count();
    if password.chars().any(char::is_control) {
        (Mark::Wrong, "Il contient un caractère invisible\u{a0}: tape-le à la main".into())
    } else if password.len() > PASSWORD_BYTES {
        (Mark::Wrong, "Trop long".into())
    } else if n == 0 {
        (Mark::Todo, "8 caractères au moins, ceux que tu veux".into())
    } else if n < PASSWORD_LEAST {
        let left = PASSWORD_LEAST - n;
        (Mark::Todo, format!("Encore {left} caractère{}", if left > 1 { "s" } else { "" }))
    } else if password.trim() != password {
        (Mark::Note, "L'espace au bord compte dans le mot de passe".into())
    } else {
        (Mark::Good, "8 caractères au moins".into())
    }
}

fn again_rule(password: &str, again: &str) -> Rule {
    if again.is_empty() {
        (Mark::Todo, "Le même, pour être sûr".into())
    } else if again == password {
        (Mark::Good, "Les deux sont identiques".into())
    } else if password.starts_with(again) {
        (Mark::Todo, "Continue…".into())
    } else {
        (Mark::Wrong, "Les deux mots de passe sont différents".into())
    }
}

/// Emptied, and its bytes with it.
fn wipe(text: &mut String) {
    let mut bytes = std::mem::take(text).into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

impl Form {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// What is sent: the pseudo, without the blanks a paste leaves around it, and the password as
    /// it was typed. None: something is not right yet.
    pub fn filled(&self) -> Option<(String, String)> {
        self.todo().is_none().then(|| (self.login.trim().to_string(), self.password.clone()))
    }

    fn rule(&self, field: Field) -> Rule {
        match field {
            Field::Login => login_rule(&self.login),
            Field::Password => password_rule(&self.password),
            Field::Again => again_rule(&self.password, &self.again),
        }
    }

    /// The first field that is not right yet. An account that exists has its password, whatever
    /// the rules are now.
    fn todo(&self) -> Option<Field> {
        let bad = |f: &Field| match f {
            Field::Password if !self.register => self.password.is_empty(),
            f => !matches!(self.rule(*f).0, Mark::Good | Mark::Note),
        };
        self.fields().iter().copied().find(bad)
    }

    fn fields(&self) -> &'static [Field] {
        if self.register { &[Field::Login, Field::Password, Field::Again] } else { &[Field::Login, Field::Password] }
    }

    /// No password stays, shown or not, nor in what Ctrl+Z would bring back.
    pub fn leave(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        wipe(&mut self.password);
        wipe(&mut self.again);
        for f in [Field::Password, Field::Again] {
            // The state is shared: emptied, then replaced.
            if let Some(mut state) = TextEditState::load(ctx, f.id()) {
                state.clear_undoer();
            }
            TextEditState::default().store(ctx, f.id());
        }
        (self.shown, self.focus, self.send, self.open) = ([false; 2], None, false, false);
    }

    /// The other form, with the same pseudo.
    fn switch(&mut self, ctx: &egui::Context) {
        self.leave(ctx);
        self.register = !self.register;
    }

    /// After a refusal: where to correct it.
    pub fn correct(&mut self, field: Field) {
        self.focus = Some(field);
    }

    /// Filled by `shot.rs`.
    #[cfg(debug_assertions)]
    pub fn fill(&mut self, register: bool, typed: [&str; 3], shown: bool, send: bool) {
        let [login, password, again] = typed.map(str::to_string);
        *self = Form { register, login, password, again, shown: [shown; 2], send, open: true, focus: None, height: 0.0 };
        self.focus = self.todo();
    }

    /// Draws the form; true when it is to be sent. `low`: there is little height. `error`: why
    /// the last one was refused.
    pub fn draw(&mut self, ui: &mut egui::Ui, low: bool, busy: bool, error: &mut Option<String>) -> bool {
        let top = ui.cursor().top();
        let send = self.contents(ui, low, busy, error);
        self.height = ui.min_rect().bottom() - top;
        send
    }

    fn contents(&mut self, ui: &mut egui::Ui, low: bool, busy: bool, error: &mut Option<String>) -> bool {
        if !self.open {
            self.open = true;
            self.focus = self.fields().iter().copied().find(|f| self.text(*f).is_empty());
        }
        let (title, about) = if self.register {
            ("Créer un compte", "Il gardera tes personnages.")
        } else {
            ("Connexion", "Retrouve tes personnages.")
        };
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(title).size(28.0).family(theme::bold()).color(Color32::WHITE));
        if !low {
            ui.label(RichText::new(about).color(theme::MUTED));
            ui.add_space(8.0);
        }
        for f in self.fields() {
            let title = match f {
                Field::Login => "Pseudo",
                Field::Password => "Mot de passe",
                Field::Again => "Mot de passe, une deuxième fois",
            };
            if !low {
                ui.add_space(6.0);
            }
            if self.field(ui, *f, title) {
                *error = None;
            }
        }
        let todo = self.todo();
        let no = if busy {
            Some("Un instant…")
        } else {
            todo.map(|f| match f {
                Field::Login => "Il manque un pseudo valable.",
                Field::Password => "Il manque le mot de passe.",
                Field::Again => "Tape le même mot de passe une deuxième fois.",
            })
        };
        if let Some(e) = error {
            ui.label(RichText::new(format!("{} {e}", ph::WARNING)).color(theme::BAD));
        }
        ui.add_space(if low { 0.0 } else { 6.0 });
        let (icon, text) = if self.register { (ph::USER_PLUS, "CRÉER MON COMPTE") } else { (ph::SIGN_IN, "SE CONNECTER") };
        let clicked = world::big_button(ui, icon, text, no);
        let send = std::mem::take(&mut self.send) || clicked;
        ui.add_space(4.0);
        let other = if self.register { "J'ai déjà un compte" } else { "Créer un compte" };
        let link = egui::Button::new(RichText::new(other).family(theme::semibold()).color(theme::ACCENT)).frame(false);
        let link = ui.vertical_centered(|ui| ui.add_enabled(!busy, link)).inner.on_hover_cursor(CursorIcon::PointingHand);
        if link.hovered() || link.has_focus() {
            ui.painter().hline(link.rect.x_range().shrink(14.0), link.rect.bottom() - 6.0, Stroke::new(1.0, theme::ACCENT));
        }
        if link.clicked() {
            *error = None;
            self.switch(ui.ctx());
            return false;
        }
        if send && todo.is_some() {
            self.focus = todo;
        }
        send && no.is_none()
    }

    fn text(&self, field: Field) -> &String {
        match field {
            Field::Login => &self.login,
            Field::Password => &self.password,
            Field::Again => &self.again,
        }
    }

    /// One field, its title and the line under it; true when it was written in.
    fn field(&mut self, ui: &mut egui::Ui, field: Field, title: &str) -> bool {
        let secret = field != Field::Login;
        let eye = (field == Field::Again) as usize;
        let shown = !secret || self.shown[eye];
        let text = match field {
            Field::Login => &mut self.login,
            Field::Password => &mut self.password,
            Field::Again => &mut self.again,
        };
        ui.label(RichText::new(title).family(theme::semibold()));
        let edit = egui::TextEdit::singleline(text)
            .id(field.id())
            .password(!shown)
            .margin(egui::Margin { left: 14, right: if secret { 46 } else { 14 }, top: 9, bottom: 9 })
            .desired_width(f32::INFINITY);
        let r = ui.add(edit);
        if self.focus == Some(field) {
            self.focus = None;
            r.request_focus();
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.send = true;
        }
        if secret {
            // Not in the way of Tab, which goes from field to field.
            let at = Rect::from_min_max(pos2(r.rect.right() - 44.0, r.rect.top()), r.rect.max);
            let see = ui.interact(at, field.id().with("eye"), Sense::CLICK).on_hover_cursor(CursorIcon::PointingHand);
            let color = if see.hovered() { Color32::WHITE } else { theme::MUTED };
            let icon = if shown { ph::EYE_SLASH } else { ph::EYE };
            ui.painter().text(at.center(), egui::Align2::CENTER_CENTER, icon, FontId::proportional(20.0), color);
            if see.on_hover_text(if shown { "Cacher" } else { "Afficher" }).clicked() {
                self.shown[eye] = !shown;
                r.request_focus();
            }
        }
        let (mark, said) = self.rule(field);
        // The rules are for a new account: of the other one, what cannot be, or could surprise.
        let told = self.register || mark == Mark::Note || (mark == Mark::Wrong && !secret);
        let edge = if told && mark == Mark::Wrong { Some(theme::BAD) } else { r.has_focus().then_some(theme::ACCENT) };
        if let Some(color) = edge {
            ui.painter().rect_stroke(r.rect, 8, Stroke::new(1.0, color), StrokeKind::Inside);
        }
        let (icon, color) = match mark {
            Mark::Todo => (ph::CIRCLE, theme::MUTED),
            Mark::Good => (ph::CHECK_CIRCLE, theme::OK),
            Mark::Note => (ph::INFO, theme::WARN),
            Mark::Wrong => (ph::WARNING_CIRCLE, theme::BAD),
        };
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        if told {
            let p = ui.painter();
            p.text(line.left_center() + vec2(2.0, 0.0), egui::Align2::LEFT_CENTER, icon, FontId::proportional(14.0), color);
            p.text(line.left_center() + vec2(22.0, 0.0), egui::Align2::LEFT_CENTER, said, FontId::proportional(12.5), color);
        }
        r.changed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, RawInput};

    #[test]
    fn each_field_says_how_it_is_doing() {
        let mark = |r: Rule| r.0;
        for (login, want) in [
            ("", Mark::Todo), ("Do", Mark::Todo), ("Dohko", Mark::Good), (" Dohko_7 ", Mark::Good),
            ("Zoé", Mark::Wrong), ("a b", Mark::Wrong), ("' OR 1=1 --", Mark::Wrong), ("a\nb", Mark::Wrong),
        ] {
            assert_eq!(mark(login_rule(login)), want, "{login:?}");
        }
        assert_eq!((mark(login_rule(&"a".repeat(24))), mark(login_rule(&"a".repeat(25)))), (Mark::Good, Mark::Wrong));
        for (password, want) in [
            ("", Mark::Todo), ("1234567", Mark::Todo), ("12345678", Mark::Good), ("é è 🔑 \"'", Mark::Good),
            (" 12345678", Mark::Note), ("12345678 ", Mark::Note), ("1234\u{0}5678", Mark::Wrong),
        ] {
            assert_eq!(mark(password_rule(password)), want, "{password:?}");
        }
        assert_eq!(mark(password_rule(&"é".repeat(129))), Mark::Wrong);
        assert_eq!(password_rule("1234567").1, "Encore 1 caractère");
        assert_eq!(["", "abc", "abd", "abcdefgh"].map(|a| mark(again_rule("abcdefgh", a))), [Mark::Todo, Mark::Todo, Mark::Wrong, Mark::Good]);
    }

    /// A window with the form alone, as the mouse and the keyboard see it.
    struct Window {
        ctx: egui::Context,
        form: Form,
        error: Option<String>,
        sent: bool,
    }

    impl Window {
        fn new(form: Form) -> Window {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut w = Window { ctx, form, error: None, sent: false };
            w.events(vec![]);
            w.events(vec![]);
            w
        }

        fn events(&mut self, events: Vec<Event>) {
            let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 700.0)));
            let input = RawInput { screen_rect, events, focused: true, ..RawInput::default() };
            let mut out = self.ctx.run_ui(input, |ui| {
                let sent = self.form.draw(ui, false, false, &mut self.error);
                self.sent |= sent;
            });
            out.textures_delta.clear();
        }

        fn key(&mut self, key: Key) {
            for pressed in [true, false] {
                self.events(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]);
            }
        }

        fn write(&mut self, text: &str) {
            self.events(vec![Event::Text(text.into())]);
        }

        fn click(&mut self, pos: egui::Pos2) {
            self.events(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.events(vec![Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
            self.events(vec![]);
        }

        fn focused(&self) -> Option<Field> {
            [Field::Login, Field::Password, Field::Again].into_iter().find(|f| self.ctx.memory(|m| m.has_focus(f.id())))
        }

        fn eye(&self, field: Field) -> egui::Pos2 {
            self.ctx.read_response(field.id().with("eye")).unwrap().rect.center()
        }
    }

    #[test]
    fn an_account_is_made_with_the_keyboard_alone() {
        let mut w = Window::new(Form { register: true, ..Form::default() });
        assert_eq!(w.focused(), Some(Field::Login));
        w.write("Dohko");
        w.key(Key::Tab);
        assert_eq!(w.focused(), Some(Field::Password));
        w.write("' OR 1=1 --é ");
        w.key(Key::Enter);
        assert!(!w.sent, "a field is missing");
        assert_eq!(w.focused(), Some(Field::Again), "Enter goes to it");
        w.write("' OR 1=1 --é");
        w.key(Key::Enter);
        assert!(!w.sent && w.form.filled().is_none(), "the space at the end is one more character");
        w.write(" ");
        w.key(Key::Enter);
        assert!(w.sent);
        assert_eq!(w.form.filled(), Some(("Dohko".into(), "' OR 1=1 --é ".into())));
    }

    #[test]
    fn the_eye_shows_one_password_and_leaving_hides_and_wipes_both() {
        let mut w = Window::new(Form { register: true, login: "Dohko".into(), ..Form::default() });
        assert_eq!(w.focused(), Some(Field::Password), "the pseudo is there already");
        w.write("correct horse");
        w.click(w.eye(Field::Password));
        assert_eq!((w.form.shown, w.focused()), ([true, false], Some(Field::Password)));
        w.click(w.eye(Field::Again));
        w.click(w.eye(Field::Again));
        assert_eq!((w.form.shown, w.focused()), ([true, false], Some(Field::Again)));
        w.error = Some("Ce pseudo est déjà pris.".into());
        w.write("correct");
        assert_eq!(w.error, None, "written in: the refusal was about something else");
        let ctx = w.ctx.clone();
        w.form.switch(&ctx);
        w.events(vec![]);
        w.events(vec![]);
        assert_eq!((w.form.register, w.form.login.as_str(), w.form.shown), (false, "Dohko", [false; 2]));
        assert!(w.form.password.is_empty() && w.form.again.is_empty());
        let undo = Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
        w.events(vec![undo]);
        assert!(w.form.password.is_empty(), "nothing to bring back");
        // An account from before has the password it has.
        w.write("court");
        assert_eq!(w.form.filled(), Some(("Dohko".into(), "court".into())));
    }
}
