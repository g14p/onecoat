// SPDX-License-Identifier: GPL-3.0-or-later
//! Three-way merge of a text box's text, word by word (md/sync_concept.md §6.4): diff3 over words
//! and the spaces between them. Edits to different words combine; edits that overlap and differ
//! are a conflict (None).

/// Longest texts merged word by word; longer ones count as one block (the comparison is
/// quadratic in the number of words).
const MAX_TOKENS: usize = 4000;

/// Words and the runs of white space between them, in order.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space = None;
    for (i, c) in s.char_indices() {
        let w = c.is_whitespace();
        if space.is_some_and(|sp| sp != w) {
            out.push(&s[start..i]);
            start = i;
        }
        space = Some(w);
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// For each token of [a], the token of [b] it stays as (longest common subsequence).
fn lcs(a: &[&str], b: &[&str]) -> Vec<Option<usize>> {
    let (n, m) = (a.len(), b.len());
    let mut t = vec![0u32; (n + 1) * (m + 1)];
    let w = m + 1;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[i * w + j] = if a[i] == b[j] { t[(i + 1) * w + j + 1] + 1 } else { t[(i + 1) * w + j].max(t[i * w + j + 1]) };
        }
    }
    let mut out = vec![None; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            out[i] = Some(j);
            i += 1;
            j += 1;
        } else if t[(i + 1) * w + j] >= t[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// [base] changed into [mine] here and into [theirs] there: both changes, or None when they
/// overlap and differ.
pub fn merge_words(base: &str, mine: &str, theirs: &str) -> Option<String> {
    if mine == theirs || theirs == base {
        return Some(mine.to_string());
    }
    if mine == base {
        return Some(theirs.to_string());
    }
    let (a, m, t) = (tokens(base), tokens(mine), tokens(theirs));
    if a.len().max(m.len()).max(t.len()) > MAX_TOKENS {
        return None;
    }
    let (am, at) = (lcs(&a, &m), lcs(&a, &t));
    let mut out = String::new();
    let (mut i, mut j, mut k) = (0, 0, 0);
    loop {
        // The next base token that both sides kept, past where each side is.
        let stable = (i..a.len()).find(|&x| matches!((am[x], at[x]), (Some(y), Some(z)) if y >= j && z >= k));
        let (ie, je, ke) = match stable {
            Some(x) => (x, am[x].unwrap(), at[x].unwrap()),
            None => (a.len(), m.len(), t.len()),
        };
        let (ca, cm, ct) = (&a[i..ie], &m[j..je], &t[k..ke]);
        let chunk = if cm == ca {
            ct
        } else if ct == ca || cm == ct {
            cm
        } else {
            return None;
        };
        out.extend(chunk.iter().copied());
        match stable {
            Some(x) => {
                out.push_str(a[x]);
                (i, j, k) = (x + 1, je + 1, ke + 1);
            }
            None => return Some(out),
        }
    }
}
