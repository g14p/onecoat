// SPDX-License-Identifier: GPL-3.0-or-later
//! The customize mode ("Neu hier"): who is using OneCoat, and what follows from it.
//!
//! The welcome asks how at home someone is with computers ([WELCOME]); each answer leads to a
//! further question or to a [Profile]. A profile sets the shortcuts ([Profile::preset]) and walks
//! through its own steps ([Profile::steps]): text to read, shortcuts to learn on the practice note
//! ([practice_note]), a question, a video. Every step has a back button ([Wizard::back]); a tutorial
//! left half-way is taken up again from the "Neu hier" tab ([Wizard::resume]).
//!
//! Which profile gets which features, shortcuts and tutorial steps, and why, is decided in
//! `md/profile.md`. How to add a profile is described there too; in short:
//! 1. add a [Profile] to [PROFILES] (an id for settings.json, a mascot, a preset, its steps);
//! 2. give an option of [WELCOME] (or of a question below it) `Goto::Profile("<id>")`;
//! 3. draw its mascot in `mascot.rs` if it has a new one;
//! 4. the tests in `tests/profile.rs` check that every profile can be reached.
//!
//! All of it is plain data and pure functions; the window only shows it.

use crate::flow::{CharStyle, ListKind, Paragraph, Run, TextFlow};
use crate::settings::{Action, Binding, Settings};

/// A text in German and English.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text {
    pub de: &'static str,
    pub en: &'static str,
}

impl Text {
    pub fn get(&self, de: bool) -> &'static str {
        if de { self.de } else { self.en }
    }
}

/// The picture a profile is shown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mascot {
    /// A farmer with a straw hat and a pitchfork.
    Farmer,
    /// A knight with a shield in the four Windows colours.
    WindowsKnight,
    /// A knight riding a penguin, a shield with a green and blue "N" (Neovim's colours).
    PenguinKnight,
}

/// A question with answers to pick from.
#[derive(Debug, PartialEq)]
pub struct Choice {
    pub question: Text,
    pub options: &'static [Opt],
}

/// One answer: where it leads.
#[derive(Debug, PartialEq)]
pub struct Opt {
    pub label: Text,
    pub to: Goto,
}

