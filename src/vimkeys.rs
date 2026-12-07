//! Vim keys while typing (INTENTIONS 64): a small part of vim's normal and visual mode, for the
//! flow and for text boxes. No windows, no command line, no Neovim: just moving the caret and
//! changing text the way vim's fingers expect (`hjkl`, `w b e`, `5jdd`, `ciw`, `p`, `u` …).
//!
//! One line is one line of the text: a paragraph of the flow, a line of a text box. The text is
//! reached through [VimText], so both keep their own way of storing it (the flow keeps its
//! formatting when text is yanked and put).

/// A place in the text: line, and the character in it (vim's cursor is *on* that character).
pub type Pos = (usize, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Typing as usual; Escape goes to [Mode::Normal].
    #[default]
    Insert,
    Normal,
    /// `v`: characters from where it started to the caret, both included.
    Visual,
    /// `V`: whole lines.
    VisualLine,
}

/// A key as vim sees it. Characters come as typed (Shift and the keyboard layout already
/// applied).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VKey {
    Char(char),
    Esc,
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    /// Ctrl+R.
    Redo,
}

/// What the caller has to do after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The key was taken (maybe only as part of a command not complete yet).
    Done,
    /// Not a vim key here: the caller handles it as usual (all keys in insert mode but Escape).
    Pass,
    /// `u` and Ctrl+R: undo or redo this many times.
    Undo(usize),
    Redo(usize),
    /// Escape with nothing pending in normal mode: stop typing.
    Leave,
}

