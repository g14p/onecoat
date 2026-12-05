// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! xtemplate page templates, as the xnotes app draws them (TemplateReader.kt, TemplateExpr.kt,
//! TemplateEval.kt, TemplateOutput.kt, TemplatePainter.kt; the format's SPEC is the app's
//! `assets/templates/AI.md`). A template is JSON, or a ZIP package holding `template.json` and the
//! pictures its `image` nodes name. Laid out per page in millimetres, then painted with tiny-skia.
//!
//! Forgiving like the app: unknown properties are ignored, a node with an unusable value is dropped
//! with its children, and only a file that is no template at all is refused.

use serde_json::Value;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::{Arc, Mutex, OnceLock};

pub type Rgba = [u8; 4];

pub const DEFAULT_INK: Rgba = [150, 150, 150, 128];
pub const DEFAULT_ACCENT: Rgba = [214, 72, 72, 150];

const MAX_BYTES: usize = 1 << 20;
const MAX_PACKAGE: usize = 16 << 20;
const MAX_DEPTH: usize = 32;
const MAX_NODES: usize = 10_000;
const MAX_PATH: usize = 100_000;
const MAX_EXPR: usize = 1000;
const MAX_EXPR_DEPTH: usize = 64;
pub const MAX_PRIMS: usize = 200_000;
const MAX_COUNT: f64 = 10_000.0;
const MAX_CELLS: i64 = 100_000;
const MIN_CELL: f64 = 0.1;
const EPS: f64 = 1e-9;
const FLATTEN_MM: f64 = 0.05;

// ---------------------------------------------------------------------------------------------
// Expressions (SPEC §2–3). Values are plain numbers; lengths are millimetres.

/// What `%` refers to for the property an expression sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Short,
    Plain,
}

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Pct(f64),
    Name(String),
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    Invalid,
}

struct Env<'a> {
    w: f64,
    h: f64,
    vars: &'a HashMap<String, f64>,
}

type Ev = Result<f64, ()>;

impl Expr {
    const ZERO: Expr = Expr::Num(0.0);

    fn full() -> Expr {
        Expr::Pct(100.0)
    }

    fn constant(&self) -> Option<f64> {
        if let Expr::Num(v) = self { Some(*v) } else { None }
    }

    fn eval(&self, env: &Env, axis: Axis) -> Ev {
        match self {
            Expr::Num(v) => Ok(*v),
            Expr::Pct(v) => Ok(v / 100.0
                * match axis {
                    Axis::X => env.w,
                    Axis::Y => env.h,
                    Axis::Short => env.w.min(env.h),
                    Axis::Plain => 1.0,
                }),
            Expr::Name(n) => match n.as_str() {
                "W" => Ok(env.w),
                "H" => Ok(env.h),
                _ => env.vars.get(n).copied().or(if n == "pi" { Some(std::f64::consts::PI) } else { None }).ok_or(()),
            },
            Expr::Neg(e) => Ok(-e.eval(env, axis)?),
            Expr::Bin(op, a, b) => {
                let (x, y) = (a.eval(env, axis)?, b.eval(env, axis)?);
                match op {
                    '+' => Ok(x + y),
                    '-' => Ok(x - y),
                    '*' => Ok(x * y),
                    _ if y == 0.0 => Err(()),
                    _ => Ok(x / y),
                }
            }
            Expr::Call(f, args) => {
                let v = args.iter().map(|a| a.eval(env, axis)).collect::<Result<Vec<_>, _>>()?;
                apply(f, &v)
            }
            Expr::Invalid => Err(()),
        }
    }

    /// [text] parsed, or [Expr::Invalid]. Constant subtrees are folded.
    fn parse(text: &str) -> Expr {
        if text.len() > MAX_EXPR {
            return Expr::Invalid;
        }
        let mut p = Parser { s: text.chars().collect(), pos: 0 };
        match p.expr(0) {
            Ok(e) if p.end() => e,
            _ => Expr::Invalid,
        }
    }
}

fn arity(f: &str) -> Option<usize> {
    Some(match f {
        "abs" | "floor" | "ceil" | "round" | "sqrt" | "sin" | "cos" | "tan" | "log10" => 1,
        "mod" | "pow" => 2,
        _ => return None,
    })
}

fn is_function(n: &str) -> bool {
    arity(n).is_some() || n == "min" || n == "max"
}

fn is_builtin(n: &str) -> bool {
    matches!(n, "W" | "H" | "i" | "j" | "pi")
}

fn round_half_away(v: f64) -> f64 {
    if v < 0.0 { -(-v + 0.5).floor() } else { (v + 0.5).floor() }
}

fn apply(f: &str, v: &[f64]) -> Ev {
    let r = match f {
        "min" => v.iter().copied().fold(f64::INFINITY, f64::min),
        "max" => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "abs" => v[0].abs(),
        "floor" => v[0].floor(),
        "ceil" => v[0].ceil(),
        "round" => round_half_away(v[0]),
        "mod" if v[1] == 0.0 => return Err(()),
        "mod" => v[0] - v[1] * (v[0] / v[1]).floor(),
        "sqrt" => v[0].sqrt(),
        "pow" => v[0].powf(v[1]),
        "sin" => v[0].to_radians().sin(),
        "cos" => v[0].to_radians().cos(),
        "tan" => v[0].to_radians().tan(),
        "log10" => v[0].log10(),
        _ => return Err(()),
    };
    if r.is_finite() { Ok(r) } else { Err(()) }
}

fn fold(e: Expr) -> Expr {
    let none = HashMap::new();
    let env = Env { w: 0.0, h: 0.0, vars: &none };
    let constant = match &e {
        Expr::Neg(x) => x.constant().is_some(),
        Expr::Bin(_, a, b) => a.constant().is_some() && b.constant().is_some(),
        Expr::Call(_, args) => args.iter().all(|a| a.constant().is_some()),
        _ => false,
    };
    if constant {
        if let Ok(v) = e.eval(&env, Axis::Plain) {
            return Expr::Num(v);
        }
    }
    e
}

fn unit(u: &str) -> Option<f64> {
    Some(match u {
        "mm" | "deg" => 1.0,
        "cm" => 10.0,
        "in" => 25.4,
        "pt" => 25.4 / 72.0,
        _ => return None,
    })
}

struct Parser {
    s: Vec<char>,
    pos: usize,
}

type Pr = Result<Expr, ()>;

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.pos).copied()
    }

    fn ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
    }

    fn end(&mut self) -> bool {
        self.ws();
        self.pos >= self.s.len()
    }

    fn expr(&mut self, depth: usize) -> Pr {
        if depth > MAX_EXPR_DEPTH {
            return Err(());
        }
        let mut left = self.product(depth)?;
        loop {
            self.ws();
            match self.peek() {
                Some(c @ ('+' | '-')) => {
                    self.pos += 1;
                    left = fold(Expr::Bin(c, Box::new(left), Box::new(self.product(depth)?)));
                }
                _ => return Ok(left),
            }
        }
    }

    fn product(&mut self, depth: usize) -> Pr {
        let mut left = self.unary(depth)?;
        loop {
            self.ws();
            match self.peek() {
                Some(c @ ('*' | '/')) => {
                    self.pos += 1;
                    left = fold(Expr::Bin(c, Box::new(left), Box::new(self.unary(depth)?)));
                }
                _ => return Ok(left),
            }
        }
    }

    fn unary(&mut self, depth: usize) -> Pr {
        if depth > MAX_EXPR_DEPTH {
            return Err(());
        }
        self.ws();
        match self.peek() {
            Some('-') => {
                self.pos += 1;
                Ok(fold(Expr::Neg(Box::new(self.unary(depth + 1)?))))
            }
            Some('+') => {
                self.pos += 1;
                self.unary(depth + 1)
            }
            _ => self.atom(depth),
        }
    }

    fn atom(&mut self, depth: usize) -> Pr {
        self.ws();
        let c = self.peek().ok_or(())?;
        if c == '(' {
            self.pos += 1;
            let e = self.expr(depth + 1)?;
            self.ws();
            if self.peek() != Some(')') {
                return Err(());
            }
            self.pos += 1;
            return Ok(e);
        }
        if c.is_ascii_digit() || c == '.' {
            return self.number();
        }
        if c.is_alphabetic() || c == '_' {
            let name = self.ident();
            self.ws();
            if self.peek() != Some('(') {
                return Ok(Expr::Name(name));
            }
            self.pos += 1;
            let mut args = Vec::new();
            self.ws();
            if self.peek() != Some(')') {
                loop {
                    args.push(self.expr(depth + 1)?);
                    self.ws();
                    match self.peek() {
                        Some(',') => self.pos += 1,
                        Some(')') => break,
                        _ => return Err(()),
                    }
                }
            }
            self.pos += 1;
            match (name.as_str(), arity(&name)) {
                ("min" | "max", _) if args.is_empty() => return Err(()),
                ("min" | "max", _) => {}
                (_, None) => return Err(()),
                (_, Some(n)) if n != args.len() => return Err(()),
                _ => {}
            }
            return Ok(fold(Expr::Call(name, args)));
        }
        Err(())
    }

    fn number(&mut self) -> Pr {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.peek() == Some('.') {
            self.pos += 1;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        let text: String = self.s[start..self.pos].iter().collect();
        let v: f64 = text.parse().map_err(|_| ())?;
        if self.peek() == Some('%') {
            self.pos += 1;
            return Ok(Expr::Pct(v));
        }
        if self.peek().is_some_and(char::is_alphabetic) {
            let u = self.ident();
            return Ok(Expr::Num(v * unit(&u).ok_or(())?));
        }
        Ok(Expr::Num(v))
    }

    fn ident(&mut self) -> String {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.pos += 1;
        }
        self.s[start..self.pos].iter().collect()
    }
}

/// [text] evaluated in a [w] by [h] box with names [vars]: for tests and tools.
pub fn eval_expr(text: &str, w: f64, h: f64, vars: &[(&str, f64)], axis: Axis) -> Result<f64, String> {
    let vars: HashMap<String, f64> = vars.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    let fail = || format!("cannot evaluate {text:?}");
    let v = Expr::parse(text).eval(&Env { w, h, vars: &vars }, axis).map_err(|_| fail())?;
    if v.is_finite() { Ok(v) } else { Err(fail()) }
}

/// A literal length: a number with an optional mm/cm/in/pt unit.
pub fn literal_length(text: &str) -> Option<f64> {
    let t = text.trim();
    let split = t.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(t.len());
    let (num, u) = t.split_at(split);
    if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+')) {
        return None;
    }
    let v: f64 = num.parse().ok()?;
    let f = if u.is_empty() { 1.0 } else if matches!(u, "mm" | "cm" | "in" | "pt") { unit(u)? } else { return None };
    Some(v * f)
}