#[derive(Debug, PartialEq)]
pub enum Goto {
    Choice(&'static Choice),
    Profile(&'static str),
}

/// Something the practice note should look like once a step is done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Check {
    /// The line with this text is a heading of this level.
    Heading { line: &'static str, level: i32 },
    /// This word is bold.
    Bold { word: &'static str },
    /// These lines are items of this kind of list.
    List { lines: &'static [&'static str], kind: ListKind },
}

/// One step of a profile's tutorial.
#[derive(Debug, Clone, Copy)]
pub enum Step {
    /// Text to read.
    Say(Text),
    /// Learn the shortcut of [action]: the combination pressed while typing into the practice note
    /// becomes it (see [crate::settings::learnable]); [check] tells when the note is done.
    Learn { action: Action, text: Text, check: Check },
    /// A yes/no question; the answer goes into the settings.
    Ask { text: Text, yes: Text, no: Text, set: fn(&mut Settings, bool) },
    /// A video to watch, with a button that opens it. [video] names its entry in
    /// `video_urls.json` ([video_url]).
    Video { text: Text, video: &'static str },
}

/// Who uses OneCoat, and how it is set up for them. See `md/profile.md`.
#[derive(Debug)]
pub struct Profile {
    /// Its id in settings.json.
    pub id: &'static str,
    /// The short name (md/GLOSSARY.md).
    pub name: &'static str,
    pub mascot: Mascot,
    /// What the shortcuts become (from the defaults).
    pub preset: fn(&mut Settings),
    pub steps: &'static [Step],
    /// Learnt shortcuts not used for a while are recalled ([crate::usage]).
    pub reminders: bool,
    /// The set-up offers to print the shortcuts (its last page). Everyone still finds
    /// "Shortcuts ausdrucken" in the "Neu hier" tab.
    pub offers_print: bool,
}

/// The video links, by name: `video_urls.json` next to Cargo.toml, built into OneCoat. Change a
/// link there (and rebuild) without touching the code. An empty or missing link: the video step
/// says the video follows soon.
const VIDEO_URLS: &str = include_str!("../video_urls.json");

/// The links in a `video_urls.json`: entries that are non-empty strings; anything else is left out.
pub fn parse_video_urls(json: &str) -> std::collections::HashMap<String, String> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    v.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| v.as_str().filter(|u| !u.trim().is_empty()).map(|u| (k.clone(), u.trim().to_string())))
        .collect()
}

/// The link of video [name], if there is one yet.
pub fn video_url(name: &str) -> Option<String> {
    parse_video_urls(VIDEO_URLS).remove(name)
}

pub static WELCOME: Choice = Choice {
    question: Text {
        de: "Willkommen in OneCoat! Eine Notizenapp. Bitte sag mir, wie IT-affin du bist!",
        en: "Welcome to OneCoat! A notes app. Please tell me how much at home you are with computers!",
    },
    options: &[
        Opt { label: Text { de: "Ich vermeide Computer", en: "I avoid computers" }, to: Goto::Profile("rentner") },
        Opt { label: Text { de: "Ich nutze Computer gerne", en: "I like using computers" }, to: Goto::Choice(&LIKES_COMPUTERS) },
    ],
};

pub static LIKES_COMPUTERS: Choice = Choice {
    question: Text { de: "Schön! Was trifft eher zu?", en: "Nice! Which fits better?" },
    options: &[
        Opt {
            label: Text { de: "Ich kenne mich standardmäßig mit Windows-Software aus", en: "I know my way around the usual Windows software" },
            to: Goto::Profile("winlover"),
        },
        Opt {
            label: Text { de: "Ich habe schon öfter mal selber etwas programmiert und mag Linux", en: "I have programmed a few things myself and like Linux" },
            to: Goto::Profile("developer"),
        },
    ],
};

const fn t(de: &'static str, en: &'static str) -> Text {
    Text { de, en }
}

// The practice note's lines the steps point at.
const H1: &str = "Mein erster Tag mit OneCoat";
const H2: &str = "Was ich heute lerne";
const H3: &str = "Bilder vom Garten";
const BOLD_WORD: &str = "wichtig";
const SHOPPING: [&str; 3] = ["Äpfel", "Brot", "Milch"];
const MORNING: [&str; 3] = ["Aufstehen", "Kaffee kochen", "Zeitung lesen"];

static RENTNER_STEPS: [Step; 8] = [
    Step::Say(t(
        "Im Folgenden führe ich dich durch das Textbearbeiten, und zusammen legen wir Tastenkürzel fest, die für dich angenehm und intuitiv sind. Ich kann sie dir auch als PDF ausdrucken: Klick im Reiter „Neu hier“ auf den Knopf „Shortcuts ausdrucken“.\n\nWenn du erst mal die Standard-Shortcuts behalten möchtest, kannst du das Tutorial auf gut Glück hier abbrechen und später unter dem Reiter „Neu hier“ weitermachen. Schreib dir das am besten auf. :)",
        "Next I will guide you through editing text, and together we set shortcuts that feel comfortable and natural to you. I can also print them for you as a PDF: click \"Print shortcuts\" in the \"New here\" tab.\n\nIf you would rather keep the standard shortcuts for now, you can cancel the tutorial here and carry on later in the \"New here\" tab. Best write that down. :)",
    )),
    Step::Learn {
        action: Action::Heading1,
        text: t(
            "Bitte klicke in die Zeile mit der Überschrift „Mein erster Tag mit OneCoat“ und tippe deine gewohnte Tastenkombination, um eine Überschrift 1 (Überschrift der größten Stufe) zu machen. (Wenn du keine hast, tippe Strg + 1.)",
            "Please click into the line with the heading \"Mein erster Tag mit OneCoat\" and press the key combination you are used to for a heading 1 (the largest heading). (If you have none, press Ctrl + 1.)",
        ),
        check: Check::Heading { line: H1, level: 1 },
    },
    Step::Learn {
        action: Action::Heading2,
        text: t(
            "Jetzt die Zeile „Was ich heute lerne“: tippe deine gewohnte Tastenkombination für eine Überschrift 2. (Wenn du keine hast, tippe Strg + 2.)",
            "Now the line \"Was ich heute lerne\": press your usual key combination for a heading 2. (If you have none, press Ctrl + 2.)",
        ),
        check: Check::Heading { line: H2, level: 2 },
    },
    Step::Learn {
        action: Action::Heading3,
        text: t(
            "Und die Zeile „Bilder vom Garten“ wird eine Überschrift 3: tippe deine gewohnte Tastenkombination. (Wenn du keine hast, tippe Strg + 3.)",
            "And the line \"Bilder vom Garten\" becomes a heading 3: press your usual key combination. (If you have none, press Ctrl + 3.)",
        ),
        check: Check::Heading { line: H3, level: 3 },
    },
    Step::Learn {
        action: Action::Bold,
        text: t(
            "Das Wort „wichtig“ im Absatz sollte eigentlich fettgedruckt sein. Markiere es und tippe deine gewohnte Tastenkombination, um das zu ändern. Wenn du keine hast, nutze Strg + B.\n\nIch führe übrigens Buch darüber, wie oft du welche Tastenkombination genutzt hast, und erinnere dich ab und zu daran, bevor du eine wieder vergisst.",
            "The word \"wichtig\" in the paragraph should really be bold. Select it and press your usual key combination to change that. If you have none, use Ctrl + B.\n\nBy the way, I keep track of how often you use each key combination, and now and then I remind you of one before you forget it.",
        ),
        check: Check::Bold { word: BOLD_WORD },
    },
    Step::Learn {
        action: Action::BulletList,
        text: t(
            "Auf Seite 2 steht eine Einkaufsliste: „Äpfel“, „Brot“, „Milch“. Markiere die drei Zeilen und tippe deine gewohnte Tastenkombination für eine Aufzählung mit Punkten. (Wenn du keine hast, tippe Strg + Punkt.)",
            "Page 2 has a shopping list: \"Äpfel\", \"Brot\", \"Milch\". Select the three lines and press your usual key combination for a bullet list. (If you have none, press Ctrl + full stop.)",
        ),
        check: Check::List { lines: &SHOPPING, kind: ListKind::Bullet },
    },
    Step::Learn {
        action: Action::NumberedList,
        text: t(
            "Darunter: „Aufstehen“, „Kaffee kochen“, „Zeitung lesen“. Markiere die drei Zeilen und tippe deine gewohnte Tastenkombination für eine nummerierte Liste. (Wenn du keine hast, tippe Strg + /.)",
            "Below it: \"Aufstehen\", \"Kaffee kochen\", \"Zeitung lesen\". Select the three lines and press your usual key combination for a numbered list. (If you have none, press Ctrl + /.)",
        ),
        check: Check::List { lines: &MORNING, kind: ListKind::Ordered },
    },
    Step::Video {
        text: t(
            "Es würde mich freuen, dir in diesem YouTube-Video persönlich zu zeigen, wie du OneCoat von Computer zu Tablet und Handy mit Nextcloud synchronisieren kannst. Wenn du Fragen hast, schreib sie gerne unter das Video.",
            "I would be glad to show you in person, in this YouTube video, how to sync OneCoat between computer, tablet and phone with Nextcloud. If you have questions, just write them under the video.",
        ),
        video: "nextcloud_sync",
    },
];

static WINLOVER_STEPS: [Step; 1] = [Step::Say(t(
    "Du – abtrünniger Windows-User, willkommen auf meiner App. Du willst wahrscheinlich einfach Windows-Verhalten + ein paar eigene Ideen.\n\nIch richte dir die Shortcuts so ein, dass es sehr ähnlich wie OneNote funktioniert, und die Notizliste auch: Notizen in deine eigene Reihenfolge ziehen, Tab macht eine Unterseite. In den Einstellungen (Strg + ,) kannst du eigene Präferenzen ändern.",
    "You – renegade Windows user, welcome to my app. You probably just want Windows behaviour plus a few ideas of your own.\n\nI set up the shortcuts to work very much like OneNote, and the notes list too: drag notes into your own order, Tab makes a subnote. In the settings (Ctrl + ,) you can change your own preferences.",
))];

static DEVELOPER_STEPS: [Step; 1] = [Step::Say(t(
    "Du bist also schon mit Programmieren vertraut – dann tippst du hier mit Vim-Tasten.\n\nBeim Schreiben im Text und in Textfeldern führt Esc in den Normal-Modus: h j k l bewegen den Cursor, und Befehle wie 5jdd, ciw, yy und p gehen wie gewohnt; i, a oder o schreiben weiter, u macht rückgängig. Auf der Seite blättern J und K seitenweise, / sucht.\n\nBeides lässt sich in den Einstellungen (Strg + ,) ausschalten.",
    "So you are at home with programming – then you type here with vim keys.\n\nWhile writing in the text and in text boxes, Escape goes to normal mode: h j k l move the caret, and commands such as 5jdd, ciw, yy and p work as you know them; i, a or o write on, u undoes. On the page, J and K go page by page, / searches.\n\nBoth can be switched off in the settings (Ctrl + ,).",
))];

/// Settings every preset starts from: the default keys, both vim modes off (the Rentner and
/// the Winlover get none, INTENTIONS 85), notes as made and on one level.
fn base(s: &mut Settings) {
    s.reset_keys();
    s.vim_editing = false;
    s.vim_paging = false;
    s.note_order = false;
    s.subnotes = false;
    // The usage metrics stay as they are (on by default): a profile does not turn them off.
}

fn rentner_preset(s: &mut Settings) {
    base(s);
    // The reminders of learnt shortcuts count on the usage metrics.
    s.usage_metrics = true;
}

fn bind(s: &mut Settings, a: Action, b: &str) {
    if let Some(b) = Binding::parse(b) {
        s.set_binding(a, b);
    }
}

/// OneNote for Windows' shortcuts where OneCoat has the same thing.
fn winlover_preset(s: &mut Settings) {
    base(s);
    // As OneNote: pages in an order of one's own, and subpages.
    s.note_order = true;
    s.subnotes = true;
    bind(s, Action::Heading1, "Ctrl+Alt+1");
    bind(s, Action::Heading2, "Ctrl+Alt+2");
    bind(s, Action::Heading3, "Ctrl+Alt+3");
    bind(s, Action::Underline, "Ctrl+U");
    bind(s, Action::BulletList, "Ctrl+.");
    bind(s, Action::NumberedList, "Ctrl+/");
    bind(s, Action::FindNotes, "Ctrl+E");
}

/// Vim keys while typing, and on the page (h j k l, /), both on (see md/profile.md).
fn developer_preset(s: &mut Settings) {
    base(s);
    s.vim_editing = true;
    s.vim_paging = true;
}

pub static PROFILES: [Profile; 3] = [
    Profile { id: "rentner", name: "Rentner", mascot: Mascot::Farmer, preset: rentner_preset, steps: &RENTNER_STEPS, reminders: true, offers_print: true },
    Profile { id: "winlover", name: "Winlover", mascot: Mascot::WindowsKnight, preset: winlover_preset, steps: &WINLOVER_STEPS, reminders: false, offers_print: false },
    Profile { id: "developer", name: "Developer", mascot: Mascot::PenguinKnight, preset: developer_preset, steps: &DEVELOPER_STEPS, reminders: false, offers_print: false },
];

pub fn profile(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.id == id)
}

