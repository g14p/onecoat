// SPDX-License-Identifier: GPL-3.0-or-later
//! The three-way merge of md/sync_concept.md: recognising the same item and page on two sides (§4)
//! and merging an ancestor, the other device's version ("theirs") and the version shown here
//! ("mine") by the rules of §6.
//!
//! Items carry no ids, so sameness is decided by content: equal up to rounding (by hash, in linear
//! time), then, for what is left over, by being moved (every coordinate shifted alike), showing the
//! same asset, or lying in the same place.

use crate::doc::{bbox, kind, Doc, Entry};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// Numbers closer than this (content px) are equal: another writer may round differently.
const TOL: f64 = 0.01;
/// Bounding boxes overlapping this much (intersection over union) are the same item changed.
const SAME_PLACE: f64 = 0.6;
/// Pages at least this similar (Jaccard of their items) are the same page.
const SAME_PAGE: f64 = 0.3;
/// Above this many leftover pairs on a page, only moves are looked for (the rest is quadratic).
const MAX_PAIRS: usize = 4_000_000;

/// The fields that place an item on the page: one field for the merge, so a move is one change.
const GEOMETRY: &[&str] = &["samples", "points", "rect", "pos", "start", "end", "cuts", "connector", "outline", "waypoints"];
/// Marks that an item's `config` is an object, split into `config.<key>` fields.
const SPLIT: &str = "\u{0}object";

// ---------------------------------------------------------------- equality and keys

/// Equal up to [TOL] (relative 1e-6 for large numbers), keys in any order.
pub fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
            (x - y).abs() <= TOL.max(1e-6 * x.abs().max(y.abs()))
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| close(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w))),
        _ => a == b,
    }
}