/// A value as `text` prints it (SPEC §5.3): whole numbers bare, others to three places.
pub fn format_value(v: f64, pad: Option<usize>) -> String {
    let r = round_half_away(v);
    if let Some(pad) = pad {
        let n = r as i64;
        let digits = format!("{:0>pad$}", n.unsigned_abs());
        return if n < 0 { format!("-{digits}") } else { digits };
    }
    if (v - r).abs() < 1e-9 {
        return if r == 0.0 { "0".into() } else { format!("{}", r as i64) };
    }
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

// ---------------------------------------------------------------------------------------------
// Colours (CSS as SVG uses it).

/// [text] as a colour, or None for `none`, `transparent` or nonsense.
pub fn parse_color(text: &str) -> Option<Rgba> {
    let s = text.trim().to_lowercase();
    if s.is_empty() || s == "none" || s == "transparent" {
        return None;
    }
    if let Some(h) = s.strip_prefix('#') {
        let d: Vec<u8> = h.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
        return match d.len() {
            3 => Some([d[0] * 17, d[1] * 17, d[2] * 17, 255]),
            4 => Some([d[0] * 17, d[1] * 17, d[2] * 17, d[3] * 17]),
            6 => Some([d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5], 255]),
            8 => Some([d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5], d[6] * 16 + d[7]]),
            _ => None,
        };
    }
    if s.starts_with("rgb") {
        let open = s.find('(')?;
        let close = s.rfind(')')?;
        if close <= open {
            return None;
        }
        let parts: Vec<&str> = s[open + 1..close].split([',', '/', ' ']).filter(|p| !p.trim().is_empty()).collect();
        if parts.len() < 3 {
            return None;
        }
        let channel = |t: &str| {
            let t = t.trim();
            let v = match t.strip_suffix('%') {
                Some(p) => p.parse::<f64>().unwrap_or(0.0) * 255.0 / 100.0,
                None => t.parse::<f64>().unwrap_or(0.0),
            };
            v.round().clamp(0.0, 255.0) as u8
        };
        let a = parts.get(3).map_or(255, |t| {
            let t = t.trim();
            let f = match t.strip_suffix('%') {
                Some(p) => p.parse::<f64>().unwrap_or(100.0) / 100.0,
                None => t.parse::<f64>().unwrap_or(1.0),
            };
            (f * 255.0).round().clamp(0.0, 255.0) as u8
        });
        return Some([channel(parts[0]), channel(parts[1]), channel(parts[2]), a]);
    }
    NAMED.iter().find(|(n, _)| *n == s).map(|(_, v)| [(v >> 16) as u8, (v >> 8) as u8, *v as u8, 255])
}

#[rustfmt::skip]
const NAMED: &[(&str, u32)] = &[
    ("aliceblue", 0xF0F8FF), ("antiquewhite", 0xFAEBD7), ("aqua", 0x00FFFF), ("aquamarine", 0x7FFFD4), ("azure", 
    0xF0FFFF), ("beige", 0xF5F5DC), ("bisque", 0xFFE4C4), ("black", 0x000000), ("blanchedalmond", 0xFFEBCD), 
    ("blue", 0x0000FF), ("blueviolet", 0x8A2BE2), ("brown", 0xA52A2A), ("burlywood", 0xDEB887), ("cadetblue", 
    0x5F9EA0), ("chartreuse", 0x7FFF00), ("chocolate", 0xD2691E), ("coral", 0xFF7F50), ("cornflowerblue", 
    0x6495ED), ("cornsilk", 0xFFF8DC), ("crimson", 0xDC143C), ("cyan", 0x00FFFF), ("darkblue", 0x00008B), 
    ("darkcyan", 0x008B8B), ("darkgoldenrod", 0xB8860B), ("darkgray", 0xA9A9A9), ("darkgreen", 0x006400), 
    ("darkgrey", 0xA9A9A9), ("darkkhaki", 0xBDB76B), ("darkmagenta", 0x8B008B), ("darkolivegreen", 0x556B2F), 
    ("darkorange", 0xFF8C00), ("darkorchid", 0x9932CC), ("darkred", 0x8B0000), ("darksalmon", 0xE9967A), 
    ("darkseagreen", 0x8FBC8F), ("darkslateblue", 0x483D8B), ("darkslategray", 0x2F4F4F), ("darkslategrey", 
    0x2F4F4F), ("darkturquoise", 0x00CED1), ("darkviolet", 0x9400D3), ("deeppink", 0xFF1493), ("deepskyblue", 
    0x00BFFF), ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1E90FF), ("firebrick", 0xB22222), 
    ("floralwhite", 0xFFFAF0), ("forestgreen", 0x228B22), ("fuchsia", 0xFF00FF), ("gainsboro", 0xDCDCDC), 
    ("ghostwhite", 0xF8F8FF), ("gold", 0xFFD700), ("goldenrod", 0xDAA520), ("gray", 0x808080), ("green", 
    0x008000), ("greenyellow", 0xADFF2F), ("grey", 0x808080), ("honeydew", 0xF0FFF0), ("hotpink", 0xFF69B4), 
    ("indianred", 0xCD5C5C), ("indigo", 0x4B0082), ("ivory", 0xFFFFF0), ("khaki", 0xF0E68C), ("lavender", 
    0xE6E6FA), ("lavenderblush", 0xFFF0F5), ("lawngreen", 0x7CFC00), ("lemonchiffon", 0xFFFACD), ("lightblue", 
    0xADD8E6), ("lightcoral", 0xF08080), ("lightcyan", 0xE0FFFF), ("lightgoldenrodyellow", 0xFAFAD2), 
    ("lightgray", 0xD3D3D3), ("lightgreen", 0x90EE90), ("lightgrey", 0xD3D3D3), ("lightpink", 0xFFB6C1), 
    ("lightsalmon", 0xFFA07A), ("lightseagreen", 0x20B2AA), ("lightskyblue", 0x87CEFA), ("lightslategray", 
    0x778899), ("lightslategrey", 0x778899), ("lightsteelblue", 0xB0C4DE), ("lightyellow", 0xFFFFE0), ("lime", 
    0x00FF00), ("limegreen", 0x32CD32), ("linen", 0xFAF0E6), ("magenta", 0xFF00FF), ("maroon", 0x800000), 
    ("mediumaquamarine", 0x66CDAA), ("mediumblue", 0x0000CD), ("mediumorchid", 0xBA55D3), ("mediumpurple", 
    0x9370DB), ("mediumseagreen", 0x3CB371), ("mediumslateblue", 0x7B68EE), ("mediumspringgreen", 0x00FA9A), 
    ("mediumturquoise", 0x48D1CC), ("mediumvioletred", 0xC71585), ("midnightblue", 0x191970), ("mintcream", 
    0xF5FFFA), ("mistyrose", 0xFFE4E1), ("moccasin", 0xFFE4B5), ("navajowhite", 0xFFDEAD), ("navy", 0x000080), 
    ("oldlace", 0xFDF5E6), ("olive", 0x808000), ("olivedrab", 0x6B8E23), ("orange", 0xFFA500), ("orangered", 
    0xFF4500), ("orchid", 0xDA70D6), ("palegoldenrod", 0xEEE8AA), ("palegreen", 0x98FB98), ("paleturquoise", 
    0xAFEEEE), ("palevioletred", 0xDB7093), ("papayawhip", 0xFFEFD5), ("peachpuff", 0xFFDAB9), ("peru", 
    0xCD853F), ("pink", 0xFFC0CB), ("plum", 0xDDA0DD), ("powderblue", 0xB0E0E6), ("purple", 0x800080), 
    ("rebeccapurple", 0x663399), ("red", 0xFF0000), ("rosybrown", 0xBC8F8F), ("royalblue", 0x4169E1), 
    ("saddlebrown", 0x8B4513), ("salmon", 0xFA8072), ("sandybrown", 0xF4A460), ("seagreen", 0x2E8B57), 
    ("seashell", 0xFFF5EE), ("sienna", 0xA0522D), ("silver", 0xC0C0C0), ("skyblue", 0x87CEEB), ("slateblue", 
    0x6A5ACD), ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xFFFAFA), ("springgreen", 0x00FF7F), 
    ("steelblue", 0x4682B4), ("tan", 0xD2B48C), ("teal", 0x008080), ("thistle", 0xD8BFD8), ("tomato", 0xFF6347), 
    ("turquoise", 0x40E0D0), ("violet", 0xEE82EE), ("wheat", 0xF5DEB3), ("white", 0xFFFFFF), ("whitesmoke", 
    0xF5F5F5), ("yellow", 0xFFFF00), ("yellowgreen", 0x9ACD32),
];

// ---------------------------------------------------------------------------------------------
// The model.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    Length,
    Number,
    Integer,
    Color,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub kind: ParamKind,
    pub default: f64,
    pub default_color: Option<Rgba>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub role: Option<String>,
}