fn profile_index(id: &str) -> Option<usize> {
    PROFILES.iter().position(|p| p.id == id)
}

/// Where the customize mode is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    Choice(&'static Choice),
    /// Profile [PROFILES]\[.0\], its step .1.
    Step(usize, usize),
    /// Through: the settings can be exported, the window closed.
    Done,
}

/// The customize mode's place, with the way back.
#[derive(Debug, Clone, PartialEq)]
pub struct Wizard {
    pub stage: Stage,
    history: Vec<Stage>,
}

impl Default for Wizard {
    fn default() -> Self {
        Wizard::new()
    }
}

impl Wizard {
    pub fn new() -> Wizard {
        Wizard { stage: Stage::Choice(&WELCOME), history: vec![] }
    }

    /// Back into a tutorial left half-way ([Settings::tutorial]).
    pub fn resume(s: &Settings) -> Option<Wizard> {
        let (id, step) = s.tutorial.as_ref()?;
        let p = profile_index(id)?;
        let step = (*step).min(PROFILES[p].steps.len().saturating_sub(1));
        Some(Wizard { stage: Stage::Step(p, step), history: vec![Stage::Choice(&WELCOME)] })
    }

    pub fn profile(&self) -> Option<&'static Profile> {
        match self.stage {
            Stage::Step(p, _) => PROFILES.get(p),
            _ => None,
        }
    }

    pub fn step(&self) -> Option<&'static Step> {
        match self.stage {
            Stage::Step(p, i) => PROFILES.get(p)?.steps.get(i),
            _ => None,
        }
    }

    /// The shortcut being learnt now, if any.
    pub fn learning(&self) -> Option<Action> {
        match self.step() {
            Some(Step::Learn { action, .. }) => Some(*action),
            _ => None,
        }
    }

    fn go(&mut self, to: Stage) {
        self.history.push(self.stage);
        self.stage = to;
    }

    /// Answer [i] of the question shown. A profile chosen is set up at once (its preset).
    pub fn pick(&mut self, i: usize, s: &mut Settings) {
        let Stage::Choice(c) = self.stage else { return };
        let Some(o) = c.options.get(i) else { return };
        match o.to {
            Goto::Choice(next) => self.go(Stage::Choice(next)),
            Goto::Profile(id) => {
                let Some(p) = profile_index(id) else { return };
                (PROFILES[p].preset)(s);
                s.profile = Some(id.to_string());
                self.go(if PROFILES[p].steps.is_empty() { Stage::Done } else { Stage::Step(p, 0) });
                self.keep_place(s);
            }
        }
    }

    /// The answer to a [Step::Ask], then on.
    pub fn answer(&mut self, yes: bool, s: &mut Settings) {
        if let Some(Step::Ask { set, .. }) = self.step() {
            set(s, yes);
            self.next(s);
        }
    }

    /// On to the next step (a step to learn may be skipped: its shortcut stays as it is).
    pub fn next(&mut self, s: &mut Settings) {
        if let Stage::Step(p, i) = self.stage {
            self.go(if i + 1 < PROFILES[p].steps.len() { Stage::Step(p, i + 1) } else { Stage::Done });
            self.keep_place(s);
        }
    }

    pub fn can_back(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn back(&mut self, s: &mut Settings) {
        if let Some(prev) = self.history.pop() {
            self.stage = prev;
            self.keep_place(s);
        }
    }

    /// Stop here; the "Neu hier" tab goes on from this step later.
    pub fn cancel(&mut self, s: &mut Settings) {
        self.keep_place(s);
    }

    fn keep_place(&self, s: &mut Settings) {
        s.tutorial = match self.stage {
            Stage::Step(p, i) => Some((PROFILES[p].id.to_string(), i)),
            _ => None,
        };
    }
}