fn close_opt(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => close(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// FNV-1a: a hash that stays the same across runs and builds (it names files in the history).
pub fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn canon_into(v: &Value, out: &mut String) {
    match v {
        Value::Number(n) => {
            let r = (n.as_f64().unwrap_or(0.0) * 100.0).round();
            out.push_str(&format!("{}", if r == 0.0 { 0.0 } else { r }));
        }
        Value::Array(a) => {
            out.push('[');
            for x in a {
                canon_into(x, out);
                out.push(',');
            }
            out.push(']');
        }
        Value::Object(o) => {
            out.push('{');
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            for k in keys {
                out.push_str(k);
                out.push(':');
                canon_into(&o[k], out);
                out.push(',');
            }
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// A hash equal for equal items (numbers rounded to 1/100, keys sorted).
pub fn key(v: &Value) -> u64 {
    let mut s = String::new();
    canon_into(v, &mut s);
    fnv(s.as_bytes())
}

/// The key of everything but an item's geometry: equal for an item and its moved self.
fn rest_key(v: &Value) -> u64 {
    match v.as_object() {
        Some(o) => {
            let rest: Map<String, Value> = o.iter().filter(|(k, _)| !GEOMETRY.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
            key(&Value::Object(rest))
        }
        None => key(v),
    }
}

/// A rough key: kind and box to 10 px. Equal for an item and its recoloured self (page matching).
fn loose_key(v: &Value) -> u64 {
    let b = bbox(v).map(|b| b.map(|x| (x / 10.0).round() as i64));
    fnv(format!("{}{:?}", kind(v), b).as_bytes())
}

// ---------------------------------------------------------------- fields

/// An item as named fields: its geometry as one, `config` split per key, the rest as they are.
fn fields(it: &Value) -> BTreeMap<String, Value> {
    let mut f = BTreeMap::new();
    let Some(o) = it.as_object() else {
        f.insert(String::new(), it.clone());
        return f;
    };
    let mut g = Map::new();
    for (k, v) in o {
        if GEOMETRY.contains(&k.as_str()) {
            g.insert(k.clone(), v.clone());
        } else if k == "config" && v.is_object() {
            f.insert("config".into(), Value::from(SPLIT));
            for (ck, cv) in v.as_object().unwrap() {
                f.insert(format!("config.{ck}"), cv.clone());
            }
        } else {
            f.insert(k.clone(), v.clone());
        }
    }
    if !g.is_empty() {
        f.insert("\u{0}geometry".into(), Value::Object(g));
    }
    f
}

fn unfields(f: BTreeMap<String, Value>) -> Value {
    if let Some(v) = f.get("") {
        return v.clone();
    }
    let mut o = Map::new();
    let mut config: Option<Map<String, Value>> = None;
    for (k, v) in f {
        if k == "\u{0}geometry" {
            if let Value::Object(g) = v {
                o.extend(g);
            }
        } else if k == "config" && v == SPLIT {
            config.get_or_insert_with(Map::new);
        } else if let Some(ck) = k.strip_prefix("config.") {
            config.get_or_insert_with(Map::new).insert(ck.to_string(), v);
        } else {
            o.insert(k, v);
        }
    }
    if let Some(c) = config {
        o.insert("config".into(), Value::Object(c));
    }
    Value::Object(o)
}

/// Both sides' changes to one item (§6.1): None when they changed a field differently.
fn merge_item(a: &Value, m: &Value, t: &Value) -> Option<Value> {
    let (fa, fm, ft) = (fields(a), fields(m), fields(t));
    let names: BTreeSet<&String> = fa.keys().chain(fm.keys()).chain(ft.keys()).collect();
    let mut out = BTreeMap::new();
    for name in names {
        let (va, vm, vt) = (fa.get(name), fm.get(name), ft.get(name));
        let pick = if close_opt(vt, va) || close_opt(vm, vt) {
            vm.cloned()
        } else if close_opt(vm, va) {
            vt.cloned()
        } else if name == "text" {
            let s = |v: Option<&Value>| v.and_then(Value::as_str).map(String::from);
            let merged = super::text::merge_words(&s(va).unwrap_or_default(), &s(vm)?, &s(vt)?)?;
            Some(Value::from(merged))
        } else {
            return None;
        };
        if let Some(v) = pick {
            out.insert(name.clone(), v);
        }
    }
    Some(in_order_of(unfields(out), m, t))
}

/// [v]'s fields in the order [m], then [t], wrote them (a clean diff, §11).
fn in_order_of(v: Value, m: &Value, t: &Value) -> Value {
    let Value::Object(mut o) = v else { return v };
    let mut ordered = Map::new();
    for k in obj(m).keys().chain(obj(t).keys()) {
        if let Some(x) = o.shift_remove(k) {
            let x = match (m.get(k), t.get(k)) {
                (Some(a), Some(b)) if a.is_object() => in_order_of(x, a, b),
                (Some(a), _) if a.is_object() => in_order_of(x, a, &Value::Null),
                _ => x,
            };
            ordered.insert(k.clone(), x);
        }
    }
    ordered.extend(o);
    Value::Object(ordered)
}

/// Three-way merge of plain fields (a page's or the note's own): returns the merged map and the
/// names both sides changed differently (mine is kept for those).
fn merge_map(a: Option<&Map<String, Value>>, m: &Map<String, Value>, t: &Map<String, Value>, skip: &[&str]) -> (Map<String, Value>, Vec<String>) {
    let empty = Map::new();
    let a = a.unwrap_or(&empty);
    // In the order the fields were written (mine first), so a merged note diffs cleanly (§11).
    let mut names: Vec<&String> = vec![];
    for k in m.keys().chain(t.keys()).chain(a.keys()) {
        if !skip.contains(&k.as_str()) && !names.contains(&k) {
            names.push(k);
        }
    }
    let mut out = Map::new();
    let mut clashes = vec![];
    for name in names {
        let (va, vm, vt) = (a.get(name), m.get(name), t.get(name));
        let pick = if close_opt(vt, va) || close_opt(vm, vt) {
            vm
        } else if close_opt(vm, va) {
            vt
        } else {
            clashes.push(name.clone());
            vm
        };
        if let Some(v) = pick {
            out.insert(name.clone(), v.clone());
        }
    }
    (out, clashes)
}

// ---------------------------------------------------------------- matching items

/// What one side did with a page's ancestor items.
struct Side {
    /// Ancestor item → the side's item it became (None: deleted there).
    pair: Vec<Option<usize>>,
    /// Whether that pair differs (a change).
    changed: Vec<bool>,
    /// The side's items that are not an ancestor item: additions.
    added: Vec<usize>,
}

impl Side {
    fn untouched(&self) -> bool {
        self.added.is_empty() && self.pair.iter().all(Option::is_some) && !self.changed.iter().any(|c| *c)
    }

    fn distance(&self) -> usize {
        2 * self.pair.iter().filter(|p| p.is_none()).count() + self.changed.iter().filter(|c| **c).count() + self.added.len()
    }
}

/// Coordinates of an item's geometry as (is it an x/y, value) in a fixed order.
fn coords(v: &Value) -> Vec<(u8, f64)> {
    fn walk(v: &Value, out: &mut Vec<(u8, f64)>) {
        match v {
            Value::Array(a) if a.len() >= 2 && a.iter().all(Value::is_number) => {
                for (i, x) in a.iter().enumerate() {
                    out.push((if i < 2 { i as u8 } else { 2 }, x.as_f64().unwrap_or(0.0)));
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => {
                let mut keys: Vec<&String> = o.keys().collect();
                keys.sort();
                for k in keys {
                    walk(&o[k], out);
                }
            }
            Value::Number(n) => out.push((2, n.as_f64().unwrap_or(0.0))),
            _ => {}
        }
    }
    let mut out = vec![];
    if let Some(o) = v.as_object() {
        for k in GEOMETRY {
            if let Some(g) = o.get(*k) {
                walk(g, &mut out);
            }
        }
    }
    out
}

/// [b] is [a] shifted by one offset, everything else equal (call only when their rest keys agree).
fn moved(a: &Value, b: &Value) -> bool {
    let (ca, cb) = (coords(a), coords(b));
    if ca.len() != cb.len() || ca.is_empty() {
        return false;
    }
    let first = |axis: u8| ca.iter().zip(&cb).find(|((r, _), _)| *r == axis).map(|((_, x), (_, y))| y - x);
    let (dx, dy) = (first(0).unwrap_or(0.0), first(1).unwrap_or(0.0));
    ca.iter().zip(&cb).all(|((ra, x), (rb, y))| {
        ra == rb
            && match ra {
                0 => (y - x - dx).abs() <= TOL * 2.0,
                1 => (y - x - dy).abs() <= TOL * 2.0,
                _ => (y - x).abs() <= TOL,
            }
    })
}

fn iou(a: [f64; 4], b: [f64; 4]) -> f64 {
    let g = |r: [f64; 4]| [r[0], r[1], r[0] + r[2].max(1.0), r[1] + r[3].max(1.0)];
    let (a, b) = (g(a), g(b));
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let inter = w * h;
    let area = |r: [f64; 4]| (r[2] - r[0]) * (r[3] - r[1]);
    let union = area(a) + area(b) - inter;
    if union > 0.0 { inter / union } else { 0.0 }
}

/// How [a]'s items became [s]'s (§4.1, §4.2).
fn match_items(a: &[Value], s: &[Value]) -> Side {
    let mut pair = vec![None; a.len()];
    let mut used = vec![false; s.len()];
    let mut by_key: HashMap<u64, VecDeque<usize>> = HashMap::new();
    for (j, v) in s.iter().enumerate() {
        by_key.entry(key(v)).or_default().push_back(j);
    }
    for (i, v) in a.iter().enumerate() {
        if let Some(q) = by_key.get_mut(&key(v)) {
            if let Some(pos) = q.iter().position(|&j| close(v, &s[j])) {
                let j = q.remove(pos).unwrap();
                pair[i] = Some(j);
                used[j] = true;
            }
        }
    }
    let la: Vec<usize> = (0..a.len()).filter(|i| pair[*i].is_none()).collect();
    let ls: Vec<usize> = (0..s.len()).filter(|j| !used[*j]).collect();
    if !la.is_empty() && !ls.is_empty() {
        let rest_s: Vec<u64> = ls.iter().map(|&j| rest_key(&s[j])).collect();
        let box_s: Vec<Option<[f64; 4]>> = ls.iter().map(|&j| bbox(&s[j])).collect();
        let full = la.len() * ls.len() <= MAX_PAIRS;
        let mut cands: Vec<(f64, usize, usize)> = vec![];
        for &i in &la {
            let (ka, ra, ba) = (kind(&a[i]), rest_key(&a[i]), bbox(&a[i]));
            for (n, &j) in ls.iter().enumerate() {
                if kind(&s[j]) != ka {
                    continue;
                }
                let mut score = 0.0;
                if rest_s[n] == ra && moved(&a[i], &s[j]) {
                    score = 3.0;
                } else if full {
                    let overlap = match (ba, box_s[n]) {
                        (Some(p), Some(q)) => iou(p, q),
                        _ => 0.0,
                    };
                    let asset = a[i].get("asset").is_some_and(|x| Some(x) == s[j].get("asset"));
                    let same_pos = ka == "text" && a[i].get("pos").is_some_and(|p| s[j].get("pos").is_some_and(|q| close(p, q)));
                    if asset {
                        score = 2.0 + overlap;
                    } else if same_pos {
                        score = 1.5 + overlap;
                    } else if overlap >= SAME_PLACE {
                        score = overlap;
                    }
                }
                if score > 0.0 {
                    cands.push((score, i, j));
                }
            }
        }
        cands.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.abs_diff(x.2).cmp(&y.1.abs_diff(y.2))).then(x.1.cmp(&y.1)));
        for (_, i, j) in cands {
            if pair[i].is_none() && !used[j] {
                pair[i] = Some(j);
                used[j] = true;
            }
        }
    }
    let changed = pair.iter().enumerate().map(|(i, p)| p.is_some_and(|j| !close(&a[i], &s[j]))).collect();
    let added = (0..s.len()).filter(|j| !used[*j]).collect();
    Side { pair, changed, added }
}

// ---------------------------------------------------------------- pages

fn page_items(p: &Value) -> &[Value] {
    p.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn page_size(p: &Value) -> (f64, f64) {
    let n = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    (n("width"), n("height"))
}

struct Sig {
    exact: HashMap<u64, usize>,
    loose: HashMap<u64, usize>,
    n: usize,
    size: (f64, f64),
}

fn sig(p: &Value) -> Sig {
    let mut exact = HashMap::new();
    let mut loose = HashMap::new();
    for it in page_items(p) {
        *exact.entry(key(it)).or_insert(0) += 1;
        *loose.entry(loose_key(it)).or_insert(0) += 1;
    }
    Sig { exact, loose, n: page_items(p).len(), size: page_size(p) }
}

fn jaccard(a: &HashMap<u64, usize>, b: &HashMap<u64, usize>, na: usize, nb: usize) -> f64 {
    let inter: usize = a.iter().map(|(k, c)| (*c).min(b.get(k).copied().unwrap_or(0))).sum();
    let union = na + nb - inter;
    if union == 0 { 0.0 } else { inter as f64 / union as f64 }
}

fn same_size(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= 1.0 && (a.1 - b.1).abs() <= 1.0
}

fn similarity(a: &Sig, b: &Sig) -> f64 {
    if a.n == 0 && b.n == 0 {
        return if same_size(a.size, b.size) { 0.5 } else { 0.0 };
    }
    jaccard(&a.exact, &b.exact, a.n, b.n).max(jaccard(&a.loose, &b.loose, a.n, b.n))
}

/// Ancestor page → the side's page it is (§4.3): an order-keeping alignment of similar pages,
/// and in a stretch between aligned pages where both sides have as many pages of the same sizes,
/// those pages in order (pages whose every item changed).
fn align(a: &[Value], s: &[Value]) -> Vec<Option<usize>> {
    let (sa, ss): (Vec<Sig>, Vec<Sig>) = (a.iter().map(sig).collect(), s.iter().map(sig).collect());
    let (n, m) = (a.len(), s.len());
    let w = m + 1;
    let mut best = vec![0.0f64; (n + 1) * (m + 1)];
    let sim = |i: usize, j: usize| similarity(&sa[i], &ss[j]);
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let mut b = best[(i + 1) * w + j].max(best[i * w + j + 1]);
            let x = sim(i, j);
            if x >= SAME_PAGE {
                b = b.max(x + best[(i + 1) * w + j + 1]);
            }
            best[i * w + j] = b;
        }
    }
    let mut out = vec![None; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        let x = sim(i, j);
        if x >= SAME_PAGE && (best[i * w + j] - (x + best[(i + 1) * w + j + 1])).abs() < 1e-9 {
            out[i] = Some(j);
            i += 1;
            j += 1;
        } else if best[(i + 1) * w + j] >= best[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    // Gaps of equal length between aligned pages: the same pages, changed throughout.
    let (mut pa, mut ps) = (0usize, 0usize);
    let mut anchors: Vec<(usize, usize)> = out.iter().enumerate().filter_map(|(i, j)| j.map(|j| (i, j))).collect();
    anchors.push((n, m));
    for (ai, sj) in anchors {
        if ai - pa == sj - ps && (pa..ai).zip(ps..sj).all(|(x, y)| same_size(sa[x].size, ss[y].size)) {
            for (x, y) in (pa..ai).zip(ps..sj) {
                out[x] = Some(y);
            }
        }
        (pa, ps) = (ai + 1, sj + 1);
    }
    out
}

fn inverse(map: &[Option<usize>], len: usize) -> Vec<Option<usize>> {
    let mut inv = vec![None; len];
    for (i, j) in map.iter().enumerate() {
        if let Some(j) = j {
            inv[*j] = Some(i);
        }
    }
    inv
}

// ---------------------------------------------------------------- the merge

/// What an ancestor of a note keeps: its manifest, and its entries by hash (md/sync_concept.md §5.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Base {
    /// Shared: a version is kept in several places (the session, its known versions, the
    /// history), and copying a big note's manifest takes long.
    pub manifest: std::sync::Arc<Value>,
    pub entries: HashMap<String, u64>,
}

/// The labels of the bookmarks OneCoat keeps itself: the page last viewed and last drawn on
/// (INTENTIONS 128).
pub const RECENT_BOOKMARKS: [&str; 2] = ["Most Recent View", "Most Recent Edit"];

impl Base {
    pub fn of(d: &Doc) -> Base {
        // A copy of its own: shared with the note, the next edit would copy it on the UI thread.
        Base { manifest: std::sync::Arc::new((*d.manifest).clone()), entries: d.entries.iter().map(|e| (e.name.clone(), fnv(&e.data))).collect() }
    }

    fn pages(&self) -> &[Value] {
        self.manifest.get("pages").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Only what [other] still has of this ancestor (pages and items, changed or not): merged
    /// against it, [other] removes nothing, it only adds and changes. For a conflict copy, which
    /// may come from a version older than the ancestor found: what it lacks it may never have
    /// had (INTENTIONS 163; better an erased stroke back than a drawn one lost).
    pub fn seen_by(&self, other: &Doc) -> Base {
        let (pa, pt) = (self.pages(), other.pages());
        let at = align(pa, pt);
        let mut pages = vec![];
        for (i, k) in at.iter().enumerate() {
            let Some(k) = k else { continue };
            let side = match_items(page_items(&pa[i]), page_items(&pt[*k]));
            let mut p = pa[i].clone();
            let kept: Vec<Value> = page_items(&pa[i]).iter().zip(&side.pair).filter(|(_, j)| j.is_some()).map(|(v, _)| v.clone()).collect();
            p["items"] = Value::Array(kept);
            pages.push(p);
        }
        let mut manifest = (*self.manifest).clone();
        manifest["pages"] = Value::Array(pages);
        Base { manifest: std::sync::Arc::new(manifest), entries: self.entries.clone() }
    }
}

/// Both sides changed the same item differently: both are on the page now, theirs just above.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    /// The page in the merged note.
    pub page: usize,
    pub base: Value,
    pub mine: Value,
    pub theirs: Value,
}

pub struct Merge {
    pub doc: Doc,
    pub conflicts: Vec<Conflict>,
    /// What the user should hear of: a change kept over a deletion, a field both changed, ….
    pub notices: Vec<String>,
    /// Each page of mine → where it is in the merged note (None: deleted there).
    pub page_map: Vec<Option<usize>>,
    /// The merge did not read back as a note: [doc] is theirs, unchanged (§6.7).
    pub failed: bool,
}

/// An item in the merged page, with where it came from.
struct Out {
    v: Value,
    /// The item of theirs it is (or stands for, for ordering theirs' additions).
    t: Option<usize>,
    /// Only theirs has it: ids it picked give way (§6.6).
    theirs_only: bool,
}

/// The notices' wording. [flip]: the merge runs with the sides swapped (see [merge3]), so "mine"
/// is the other device's version.
#[derive(Clone, Copy)]
struct Say {
    flip: bool,
}

impl Say {
    fn changed_here_deleted_there(self) -> String {
        if self.flip { "An item you deleted was changed on the other device; their version is kept." } else { "An item you changed was deleted on the other device; your version is kept." }.into()
    }
    fn deleted_here_changed_there(self) -> String {
        Say { flip: !self.flip }.changed_here_deleted_there()
    }
    fn page_kept_mine(self, page: usize) -> String {
        if self.flip {
            format!("A page you deleted was changed on the other device, so it is kept (page {page}).")
        } else {
            format!("Page {page} was deleted on the other device, but you changed it, so it is kept.")
        }
    }
    fn page_kept_theirs(self, page: usize) -> String {
        Say { flip: !self.flip }.page_kept_mine(page)
    }
    fn clash(self, what: &str) -> String {
        format!("{what} was changed on both devices; {} is kept.", if self.flip { "the other device's version" } else { "yours" })
    }
}

fn merge_page_items(a: &[Value], m: &[Value], t: &[Value], say: Say, notices: &mut Vec<String>, conflicts: &mut Vec<(Value, Value, Value)>) -> Vec<Out> {
    let (sm, st) = (match_items(a, m), match_items(a, t));
    let inv_m = {
        let mut v = vec![None; m.len()];
        for (i, j) in sm.pair.iter().enumerate() {
            if let Some(j) = j {
                v[*j] = Some(i);
            }
        }
        v
    };
    // Additions on both sides that are equal: once (as multisets).
    let mut mine_added: HashMap<u64, Vec<usize>> = HashMap::new();
    for &j in &sm.added {
        mine_added.entry(key(&m[j])).or_default().push(j);
    }
    let mut stands_for: HashMap<usize, usize> = HashMap::new(); // mine index → theirs index
    let mut theirs_new: Vec<usize> = vec![];
    for &k in &st.added {
        let same = mine_added.get_mut(&key(&t[k])).and_then(|js| js.iter().position(|&j| close(&m[j], &t[k])).map(|p| js.remove(p)));
        match same {
            Some(j) => {
                stands_for.insert(j, k);
            }
            None => theirs_new.push(k),
        }
    }
    let mut out: Vec<Out> = Vec::with_capacity(m.len() + theirs_new.len());
    for (j, mv) in m.iter().enumerate() {
        let Some(i) = inv_m[j] else {
            out.push(Out { v: mv.clone(), t: stands_for.get(&j).copied(), theirs_only: false });
            continue;
        };
        match st.pair[i] {
            None if !sm.changed[i] => {} // deleted there, untouched here
            None => {
                notices.push(say.changed_here_deleted_there());
                out.push(Out { v: mv.clone(), t: None, theirs_only: false });
            }
            Some(k) if !st.changed[i] => out.push(Out { v: mv.clone(), t: Some(k), theirs_only: false }),
            Some(k) if !sm.changed[i] => out.push(Out { v: t[k].clone(), t: Some(k), theirs_only: false }),
            Some(k) => match merge_item(&a[i], mv, &t[k]) {
                Some(v) => out.push(Out { v, t: Some(k), theirs_only: false }),
                None => {
                    conflicts.push((a[i].clone(), mv.clone(), t[k].clone()));
                    out.push(Out { v: mv.clone(), t: None, theirs_only: false });
                    out.push(Out { v: t[k].clone(), t: Some(k), theirs_only: true });
                }
            },
        }
    }
    // Deleted here, changed there: theirs survives.
    for (i, p) in sm.pair.iter().enumerate() {
        if p.is_none() && st.changed[i] {
            if let Some(k) = st.pair[i] {
                notices.push(say.deleted_here_changed_there());
                theirs_new.push(k);
            }
        }
    }
    theirs_new.sort_unstable();
    for k in theirs_new {
        let at = (0..k).rev().find_map(|prev| out.iter().position(|o| o.t == Some(prev))).map_or(0, |p| p + 1);
        out.insert(at, Out { v: t[k].clone(), t: Some(k), theirs_only: true });
    }
    renumber(&mut out, a);
    out
}

/// Glue ids and group numbers both sides picked for different things: theirs give way (§6.6).
fn renumber(out: &mut [Out], a: &[Value]) {
    let int = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64);
    // Glue ids.
    let ours: HashSet<i64> = out.iter().filter(|o| !o.theirs_only).filter_map(|o| int(&o.v, "id")).collect();
    let mut next = out.iter().filter_map(|o| int(&o.v, "id")).max().unwrap_or(0) + 1;
    let mut ids: HashMap<i64, i64> = HashMap::new();
    for o in out.iter_mut().filter(|o| o.theirs_only) {
        if let Some(id) = int(&o.v, "id") {
            if ours.contains(&id) {
                let new = *ids.entry(id).or_insert_with(|| {
                    next += 1;
                    next - 1
                });
                o.v["id"] = json!(new);
            }
        }
    }
    if !ids.is_empty() {
        for o in out.iter_mut().filter(|o| o.theirs_only) {
            for end in ["from", "to"] {
                if let Some(e) = o.v.get_mut("connector").and_then(|c| c.get_mut(end)) {
                    if let Some(new) = e.get("item").and_then(Value::as_i64).and_then(|id| ids.get(&id)) {
                        e["item"] = json!(*new);
                    }
                }
            }
        }
    }
    // Group numbers new on both sides.
    let old: HashSet<i64> = a.iter().filter_map(|v| int(v, "group")).collect();
    let ours: HashSet<i64> = out.iter().filter(|o| !o.theirs_only).filter_map(|o| int(&o.v, "group")).filter(|g| !old.contains(g)).collect();
    let mut next = out.iter().filter_map(|o| int(&o.v, "group")).chain(old.iter().copied()).max().unwrap_or(0) + 1;
    let mut groups: HashMap<i64, i64> = HashMap::new();
    for o in out.iter_mut().filter(|o| o.theirs_only) {
        if let Some(g) = int(&o.v, "group") {
            if ours.contains(&g) {
                let new = *groups.entry(g).or_insert_with(|| {
                    next += 1;
                    next - 1
                });
                o.v["group"] = json!(new);
            }
        }
    }
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// A page merged: its own fields three-way, its items by §6.1.
fn merge_page(a: &Value, m: &Value, t: &Value, say: Say, notices: &mut Vec<String>, conflicts: &mut Vec<(Value, Value, Value)>) -> (Value, Vec<bool>) {
    let (mut fields, clashes) = merge_map(a.as_object(), &obj(m), &obj(t), &["items"]);
    for c in clashes {
        notices.push(say.clash(&format!("The page setting \"{c}\"")));
    }
    let items = merge_page_items(page_items(a), page_items(m), page_items(t), say, notices, conflicts);
    let flags = items.iter().map(|o| o.theirs_only).collect();
    fields.insert("items".into(), Value::Array(items.into_iter().map(|o| o.v).collect()));
    (Value::Object(fields), flags)
}

/// A page in the merged note, with where it came from.
struct OutPage {
    v: Value,
    t: Option<usize>,
    mine_added: bool,
    conflicts: Vec<(Value, Value, Value)>,
    /// Items that only theirs has (their asset names give way, §6.5).
    theirs_items: Vec<bool>,
}

/// A total order on versions, the same on every device.
fn doc_key(d: &Doc) -> (u64, Vec<(String, u64)>) {
    let mut e: Vec<(String, u64)> = d.entries.iter().map(|e| (e.name.clone(), fnv(&e.data))).collect();
    e.sort();
    (key(&d.manifest), e)
}

/// Merge [theirs] and [mine], which both grew from [base] (md/sync_concept.md §6).
///
/// Symmetric (INTENTIONS 163): both devices get the same note, whichever side they are on, or two
/// OneCoats would each keep their own order, names and settings and write them back forever. So
/// the merge always runs with the two versions in one fixed order; only the notices' wording,
/// the conflicts' sides and the page map follow the caller's side.
pub fn merge3(base: &Base, theirs: &Doc, mine: &Doc) -> Merge {
    if doc_key(mine) <= doc_key(theirs) {
        return merge3_sided(base, theirs, mine, Say { flip: false }).0;
    }
    let (mut r, theirs_map) = merge3_sided(base, mine, theirs, Say { flip: true });
    if r.failed {
        r.doc = theirs.clone();
        r.page_map = vec![None; mine.pages().len()];
        return r;
    }
    for c in &mut r.conflicts {
        std::mem::swap(&mut c.mine, &mut c.theirs);
    }
    r.page_map = theirs_map;
    r
}

/// [merge3] with [mine]'s order, names and settings first. Also returns each page of theirs →
/// where it is in the merged note.
fn merge3_sided(base: &Base, theirs: &Doc, mine: &Doc, say: Say) -> (Merge, Vec<Option<usize>>) {
    let (pa, pm, pt) = (base.pages(), mine.pages(), theirs.pages());
    let am = align(pa, pm);
    let at = align(pa, pt);
    let inv_m = inverse(&am, pm.len());
    let mut notices = vec![];
    let mut out: Vec<OutPage> = vec![];
    let mut out_of_mine: Vec<Option<usize>> = vec![None; pm.len()];
    for (j, page) in pm.iter().enumerate() {
        let Some(i) = inv_m[j] else {
            out_of_mine[j] = Some(out.len());
            out.push(OutPage { v: page.clone(), t: None, mine_added: true, conflicts: vec![], theirs_items: vec![] });
            continue;
        };
        match at[i] {
            Some(k) => {
                let mut conflicts = vec![];
                let (v, theirs_items) = merge_page(&pa[i], page, &pt[k], say, &mut notices, &mut conflicts);
                out_of_mine[j] = Some(out.len());
                out.push(OutPage { v, t: Some(k), mine_added: false, conflicts, theirs_items });
            }
            None => {
                let mine_changed = !match_items(page_items(&pa[i]), page_items(page)).untouched() || !close(&strip_items(&pa[i]), &strip_items(page));
                if mine_changed {
                    notices.push(say.page_kept_mine(j + 1));
                    out_of_mine[j] = Some(out.len());
                    out.push(OutPage { v: page.clone(), t: None, mine_added: false, conflicts: vec![], theirs_items: vec![] });
                }
            }
        }
    }
    // Their pages that mine does not have: added there, or deleted here but changed there.
    let mut theirs_new: Vec<usize> = (0..pt.len()).filter(|k| !at.contains(&Some(*k))).collect();
    for (i, p) in am.iter().enumerate() {
        if p.is_none() {
            if let Some(k) = at[i] {
                let changed = !match_items(page_items(&pa[i]), page_items(&pt[k])).untouched() || !close(&strip_items(&pa[i]), &strip_items(&pt[k]));
                if changed {
                    notices.push(say.page_kept_theirs(k + 1));
                    theirs_new.push(k);
                }
            }
        }
    }
    theirs_new.sort_unstable();
    for k in theirs_new {
        let mut at_pos = (0..k).rev().find_map(|prev| out.iter().position(|o| o.t == Some(prev))).map_or(0, |p| p + 1);
        while out.get(at_pos).is_some_and(|o| o.mine_added) {
            at_pos += 1;
        }
        let n = page_items(&pt[k]).len();
        out.insert(at_pos, OutPage { v: pt[k].clone(), t: Some(k), mine_added: false, conflicts: vec![], theirs_items: vec![true; n] });
        for slot in out_of_mine.iter_mut().flatten() {
            if *slot >= at_pos {
                *slot += 1;
            }
        }
    }

    // The note's own fields.
    let (mut top, clashes) = merge_map(base.manifest.as_object(), &obj(&mine.manifest), &obj(&theirs.manifest), &["pages", "bookmarks", "writer"]);
    for c in clashes {
        notices.push(say.clash(&format!("The note setting \"{c}\"")));
    }
    if let Some(w) = mine.manifest.get("writer") {
        top.insert("writer".into(), w.clone());
    }
    // Bookmarks, on the pages they mark now.
    let out_of_theirs = |k: usize| out.iter().position(|o| o.t == Some(k));
    let marks = |doc: &Value, map: &dyn Fn(usize) -> Option<usize>| -> Vec<(usize, Value)> {
        doc.get("bookmarks")
            .and_then(Value::as_array)
            .map(|b| b.iter().filter_map(|x| Some((map(x.get("page")?.as_u64()? as usize)?, x.get("label").cloned().unwrap_or(Value::Null)))).collect())
            .unwrap_or_default()
    };
    let in_base = marks(&base.manifest, &|i| am.get(i).copied().flatten().and_then(|j| out_of_mine[j]).or_else(|| at.get(i).copied().flatten().and_then(out_of_theirs)));
    let (bm, bt) = (marks(&mine.manifest, &|j| out_of_mine.get(j).copied().flatten()), marks(&theirs.manifest, &out_of_theirs));
    if [&base.manifest, &mine.manifest, &theirs.manifest].iter().any(|d| d.get("bookmarks").is_some()) {
        let mut all: Vec<(usize, Value)> = vec![];
        for b in bm.iter().chain(&bt) {
            let dropped = in_base.contains(b) && (!bm.contains(b) || !bt.contains(b));
            if !dropped && !all.contains(b) {
                all.push(b.clone());
            }
        }
        // OneCoat's own bookmarks are one of each per note, and the phone never sets them: the
        // side that moved it since the ancestor wins, so this device's one is kept (INTENTIONS
        // 128); when both moved it, one fixed side, or two OneCoats would trade them forever (163).
        for label in RECENT_BOOKMARKS {
            let last = |v: &[(usize, Value)]| v.iter().rev().find(|(_, l)| l.as_str() == Some(label)).cloned();
            let (la, lm, lt) = (last(&in_base), last(&bm), last(&bt));
            let keep = if lm == la && lt.is_some() { lt } else { lm.or(lt) };
            if let Some(k) = keep {
                all.retain(|b| b.1.as_str() != Some(label) || *b == k);
                if !all.contains(&k) {
                    all.push(k);
                }
            }
        }
        top.insert("bookmarks".into(), Value::Array(all.into_iter().map(|(p, l)| json!({"page": p, "label": l})).collect()));
    }

    // Entries: mine, plus theirs; a picture name both used for different pictures is renamed on
    // their side (§6.5).
    let mut doc = Doc { manifest: std::sync::Arc::new(Value::Null), entries: mine.entries.clone() };
    let mut renamed: HashMap<String, String> = HashMap::new();
    for e in &theirs.entries {
        let h = fnv(&e.data);
        match doc.entries.iter().position(|x| x.name == e.name) {
            None => {
                if base.entries.get(&e.name) != Some(&h) || is_media(&e.name) {
                    doc.entries.push(e.clone());
                }
            }
            Some(p) if fnv(&doc.entries[p].data) == h => {}
            Some(p) => {
                if is_media(&e.name) {
                    let ext = e.name.rsplit('.').next().unwrap_or("png");
                    let new = doc.content_asset_name(ext, &e.data);
                    if doc.asset(&new).is_none() {
                        doc.entries.push(Entry { name: new.clone(), data: e.data.clone(), stored: e.stored });
                    }
                    renamed.insert(e.name.clone(), new);
                } else if base.entries.get(&e.name) == Some(&fnv(&doc.entries[p].data)) {
                    doc.entries[p] = e.clone();
                } else if base.entries.get(&e.name) != Some(&h) {
                    notices.push(say.clash(&e.name));
                }
            }
        }
    }
    let theirs_map: Vec<Option<usize>> = (0..pt.len()).map(|k| out.iter().position(|o| o.t == Some(k))).collect();
    let mut conflicts = vec![];
    let mut pages = Vec::with_capacity(out.len());
    for (n, mut p) in out.into_iter().enumerate() {
        if !renamed.is_empty() {
            if let Some(items) = p.v.get_mut("items").and_then(Value::as_array_mut) {
                for (it, theirs_only) in items.iter_mut().zip(p.theirs_items.iter().chain(std::iter::repeat(&false))) {
                    if !theirs_only {
                        continue;
                    }
                    if let Some(new) = it.get("asset").and_then(Value::as_str).and_then(|a| renamed.get(a)) {
                        it["asset"] = json!(new);
                    }
                }
            }
        }
        for (b, m, t) in p.conflicts {
            conflicts.push(Conflict { page: n, base: b, mine: m, theirs: t });
        }
        pages.push(p.v);
    }
    top.insert("pages".into(), Value::Array(pages));
    // The note's fields in mine's order, then any new ones (§11: a clean diff).
    let mut ordered = Map::new();
    for k in obj(&mine.manifest).keys() {
        if let Some(v) = top.shift_remove(k) {
            ordered.insert(k.clone(), v);
        }
    }
    ordered.extend(top);
    doc.manifest = std::sync::Arc::new(Value::Object(ordered));

    // Safety net (§6.7).
    let assets = doc.entries.iter().map(|e| (e.name.clone(), e.data.clone())).collect();
    if crate::note::Note::from_parts(&doc.manifest, assets).is_err() {
        return (Merge { doc: theirs.clone(), conflicts: vec![], notices: vec!["The two versions could not be merged.".into()], page_map: vec![None; pm.len()], failed: true }, theirs_map);
    }
    notices.dedup();
    (Merge { doc, conflicts, notices, page_map: out_of_mine, failed: false }, theirs_map)
}

/// Pictures and recordings: a name holds one picture, so two different ones under one name are
/// both kept (the app names them `assets/image-N`, other writers may not).
fn is_media(name: &str) -> bool {
    name.starts_with("assets/")
}

fn strip_items(p: &Value) -> Value {
    let mut p = p.clone();
    if let Some(o) = p.as_object_mut() {
        o.shift_remove("items");
    }
    p
}

/// How far [theirs] is from [base]: 2 per deletion, 1 per change or addition (§5.3).
pub fn distance(base: &Base, theirs: &Doc) -> usize {
    let (pa, pt) = (base.pages(), theirs.pages());
    let at = align(pa, pt);
    let mut d = 0;
    for (i, k) in at.iter().enumerate() {
        d += match k {
            Some(k) => match_items(page_items(&pa[i]), page_items(&pt[*k])).distance() + usize::from(!close(&strip_items(&pa[i]), &strip_items(&pt[*k]))),
            None => 2 * page_items(&pa[i]).len().max(1),
        };
    }
    for (k, p) in pt.iter().enumerate() {
        if !at.contains(&Some(k)) {
            d += page_items(p).len().max(1);
        }
    }
    d
}