/// The text vim works on.
pub trait VimText {
    /// What `y` and `d` keep for `p`.
    type Clip: Clone;
    /// At least 1 (an empty text is one empty line).
    fn line_count(&self) -> usize;
    fn line(&self, l: usize) -> Vec<char>;
    fn line_len(&self, l: usize) -> usize {
        self.line(l).len()
    }
    /// The caret (between characters: before character `.1`).
    fn cursor(&self) -> Pos;
    /// Put the caret at [head]; with [anchor], the text between them is shown selected.
    fn show(&mut self, head: Pos, anchor: Option<Pos>);
    /// The text from [a] up to [b] ([b] not included; `(l, len)` is the end of line l, `(l+1, 0)`
    /// takes its line break too), or with [lines] the whole lines a.0 ..= b.0.
    fn copy(&self, a: Pos, b: Pos, lines: bool) -> Self::Clip;
    /// Delete what [copy] would take. Deleting every line leaves one empty line.
    fn delete(&mut self, a: Pos, b: Pos, lines: bool);
    /// Put [clip] in at [at] (with [lines]: as whole lines before line `at.0`, which may be
    /// [line_count]). Returns where the put text starts and ends.
    fn put(&mut self, at: Pos, clip: &Self::Clip, lines: bool) -> (Pos, Pos);
    /// Type [text] at [at] ('\n' starts a new line); returns the place after it.
    fn insert(&mut self, at: Pos, text: &str) -> Pos;
    /// Indent lines [from] ..= [to] one step more or less.
    fn indent(&mut self, from: usize, to: usize, more: bool);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Up to the target, not including it.
    Exclusive,
    /// Including the character at the target.
    Inclusive,
    /// Whole lines.
    Lines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MotionKey {
    Left,
    Right,
    Down,
    Up,
    Word { big: bool },
    Back { big: bool },
    WordEnd { big: bool },
    LineStart,
    FirstNonBlank,
    LineEnd,
    /// `G` (to a line, or the last one).
    Last,
    /// `gg`.
    First,
    ParaNext,
    ParaPrev,
    Find { ch: char, forward: bool, till: bool },
    RepeatFind { reverse: bool },
    NextLine,
    PrevLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Motion(MotionKey),
    /// The operator twice (`dd`, `yy`, `cc`, `>>`): whole lines.
    Lines,
    /// `iw`, `aw`, `iW`, `aW`.
    Word { around: bool, big: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cmd {
    Move(MotionKey),
    Op(char, Target),
    /// A key alone: `x`, `p`, `i`, `J`, `u` …
    Key(VKey),
    Replace(char),
}

/// A parse of the keys so far.
enum Parse {
    More,
    Bad,
    Got { count: Option<usize>, cmd: Cmd },
}

/// Vim's state for one text: the mode, keys of a command not complete yet, the register.
#[derive(Debug, Clone)]
pub struct Vim<C> {
    pub mode: Mode,
    keys: Vec<VKey>,
    register: Option<(C, bool)>,
    /// The column `j` and `k` keep to (usize::MAX after `$`).
    goal: Option<usize>,
    last_find: Option<(char, bool, bool)>,
    /// Visual mode: where it started, and the moving end (on a character).
    anchor: Pos,
    head: Pos,
}

impl<C> Default for Vim<C> {
    fn default() -> Self {
        Vim { mode: Mode::Insert, keys: vec![], register: None, goal: None, last_find: None, anchor: (0, 0), head: (0, 0) }
    }
}

fn class(c: char, big: bool) -> u8 {
    if c.is_whitespace() {
        0
    } else if big || c.is_alphanumeric() || c == '_' {
        1
    } else {
        2
    }
}

fn first_non_blank(line: &[char]) -> usize {
    line.iter().position(|c| !c.is_whitespace()).unwrap_or(0)
}

/// Walking over the text as one sequence of characters, a line break ('\n') at each line's end.
struct Walk {
    lines: Vec<Vec<char>>,
}

impl Walk {
    fn new<T: VimText + ?Sized>(t: &T) -> Self {
        Walk { lines: (0..t.line_count()).map(|l| t.line(l)).collect() }
    }
    fn len(&self, l: usize) -> usize {
        self.lines[l].len()
    }
    fn at(&self, p: Pos) -> char {
        self.lines[p.0].get(p.1).copied().unwrap_or('\n')
    }
    fn next(&self, p: Pos) -> Option<Pos> {
        if p.1 < self.len(p.0) {
            Some((p.0, p.1 + 1))
        } else if p.0 + 1 < self.lines.len() {
            Some((p.0 + 1, 0))
        } else {
            None
        }
    }
    fn prev(&self, p: Pos) -> Option<Pos> {
        if p.1 > 0 {
            Some((p.0, p.1 - 1))
        } else if p.0 > 0 {
            Some((p.0 - 1, self.len(p.0 - 1)))
        } else {
            None
        }
    }
    /// An empty line counts as a word.
    fn empty_line(&self, p: Pos) -> bool {
        p.1 == 0 && self.len(p.0) == 0
    }
    fn end(&self) -> Pos {
        let l = self.lines.len() - 1;
        (l, self.len(l))
    }
    fn word(&self, start: Pos, big: bool) -> Pos {
        let mut p = start;
        // The rest of the word the caret is on (it ends at the line's end too) …
        let c = class(self.at(p), big);
        if c != 0 {
            loop {
                match self.next(p) {
                    None => return self.end(),
                    Some(n) => {
                        p = n;
                        if n.0 != start.0 || class(self.at(n), big) != c {
                            break;
                        }
                    }
                }
            }
        }
        // … then blanks and line breaks; an empty line is a word of its own.
        loop {
            if (p != start && self.empty_line(p)) || class(self.at(p), big) != 0 {
                return p;
            }
            match self.next(p) {
                Some(n) => p = n,
                None => return p,
            }
        }
    }
    fn back(&self, mut p: Pos, big: bool) -> Pos {
        // Back over blanks (an empty line stops it), then to the start of the word there.
        loop {
            match self.prev(p) {
                Some(n) => p = n,
                None => return p,
            }
            if self.empty_line(p) || class(self.at(p), big) != 0 {
                break;
            }
        }
        if self.empty_line(p) {
            return p;
        }
        let c = class(self.at(p), big);
        while let Some(n) = self.prev(p) {
            if n.0 != p.0 || class(self.at(n), big) != c {
                break;
            }
            p = n;
        }
        p
    }
    fn word_end(&self, mut p: Pos, big: bool) -> Pos {
        match self.next(p) {
            Some(n) => p = n,
            None => return p,
        }
        while class(self.at(p), big) == 0 {
            match self.next(p) {
                Some(n) => p = n,
                None => return p,
            }
        }
        let c = class(self.at(p), big);
        while let Some(n) = self.next(p) {
            if n.0 != p.0 || class(self.at(n), big) != c {
                break;
            }
            p = n;
        }
        p
    }
}

impl<C: Clone> Vim<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Keys of a command typed so far (shown nowhere; for tests).
    pub fn pending(&self) -> usize {
        self.keys.len()
    }

    /// Typing goes on as usual (as after `i`), e.g. when the caret is put somewhere new.
    pub fn insert_mode(&mut self) {
        self.mode = Mode::Insert;
        self.keys.clear();
    }

    /// Normal mode from wherever: e.g. when typing starts.
    pub fn normal_mode<T: VimText<Clip = C>>(&mut self, t: &mut T) {
        self.mode = Mode::Normal;
        self.keys.clear();
        let c = t.cursor();
        self.show_normal(t, c);
    }

    /// The caret shows as a block on its character (normal and visual mode).
    pub fn block_caret(&self) -> bool {
        self.mode != Mode::Insert
    }

    /// The visual selection as the text should show it: from, to (to not included).
    fn visual_range<T: VimText<Clip = C>>(&self, t: &T) -> (Pos, Pos) {
        let (a, b) = if self.anchor <= self.head { (self.anchor, self.head) } else { (self.head, self.anchor) };
        if self.mode == Mode::VisualLine {
            ((a.0, 0), (b.0, t.line_len(b.0)))
        } else {
            (a, (b.0, (b.1 + 1).min(t.line_len(b.0))))
        }
    }

    fn show_visual<T: VimText<Clip = C>>(&self, t: &mut T) {
        let (a, b) = self.visual_range(t);
        if self.head >= self.anchor {
            t.show(b, Some(a));
        } else {
            t.show(a, Some(b));
        }
    }

    /// Normal mode's caret: on a character, never past the line's last one.
    fn clamp_normal<T: VimText<Clip = C>>(t: &T, p: Pos) -> Pos {
        let l = p.0.min(t.line_count() - 1);
        let len = t.line_len(l);
        (l, p.1.min(len.saturating_sub(1)))
    }

    fn show_normal<T: VimText<Clip = C>>(&self, t: &mut T, p: Pos) {
        let p = Self::clamp_normal(t, p);
        t.show(p, None);
    }

    /// A key. In insert mode only Escape is taken.
    pub fn key<T: VimText<Clip = C>>(&mut self, t: &mut T, k: VKey) -> Outcome {
        if self.mode == Mode::Insert {
            if k != VKey::Esc {
                return Outcome::Pass;
            }
            self.mode = Mode::Normal;
            let c = t.cursor();
            // Leaving insert mode steps back onto the character typed last.
            self.show_normal(t, (c.0, c.1.saturating_sub(1)));
            return Outcome::Done;
        }
        if k == VKey::Esc {
            let had = !self.keys.is_empty();
            self.keys.clear();
            match self.mode {
                Mode::Visual | Mode::VisualLine => {
                    self.mode = Mode::Normal;
                    let h = self.head;
                    self.show_normal(t, h);
                    return Outcome::Done;
                }
                _ => return if had { Outcome::Done } else { Outcome::Leave },
            }
        }
        self.keys.push(k);
        let visual = matches!(self.mode, Mode::Visual | Mode::VisualLine);
        let parsed = match (visual, k) {
            // In visual mode an operator works on the selection at once.
            (true, VKey::Char(op @ ('d' | 'c' | 'y' | '>' | '<'))) if self.keys[..self.keys.len() - 1].iter().all(|k| digit(*k).is_some()) => {
                let mut i = 0;
                Parse::Got { count: read_count(&self.keys, &mut i), cmd: Cmd::Op(op, Target::Lines) }
            }
            _ => parse(&self.keys),
        };
        match parsed {
            Parse::More => Outcome::Done,
            Parse::Bad => {
                self.keys.clear();
                Outcome::Done
            }
            Parse::Got { count, cmd } => {
                self.keys.clear();
                if visual {
                    self.visual(t, count, cmd)
                } else {
                    self.normal(t, count, cmd)
                }
            }
        }
    }

    /// Where [m] takes the caret from [from]. None: it can't go there (`h` at a line's start
    /// with an operator, `f` with no such character).
    fn motion<T: VimText<Clip = C>>(&mut self, t: &T, from: Pos, m: MotionKey, count: Option<usize>) -> Option<(Pos, Kind)> {
        let n = count.unwrap_or(1).max(1);
        let w = Walk::new(t);
        let last = t.line_count() - 1;
        let nonblank = |l: usize| (l, first_non_blank(&w.lines[l]));
        Some(match m {
            MotionKey::Left => {
                if from.1 == 0 {
                    return None;
                }
                ((from.0, from.1.saturating_sub(n)), Kind::Exclusive)
            }
            MotionKey::Right => {
                let len = w.len(from.0);
                if len == 0 {
                    return None;
                }
                ((from.0, (from.1 + n).min(len)), Kind::Exclusive)
            }
            MotionKey::Down | MotionKey::Up => {
                let l = if m == MotionKey::Down { (from.0 + n).min(last) } else { from.0.saturating_sub(n) };
                if l == from.0 && n > 0 && (m == MotionKey::Down && from.0 == last || m == MotionKey::Up && from.0 == 0) {
                    return None;
                }
                let goal = *self.goal.get_or_insert(from.1);
                ((l, goal.min(w.len(l).saturating_sub(1))), Kind::Lines)
            }
            MotionKey::Word { big } => {
                let mut p = from;
                for _ in 0..n {
                    p = w.word(p, big);
                }
                (p, Kind::Exclusive)
            }
            MotionKey::Back { big } => {
                let mut p = from;
                for _ in 0..n {
                    p = w.back(p, big);
                }
                (p, Kind::Exclusive)
            }
            MotionKey::WordEnd { big } => {
                let mut p = from;
                for _ in 0..n {
                    p = w.word_end(p, big);
                }
                (p, Kind::Inclusive)
            }
            MotionKey::LineStart => ((from.0, 0), Kind::Exclusive),
            MotionKey::FirstNonBlank => (nonblank(from.0), Kind::Exclusive),
            MotionKey::LineEnd => {
                let l = (from.0 + n - 1).min(last);
                ((l, w.len(l)), Kind::Exclusive)
            }
            MotionKey::Last => (nonblank(count.map_or(last, |c| c.saturating_sub(1).min(last))), Kind::Lines),
            MotionKey::First => (nonblank(count.map_or(0, |c| c.saturating_sub(1).min(last))), Kind::Lines),
            MotionKey::ParaNext | MotionKey::ParaPrev => {
                let down = m == MotionKey::ParaNext;
                let mut l = from.0;
                for _ in 0..n {
                    // Over empty lines, then to the next empty one.
                    loop {
                        let next = if down { (l < last).then(|| l + 1) } else { l.checked_sub(1) };
                        let Some(x) = next else { break };
                        l = x;
                        if w.len(l) > 0 {
                            break;
                        }
                    }
                    loop {
                        if w.len(l) == 0 {
                            break;
                        }
                        let next = if down { (l < last).then(|| l + 1) } else { l.checked_sub(1) };
                        let Some(x) = next else { break };
                        l = x;
                    }
                }
                let to = if w.len(l) == 0 { (l, 0) } else if down { (l, w.len(l)) } else { (l, 0) };
                (to, Kind::Exclusive)
            }
            MotionKey::Find { ch, forward, till } => {
                self.last_find = Some((ch, forward, till));
                return find(&w.lines[from.0], from, ch, forward, till, n, false);
            }
            MotionKey::RepeatFind { reverse } => {
                let (ch, forward, till) = self.last_find?;
                return find(&w.lines[from.0], from, ch, forward != reverse, till, n, true);
            }
            MotionKey::NextLine => {
                if from.0 == last {
                    return None;
                }
                (nonblank((from.0 + n).min(last)), Kind::Lines)
            }
            MotionKey::PrevLine => {
                if from.0 == 0 {
                    return None;
                }
                (nonblank(from.0.saturating_sub(n)), Kind::Lines)
            }
        })
    }

    /// The range an operator works on: from, to (to not included), whole lines?
    fn range<T: VimText<Clip = C>>(&mut self, t: &T, from: Pos, target: Target, count: Option<usize>, op: char) -> Option<(Pos, Pos, bool)> {
        let n = count.unwrap_or(1).max(1);
        let last = t.line_count() - 1;
        match target {
            Target::Lines => {
                let to = (from.0 + n - 1).min(last);
                Some(((from.0, 0), (to, t.line_len(to)), true))
            }
            Target::Word { around, big } => {
                let line = t.line(from.0);
                if line.is_empty() {
                    return None;
                }
                let at = from.1.min(line.len() - 1);
                let c = class(line[at], big);
                let mut a = at;
                while a > 0 && class(line[a - 1], big) == c {
                    a -= 1;
                }
                let mut b = at + 1;
                while b < line.len() && class(line[b], big) == c {
                    b += 1;
                }
                if around {
                    let b2 = {
                        let mut e = b;
                        while e < line.len() && line[e].is_whitespace() {
                            e += 1;
                        }
                        e
                    };
                    if b2 > b {
                        b = b2;
                    } else {
                        while a > 0 && line[a - 1].is_whitespace() {
                            a -= 1;
                        }
                    }
                }
                Some(((from.0, a), (from.0, b), false))
            }
            Target::Motion(m) => {
                // `cw` on a word changes to its end, as `ce` (vim does so).
                let m = match m {
                    MotionKey::Word { big } if op == 'c' && t.line(from.0).get(from.1).is_some_and(|c| !c.is_whitespace()) => MotionKey::WordEnd { big },
                    m => m,
                };
                let (mut to, kind) = self.motion(t, from, m, count)?;
                if kind == Kind::Lines {
                    let (a, b) = if to.0 < from.0 { (to.0, from.0) } else { (from.0, to.0) };
                    return Some(((a, 0), (b, t.line_len(b)), true));
                }
                // `dw` on a line's last word stops at the line's end, not on the next line.
                if matches!(m, MotionKey::Word { .. }) && to.0 > from.0 && to.1 <= first_non_blank(&t.line(to.0)) {
                    to = (to.0 - 1, t.line_len(to.0 - 1));
                }
                let (a, mut b) = if to < from { (to, from) } else { (from, to) };
                if kind == Kind::Inclusive {
                    let w = Walk::new(t);
                    b = if b.1 < w.len(b.0) { (b.0, b.1 + 1) } else { w.next(b).unwrap_or(b) };
                }
                if a == b {
                    return None;
                }
                Some((a, b, false))
            }
        }
    }

    fn take<T: VimText<Clip = C>>(&mut self, t: &mut T, a: Pos, b: Pos, lines: bool) {
        self.register = Some((t.copy(a, b, lines), lines));
        t.delete(a, b, lines);
    }

    /// Run operator [op] on [a] .. [b]; the caret's place after it.
    fn operate<T: VimText<Clip = C>>(&mut self, t: &mut T, op: char, a: Pos, b: Pos, lines: bool, cursor: Pos) {
        match op {
            'y' => {
                self.register = Some((t.copy(a, b, lines), lines));
                let to = if lines { if a.0 < cursor.0 { (a.0, cursor.1) } else { cursor } } else { a.min(cursor) };
                self.show_normal(t, to);
            }
            'd' => {
                self.take(t, a, b, lines);
                let to = if lines {
                    let l = a.0.min(t.line_count() - 1);
                    (l, first_non_blank(&t.line(l)))
                } else {
                    a
                };
                self.show_normal(t, to);
            }
            'c' => {
                if lines {
                    // The lines go, one empty line stays to type in (it keeps the first line's kind).
                    self.register = Some((t.copy(a, b, true), true));
                    t.delete((a.0, 0), (b.0, t.line_len(b.0)), false);
                    t.show((a.0, 0), None);
                } else {
                    self.take(t, a, b, false);
                    t.show(a, None);
                }
                self.mode = Mode::Insert;
            }
            '>' | '<' => {
                t.indent(a.0, b.0, op == '>');
                let l = a.0;
                self.show_normal(t, (l, first_non_blank(&t.line(l))));
            }
            _ => {}
        }
    }

    fn put_register<T: VimText<Clip = C>>(&mut self, t: &mut T, after: bool, count: usize, c: Pos) {
        let Some((clip, lines)) = self.register.clone() else { return };
        if lines {
            let at = if after { c.0 + 1 } else { c.0 };
            for _ in 0..count {
                t.put((at, 0), &clip, true);
            }
            self.show_normal(t, (at, first_non_blank(&t.line(at.min(t.line_count() - 1)))));
        } else {
            let at = if after && t.line_len(c.0) > 0 { (c.0, c.1 + 1) } else { c };
            let mut p = at;
            for _ in 0..count {
                p = t.put(p, &clip, false).1;
            }
            let w = Walk::new(t);
            let on = w.prev(p).unwrap_or(p);
            self.show_normal(t, on);
        }
    }

    fn join<T: VimText<Clip = C>>(&mut self, t: &mut T, l: usize, count: usize) {
        let mut at = (l, t.line_len(l));
        for _ in 0..count.max(2) - 1 {
            if l + 1 >= t.line_count() {
                break;
            }
            let len = t.line_len(l);
            let next = t.line(l + 1);
            let lead = first_non_blank(&next).min(next.len());
            let lead = if next.iter().all(|c| c.is_whitespace()) { next.len() } else { lead };
            t.delete((l, len), (l + 1, lead), false);
            let here = t.line(l);
            let space = len > 0 && !here[len - 1].is_whitespace() && here.len() > len && here[len] != ')';
            if space {
                t.insert((l, len), " ");
            }
            at = (l, len);
        }
        self.show_normal(t, at);
    }

    fn normal<T: VimText<Clip = C>>(&mut self, t: &mut T, count: Option<usize>, cmd: Cmd) -> Outcome {
        let c = Self::clamp_normal(t, t.cursor());
        let n = count.unwrap_or(1).max(1);
        if !matches!(cmd, Cmd::Move(MotionKey::Up | MotionKey::Down)) {
            self.goal = None;
        }
        match cmd {
            Cmd::Move(m) => {
                if let Some((to, _)) = self.motion(t, c, m, count) {
                    if m == MotionKey::LineEnd {
                        self.goal = Some(usize::MAX);
                    }
                    self.show_normal(t, to);
                }
            }
            Cmd::Op(op, target) => {
                if let Some((a, b, lines)) = self.range(t, c, target, count, op) {
                    self.operate(t, op, a, b, lines, c);
                }
            }
            Cmd::Replace(ch) => {
                let len = t.line_len(c.0);
                if c.1 + n <= len {
                    t.delete(c, (c.0, c.1 + n), false);
                    let s: String = std::iter::repeat_n(ch, n).collect();
                    t.insert(c, &s);
                    self.show_normal(t, (c.0, c.1 + n - 1));
                }
            }
            Cmd::Key(k) => return self.simple(t, k, count, c),
        }
        Outcome::Done
    }

    fn simple<T: VimText<Clip = C>>(&mut self, t: &mut T, k: VKey, count: Option<usize>, c: Pos) -> Outcome {
        let n = count.unwrap_or(1).max(1);
        let len = t.line_len(c.0);
        let to_insert = |me: &mut Self, t: &mut T, at: Pos| {
            me.mode = Mode::Insert;
            t.show(at, None);
        };
        match k {
            VKey::Char('x') | VKey::Delete => return self.normal(t, count, Cmd::Op('d', Target::Motion(MotionKey::Right))),
            VKey::Char('X') => return self.normal(t, count, Cmd::Op('d', Target::Motion(MotionKey::Left))),
            VKey::Char('D') => return self.normal(t, count, Cmd::Op('d', Target::Motion(MotionKey::LineEnd))),
            VKey::Char('C') => {
                if len == 0 && n == 1 {
                    to_insert(self, t, c);
                    return Outcome::Done;
                }
                return self.normal(t, count, Cmd::Op('c', Target::Motion(MotionKey::LineEnd)));
            }
            VKey::Char('s') => {
                if len == 0 {
                    to_insert(self, t, c);
                    return Outcome::Done;
                }
                return self.normal(t, count, Cmd::Op('c', Target::Motion(MotionKey::Right)));
            }
            VKey::Char('S') => return self.normal(t, count, Cmd::Op('c', Target::Lines)),
            VKey::Char('Y') => return self.normal(t, count, Cmd::Op('y', Target::Lines)),
            VKey::Char('p') => self.put_register(t, true, n, c),
            VKey::Char('P') => self.put_register(t, false, n, c),
            VKey::Char('i') => to_insert(self, t, c),
            VKey::Char('a') => to_insert(self, t, (c.0, (c.1 + 1).min(len))),
            VKey::Char('I') => to_insert(self, t, (c.0, first_non_blank(&t.line(c.0)))),
            VKey::Char('A') => to_insert(self, t, (c.0, len)),
            VKey::Char('o') => {
                let at = t.insert((c.0, len), "\n");
                to_insert(self, t, at);
            }
            VKey::Char('O') => {
                t.insert((c.0, 0), "\n");
                to_insert(self, t, (c.0, 0));
            }
            VKey::Char('J') => self.join(t, c.0, n),
            VKey::Char('u') => return Outcome::Undo(n),
            VKey::Redo => return Outcome::Redo(n),
            VKey::Char('v') | VKey::Char('V') => {
                self.mode = if k == VKey::Char('v') { Mode::Visual } else { Mode::VisualLine };
                self.anchor = c;
                self.head = c;
                self.show_visual(t);
            }
            _ => {}
        }
        Outcome::Done
    }

    fn visual<T: VimText<Clip = C>>(&mut self, t: &mut T, count: Option<usize>, cmd: Cmd) -> Outcome {
        let n = count.unwrap_or(1).max(1);
        let leave = |me: &mut Self, t: &mut T, at: Pos| {
            me.mode = Mode::Normal;
            me.show_normal(t, at);
        };
        match cmd {
            Cmd::Move(m) => {
                if !matches!(m, MotionKey::Up | MotionKey::Down) {
                    self.goal = None;
                }
                if let Some((to, _)) = self.motion(t, self.head, m, count) {
                    self.head = Self::clamp_normal(t, to);
                }
                self.show_visual(t);
            }
            Cmd::Op(op, _) => {
                // In visual mode an operator works on the selection at once.
                let (a, b) = self.visual_range(t);
                let lines = self.mode == Mode::VisualLine;
                self.mode = Mode::Normal;
                let (a, b) = if !lines && b.1 == t.line_len(b.0) && b.0 + 1 < t.line_count() && self.head.1 >= t.line_len(b.0) { (a, (b.0 + 1, 0)) } else { (a, b) };
                self.operate(t, op, a, b, lines, a);
            }
            Cmd::Key(k) => match k {
                VKey::Char('o') => {
                    std::mem::swap(&mut self.anchor, &mut self.head);
                    self.show_visual(t);
                }
                VKey::Char('x') | VKey::Delete | VKey::Char('X') | VKey::Char('D') => return self.visual(t, count, Cmd::Op('d', Target::Lines)),
                VKey::Char('s') | VKey::Char('S') | VKey::Char('C') => return self.visual(t, count, Cmd::Op('c', Target::Lines)),
                VKey::Char('Y') => return self.visual(t, count, Cmd::Op('y', Target::Lines)),
                VKey::Char('J') => {
                    let (a, b) = self.visual_range(t);
                    self.mode = Mode::Normal;
                    self.join(t, a.0, (b.0 - a.0 + 1).max(2));
                }
                VKey::Char('p') | VKey::Char('P') => {
                    let Some(reg) = self.register.clone() else { return Outcome::Done };
                    let (a, b) = self.visual_range(t);
                    let lines = self.mode == Mode::VisualLine;
                    self.mode = Mode::Normal;
                    t.delete(a, b, lines);
                    self.register = Some(reg.clone());
                    if lines {
                        let at = a.0.min(t.line_count());
                        let at = if reg.1 { at } else { at.min(t.line_count() - 1) };
                        if reg.1 {
                            t.put((at, 0), &reg.0, true);
                            self.show_normal(t, (at, 0));
                        } else {
                            t.insert((at, 0), "\n");
                            let e = t.put((at, 0), &reg.0, false).1;
                            self.show_normal(t, e);
                        }
                    } else {
                        let e = t.put(a, &reg.0, reg.1).1;
                        let w = Walk::new(t);
                        let on = w.prev(e).unwrap_or(e);
                        self.show_normal(t, on);
                    }
                }
                VKey::Char('v') | VKey::Char('V') => {
                    let m = if k == VKey::Char('v') { Mode::Visual } else { Mode::VisualLine };
                    if self.mode == m {
                        let h = self.head;
                        leave(self, t, h);
                    } else {
                        self.mode = m;
                        self.show_visual(t);
                    }
                }
                VKey::Char('u') | VKey::Redo => {}
                VKey::Char('i') | VKey::Char('a') => {}
                _ => {}
            },
            Cmd::Replace(ch) => {
                let (a, b) = self.visual_range(t);
                self.mode = Mode::Normal;
                for l in a.0..=b.0 {
                    let from = if l == a.0 { a.1 } else { 0 };
                    let to = if l == b.0 { b.1 } else { t.line_len(l) };
                    if to > from {
                        t.delete((l, from), (l, to), false);
                        t.insert((l, from), &std::iter::repeat_n(ch, to - from).collect::<String>());
                    }
                }
                self.show_normal(t, a);
            }
        }
        let _ = n;
        Outcome::Done
    }
}

/// `f`, `t`, `F`, `T` on [line] from [from]: the [n]th [ch].
fn find(line: &[char], from: Pos, ch: char, forward: bool, till: bool, n: usize, repeat: bool) -> Option<(Pos, Kind)> {
    let mut at = from.1;
    for k in 0..n {
        // A repeated `t` would find the character just next to the caret again: skip it.
        let skip = usize::from(till && repeat && k == 0);
        if forward {
            let start = at + 1 + skip;
            let off = line.get(start..)?.iter().position(|&c| c == ch)?;
            at = start + off;
        } else {
            let end = at.checked_sub(skip)?;
            at = line.get(..end)?.iter().rposition(|&c| c == ch)?;
        }
    }
    let to = match (forward, till) {
        (true, true) => at - 1,
        (false, true) => at + 1,
        _ => at,
    };
    Some(((from.0, to), if forward { Kind::Inclusive } else { Kind::Exclusive }))
}

fn digit(k: VKey) -> Option<usize> {
    match k {
        VKey::Char(c) if c.is_ascii_digit() => c.to_digit(10).map(|d| d as usize),
        _ => None,
    }
}

/// A count: digits, not starting with 0 (`0` alone is a motion).
fn read_count(keys: &[VKey], i: &mut usize) -> Option<usize> {
    let mut n: Option<usize> = None;
    while let Some(d) = keys.get(*i).copied().and_then(digit) {
        if n.is_none() && d == 0 {
            break;
        }
        n = Some(n.unwrap_or(0).saturating_mul(10).saturating_add(d).min(99_999));
        *i += 1;
    }
    n
}

/// A motion at keys[i..]: Ok(None) needs more keys, Err is not a motion.
fn read_motion(keys: &[VKey], i: usize) -> Result<Option<(MotionKey, usize)>, ()> {
    let Some(&k) = keys.get(i) else { return Ok(None) };
    let m = match k {
        VKey::Char('h') | VKey::Left | VKey::Backspace => MotionKey::Left,
        VKey::Char('l') | VKey::Right | VKey::Char(' ') => MotionKey::Right,
        VKey::Char('j') | VKey::Down => MotionKey::Down,
        VKey::Char('k') | VKey::Up => MotionKey::Up,
        VKey::Char('w') => MotionKey::Word { big: false },
        VKey::Char('W') => MotionKey::Word { big: true },
        VKey::Char('b') => MotionKey::Back { big: false },
        VKey::Char('B') => MotionKey::Back { big: true },
        VKey::Char('e') => MotionKey::WordEnd { big: false },
        VKey::Char('E') => MotionKey::WordEnd { big: true },
        VKey::Char('0') | VKey::Home => MotionKey::LineStart,
        VKey::Char('^') => MotionKey::FirstNonBlank,
        VKey::Char('$') | VKey::End => MotionKey::LineEnd,
        VKey::Char('G') => MotionKey::Last,
        VKey::Char('}') => MotionKey::ParaNext,
        VKey::Char('{') => MotionKey::ParaPrev,
        VKey::Char(';') => MotionKey::RepeatFind { reverse: false },
        VKey::Char(',') => MotionKey::RepeatFind { reverse: true },
        VKey::Char('+') | VKey::Enter => MotionKey::NextLine,
        VKey::Char('-') => MotionKey::PrevLine,
        VKey::Char('g') => {
            return match keys.get(i + 1) {
                None => Ok(None),
                Some(VKey::Char('g')) => Ok(Some((MotionKey::First, 2))),
                Some(_) => Err(()),
            }
        }
        VKey::Char(c @ ('f' | 'F' | 't' | 'T')) => {
            return match keys.get(i + 1) {
                None => Ok(None),
                Some(VKey::Char(ch)) => Ok(Some((MotionKey::Find { ch: *ch, forward: c == 'f' || c == 't', till: c == 't' || c == 'T' }, 2))),
                Some(_) => Err(()),
            }
        }
        _ => return Err(()),
    };
    Ok(Some((m, 1)))
}

fn parse(keys: &[VKey]) -> Parse {
    let mut i = 0;
    let count1 = read_count(keys, &mut i);
    let Some(&k) = keys.get(i) else { return Parse::More };
    let times = |a: Option<usize>, b: Option<usize>| match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(1).saturating_mul(b.unwrap_or(1)).min(99_999)),
    };
    match k {
        VKey::Char(op @ ('d' | 'c' | 'y' | '>' | '<')) => {
            i += 1;
            let count2 = read_count(keys, &mut i);
            let count = times(count1, count2);
            let Some(&k2) = keys.get(i) else { return Parse::More };
            if k2 == VKey::Char(op) {
                return Parse::Got { count, cmd: Cmd::Op(op, Target::Lines) };
            }
            if let VKey::Char(c @ ('i' | 'a')) = k2 {
                return match keys.get(i + 1) {
                    None => Parse::More,
                    Some(VKey::Char(w @ ('w' | 'W'))) => Parse::Got { count, cmd: Cmd::Op(op, Target::Word { around: c == 'a', big: *w == 'W' }) },
                    Some(_) => Parse::Bad,
                };
            }
            match read_motion(keys, i) {
                Ok(None) => Parse::More,
                Ok(Some((m, _))) => Parse::Got { count, cmd: Cmd::Op(op, Target::Motion(m)) },
                Err(()) => Parse::Bad,
            }
        }
        VKey::Char('r') => match keys.get(i + 1) {
            None => Parse::More,
            Some(VKey::Char(c)) => Parse::Got { count: count1, cmd: Cmd::Replace(*c) },
            Some(VKey::Enter) => Parse::Bad,
            Some(_) => Parse::Bad,
        },
        VKey::Char('x' | 'X' | 'D' | 'C' | 's' | 'S' | 'Y' | 'p' | 'P' | 'i' | 'a' | 'I' | 'A' | 'o' | 'O' | 'J' | 'u' | 'v' | 'V') | VKey::Redo | VKey::Delete => Parse::Got { count: count1, cmd: Cmd::Key(k) },
        _ => match read_motion(keys, i) {
            Ok(None) => Parse::More,
            Ok(Some((m, _))) => Parse::Got { count: count1, cmd: Cmd::Move(m) },
            Err(()) => Parse::Bad,
        },
    }
}