// --- the practice note ---

/// The range of chars of [word] in [p], if there.
fn find(p: &Paragraph, word: &str) -> Option<(usize, usize)> {
    let text = p.plain_text();
    let at = text.find(word)?;
    let start = text[..at].chars().count();
    Some((start, start + word.chars().count()))
}

fn para_with<'a>(flow: &'a TextFlow, line: &str) -> Option<&'a Paragraph> {
    flow.paragraphs.iter().find(|p| p.plain_text().trim() == line)
}

impl Check {
    /// Whether the practice note looks as this step wants.
    pub fn met(&self, flow: &TextFlow) -> bool {
        match *self {
            Check::Heading { line, level } => para_with(flow, line).is_some_and(|p| p.heading_level == level),
            Check::Bold { word } => flow.paragraphs.iter().any(|p| {
                let Some((a, b)) = find(p, word) else { return false };
                let mut at = 0;
                p.runs.iter().all(|r| {
                    let (s, e) = (at, at + r.text.chars().count());
                    at = e;
                    e <= a || s >= b || r.style.bold
                })
            }),
            Check::List { lines, kind } => lines.iter().all(|l| para_with(flow, l).is_some_and(|p| p.list == kind)),
        }
    }

    /// Whether the text it looks at is in [flow] at all (else the step cannot be done there).
    pub fn found(&self, flow: &TextFlow) -> bool {
        match *self {
            Check::Heading { line, .. } => para_with(flow, line).is_some(),
            Check::Bold { word } => flow.paragraphs.iter().any(|p| find(p, word).is_some()),
            Check::List { lines, .. } => lines.iter().all(|l| para_with(flow, l).is_some()),
        }
    }

