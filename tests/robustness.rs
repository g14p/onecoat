//! Cloud folders hand the viewer half-synced, damaged and strange files. None of them may crash it,
//! and nothing it draws may contain NaN or infinity.

use onecoat_viewer::ink::{mesh, ribbon};
use onecoat_viewer::note::{Item, Note, Stroke};
use std::time::Instant;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn zip_with(manifest: &str) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, manifest.as_bytes()).unwrap();
        z.finish().unwrap();
    }
    buf.into_inner()
}

/// Everything the window would compute from a note: ink triangles for every stroke.
fn draw_all(n: &Note) -> usize {
    let mut tris = 0;
    for p in &n.pages {
        assert!(p.width.is_finite() && p.height.is_finite() && p.width > 0.0 && p.height > 0.0);
        for it in &p.items {
            if let Item::Stroke(s) = it {
                let m = mesh(&ribbon(s));
                assert!(m.iter().all(|v| v[0].is_finite() && v[1].is_finite()), "non-finite ink");
                tris += m.len() / 3;
            }
        }
    }
    tris
}

#[test]
fn every_truncation_of_a_note_is_an_error_not_a_crash() {
    // What a reader sees while a sync client is still writing the file.
    let full = std::fs::read(format!("{FIX}/basic.xnote")).unwrap();
    let mut ok = 0;
    for len in 0..full.len() {
        match Note::from_bytes(&full[..len]) {
            Ok(n) => {
                draw_all(&n);
                ok += 1;
            }
            Err(e) => assert!(e.contains("not an xnotes document"), "{len}: {e}"),
        }
    }
    assert!(ok <= 1, "a cut-off file should not read as a note ({ok} prefixes did)");
    assert!(Note::from_bytes(&full).is_ok());
}

#[test]
fn random_corruption_never_crashes() {
    let full = std::fs::read(format!("{FIX}/basic.xnote")).unwrap();
    let mut seed: u64 = 0x5eed_1234_abcd;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..3000 {
        let mut b = full.clone();
        for _ in 0..(1 + next() % 8) {
            let i = (next() as usize) % b.len();
            b[i] = next() as u8;
        }
        if let Ok(n) = Note::from_bytes(&b) {
            draw_all(&n);
        }
    }
}

#[test]
fn strange_manifests_still_draw() {
    for m in [
        r#"{"format":"xnote"}"#,
        r#"{"format":"xnote","pages":"nope"}"#,
        r#"{"format":"xnote","pages":[1, "x", null, {}]}"#,
        r#"{"format":"xnote","pages":[{"width":"NaN","height":"inf","items":[null, 3, "s", {"kind": 7}]}]}"#,
        r#"{"format":"xnote","pages":[{"width":1e308,"height":1e-300,"items":[]}]}"#,
        r#"{"format":"xnote","pages":[{"items":[{"kind":"stroke","samples":[[], [1], [1,2,3,4,5,6], "x", [null, null]]}]}]}"#,
        r#"{"format":"xnote","pages":[{"items":[{"kind":"stroke","config":{"base_width":-5,"rgba":[999,-3]},"samples":[[0,0,2],[1,1,-1]]}]}]}"#,
        r#"{"format":"xnote","pages":[{"items":[{"kind":"stroke","config":{"base_width":"3","pressure_enabled":"false","smooth_scale":-1},"samples":[[0,0],[0,0],[0,0]]}]}]}"#,
        r#"{"format":"xnote","pages":[{"items":[{"kind":"shape","shape":"ellipse","start":[5],"end":"x"},{"kind":"shape","points":[[1,1]]},{"kind":"image","asset":"assets/none.png","rect":[1,2]},{"kind":"tape","points":[]},{"kind":"text","pos":"here","text":42}]}]}"#,
        r#"{"format":"xnote","style":{"pattern":"grid","spacing":-10,"pattern_color":"red"},"pages":[{"style":{"spacing":"2"},"items":[]}]}"#,
    ] {
        let n = Note::from_bytes(&zip_with(m)).unwrap_or_else(|e| panic!("{m}: {e}"));
        draw_all(&n);
        for p in &n.pages {
            assert!(p.style.spacing >= 4.0, "a ruling spacing that would draw forever: {}", p.style.spacing);
        }
    }
}

#[test]
fn degenerate_strokes_give_finite_ink() {
    let cases: Vec<Vec<[f64; 3]>> = vec![
        vec![[5.0, 5.0, 0.5]; 50],                                         // pen held still
        vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1.0]],                            // a tap
        (0..100).map(|i| [i as f64 * 1e-9, 0.0, 0.5]).collect(),           // sub-pixel jitter
        (0..100).map(|i| [1e6 + i as f64, -1e6, 1.0]).collect(),           // far away
        (0..50).map(|i| [(i % 2) as f64 * 10.0, 0.0, 1.0]).collect(),      // zig-zag reversals
    ];
    for tool in ["pen", "highlighter", "calligraphy", "taper"] {
        for c in &cases {
            let s = Stroke { tool: tool.into(), samples: c.clone(), direction_strength: if tool == "calligraphy" { 0.6 } else { 0.0 }, taper_enabled: tool == "taper", ..Stroke::default() };
            let m = mesh(&ribbon(&s));
            assert!(m.iter().all(|v| v[0].is_finite() && v[1].is_finite()), "{tool}: non-finite ink");
        }
    }
}

#[test]
fn a_big_note_is_read_and_shaped_quickly() {
    // 2000 strokes of 300 samples: a long lecture's worth of handwriting.
    let mut items = String::new();
    for k in 0..2000 {
        let pts: Vec<String> = (0..300).map(|i| format!("[{},{},0.5]", 100 + i * 2, 100 + k % 900 + (i % 7))).collect();
        if k > 0 {
            items.push(',');
        }
        items.push_str(&format!(r#"{{"kind":"stroke","tool":"pen","config":{{"base_width":3,"rgba":[0,0,0,255]}},"samples":[{}]}}"#, pts.join(",")));
    }
    let bytes = zip_with(&format!(r#"{{"format":"xnote","pages":[{{"width":1240,"height":1754,"items":[{items}]}}]}}"#));
    let t = Instant::now();
    let n = Note::from_bytes(&bytes).unwrap();
    let tris = draw_all(&n);
    let took = t.elapsed();
    eprintln!("2000 strokes × 300 samples: read + shaped in {took:?}, {tris} triangles");
    // Generous, for unoptimised test builds; a release build is several times faster.
    assert!(took.as_secs_f64() < 30.0, "{took:?}");
}