/// Plain text as [VimText]: a text box's text, its caret and selection as character indices.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlainText {
    pub text: String,
    /// Character index of the caret.
    pub caret: usize,
    /// The selection's other end, when one is shown.
    pub anchor: Option<usize>,
}

impl PlainText {
    pub fn new(text: &str, caret: usize) -> Self {
        PlainText { text: text.to_string(), caret, anchor: None }
    }
    fn lines(&self) -> Vec<Vec<char>> {
        self.text.split('\n').map(|l| l.chars().collect()).collect()
    }
    /// The character index of [p].
    pub fn index(&self, p: Pos) -> usize {
        let lines = self.lines();
        let l = p.0.min(lines.len() - 1);
        lines[..l].iter().map(|x| x.len() + 1).sum::<usize>() + p.1.min(lines[l].len())
    }
    fn pos(&self, mut i: usize) -> Pos {
        let lines = self.lines();
        for (l, x) in lines.iter().enumerate() {
            if i <= x.len() {
                return (l, i);
            }
            i -= x.len() + 1;
        }
        let l = lines.len() - 1;
        (l, lines[l].len())
    }
    fn byte(&self, i: usize) -> usize {
        self.text.char_indices().nth(i).map_or(self.text.len(), |(b, _)| b)
    }
    fn span(&self, a: Pos, b: Pos, lines: bool) -> (usize, usize) {
        if lines {
            let n = self.line_count();
            let (a, b) = (a.0.min(n - 1), b.0.min(n - 1));
            let from = self.index((a, 0));
            let to = self.index((b, usize::MAX));
            // The line breaks go with the lines: the one after them, or before them at the end.
            if b + 1 < n {
                (from, to + 1)
            } else if a > 0 {
                (from - 1, to)
            } else {
                (from, to)
            }
        } else {
            (self.index(a), if b.0 >= self.line_count() { self.text.chars().count() } else { self.index(b) })
        }
    }
}