    /// Do it to [flow] (for the tests: what the user is asked to do).
    #[doc(hidden)]
    pub fn fulfil(&self, flow: &mut TextFlow) {
        match *self {
            Check::Heading { line, level } => {
                if let Some(p) = flow.paragraphs.iter_mut().find(|p| p.plain_text().trim() == line) {
                    crate::flowtype::set_heading(p, level);
                }
            }
            Check::Bold { word } => {
                for p in &mut flow.paragraphs {
                    if let Some((a, b)) = find(p, word) {
                        let text: Vec<char> = p.plain_text().chars().collect();
                        let s = |r: std::ops::Range<usize>| text[r].iter().collect::<String>();
                        p.runs = vec![
                            Run { text: s(0..a), style: CharStyle::default() },
                            Run { text: s(a..b), style: CharStyle { bold: true, ..Default::default() } },
                            Run { text: s(b..text.len()), style: CharStyle::default() },
                        ];
                        p.runs.retain(|r| !r.text.is_empty());
                        return;
                    }
                }
            }
            Check::List { lines, kind } => {
                for p in flow.paragraphs.iter_mut().filter(|p| lines.contains(&p.plain_text().trim())) {
                    p.list = kind;
                }
            }
        }
    }
}

fn line(text: &str) -> Paragraph {
    Paragraph { runs: vec![Run { text: text.into(), style: CharStyle::default() }], ..Default::default() }
}

