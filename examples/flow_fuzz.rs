//! Writes random flows as flow.xml files (for round trips through the phone's reader).
//!
//!     cargo run --example flow_fuzz -- OUT_DIR COUNT

use onecoat_viewer::flow::{self, Align, Callout, CharStyle, ListKind, Paragraph, Quote, Run, TextFlow};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

const BITS: &[&str] = &["word", " ", "  ", "     ", "\t", "<b>", "&amp;", "\"q\"", "'", "ü", "ß", "😀", "👩‍💻", "中文", "a]]>b", "x\u{200b}y", "-->", "\u{00a0}", "\\", "%", "#", "e\u{301}"];
const FACES: &[&str] = &["Lora", "Inter", "Fira Code", "Playfair Display", "sans", "serif", "mono"];

fn text(r: &mut Rng) -> String {
    let n = r.below(6) + 1;
    (0..n).map(|_| BITS[r.below(BITS.len() as u64) as usize]).collect()
}

fn style(r: &mut Rng) -> CharStyle {
    CharStyle {
        bold: r.chance(30),
        italic: r.chance(30),
        underline: r.chance(15),
        strike: r.chance(10),
        code: r.chance(10),
        color: r.chance(15).then(|| [r.below(256) as u8, r.below(256) as u8, r.below(256) as u8]),
        highlight: r.chance(10).then(|| [r.below(256) as u8, r.below(256) as u8, r.below(256) as u8]),
        size_pt: r.chance(15).then(|| [9.0, 12.0, 14.5, 18.0, 30.0][r.below(5) as usize]),
        face: r.chance(20).then(|| FACES[r.below(FACES.len() as u64) as usize].to_string()),
        link: r.chance(5).then(|| "https://example.org/a?b=1&c=<2>".to_string()),
        ..CharStyle::default()
    }
}

fn main() {
    let mut a = std::env::args().skip(1);
    let dir = a.next().expect("an output folder");
    let count: u64 = a.next().and_then(|n| n.parse().ok()).unwrap_or(50);
    std::fs::create_dir_all(&dir).unwrap();
    for k in 0..count {
        let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ (k + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let n = r.below(30) + 1;
        let mut ps = vec![];
        for _ in 0..n {
            let runs: Vec<Run> = (0..r.below(4)).map(|_| Run { text: text(&mut r), style: style(&mut r) }).collect();
            let mut p = Paragraph { runs, ..Paragraph::default() };
            p.indent = r.below(7) as i32;
            p.align = [Align::Left, Align::Center, Align::Right, Align::Justify][r.below(4) as usize];
            match r.below(8) {
                0 => p.list = ListKind::Bullet,
                1 => p.list = ListKind::Ordered,
                2 => {
                    p.list = ListKind::Check;
                    p.checked = r.chance(50);
                }
                3 => p.heading_level = r.below(6) as i32 + 1,
                4 => p.quote = Some(Quote { id: r.below(3) as u32 + 1, kind: r.chance(50).then_some(Callout::Note) }),
                5 => p.code_lang = Some("rust".into()),
                _ => {}
            }
            p.break_before = r.chance(5);
            ps.push(p);
        }
        let f = TextFlow { paragraphs: ps, ..TextFlow::default() };
        std::fs::write(format!("{dir}/f{k:03}.xml"), flow::write(&f)).unwrap();
    }
}