impl VimText for PlainText {
    type Clip = String;
    fn line_count(&self) -> usize {
        self.text.split('\n').count()
    }
    fn line(&self, l: usize) -> Vec<char> {
        self.text.split('\n').nth(l).map(|x| x.chars().collect()).unwrap_or_default()
    }
    fn cursor(&self) -> Pos {
        self.pos(self.caret)
    }
    fn show(&mut self, head: Pos, anchor: Option<Pos>) {
        self.caret = self.index(head);
        self.anchor = anchor.map(|a| self.index(a));
    }
    fn copy(&self, a: Pos, b: Pos, lines: bool) -> String {
        if lines {
            let n = self.line_count();
            return (a.0..=b.0.min(n - 1)).map(|l| self.line(l).into_iter().collect::<String>()).collect::<Vec<_>>().join("\n");
        }
        let (x, y) = self.span(a, b, false);
        self.text.chars().skip(x).take(y.saturating_sub(x)).collect()
    }
    fn delete(&mut self, a: Pos, b: Pos, lines: bool) {
        let (x, y) = self.span(a, b, lines);
        let (bx, by) = (self.byte(x), self.byte(y));
        self.text.replace_range(bx..by, "");
        self.caret = x.min(self.text.chars().count());
        self.anchor = None;
    }
    fn put(&mut self, at: Pos, clip: &String, lines: bool) -> (Pos, Pos) {
        if lines {
            let n = self.line_count();
            if at.0 >= n {
                let end = self.text.chars().count();
                let b = self.byte(end);
                self.text.insert_str(b, &format!("\n{clip}"));
                let start = (n, 0);
                return (start, self.pos(end + 1 + clip.chars().count()));
            }
            let i = self.index((at.0, 0));
            let b = self.byte(i);
            self.text.insert_str(b, &format!("{clip}\n"));
            return ((at.0, 0), self.pos(i + clip.chars().count()));
        }
        let i = self.index(at);
        let b = self.byte(i);
        self.text.insert_str(b, clip);
        (self.pos(i), self.pos(i + clip.chars().count()))
    }
    fn insert(&mut self, at: Pos, text: &str) -> Pos {
        let i = self.index(at);
        let b = self.byte(i);
        self.text.insert_str(b, text);
        self.pos(i + text.chars().count())
    }
    fn indent(&mut self, from: usize, to: usize, more: bool) {
        let mut lines: Vec<String> = self.text.split('\n').map(str::to_string).collect();
        for l in lines.iter_mut().take(to + 1).skip(from) {
            if more {
                if !l.is_empty() {
                    l.insert_str(0, "    ");
                }
            } else {
                let n = l.chars().take(4).take_while(|c| *c == ' ').count();
                l.replace_range(..n, "");
            }
        }
        self.text = lines.join("\n");
    }
}

/// The keys of [s] as vim keys (for tests and for typing commands in): `<Esc>`, `<CR>`, `<BS>`
/// and `<C-r>` are named, everything else is a character.
pub fn keys(s: &str) -> Vec<VKey> {
    let mut out = vec![];
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let named = [("<Esc>", VKey::Esc), ("<CR>", VKey::Enter), ("<BS>", VKey::Backspace), ("<C-r>", VKey::Redo), ("<Del>", VKey::Delete)];
        if let Some((name, k)) = named.iter().find(|(n, _)| rest.starts_with(n)) {
            out.push(*k);
            rest = &rest[name.len()..];
            continue;
        }
        out.push(VKey::Char(c));
        rest = &rest[c.len_utf8()..];
    }
    out
}