/// The practice note's text: plain, nothing formatted yet. Page 1 has headings to be and a
/// paragraph, page 2 two lists to be; the flow skips page 3 (left empty) to page 4.
pub fn practice_flow() -> TextFlow {
    let mut ps = vec![
        line(H1),
        line(H2),
        line(&format!("OneCoat ist eine Notizenapp. Hier schreibe ich Texte, male mit dem Stift und klebe Bilder ein. Dieses Wort ist {BOLD_WORD} und sollte fett sein.")),
        line(H3),
        line("Unten auf dieser Seite sind zwei Bilder. Bilder kann man mit der Hand verschieben und an den Ecken größer oder kleiner ziehen."),
    ];
    let mut shop = line("Das brauche ich zum Einkaufen:");
    shop.break_before = true;
    ps.push(shop);
    ps.extend(SHOPPING.iter().map(|l| line(l)));
    ps.push(line(""));
    ps.push(line("So fängt mein Morgen an:"));
    ps.extend(MORNING.iter().map(|l| line(l)));
    let mut last = line("Seite 3 ist leer geblieben, für deine Zeichnungen. Hier auf Seite 4 ist Platz für deine eigenen Notizen.");
    last.break_before = true;
    last.break_to_page = Some(3);
    ps.push(last);
    TextFlow { paragraphs: ps, ..Default::default() }
}