impl Param {
    pub fn clamp(&self, v: f64) -> f64 {
        let mut x = v;
        if let Some(m) = self.min {
            if x < m {
                x = m;
            }
        }
        if let Some(m) = self.max {
            if x > m {
                x = m;
            }
        }
        if self.kind == ParamKind::Integer { x.round() } else { x }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum TColor {
    Ink,
    Accent,
    None,
    Literal(Rgba),
    Param(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Font {
    Sans,
    Serif,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Align {
    Start,
    Middle,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Baseline {
    Alphabetic,
    Middle,
    Top,
}

#[derive(Debug, Clone, Default)]
struct TStyle {
    stroke: Option<TColor>,
    stroke_width: Option<Expr>,
    dash: Option<Vec<Expr>>,
    fill: Option<TColor>,
    opacity: Option<Expr>,
    font: Option<Font>,
    size: Option<Expr>,
    align: Option<Align>,
    baseline: Option<Baseline>,
    rotate: Option<Expr>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum RepeatAxis {
    X,
    Y,
    XY,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fit {
    Repeat,
    Space,
    Round,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ImageFit {
    Contain,
    Cover,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum EllipseKind {
    Circle,
    Ellipse,
    Dot,
}

#[derive(Debug, Clone)]
enum TextPart {
    Literal(String),
    Value(Expr, Option<usize>),
}

#[derive(Debug, Clone)]
enum Kind {
    Group { x: Expr, y: Expr, w: Expr, h: Expr, inset: Option<[Expr; 4]>, clip: bool, children: Vec<Node> },
    Repeat(Box<Repeat>),
    Line { x1: Expr, y1: Expr, x2: Expr, y2: Expr },
    Hatch { angle: Expr, period: Expr, offset: Expr, extend: bool },
    Rect { x: Expr, y: Expr, w: Expr, h: Expr, rx: Expr },
    Ellipse { kind: EllipseKind, cx: Expr, cy: Expr, rx: Expr, ry: Expr },
    Poly { points: Vec<Expr>, closed: bool },
    Path { path: kurbo::BezPath, view_box: Option<[f64; 4]>, x: Expr, y: Expr, w: Expr, h: Expr, stretch: bool },
    Text { texts: Vec<Vec<TextPart>>, x: Expr, y: Expr, select: Expr },
    Image { src: String, x: Expr, y: Expr, w: Expr, h: Expr, fit: ImageFit, pos: (f64, f64) },
}

#[derive(Debug, Clone)]
struct Repeat {
    axis: RepeatAxis,
    period_x: Option<Expr>,
    period_y: Option<Expr>,
    count_x: Option<Expr>,
    count_y: Option<Expr>,
    fit_x: Fit,
    fit_y: Fit,
    stagger: Option<Expr>,
    extend: bool,
    index_x: Option<String>,
    index_y: Option<String>,
    children: Vec<Node>,
}

#[derive(Debug, Clone)]
struct Node {
    style: TStyle,
    kind: Kind,
}

/// A template, read.
pub struct Template {
    pub name: String,
    /// `kind: "cover"`: made for a note's first page.
    pub cover: bool,
    pub params: Vec<Param>,
    root: Node,
    /// A package's other entries, by name: the pictures.
    pictures: HashMap<String, Arc<Vec<u8>>>,
    decoded: Mutex<HashMap<String, Option<Arc<tiny_skia::Pixmap>>>>,
}

impl std::fmt::Debug for Template {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Template").field("name", &self.name).field("cover", &self.cover).finish()
    }
}

/// The page a template is laid out for, in millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSpec {
    pub width: f64,
    pub height: f64,
    /// `[x, y, w, h]`: the paper, the page itself or more where margins add paper around it.
    pub paper: [f64; 4],
    pub ink: Rgba,
    pub accent: Rgba,
    /// Parameter values by name (lengths in mm), and colour parameters.
    pub numbers: HashMap<String, f64>,
    pub colors: HashMap<String, Rgba>,
}

impl PageSpec {
    pub fn new(width: f64, height: f64) -> PageSpec {
        PageSpec { width, height, paper: [0.0, 0.0, width, height], ink: DEFAULT_INK, accent: DEFAULT_ACCENT, numbers: HashMap::new(), colors: HashMap::new() }
    }
}

// ---------------------------------------------------------------------------------------------
// Reading.

fn valid_name(n: &str) -> bool {
    let mut c = n.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_') && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

/// Whether [src] is a path an `image` may name: relative, with no `..`.
fn valid_src(src: &str) -> bool {
    !src.is_empty() && !src.starts_with('/') && src.split('/').all(|p| p != "..")
}

struct Builder {
    nodes: usize,
    color_params: Vec<String>,
}

/// A value that cannot be used: its node is dropped.
struct Unusable;

type Rd<T> = Result<T, Unusable>;

impl Template {
    /// A template file: JSON, or a ZIP package (`PK`) with `template.json` and its pictures.
    pub fn from_bytes(bytes: &[u8]) -> Result<Template, String> {
        if bytes.starts_with(b"PK") {
            if bytes.len() > MAX_PACKAGE {
                return Err("template package is larger than 16 MiB".into());
            }
            let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "not a readable template package".to_string())?;
            let mut json = None;
            let mut pictures = HashMap::new();
            for i in 0..z.len() {
                let Ok(mut f) = z.by_index(i) else { continue };
                if f.is_dir() || f.size() > MAX_PACKAGE as u64 {
                    continue;
                }
                let name = f.name().to_string();
                let mut data = Vec::new();
                if f.read_to_end(&mut data).is_err() {
                    continue;
                }
                if name == "template.json" {
                    json = Some(data);
                } else {
                    pictures.insert(name, Arc::new(data));
                }
            }
            let json = json.ok_or("package has no template.json")?;
            let mut t = Template::read(std::str::from_utf8(&json).map_err(|_| "template.json is not text")?)?;
            t.pictures = pictures;
            Ok(t)
        } else {
            Template::read(std::str::from_utf8(bytes).map_err(|_| "template is not text")?)
        }
    }

    /// Template JSON.
    pub fn read(text: &str) -> Result<Template, String> {
        if text.len() > MAX_BYTES {
            return Err("template is larger than 1 MiB".into());
        }
        let v: Value = serde_json::from_str(text).map_err(|_| "not valid JSON".to_string())?;
        let o = v.as_object().ok_or("not a JSON object")?;
        if !o.get("xtemplate").is_some_and(Value::is_number) {
            return Err("missing the xtemplate version".into());
        }
        let items = o.get("items").and_then(Value::as_array).ok_or("missing items")?;
        let mut b = Builder { nodes: 0, color_params: Vec::new() };
        let params = b.params(o.get("params"));
        b.color_params = params.iter().filter(|p| p.kind == ParamKind::Color).map(|p| p.name.clone()).collect();
        let style = b.style(&v).unwrap_or_default();
        let root = Node {
            style,
            kind: Kind::Group { x: Expr::ZERO, y: Expr::ZERO, w: Expr::full(), h: Expr::full(), inset: None, clip: false, children: b.children(items, 1) },
        };
        Ok(Template {
            name: o.get("name").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("Untitled").to_string(),
            cover: o.get("kind").and_then(Value::as_str) == Some("cover"),
            params,
            root,
            pictures: HashMap::new(),
            decoded: Mutex::new(HashMap::new()),
        })
    }

    /// The parameter that takes the page's ruling spacing.
    pub fn spacing_param(&self) -> Option<&Param> {
        self.params.iter().find(|p| p.role.as_deref() == Some("spacing"))
    }

    pub fn has_picture(&self, src: &str) -> bool {
        self.pictures.contains_key(src)
    }
}

impl Builder {
    fn params(&self, v: Option<&Value>) -> Vec<Param> {
        let Some(m) = v.and_then(Value::as_object) else { return Vec::new() };
        let mut out = Vec::new();
        let mut spacing_taken = false;
        for (name, d) in m {
            let Some(d) = d.as_object() else { continue };
            if !valid_name(name) || is_builtin(name) || is_function(name) {
                continue;
            }
            let kind = match d.get("type").and_then(Value::as_str) {
                Some("length") => ParamKind::Length,
                Some("number") => ParamKind::Number,
                Some("integer") => ParamKind::Integer,
                Some("color") => ParamKind::Color,
                _ => continue,
            };
            let mut role = d.get("role").and_then(Value::as_str).map(String::from);
            if role.as_deref() == Some("spacing") && (kind != ParamKind::Length || spacing_taken) {
                role = None;
            }
            if role.as_deref() == Some("spacing") {
                spacing_taken = true;
            }
            if kind == ParamKind::Color {
                let Some(c) = d.get("default").and_then(Value::as_str).and_then(parse_color) else { continue };
                out.push(Param { name: name.clone(), kind, default: 0.0, default_color: Some(c), min: None, max: None, role });
                continue;
            }
            let lit = |x: Option<&Value>| match x {
                Some(Value::Number(n)) => n.as_f64(),
                Some(Value::String(s)) if kind == ParamKind::Length => literal_length(s),
                Some(Value::String(s)) => s.trim().parse().ok(),
                _ => None,
            };
            let Some(default) = lit(d.get("default")) else { continue };
            out.push(Param { name: name.clone(), kind, default, default_color: None, min: lit(d.get("min")), max: lit(d.get("max")), role });
        }
        out
    }

    fn children(&mut self, v: &[Value], depth: usize) -> Vec<Node> {
        if depth > MAX_DEPTH {
            return Vec::new();
        }
        let mut out = Vec::new();
        for item in v {
            if self.nodes >= MAX_NODES {
                break;
            }
            if !item.is_object() {
                continue;
            }
            if let Ok(Some(n)) = self.node(item, depth) {
                self.nodes += 1;
                out.push(n);
            }
        }
        out
    }

    fn kids(&mut self, m: &Value, depth: usize) -> Vec<Node> {
        m.get("children").and_then(Value::as_array).map(|c| self.children(c, depth + 1)).unwrap_or_default()
    }

    fn node(&mut self, m: &Value, depth: usize) -> Rd<Option<Node>> {
        let style = self.style(m)?;
        let ty = m.get("type").and_then(Value::as_str).unwrap_or("");
        let kind = match ty {
            "group" => Kind::Group {
                x: len(m, "x", Expr::ZERO)?,
                y: len(m, "y", Expr::ZERO)?,
                w: len(m, "w", Expr::full())?,
                h: len(m, "h", Expr::full())?,
                inset: inset(m.get("inset"))?,
                clip: m.get("clip") == Some(&Value::Bool(true)),
                children: self.kids(m, depth),
            },
            "repeat" => self.repeat(m, depth)?,
            "line" => Kind::Line { x1: len(m, "x1", Expr::ZERO)?, y1: len(m, "y1", Expr::ZERO)?, x2: len(m, "x2", Expr::ZERO)?, y2: len(m, "y2", Expr::ZERO)? },
            "hline" => {
                let y = len(m, "y", Expr::ZERO)?;
                Kind::Line { x1: len(m, "x1", Expr::ZERO)?, y1: y.clone(), x2: len(m, "x2", Expr::full())?, y2: y }
            }
            "vline" => {
                let x = len(m, "x", Expr::ZERO)?;
                Kind::Line { x1: x.clone(), y1: len(m, "y1", Expr::ZERO)?, x2: x, y2: len(m, "y2", Expr::full())? }
            }
            "hatch" => Kind::Hatch {
                angle: len(m, "angle", Expr::ZERO)?,
                period: required(m, "period")?,
                offset: len(m, "offset", Expr::ZERO)?,
                extend: m.get("extend") == Some(&Value::Bool(true)),
            },
            "rect" => Kind::Rect {
                x: len(m, "x", Expr::ZERO)?,
                y: len(m, "y", Expr::ZERO)?,
                w: len(m, "w", Expr::full())?,
                h: len(m, "h", Expr::full())?,
                rx: len(m, "rx", Expr::ZERO)?,
            },
            "circle" => {
                let r = required(m, "r")?;
                Kind::Ellipse { kind: EllipseKind::Circle, cx: len(m, "cx", Expr::ZERO)?, cy: len(m, "cy", Expr::ZERO)?, rx: r.clone(), ry: r }
            }
            "ellipse" => Kind::Ellipse {
                kind: EllipseKind::Ellipse,
                cx: len(m, "cx", Expr::ZERO)?,
                cy: len(m, "cy", Expr::ZERO)?,
                rx: required(m, "rx")?,
                ry: required(m, "ry")?,
            },
            "dot" => {
                let r = len(m, "r", Expr::Num(0.35))?;
                Kind::Ellipse { kind: EllipseKind::Dot, cx: len(m, "cx", Expr::ZERO)?, cy: len(m, "cy", Expr::ZERO)?, rx: r.clone(), ry: r }
            }
            "polyline" | "polygon" => Kind::Poly { points: points(m.get("points"))?, closed: ty == "polygon" },
            "path" => {
                let d = m.get("d").and_then(Value::as_str).ok_or(Unusable)?;
                if d.len() > MAX_PATH {
                    return Err(Unusable);
                }
                let path = kurbo::BezPath::from_svg(d).map_err(|_| Unusable)?;
                let vb: Option<Vec<f64>> = match m.get("viewBox") {
                    Some(Value::String(s)) => Some(s.split([' ', ',', '\t', '\n']).filter(|t| !t.is_empty()).filter_map(|t| t.parse().ok()).collect()),
                    Some(Value::Array(a)) => Some(a.iter().map(|x| x.as_f64().ok_or(Unusable)).collect::<Rd<_>>()?),
                    _ => None,
                };
                let view_box = match vb {
                    Some(v) if v.len() == 4 => Some([v[0], v[1], v[2], v[3]]),
                    Some(_) => return Err(Unusable),
                    None => None,
                };
                Kind::Path {
                    path,
                    view_box,
                    x: len(m, "x", Expr::ZERO)?,
                    y: len(m, "y", Expr::ZERO)?,
                    w: len(m, "w", Expr::full())?,
                    h: len(m, "h", Expr::full())?,
                    stretch: m.get("aspect").and_then(Value::as_str) == Some("stretch"),
                }
            }
            "text" => {
                let texts = match m.get("text") {
                    Some(Value::String(s)) => vec![text_parts(s)?],
                    Some(Value::Array(a)) => a.iter().map(|t| t.as_str().ok_or(Unusable).and_then(text_parts)).collect::<Rd<_>>()?,
                    _ => return Err(Unusable),
                };
                if texts.is_empty() {
                    return Err(Unusable);
                }
                Kind::Text { texts, x: len(m, "x", Expr::ZERO)?, y: len(m, "y", Expr::ZERO)?, select: len(m, "select", Expr::Name("i".into()))? }
            }
            "image" => {
                let src = m.get("src").and_then(Value::as_str).filter(|s| valid_src(s)).ok_or(Unusable)?.to_string();
                let fit = match m.get("fit").and_then(Value::as_str) {
                    Some("cover") => ImageFit::Cover,
                    Some("stretch") => ImageFit::Stretch,
                    _ => ImageFit::Contain,
                };
                let pos = match m.get("position").and_then(Value::as_str) {
                    Some("top") => (0.5, 0.0),
                    Some("bottom") => (0.5, 1.0),
                    Some("left") => (0.0, 0.5),
                    Some("right") => (1.0, 0.5),
                    Some("top left") => (0.0, 0.0),
                    Some("top right") => (1.0, 0.0),
                    Some("bottom left") => (0.0, 1.0),
                    Some("bottom right") => (1.0, 1.0),
                    _ => (0.5, 0.5),
                };
                Kind::Image { src, x: len(m, "x", Expr::ZERO)?, y: len(m, "y", Expr::ZERO)?, w: len(m, "w", Expr::full())?, h: len(m, "h", Expr::full())?, fit, pos }
            }
            _ => return Ok(None),
        };
        Ok(Some(Node { style, kind }))
    }

    fn repeat(&mut self, m: &Value, depth: usize) -> Rd<Kind> {
        let axis = match m.get("axis").and_then(Value::as_str) {
            Some("x") => RepeatAxis::X,
            Some("xy") => RepeatAxis::XY,
            Some("none") => RepeatAxis::None,
            _ => RepeatAxis::Y,
        };
        let (px, py) = pair(m.get("period"))?;
        let (cx, cy) = pair(m.get("count"))?;
        let (fx, fy) = match m.get("fit") {
            Some(Value::Array(a)) if a.len() == 2 => (fit(a.first()), fit(a.get(1))),
            f => (fit(f), fit(f)),
        };
        let ok = |n: Option<&Value>| n.and_then(Value::as_str).filter(|n| valid_name(n) && !is_builtin(n) && !is_function(n)).map(String::from);
        let (ix, iy) = match m.get("index") {
            Some(s @ Value::String(_)) => (ok(Some(s)), None),
            Some(Value::Array(a)) if a.len() == 2 => (ok(a.first()), ok(a.get(1))),
            _ => (None, None),
        };
        let single = axis != RepeatAxis::XY;
        Ok(Kind::Repeat(Box::new(Repeat {
            axis,
            period_y: if single { px.clone() } else { py },
            period_x: px,
            count_y: if single { cx.clone() } else { cy },
            count_x: cx,
            fit_x: fx,
            fit_y: if single { fx } else { fy },
            stagger: opt(m.get("stagger"))?,
            extend: m.get("extend") == Some(&Value::Bool(true)),
            index_x: ix,
            index_y: iy,
            children: self.kids(m, depth),
        })))
    }

    fn style(&self, m: &Value) -> Rd<TStyle> {
        let dash = match m.get("dash") {
            None | Some(Value::Null) => None,
            Some(Value::Array(d)) if d.len() == 2 => Some(d.iter().map(|x| expr(x)?.ok_or(Unusable)).collect::<Rd<Vec<_>>>()?),
            Some(_) => Some(Vec::new()),
        };
        let s = |k: &str| m.get(k).and_then(Value::as_str);
        Ok(TStyle {
            stroke: s("stroke").map(|c| self.color(c)),
            stroke_width: opt(m.get("strokeWidth"))?,
            dash,
            fill: s("fill").map(|c| self.color(c)),
            opacity: opt(m.get("opacity"))?,
            font: m.get("font").filter(|v| !v.is_null()).map(|v| match v.as_str() {
                Some("serif") => Font::Serif,
                Some("mono") => Font::Mono,
                _ => Font::Sans,
            }),
            size: opt(m.get("size"))?,
            align: m.get("align").filter(|v| !v.is_null()).map(|v| match v.as_str() {
                Some("middle") => Align::Middle,
                Some("end") => Align::End,
                _ => Align::Start,
            }),
            baseline: m.get("baseline").filter(|v| !v.is_null()).map(|v| match v.as_str() {
                Some("middle") => Baseline::Middle,
                Some("top") => Baseline::Top,
                _ => Baseline::Alphabetic,
            }),
            rotate: opt(m.get("rotate"))?,
        })
    }

    fn color(&self, v: &str) -> TColor {
        let t = v.trim();
        match t.to_lowercase().as_str() {
            "ink" => TColor::Ink,
            "accent" => TColor::Accent,
            "none" => TColor::None,
            _ if self.color_params.iter().any(|p| p == t) => TColor::Param(t.to_string()),
            _ => parse_color(t).map(TColor::Literal).unwrap_or(TColor::Ink),
        }
    }
}

fn fit(v: Option<&Value>) -> Fit {
    match v.and_then(Value::as_str) {
        Some("space") => Fit::Space,
        Some("round") => Fit::Round,
        Some("center") => Fit::Center,
        _ => Fit::Repeat,
    }
}

/// A number or an expression string; None for anything else. Unparseable text is unusable.
fn expr(v: &Value) -> Rd<Option<Expr>> {
    match v {
        Value::Number(n) => Ok(n.as_f64().map(Expr::Num)),
        Value::String(s) => match Expr::parse(s) {
            Expr::Invalid => Err(Unusable),
            e => Ok(Some(e)),
        },
        _ => Ok(None),
    }
}

fn len(m: &Value, key: &str, default: Expr) -> Rd<Expr> {
    match m.get(key) {
        Some(v) => expr(v)?.ok_or(Unusable),
        None => Ok(default),
    }
}

fn required(m: &Value, key: &str) -> Rd<Expr> {
    m.get(key).map(expr).transpose()?.flatten().ok_or(Unusable)
}

fn opt(v: Option<&Value>) -> Rd<Option<Expr>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(v) => expr(v)?.ok_or(Unusable).map(Some),
    }
}

fn pair(v: Option<&Value>) -> Rd<(Option<Expr>, Option<Expr>)> {
    match v {
        None | Some(Value::Null) => Ok((None, None)),
        Some(Value::Array(a)) if a.len() == 2 => Ok((Some(expr(&a[0])?.ok_or(Unusable)?), Some(expr(&a[1])?.ok_or(Unusable)?))),
        Some(Value::Array(_)) => Err(Unusable),
        Some(v) => {
            let e = expr(v)?.ok_or(Unusable)?;
            Ok((Some(e.clone()), Some(e)))
        }
    }
}

fn inset(v: Option<&Value>) -> Rd<Option<[Expr; 4]>> {
    let l: Vec<Expr> = match v {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(a)) => a.iter().map(|x| expr(x)?.ok_or(Unusable)).collect::<Rd<_>>()?,
        Some(x) => vec![expr(x)?.ok_or(Unusable)?],
    };
    let c = |i: usize| l[i].clone();
    Ok(Some(match l.len() {
        1 => [c(0), c(0), c(0), c(0)],
        2 => [c(0), c(1), c(0), c(1)],
        3 => [c(0), c(1), c(2), c(1)],
        4 => [c(0), c(1), c(2), c(3)],
        _ => return Err(Unusable),
    }))
}

fn points(v: Option<&Value>) -> Rd<Vec<Expr>> {
    let mut out = Vec::new();
    match v {
        Some(Value::String(s)) => {
            for t in s.split([' ', ',', '\t', '\n']).filter(|t| !t.is_empty()) {
                out.push(Expr::Num(t.parse().map_err(|_| Unusable)?));
            }
        }
        Some(Value::Array(a)) => {
            for pt in a {
                let xy = pt.as_array().filter(|xy| xy.len() == 2).ok_or(Unusable)?;
                out.push(expr(&xy[0])?.ok_or(Unusable)?);
                out.push(expr(&xy[1])?.ok_or(Unusable)?);
            }
        }
        _ => return Err(Unusable),
    }
    if out.len() < 4 || out.len() % 2 != 0 {
        return Err(Unusable);
    }
    Ok(out)
}

/// `{expr}` and `{expr:0N}` interpolations with `{{`/`}}` escapes (SPEC §5.3).
fn text_parts(t: &str) -> Rd<Vec<TextPart>> {
    let c: Vec<char> = t.chars().collect();
    let mut out = Vec::new();
    let mut lit = String::new();
    let mut k = 0;
    while k < c.len() {
        match c[k] {
            '{' if c.get(k + 1) == Some(&'{') => {
                lit.push('{');
                k += 2;
            }
            '}' if c.get(k + 1) == Some(&'}') => {
                lit.push('}');
                k += 2;
            }
            '{' => {
                let end = (k + 1..c.len()).find(|&i| c[i] == '}').ok_or(Unusable)?;
                if !lit.is_empty() {
                    out.push(TextPart::Literal(std::mem::take(&mut lit)));
                }
                let body: String = c[k + 1..end].iter().collect();
                let (e, pad) = match body.rfind(':') {
                    Some(colon) => {
                        let p = body[colon + 1..].trim();
                        let n = p.strip_prefix('0').filter(|d| !d.is_empty() && d.chars().all(|x| x.is_ascii_digit())).and_then(|d| d.parse().ok()).ok_or(Unusable)?;
                        (&body[..colon], Some(n))
                    }
                    None => (body.as_str(), None),
                };
                match Expr::parse(e) {
                    Expr::Invalid => return Err(Unusable),
                    e => out.push(TextPart::Value(e, pad)),
                }
                k = end + 1;
            }
            ch => {
                lit.push(ch);
                k += 1;
            }
        }
    }
    if !lit.is_empty() {
        out.push(TextPart::Literal(lit));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Layout (TemplateEval.kt): every shape, clipped and grouped into colour layers, in page mm.

/// One laid-out shape. Point lists alternate x and y.
#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    /// A stroked polyline; `dash.1` of 0 means solid.
    Stroke { pts: Vec<f64>, closed: bool, width: f64, dash: (f64, f64) },
    /// A nonzero fill of one or more rings joined into one run.
    Fill { pts: Vec<f64> },
    FillRect { rect: [f64; 4] },
    Ellipse { cx: f64, cy: f64, rx: f64, ry: f64, fill: bool, width: f64, dash: (f64, f64) },
}

/// A picture placed: `bx` is the box `fit` and `pos` place it in; only the part in `clip` shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub src: String,
    pub bx: [f64; 4],
    pub clip: [f64; 4],
    fit: ImageFit,
    pos: (f64, f64),
}

impl Placed {
    /// Where a picture [iw] by [ih] pixels lands.
    pub fn dest(&self, iw: f64, ih: f64) -> [f64; 4] {
        let b = self.bx;
        if self.fit == ImageFit::Stretch || iw <= 0.0 || ih <= 0.0 {
            return b;
        }
        let s = if self.fit == ImageFit::Contain { (b[2] / iw).min(b[3] / ih) } else { (b[2] / iw).max(b[3] / ih) };
        let (w, h) = (iw * s, ih * s);
        [b[0] + (b[2] - w) * self.pos.0, b[1] + (b[3] - h) * self.pos.1, w, h]
    }
}

/// Every shape of one colour, painted opaque together then composited at the colour's alpha, so
/// crossings never darken. A picture is a layer of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub color: Rgba,
    pub prims: Vec<Prim>,
    pub image: Option<Placed>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Output {
    pub layers: Vec<Layer>,
}

impl Output {
    pub fn prim_count(&self) -> usize {
        self.layers.iter().map(|l| l.prims.len()).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct R {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl R {
    fn right(&self) -> f64 {
        self.x + self.w
    }
    fn bottom(&self) -> f64 {
        self.y + self.h
    }
    fn arr(&self) -> [f64; 4] {
        [self.x, self.y, self.w, self.h]
    }
}

fn intersect(a: R, b: R) -> Option<R> {
    let (l, t) = (a.x.max(b.x), a.y.max(b.y));
    let (r, bo) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (r > l && bo > t).then_some(R { x: l, y: t, w: r - l, h: bo - t })
}

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const TOP: u8 = 4;
const BOTTOM: u8 = 8;

/// The sides of [c] on the paper's edge: a line lying exactly there is dropped (SPEC §7.2).
fn open(c: R, paper: R) -> u8 {
    let e = |a: f64, b: f64, bit| if (a - b).abs() < EPS { bit } else { 0 };
    e(c.x, paper.x, LEFT) | e(c.right(), paper.right(), RIGHT) | e(c.y, paper.y, TOP) | e(c.bottom(), paper.bottom(), BOTTOM)
}

fn side(q: f64, open: bool) -> bool {
    if open { q > EPS } else { q >= -EPS }
}

fn inside(x: f64, y: f64, c: R, open: u8) -> bool {
    side(x - c.x, open & LEFT != 0) && side(c.right() - x, open & RIGHT != 0) && side(y - c.y, open & TOP != 0) && side(c.bottom() - y, open & BOTTOM != 0)
}

/// The parameter range of a segment inside [c], or None.
fn segment(x0: f64, y0: f64, x1: f64, y1: f64, c: R, open: u8) -> Option<(f64, f64)> {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let ps = [-dx, dx, -dy, dy];
    let qs = [x0 - c.x, c.right() - x0, y0 - c.y, c.bottom() - y0];
    let sides = [LEFT, RIGHT, TOP, BOTTOM];
    for k in 0..4 {
        let (p, q) = (ps[k], qs[k]);
        if p.abs() < 1e-12 {
            if !side(q, open & sides[k] != 0) {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            t0 = t0.max(r);
        } else {
            t1 = t1.min(r);
        }
        if t0 > t1 {
            return None;
        }
    }
    if (t1 - t0) * dx.hypot(dy) <= EPS {
        return None;
    }
    Some((t0, t1))
}

/// [pts] cut to [c]: each surviving run, with whether it is still a closed ring.
fn clip_polyline(pts: &[f64], closed: bool, c: R, open: u8, mut emit: impl FnMut(Vec<f64>, bool)) {
    let n = pts.len() / 2;
    if n < 2 {
        return;
    }
    if (0..n).all(|i| inside(pts[2 * i], pts[2 * i + 1], c, open)) {
        emit(pts.to_vec(), closed);
        return;
    }
    let segs = if closed { n } else { n - 1 };
    let mut pieces: Vec<Vec<f64>> = Vec::new();
    let mut cur = false;
    let (mut first_at_zero, mut last_at_one) = (false, false);
    for s in 0..segs {
        let (ax, ay) = (pts[2 * s], pts[2 * s + 1]);
        let b = (s + 1) % n;
        let (bx, by) = (pts[2 * b], pts[2 * b + 1]);
        let Some((t0, t1)) = segment(ax, ay, bx, by, c, open) else {
            cur = false;
            continue;
        };
        if !(cur && t0 <= 0.0) {
            pieces.push(vec![ax + (bx - ax) * t0, ay + (by - ay) * t0]);
            if s == 0 && t0 <= 0.0 {
                first_at_zero = true;
            }
        }
        let p = pieces.last_mut().unwrap();
        p.push(ax + (bx - ax) * t1);
        p.push(ay + (by - ay) * t1);
        if s == segs - 1 {
            last_at_one = t1 >= 1.0;
        }
        cur = t1 >= 1.0;
    }
    // A ring cut open that runs through its own start: its last run continues into its first.
    if closed && pieces.len() > 1 && first_at_zero && last_at_one {
        let mut last = pieces.pop().unwrap();
        last.extend_from_slice(&pieces[0][2..]);
        pieces[0] = last;
    }
    for p in pieces {
        if p.len() >= 4 {
            emit(p, false);
        }
    }
}

/// The part of polygon [pts] inside [c] (Sutherland-Hodgman).
fn clip_polygon(pts: &[f64], c: R) -> Vec<f64> {
    let mut cur = pts.to_vec();
    for edge in 0..4 {
        if cur.len() < 6 {
            return Vec::new();
        }
        let ins = |x: f64, y: f64| match edge {
            0 => x >= c.x,
            1 => x <= c.right(),
            2 => y >= c.y,
            _ => y <= c.bottom(),
        };
        let cross = |ax: f64, ay: f64, bx: f64, by: f64| match edge {
            0 => (c.x - ax) / (bx - ax),
            1 => (c.right() - ax) / (bx - ax),
            2 => (c.y - ay) / (by - ay),
            _ => (c.bottom() - ay) / (by - ay),
        };
        let n = cur.len() / 2;
        let mut out = Vec::with_capacity(cur.len() + 4);
        for i in 0..n {
            let (ax, ay) = (cur[2 * i], cur[2 * i + 1]);
            let j = (i + 1) % n;
            let (bx, by) = (cur[2 * j], cur[2 * j + 1]);
            let (ai, bi) = (ins(ax, ay), ins(bx, by));
            if ai {
                out.extend_from_slice(&[ax, ay]);
            }
            if ai != bi {
                let t = cross(ax, ay, bx, by);
                out.extend_from_slice(&[ax + (bx - ax) * t, ay + (by - ay) * t]);
            }
        }
        cur = out;
    }
    if cur.len() >= 6 { cur } else { Vec::new() }
}

/// Rings joined into one run for a single nonzero fill: each ring then a step back to the first
/// ring's start, walked once each way so the steps cancel in the winding count.
fn join_rings(rings: Vec<Vec<f64>>) -> Vec<f64> {
    let live: Vec<Vec<f64>> = rings.into_iter().filter(|r| r.len() >= 6).collect();
    match live.len() {
        0 => return Vec::new(),
        1 => return live.into_iter().next().unwrap(),
        _ => {}
    }
    let (ox, oy) = (live[0][0], live[0][1]);
    let mut out = Vec::new();
    for (k, ring) in live.iter().enumerate() {
        out.extend_from_slice(ring);
        out.extend_from_slice(&ring[..2]);
        if k > 0 {
            out.extend_from_slice(&[ox, oy]);
        }
    }
    out
}

fn rounded_ring(x: f64, y: f64, w: f64, h: f64, r: f64) -> Vec<f64> {
    let steps = ((std::f64::consts::FRAC_PI_2 / (2.0 * (1.0 - FLATTEN_MM / r).clamp(-1.0, 1.0).acos())).ceil() as usize).max(2);
    let mut out = Vec::new();
    let mut corner = |cx: f64, cy: f64, from: f64| {
        for s in 0..=steps {
            let a = from + std::f64::consts::FRAC_PI_2 * s as f64 / steps as f64;
            out.extend_from_slice(&[cx + r * a.cos(), cy + r * a.sin()]);
        }
    };
    corner(x + w - r, y + r, -std::f64::consts::FRAC_PI_2);
    corner(x + w - r, y + h - r, 0.0);
    corner(x + r, y + h - r, std::f64::consts::FRAC_PI_2);
    corner(x + r, y + r, std::f64::consts::PI);
    out
}

/// [path]'s contours flattened, each mapped through [map], with whether it was closed.
fn flatten(path: &kurbo::BezPath, tol: f64, map: impl Fn(f64, f64) -> (f64, f64)) -> Vec<(Vec<f64>, bool)> {
    let mut out: Vec<(Vec<f64>, bool)> = Vec::new();
    kurbo::flatten(path.elements().iter().copied(), tol.max(1e-6), |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            let (x, y) = map(p.x, p.y);
            out.push((vec![x, y], false));
        }
        kurbo::PathEl::LineTo(p) => {
            let (x, y) = map(p.x, p.y);
            if let Some(c) = out.last_mut() {
                c.0.extend_from_slice(&[x, y]);
            }
        }
        kurbo::PathEl::ClosePath => {
            if let Some(c) = out.last_mut() {
                c.1 = true;
            }
        }
        _ => {}
    });
    out
}

/// Style with every inherited value resolved; colours before opacity.
#[derive(Clone)]
struct St {
    stroke: Option<Rgba>,
    stroke_width: f64,
    dash: (f64, f64),
    fill: Option<Rgba>,
    opacity: f64,
    font: Font,
    size: f64,
    align: Align,
    baseline: Baseline,
    turns: i64,
}

#[derive(Debug)]
enum Stop {
    /// The node is skipped with its children.
    Skip,
    /// Past the shape cap: keep what was laid out.
    Full,
}

type Lay = Result<(), Stop>;

struct Cells {
    index: Vec<i64>,
    pos: Vec<f64>,
    size: f64,
}

impl Cells {
    fn none() -> Cells {
        Cells { index: Vec::new(), pos: Vec::new(), size: 0.0 }
    }
    fn make(first: i64, n: i64, size: f64, pos: impl Fn(i64) -> f64) -> Cells {
        let index: Vec<i64> = (first..first + n).collect();
        let pos = index.iter().map(|&k| pos(k)).collect();
        Cells { index, pos, size }
    }
}

struct Run<'a> {
    page: &'a PageSpec,
    paper: R,
    vars: HashMap<String, f64>,
    color_params: HashMap<String, Rgba>,
    layers: Vec<Layer>,
    by_color: HashMap<Rgba, usize>,
    count: usize,
    max: usize,
    pictures: &'a HashMap<String, Arc<Vec<u8>>>,
}

impl Template {
    /// The template laid out for [page].
    pub fn layout(&self, page: &PageSpec) -> Output {
        let p = page.paper;
        let mut run = Run {
            page,
            paper: R { x: p[0], y: p[1], w: p[2], h: p[3] },
            vars: HashMap::new(),
            color_params: HashMap::new(),
            layers: Vec::new(),
            by_color: HashMap::new(),
            count: 0,
            max: MAX_PRIMS,
            pictures: &self.pictures,
        };
        for prm in &self.params {
            if prm.kind == ParamKind::Color {
                if let Some(c) = page.colors.get(&prm.name).copied().or(prm.default_color) {
                    run.color_params.insert(prm.name.clone(), c);
                }
            } else {
                run.vars.insert(prm.name.clone(), prm.clamp(page.numbers.get(&prm.name).copied().unwrap_or(prm.default)));
            }
        }
        run.vars.insert("i".into(), 0.0);
        run.vars.insert("j".into(), 0.0);
        let page_box = R { x: 0.0, y: 0.0, w: page.width, h: page.height };
        let defaults = St {
            stroke: Some(page.ink),
            stroke_width: 0.25,
            dash: (0.0, 0.0),
            fill: None,
            opacity: 1.0,
            font: Font::Sans,
            size: 3.5,
            align: Align::Start,
            baseline: Baseline::Alphabetic,
            turns: 0,
        };
        let paper = run.paper;
        let _ = run.node(&self.root, page_box, paper, &defaults);
        Output { layers: run.layers }
    }
}

impl Run<'_> {
    fn ev(&self, e: &Expr, b: R, axis: Axis) -> Result<f64, Stop> {
        if let Some(v) = e.constant() {
            return Ok(v);
        }
        let v = e.eval(&Env { w: b.w, h: b.h, vars: &self.vars }, axis).map_err(|_| Stop::Skip)?;
        if v.is_finite() { Ok(v) } else { Err(Stop::Skip) }
    }

    fn color(&self, c: &TColor) -> Option<Rgba> {
        match c {
            TColor::Ink => Some(self.page.ink),
            TColor::Accent => Some(self.page.accent),
            TColor::None => None,
            TColor::Literal(c) => Some(*c),
            TColor::Param(n) => Some(self.color_params.get(n).copied().unwrap_or(self.page.ink)),
        }
    }

    fn resolve(&self, s: &TStyle, p: &St, b: R) -> Result<St, Stop> {
        let mut dash = p.dash;
        if let Some(d) = &s.dash {
            dash = (0.0, 0.0);
            if d.len() == 2 {
                let (on, off) = (self.ev(&d[0], b, Axis::Short)?, self.ev(&d[1], b, Axis::Short)?);
                if on > 0.0 && off > 0.0 {
                    dash = (on, off);
                }
            }
        }
        Ok(St {
            stroke: if let Some(c) = &s.stroke { self.color(c) } else { p.stroke },
            stroke_width: match &s.stroke_width {
                Some(e) => self.ev(e, b, Axis::Short)?,
                None => p.stroke_width,
            },
            dash,
            fill: if let Some(c) = &s.fill { self.color(c) } else { p.fill },
            opacity: p.opacity
                * match &s.opacity {
                    Some(e) => self.ev(e, b, Axis::Plain)?.clamp(0.0, 1.0),
                    None => 1.0,
                },
            font: s.font.unwrap_or(p.font),
            size: match &s.size {
                Some(e) => self.ev(e, b, Axis::Short)?,
                None => p.size,
            },
            align: s.align.unwrap_or(p.align),
            baseline: s.baseline.unwrap_or(p.baseline),
            turns: match &s.rotate {
                Some(e) => ((round_half_away(self.ev(e, b, Axis::Plain)? / 90.0) as i64) % 4 + 4) % 4,
                None => p.turns,
            },
        })
    }

    fn emit(&mut self, color: Rgba, opacity: f64, prim: Prim) -> Lay {
        let a = (color[3] as f64 * opacity).round() as i64;
        if a <= 0 {
            return Ok(());
        }
        if self.count >= self.max {
            return Err(Stop::Full);
        }
        let key = [color[0], color[1], color[2], a as u8];
        let i = match self.by_color.get(&key) {
            Some(i) => *i,
            None => {
                self.layers.push(Layer { color: key, prims: Vec::new(), image: None });
                self.by_color.insert(key, self.layers.len() - 1);
                self.layers.len() - 1
            }
        };
        self.layers[i].prims.push(prim);
        self.count += 1;
        Ok(())
    }

    fn node(&mut self, n: &Node, b: R, clip: R, parent: &St) -> Lay {
        let r = self.resolve(&n.style, parent, b).and_then(|st| match &n.kind {
            Kind::Group { x, y, w, h, inset, clip: c, children } => {
                let (mut gx, mut gy) = (b.x + self.ev(x, b, Axis::X)?, b.y + self.ev(y, b, Axis::Y)?);
                let (mut gw, mut gh) = (self.ev(w, b, Axis::X)?, self.ev(h, b, Axis::Y)?);
                if let Some(i) = inset {
                    let (t, r, bo, l) = (self.ev(&i[0], b, Axis::Y)?, self.ev(&i[1], b, Axis::X)?, self.ev(&i[2], b, Axis::Y)?, self.ev(&i[3], b, Axis::X)?);
                    gx += l;
                    gy += t;
                    gw -= l + r;
                    gh -= t + bo;
                }
                let gb = R { x: gx, y: gy, w: gw.max(0.0), h: gh.max(0.0) };
                let cl = if *c {
                    match intersect(clip, gb) {
                        Some(c) => c,
                        None => return Ok(()),
                    }
                } else {
                    clip
                };
                for child in children {
                    self.node(child, gb, cl, &st)?;
                }
                Ok(())
            }
            Kind::Repeat(rep) => self.repeat(rep, b, clip, &st),
            Kind::Line { x1, y1, x2, y2 } => {
                let pts = vec![b.x + self.ev(x1, b, Axis::X)?, b.y + self.ev(y1, b, Axis::Y)?, b.x + self.ev(x2, b, Axis::X)?, b.y + self.ev(y2, b, Axis::Y)?];
                self.stroke_run(&pts, false, clip, &st)
            }
            Kind::Hatch { angle, period, offset, extend } => self.hatch(self.ev(angle, b, Axis::Plain)?, self.ev(period, b, Axis::Short)?, self.ev(offset, b, Axis::Short)?, *extend, b, clip, &st),
            Kind::Rect { x, y, w, h, rx } => {
                let (x, y) = (b.x + self.ev(x, b, Axis::X)?, b.y + self.ev(y, b, Axis::Y)?);
                let (w, h) = (self.ev(w, b, Axis::X)?, self.ev(h, b, Axis::Y)?);
                if w <= 0.0 || h <= 0.0 {
                    return Ok(());
                }
                let rx = self.ev(rx, b, Axis::X)?.clamp(0.0, w.min(h) / 2.0);
                let ring = if rx > 0.0 { rounded_ring(x, y, w, h, rx) } else { vec![x, y, x + w, y, x + w, y + h, x, y + h] };
                if let Some(f) = st.fill {
                    if rx > 0.0 {
                        self.fill_rings(vec![ring.clone()], clip, &st)?;
                    } else if let Some(r) = intersect(R { x, y, w, h }, clip) {
                        self.emit(f, st.opacity, Prim::FillRect { rect: r.arr() })?;
                    }
                }
                self.stroke_run(&ring, true, clip, &st)
            }
            Kind::Ellipse { kind, cx, cy, rx, ry } => {
                let (cx, cy) = (b.x + self.ev(cx, b, Axis::X)?, b.y + self.ev(cy, b, Axis::Y)?);
                let round = *kind != EllipseKind::Ellipse;
                let rx = self.ev(rx, b, if round { Axis::Short } else { Axis::X })?;
                let ry = if round { rx } else { self.ev(ry, b, Axis::Y)? };
                if rx <= 0.0 || ry <= 0.0 || !inside(cx, cy, clip, open(clip, self.paper)) {
                    return Ok(());
                }
                if *kind == EllipseKind::Dot {
                    let Some(c) = st.fill.or(st.stroke) else { return Ok(()) };
                    return self.emit(c, st.opacity, Prim::Ellipse { cx, cy, rx, ry, fill: true, width: 0.0, dash: (0.0, 0.0) });
                }
                if let Some(f) = st.fill {
                    self.emit(f, st.opacity, Prim::Ellipse { cx, cy, rx, ry, fill: true, width: 0.0, dash: (0.0, 0.0) })?;
                }
                if let Some(s) = st.stroke.filter(|_| st.stroke_width > 0.0) {
                    self.emit(s, st.opacity, Prim::Ellipse { cx, cy, rx, ry, fill: false, width: st.stroke_width, dash: st.dash })?;
                }
                Ok(())
            }
            Kind::Poly { points, closed } => {
                let mut pts = Vec::with_capacity(points.len());
                for (k, p) in points.iter().enumerate() {
                    pts.push(if k % 2 == 0 { b.x + self.ev(p, b, Axis::X)? } else { b.y + self.ev(p, b, Axis::Y)? });
                }
                if *closed {
                    self.fill_rings(vec![pts.clone()], clip, &st)?;
                }
                self.stroke_run(&pts, *closed, clip, &st)
            }
            Kind::Path { path, view_box, x, y, w, h, stretch } => {
                let (mut sx, mut sy, mut tx, mut ty) = (1.0, 1.0, b.x, b.y);
                if let Some(vb) = view_box {
                    let (x, y) = (b.x + self.ev(x, b, Axis::X)?, b.y + self.ev(y, b, Axis::Y)?);
                    let (w, h) = (self.ev(w, b, Axis::X)?, self.ev(h, b, Axis::Y)?);
                    if w <= 0.0 || h <= 0.0 || vb[2] <= 0.0 || vb[3] <= 0.0 {
                        return Ok(());
                    }
                    sx = w / vb[2];
                    sy = h / vb[3];
                    if *stretch {
                        tx = x - vb[0] * sx;
                        ty = y - vb[1] * sy;
                    } else {
                        let s = sx.min(sy);
                        sx = s;
                        sy = s;
                        tx = x + (w - vb[2] * s) / 2.0 - vb[0] * s;
                        ty = y + (h - vb[3] * s) / 2.0 - vb[1] * s;
                    }
                }
                let rings = flatten(path, FLATTEN_MM / sx.max(sy), |px, py| (tx + px * sx, ty + py * sy));
                if st.fill.is_some() {
                    self.fill_rings(rings.iter().map(|r| r.0.clone()).filter(|r| r.len() >= 6).collect(), clip, &st)?;
                }
                for (pts, closed) in &rings {
                    self.stroke_run(pts, *closed, clip, &st)?;
                }
                Ok(())
            }
            Kind::Text { texts, x, y, select } => self.text(texts, self.ev(x, b, Axis::X)? + b.x, self.ev(y, b, Axis::Y)? + b.y, select, b, clip, &st),
            Kind::Image { src, x, y, w, h, fit, pos } => {
                let (x, y) = (b.x + self.ev(x, b, Axis::X)?, b.y + self.ev(y, b, Axis::Y)?);
                let (w, h) = (self.ev(w, b, Axis::X)?, self.ev(h, b, Axis::Y)?);
                if w <= 0.0 || h <= 0.0 {
                    return Ok(());
                }
                let r = R { x, y, w, h };
                let Some(shown) = intersect(r, clip) else { return Ok(()) };
                let a = (255.0 * st.opacity).round() as i64;
                if a <= 0 || !self.pictures.contains_key(src) {
                    return Ok(());
                }
                if self.count >= self.max {
                    return Err(Stop::Full);
                }
                self.layers.push(Layer { color: [255, 255, 255, a as u8], prims: Vec::new(), image: Some(Placed { src: src.clone(), bx: r.arr(), clip: shown.arr(), fit: *fit, pos: *pos }) });
                self.count += 1;
                Ok(())
            }
        });
        match r {
            Err(Stop::Full) => Err(Stop::Full),
            _ => Ok(()),
        }
    }

    fn stroke_run(&mut self, pts: &[f64], closed: bool, clip: R, st: &St) -> Lay {
        let Some(color) = st.stroke.filter(|_| st.stroke_width > 0.0) else { return Ok(()) };
        let mut runs = Vec::new();
        clip_polyline(pts, closed, clip, open(clip, self.paper), |run, ring| runs.push((run, ring)));
        for (pts, closed) in runs {
            self.emit(color, st.opacity, Prim::Stroke { pts, closed, width: st.stroke_width, dash: st.dash })?;
        }
        Ok(())
    }

    fn fill_rings(&mut self, rings: Vec<Vec<f64>>, clip: R, st: &St) -> Lay {
        let Some(color) = st.fill else { return Ok(()) };
        let joined = join_rings(rings.iter().map(|r| clip_polygon(r, clip)).collect());
        if joined.len() >= 6 {
            self.emit(color, st.opacity, Prim::Fill { pts: joined })?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn hatch(&mut self, angle: f64, p: f64, off: f64, extend: bool, b: R, clip: R, st: &St) -> Lay {
        let Some(color) = st.stroke.filter(|_| st.stroke_width > 0.0) else { return Ok(()) };
        if p < MIN_CELL {
            return Ok(());
        }
        let c = if extend { Some(clip) } else { intersect(clip, b) };
        let Some(c) = c else { return Ok(()) };
        let th = angle.to_radians();
        let (dx, dy, nx, ny) = (th.cos(), -th.sin(), th.sin(), th.cos());
        let (mut tmin, mut tmax) = (f64::INFINITY, f64::NEG_INFINITY);
        for (x, y) in [(c.x, c.y), (c.right(), c.y), (c.x, c.bottom()), (c.right(), c.bottom())] {
            let t = (x - b.x) * nx + (y - b.y) * ny;
            tmin = tmin.min(t);
            tmax = tmax.max(t);
        }
        let kmin = ((tmin - off) / p).ceil() as i64;
        let kmax = ((tmax - off) / p).floor() as i64;
        if kmax < kmin || kmax - kmin >= MAX_CELLS {
            return Ok(());
        }
        let op = open(c, self.paper);
        let reach = c.w.hypot(c.h) + (c.x + c.w / 2.0 - b.x).hypot(c.y + c.h / 2.0 - b.y) + off.abs() + (kmax as f64 * p).abs() + (kmin as f64 * p).abs() + 1.0;
        for k in kmin..=kmax {
            let d = off + k as f64 * p;
            let (bx, by) = (b.x + nx * d, b.y + ny * d);
            let (ax0, ay0, ax1, ay1) = (bx - dx * reach, by - dy * reach, bx + dx * reach, by + dy * reach);
            let Some((t0, t1)) = segment(ax0, ay0, ax1, ay1, c, op) else { continue };
            let run = vec![ax0 + (ax1 - ax0) * t0, ay0 + (ay1 - ay0) * t0, ax0 + (ax1 - ax0) * t1, ay0 + (ay1 - ay0) * t1];
            self.emit(color, st.opacity, Prim::Stroke { pts: run, closed: false, width: st.stroke_width, dash: st.dash })?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, texts: &[Vec<TextPart>], x: f64, y: f64, select: &Expr, b: R, clip: R, st: &St) -> Lay {
        if !inside(x, y, clip, open(clip, self.paper)) {
            return Ok(());
        }
        let Some(color) = st.fill.or(st.stroke) else { return Ok(()) };
        if st.size <= 0.0 || texts.is_empty() {
            return Ok(());
        }
        let pick = (self.ev(select, b, Axis::Plain)?.floor() as i64).rem_euclid(texts.len() as i64) as usize;
        let mut s = String::new();
        for part in &texts[pick] {
            match part {
                TextPart::Literal(t) => s.push_str(t),
                TextPart::Value(e, pad) => s.push_str(&format_value(self.ev(e, b, Axis::Plain)?, *pad)),
            }
        }
        if s.is_empty() {
            return Ok(());
        }
        let Some((outline, advance)) = glyphs(&s, st.font, st.size) else { return Ok(()) };
        let dx = match st.align {
            Align::Start => 0.0,
            Align::Middle => -advance / 2.0,
            Align::End => -advance,
        };
        let dy = match st.baseline {
            Baseline::Alphabetic => 0.0,
            Baseline::Middle => 0.35 * st.size,
            Baseline::Top => 0.7 * st.size,
        };
        let turns = st.turns;
        let rings: Vec<Vec<f64>> = flatten(&outline, FLATTEN_MM, |gx, gy| {
            let (lx, ly) = (gx + dx, gy + dy);
            let (rx, ry) = match turns {
                1 => (-ly, lx),
                2 => (-lx, -ly),
                3 => (ly, -lx),
                _ => (lx, ly),
            };
            (x + rx, y + ry)
        })
        .into_iter()
        .map(|r| r.0)
        .filter(|r| r.len() >= 6)
        .collect();
        let joined = join_rings(rings);
        if joined.len() >= 6 {
            self.emit(color, st.opacity, Prim::Fill { pts: joined })?;
        }
        Ok(())
    }

    fn layout_cells(&self, a: Axis1) -> Cells {
        let Axis1 { start, s, p, count, fit, extended, lo, hi, shift } = a;
        let Some(p) = p else {
            let Some(n) = count else { return Cells::none() };
            if !(1.0..=MAX_COUNT).contains(&n) {
                return Cells::none();
            }
            let size = s / n;
            if size < MIN_CELL {
                return Cells::none();
            }
            return Cells::make(0, n as i64, size, |k| start + shift + k as f64 * size);
        };
        if p < MIN_CELL {
            return Cells::none();
        }
        if count.is_some_and(|c| !(1.0..=MAX_COUNT).contains(&c)) {
            return Cells::none();
        }
        match fit {
            Fit::Repeat => {
                let (kmin, kmax) = if extended {
                    (((lo - start - shift) / p + EPS).floor() as i64, ((hi - start - shift) / p - EPS).ceil() as i64 - 1)
                } else if let Some(c) = count {
                    (0, c as i64 - 1)
                } else {
                    ((-shift / p + EPS).floor() as i64, ((s - shift) / p - EPS).ceil() as i64 - 1)
                };
                if kmax < kmin || kmax - kmin >= MAX_CELLS {
                    return Cells::none();
                }
                Cells::make(kmin, kmax - kmin + 1, p, |k| start + shift + k as f64 * p)
            }
            Fit::Space => {
                let mut n = (s / p + EPS).floor();
                if let Some(c) = count {
                    n = n.min(c);
                }
                if n < 1.0 {
                    return Cells::none();
                }
                if n == 1.0 {
                    return Cells::make(0, 1, p, |_| start + shift + (s - p) / 2.0);
                }
                let gap = (s - n * p) / (n - 1.0);
                Cells::make(0, n as i64, p, |k| start + shift + k as f64 * (p + gap))
            }
            Fit::Round => {
                let n = count.unwrap_or_else(|| (s / p).round().max(1.0));
                let size = s / n;
                if size < MIN_CELL || n > MAX_COUNT {
                    return Cells::none();
                }
                Cells::make(0, n as i64, size, |k| start + shift + k as f64 * size)
            }
            Fit::Center => {
                let mut n = (s / p + EPS).floor();
                if let Some(c) = count {
                    n = n.min(c);
                }
                if n < 1.0 {
                    return Cells::none();
                }
                let o = (s - n * p) / 2.0;
                Cells::make(0, n as i64, p, |k| start + shift + o + k as f64 * p)
            }
        }
    }

    fn set_index(&mut self, alias: &Option<String>, builtin: &str, v: i64) {
        self.vars.insert(builtin.into(), v as f64);
        if let Some(a) = alias {
            self.vars.insert(a.clone(), v as f64);
        }
    }

    fn repeat(&mut self, n: &Repeat, b: R, clip: R, st: &St) -> Lay {
        let names: Vec<String> = ["i", "j"].iter().map(|s| s.to_string()).chain(n.index_x.clone()).chain(n.index_y.clone()).collect();
        let saved: Vec<(String, Option<f64>)> = names.iter().map(|k| (k.clone(), self.vars.get(k).copied())).collect();
        let r = self.repeat_inner(n, b, clip, st);
        for (k, v) in saved {
            match v {
                Some(v) => self.vars.insert(k, v),
                None => self.vars.remove(&k),
            };
        }
        r
    }

    fn repeat_inner(&mut self, n: &Repeat, b: R, clip: R, st: &St) -> Lay {
        if n.axis == RepeatAxis::None {
            let count = self.ev(n.count_x.as_ref().ok_or(Stop::Skip)?, b, Axis::Plain)?.floor();
            if !(1.0..=MAX_COUNT).contains(&count) {
                return Ok(());
            }
            let Some(c) = intersect(clip, b) else { return Ok(()) };
            for k in 0..count as i64 {
                self.set_index(&n.index_x, "i", k);
                for child in &n.children {
                    self.node(child, b, c, st)?;
                }
            }
            return Ok(());
        }
        let on_x = n.axis != RepeatAxis::Y;
        let on_y = n.axis != RepeatAxis::X;
        let paper = self.paper;
        let ev = |e: &Option<Expr>, on: bool, axis| -> Result<Option<f64>, Stop> {
            match e {
                Some(e) if on => Ok(Some(self.ev(e, b, axis)?)),
                _ => Ok(None),
            }
        };
        let px = ev(&n.period_x, on_x, Axis::X)?;
        let py = ev(&n.period_y, on_y, Axis::Y)?;
        let cx = ev(&n.count_x, on_x, Axis::Plain)?.map(f64::floor);
        let cy = ev(&n.count_y, on_y, Axis::Plain)?.map(f64::floor);
        if (on_x && px.is_none() && cx.is_none()) || (on_y && py.is_none() && cy.is_none()) {
            return Err(Stop::Skip);
        }
        let ext_x = n.extend && on_x && px.is_some() && n.fit_x == Fit::Repeat;
        let ext_y = n.extend && on_y && py.is_some() && n.fit_y == Fit::Repeat;
        let stagger = match (&n.stagger, n.axis) {
            (Some(e), RepeatAxis::XY) => self.ev(e, b, Axis::X)?,
            _ => 0.0,
        };
        // Across a one-axis repeat each cell spans the box, or the paper once extended (SPEC §8).
        let span_x = if ext_x || (n.axis == RepeatAxis::Y && ext_y) { (paper.x, paper.right()) } else { (b.x, b.right()) };
        let span_y = if ext_y || (n.axis == RepeatAxis::X && ext_x) { (paper.y, paper.bottom()) } else { (b.y, b.bottom()) };
        let region = R { x: span_x.0, y: span_y.0, w: span_x.1 - span_x.0, h: span_y.1 - span_y.0 };
        let Some(c) = intersect(clip, region) else { return Ok(()) };
        let along_x = |shift| Axis1 { start: b.x, s: b.w, p: px, count: cx, fit: n.fit_x, extended: ext_x, lo: paper.x, hi: paper.right(), shift };
        let cols_even = on_x.then(|| self.layout_cells(along_x(0.0)));
        let cols_odd = if on_x && stagger != 0.0 { Some(self.layout_cells(along_x(stagger))) } else { None };
        let rows = on_y.then(|| self.layout_cells(Axis1 { start: b.y, s: b.h, p: py, count: cy, fit: n.fit_y, extended: ext_y, lo: paper.y, hi: paper.bottom(), shift: 0.0 }));
        match n.axis {
            RepeatAxis::Y => {
                let r = rows.unwrap();
                for k in 0..r.index.len() {
                    self.set_index(&n.index_x, "i", r.index[k]);
                    let cell = R { x: span_x.0, y: r.pos[k], w: span_x.1 - span_x.0, h: r.size };
                    for child in &n.children {
                        self.node(child, cell, c, st)?;
                    }
                }
            }
            RepeatAxis::X => {
                let cs = cols_even.unwrap();
                for k in 0..cs.index.len() {
                    self.set_index(&n.index_x, "i", cs.index[k]);
                    let cell = R { x: cs.pos[k], y: span_y.0, w: cs.size, h: span_y.1 - span_y.0 };
                    for child in &n.children {
                        self.node(child, cell, c, st)?;
                    }
                }
            }
            RepeatAxis::XY => {
                let r = rows.unwrap();
                let even = cols_even.unwrap();
                for rk in 0..r.index.len() {
                    let row = r.index[rk];
                    let cs = if row.rem_euclid(2) == 1 { cols_odd.as_ref().unwrap_or(&even) } else { &even };
                    let (idx, pos, size) = (cs.index.clone(), cs.pos.clone(), cs.size);
                    self.set_index(&n.index_y, "j", row);
                    for k in 0..idx.len() {
                        self.set_index(&n.index_x, "i", idx[k]);
                        let cell = R { x: pos[k], y: r.pos[rk], w: size, h: r.size };
                        for child in &n.children {
                            self.node(child, cell, c, st)?;
                        }
                    }
                }
            }
            RepeatAxis::None => {}
        }
        Ok(())
    }
}

/// One axis of a repeat: the box span `[start, start + s)`, period or count, and the paper.
struct Axis1 {
    start: f64,
    s: f64,
    p: Option<f64>,
    count: Option<f64>,
    fit: Fit,
    extended: bool,
    lo: f64,
    hi: f64,
    shift: f64,
}

// ---------------------------------------------------------------------------------------------
// Text: glyph outlines from the fonts egui ships (Ubuntu Light; Hack for `mono`). No bold or italic
// faces, so those draw regular.

fn font(f: Font) -> Option<&'static skrifa::FontRef<'static>> {
    static SANS: OnceLock<Option<skrifa::FontRef<'static>>> = OnceLock::new();
    static MONO: OnceLock<Option<skrifa::FontRef<'static>>> = OnceLock::new();
    match f {
        Font::Mono => MONO.get_or_init(|| skrifa::FontRef::new(epaint_default_fonts::HACK_REGULAR).ok()).as_ref(),
        _ => SANS.get_or_init(|| skrifa::FontRef::new(epaint_default_fonts::UBUNTU_LIGHT).ok()).as_ref(),
    }
}

struct Pen {
    path: kurbo::BezPath,
    dx: f64,
}

impl skrifa::outline::OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to((self.dx + x as f64, -y as f64));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to((self.dx + x as f64, -y as f64));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.path.quad_to((self.dx + cx0 as f64, -cy0 as f64), (self.dx + x as f64, -y as f64));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.path.curve_to((self.dx + cx0 as f64, -cy0 as f64), (self.dx + cx1 as f64, -cy1 as f64), (self.dx + x as f64, -y as f64));
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

/// [s] outlined at [size] mm with its baseline at y = 0 (y down), and its advance.
fn glyphs(s: &str, f: Font, size: f64) -> Option<(kurbo::BezPath, f64)> {
    use skrifa::MetadataProvider;
    let font = font(f)?;
    let sz = skrifa::instance::Size::new(size as f32);
    let loc = skrifa::instance::LocationRef::default();
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(sz, loc);
    let outlines = font.outline_glyphs();
    let mut pen = Pen { path: kurbo::BezPath::new(), dx: 0.0 };
    for ch in s.chars() {
        let gid = charmap.map(ch).unwrap_or_default();
        if let Some(g) = outlines.get(gid) {
            let _ = g.draw(skrifa::outline::DrawSettings::unhinted(sz, loc), &mut pen);
        }
        pen.dx += metrics.advance_width(gid).unwrap_or(0.0) as f64;
    }
    Some((pen.path, pen.dx))
}

// ---------------------------------------------------------------------------------------------
// Painting (TemplatePainter.kt).

/// A painted template, premultiplied RGBA.
pub struct Rendered {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

fn paint_of(c: Rgba) -> tiny_skia::Paint<'static> {
    let mut p = tiny_skia::Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], 255);
    p.anti_alias = true;
    p
}

fn poly_path(pts: &[f64], close: bool) -> Option<tiny_skia::Path> {
    let mut b = tiny_skia::PathBuilder::new();
    b.move_to(pts[0] as f32, pts[1] as f32);
    for k in 1..pts.len() / 2 {
        b.line_to(pts[2 * k] as f32, pts[2 * k + 1] as f32);
    }
    if close {
        b.close();
    }
    b.finish()
}

impl Template {
    /// The template painted for [page] at [scale] px per mm, its paper filling the picture.
    pub fn render(&self, page: &PageSpec, scale: f64) -> Option<Rendered> {
        let out = self.layout(page);
        let [px, py, pw, ph] = page.paper;
        let (w, h) = ((pw * scale).round().max(1.0) as u32, (ph * scale).round().max(1.0) as u32);
        let mut pm = tiny_skia::Pixmap::new(w, h)?;
        let mut scratch: Option<tiny_skia::Pixmap> = None;
        let tf = tiny_skia::Transform::from_row(scale as f32, 0.0, 0.0, scale as f32, (-px * scale) as f32, (-py * scale) as f32);
        // The thinnest line: about a pixel, so a ruling never fades away.
        let min_line = 0.8 / scale;
        for layer in &out.layers {
            if let Some(img) = &layer.image {
                self.draw_image(&mut pm, img, layer.color[3], scale, [px, py]);
                continue;
            }
            let opaque = layer.color[3] == 255;
            let target = if opaque {
                &mut pm
            } else {
                let s = scratch.get_or_insert_with(|| tiny_skia::Pixmap::new(w, h).unwrap());
                s.fill(tiny_skia::Color::TRANSPARENT);
                s
            };
            let paint = paint_of(layer.color);
            for p in &layer.prims {
                draw_prim(target, p, &paint, tf, min_line);
            }
            if !opaque {
                let s = scratch.as_ref().unwrap();
                let pp = tiny_skia::PixmapPaint { opacity: layer.color[3] as f32 / 255.0, ..Default::default() };
                pm.draw_pixmap(0, 0, s.as_ref(), &pp, tiny_skia::Transform::identity(), None);
            }
        }
        Some(Rendered { width: w as usize, height: h as usize, rgba: pm.take() })
    }

    fn picture(&self, src: &str) -> Option<Arc<tiny_skia::Pixmap>> {
        let mut cache = self.decoded.lock().ok()?;
        cache
            .entry(src.to_string())
            .or_insert_with(|| {
                let bytes = self.pictures.get(src)?;
                let img = image::load_from_memory(bytes).ok()?.into_rgba8();
                let (w, h) = img.dimensions();
                let mut data = img.into_raw();
                for px in data.chunks_exact_mut(4) {
                    let a = px[3] as u16;
                    for c in &mut px[..3] {
                        *c = ((*c as u16 * a + 127) / 255) as u8;
                    }
                }
                tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h)?).map(Arc::new)
            })
            .clone()
    }

    fn draw_image(&self, pm: &mut tiny_skia::Pixmap, img: &Placed, alpha: u8, scale: f64, origin: [f64; 2]) {
        let Some(pic) = self.picture(&img.src) else { return };
        let (iw, ih) = (pic.width() as f64, pic.height() as f64);
        let d = img.dest(iw, ih);
        let to_px = |x: f64, o: f64| (x - o) * scale;
        let (dx, dy, dw, dh) = (to_px(d[0], origin[0]), to_px(d[1], origin[1]), d[2] * scale, d[3] * scale);
        // A big shrink first goes through a proper filter, so the picture does not shimmer.
        let shrunk;
        let mut src = pic.as_ref().as_ref();
        if dw < iw / 2.0 && dw >= 1.0 && dh >= 1.0 {
            let rgba = image::RgbaImage::from_raw(pic.width(), pic.height(), pic.data().to_vec());
            if let Some(r) = rgba.map(|i| image::imageops::resize(&i, dw.round() as u32, dh.round() as u32, image::imageops::FilterType::Triangle)) {
                let (w, h) = r.dimensions();
                shrunk = tiny_skia::IntSize::from_wh(w, h).and_then(|s| tiny_skia::Pixmap::from_vec(r.into_raw(), s));
                if let Some(s) = &shrunk {
                    src = s.as_ref();
                }
            }
        }
        let c = img.clip;
        let clip = tiny_skia::Rect::from_xywh(to_px(c[0], origin[0]) as f32, to_px(c[1], origin[1]) as f32, (c[2] * scale) as f32, (c[3] * scale) as f32);
        let mut mask = tiny_skia::Mask::new(pm.width(), pm.height());
        if let (Some(m), Some(r)) = (mask.as_mut(), clip) {
            m.fill_path(&tiny_skia::PathBuilder::from_rect(r), tiny_skia::FillRule::Winding, true, tiny_skia::Transform::identity());
        }
        let tf = tiny_skia::Transform::from_row((dw / src.width() as f64) as f32, 0.0, 0.0, (dh / src.height() as f64) as f32, dx as f32, dy as f32);
        let pp = tiny_skia::PixmapPaint { opacity: alpha as f32 / 255.0, quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        pm.draw_pixmap(0, 0, src, &pp, tf, mask.as_ref());
    }
}

fn stroke_of(width: f64, dash: (f64, f64), min_line: f64) -> tiny_skia::Stroke {
    tiny_skia::Stroke {
        width: width.max(min_line) as f32,
        dash: if dash.1 > 0.0 { tiny_skia::StrokeDash::new(vec![dash.0 as f32, dash.1 as f32], 0.0) } else { None },
        ..Default::default()
    }
}

fn draw_prim(pm: &mut tiny_skia::Pixmap, p: &Prim, paint: &tiny_skia::Paint, tf: tiny_skia::Transform, min_line: f64) {
    match p {
        Prim::Stroke { pts, closed, width, dash } => {
            if *width <= 0.0 || pts.len() < 4 {
                return;
            }
            if let Some(path) = poly_path(pts, *closed) {
                pm.stroke_path(&path, paint, &stroke_of(*width, *dash, min_line), tf, None);
            }
        }
        Prim::Fill { pts } => {
            if let Some(path) = poly_path(pts, true) {
                pm.fill_path(&path, paint, tiny_skia::FillRule::Winding, tf, None);
            }
        }
        Prim::FillRect { rect } => {
            if let Some(r) = tiny_skia::Rect::from_xywh(rect[0] as f32, rect[1] as f32, rect[2] as f32, rect[3] as f32) {
                pm.fill_rect(r, paint, tf, None);
            }
        }
        Prim::Ellipse { cx, cy, rx, ry, fill, width, dash } => {
            let (rx, ry) = if *fill { (rx.max(min_line * 0.75), ry.max(min_line * 0.75)) } else { (*rx, *ry) };
            let Some(oval) = tiny_skia::Rect::from_xywh((cx - rx) as f32, (cy - ry) as f32, (2.0 * rx) as f32, (2.0 * ry) as f32) else { return };
            let Some(path) = tiny_skia::PathBuilder::from_oval(oval) else { return };
            if *fill {
                pm.fill_path(&path, paint, tiny_skia::FillRule::Winding, tf, None);
            } else if *width > 0.0 {
                pm.stroke_path(&path, paint, &stroke_of(*width, *dash, min_line), tf, None);
            }
        }
    }
}