/// A simple picture for the practice note, [w]×[h] pixels: a sun over a garden ([house] false) or
/// a house in it.
fn picture(w: u32, h: u32, house: bool) -> Vec<u8> {
    use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};
    let mut pm = Pixmap::new(w, h).expect("a size above zero");
    pm.fill(Color::from_rgba8(0xbf, 0xe3, 0xff, 0xff));
    let (wf, hf) = (w as f32, h as f32);
    let fill = |pm: &mut Pixmap, path: Option<tiny_skia::Path>, rgb: [u8; 3]| {
        let mut p = Paint::default();
        p.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
        p.anti_alias = true;
        if let Some(path) = path {
            pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    };
    fill(&mut pm, PathBuilder::from_rect(Rect::from_xywh(0.0, hf * 0.7, wf, hf * 0.3).expect("inside")).into(), [0x6a, 0xb0, 0x4c]);
    fill(&mut pm, PathBuilder::from_circle(wf * 0.8, hf * 0.22, hf * 0.12), [0xff, 0xc1, 0x07]);
    if house {
        fill(&mut pm, PathBuilder::from_rect(Rect::from_xywh(wf * 0.25, hf * 0.45, wf * 0.35, hf * 0.3).expect("inside")).into(), [0xe8, 0xd5, 0xb0]);
        let mut roof = PathBuilder::new();
        roof.move_to(wf * 0.2, hf * 0.46);
        roof.line_to(wf * 0.425, hf * 0.25);
        roof.line_to(wf * 0.65, hf * 0.46);
        roof.close();
        fill(&mut pm, roof.finish(), [0xc6, 0x28, 0x28]);
        fill(&mut pm, PathBuilder::from_rect(Rect::from_xywh(wf * 0.39, hf * 0.58, wf * 0.07, hf * 0.17).expect("inside")).into(), [0x79, 0x55, 0x48]);
    } else {
        for i in 0..5 {
            let x = wf * (0.12 + 0.17 * i as f32);
            fill(&mut pm, PathBuilder::from_rect(Rect::from_xywh(x - 2.0, hf * 0.55, 4.0, hf * 0.2).expect("inside")).into(), [0x2e, 0x7d, 0x32]);
            let petal = [[0xe9, 0x1e, 0x63], [0xff, 0x98, 0x00], [0x9c, 0x27, 0xb0]][i % 3];
            fill(&mut pm, PathBuilder::from_circle(x, hf * 0.53, hf * 0.06), petal);
            fill(&mut pm, PathBuilder::from_circle(x, hf * 0.53, hf * 0.025), [0xff, 0xeb, 0x3b]);
        }
    }
    crate::editor::png(pm.data(), w, h).unwrap_or_default()
}

/// The practice note the customize mode makes: four upright A4 pages; on the first, headings to
/// be, a paragraph and two pictures; on the second, lists to be; the third empty; the fourth with
/// a last line. No text is formatted yet: that is what the tutorial does. [created] is ISO 8601.
pub fn practice_note(created: &str) -> Vec<u8> {
    let blank = crate::create::blank_portrait_note(created);
    let Ok(mut doc) = crate::doc::Doc::from_bytes(&blank) else { return blank };
    let first = doc.pages().first().cloned().unwrap_or_default();
    for _ in 0..3 {
        let mut p = first.clone();
        p["items"] = serde_json::json!([]);
        doc.pages_mut().push(p);
    }
    let (pw, ph) = (first.get("width").and_then(|v| v.as_f64()).unwrap_or(1240.0), first.get("height").and_then(|v| v.as_f64()).unwrap_or(1754.0));
    let (w, h) = (480u32, 320u32);
    let y = ph * 0.55;
    for (i, house) in [false, true].into_iter().enumerate() {
        let name = doc.add_asset("png", picture(w, h, house));
        let x = pw * 0.1 + i as f64 * (w as f64 + pw * 0.05);
        // An image's rect is [x, y, width, height] (docs/xnote-format/03-items.md).
        let item = crate::doc::image_item(&name, [x, y, w as f64, h as f64], w, h);
        if let Some(items) = doc.items_mut(0) {
            items.push(item);
        }
    }
    doc.set_entry(crate::flow::ENTRY_NAME, Some(std::sync::Arc::new(crate::flow::write(&practice_flow()))));
    doc.to_bytes().unwrap_or(blank)
}

/// The title the practice note gets.
pub const PRACTICE_TITLE: &str = "OneCoat Übung";
