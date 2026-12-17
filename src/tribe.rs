// SPDX-License-Identifier: GPL-3.0-or-later
//! The tribe: the OneCoats that share one vault (INTENTIONS 178). Each has a device id (random
//! hex, `Settings::device`, the name of its lineage file); from that id comes an alliterative
//! animal name ("Wandering Wombat") shown on the avatar next to "Saved". Names are made from the
//! id alone, so every OneCoat calls a device the same, with nothing shared. They are not
//! guaranteed to differ (about 800 names); the id stays what tells devices apart. A user can give
//! a device an alias of his own ("Tom"), kept only in his settings.

use std::collections::BTreeMap;

/// Per letter: adjectives, then animals. Never change or reorder these: every name made from an
/// id would change with them (add new letters only at the end).
const WORDS: &[(&[&str], &[&str])] = &[
    (&["Agile", "Amber", "Artful", "Astute", "Amiable", "Adventurous"], &["Aardvark", "Albatross", "Alpaca", "Anteater", "Antelope", "Armadillo"]),
    (&["Bold", "Brave", "Bouncy", "Breezy", "Bright", "Busy"], &["Badger", "Bat", "Bear", "Beaver", "Bison", "Buffalo"]),
    (&["Calm", "Clever", "Cheerful", "Curious", "Cosy", "Crafty"], &["Camel", "Capybara", "Caribou", "Cheetah", "Cougar", "Crane"]),
    (&["Daring", "Dapper", "Dreamy", "Dizzy", "Dashing", "Diligent"], &["Dingo", "Dolphin", "Donkey", "Dormouse", "Dove", "Duck"]),
    (&["Eager", "Easy", "Elegant", "Epic", "Earnest", "Electric"], &["Eagle", "Eel", "Egret", "Elephant", "Elk", "Emu"]),
    (&["Fancy", "Fearless", "Fluffy", "Friendly", "Funky", "Fuzzy"], &["Falcon", "Ferret", "Finch", "Flamingo", "Fox", "Frog"]),
    (&["Gentle", "Giddy", "Glad", "Golden", "Graceful", "Grumpy"], &["Gazelle", "Gecko", "Gerbil", "Gibbon", "Giraffe", "Goose"]),
    (&["Happy", "Hasty", "Hearty", "Helpful", "Honest", "Humble"], &["Hamster", "Hare", "Hawk", "Hedgehog", "Heron", "Hippo"]),
    (&["Icy", "Idle", "Inky", "Inventive", "Itchy", "Iridescent"], &["Ibex", "Ibis", "Iguana", "Impala", "Inchworm", "Indri"]),
    (&["Jaunty", "Jazzy", "Jolly", "Joyful", "Jumpy", "Jovial"], &["Jackal", "Jaguar", "Jay", "Jellyfish", "Jerboa", "Junco"]),
    (&["Keen", "Kind", "Kingly", "Kooky", "Knowing", "Kinetic"], &["Kangaroo", "Kestrel", "Kingfisher", "Kiwi", "Koala", "Kudu"]),
    (&["Lazy", "Lively", "Lofty", "Loyal", "Lucky", "Lunar"], &["Lemur", "Leopard", "Lion", "Llama", "Lobster", "Lynx"]),
    (&["Merry", "Mighty", "Mellow", "Misty", "Modest", "Mystic"], &["Magpie", "Manatee", "Marmot", "Meerkat", "Mole", "Moose"]),
    (&["Nimble", "Noble", "Nifty", "Nutty", "Neat", "Nocturnal"], &["Narwhal", "Newt", "Nightingale", "Nightjar", "Numbat", "Nuthatch"]),
    (&["Odd", "Orange", "Optimistic", "Outgoing", "Original", "Opulent"], &["Ocelot", "Octopus", "Okapi", "Opossum", "Orca", "Otter"]),
    (&["Patient", "Peppy", "Perky", "Playful", "Plucky", "Proud"], &["Panda", "Panther", "Parrot", "Pelican", "Penguin", "Puffin"]),
    (&["Quick", "Quiet", "Quirky", "Quaint", "Quizzical"], &["Quail", "Quokka", "Quetzal", "Quoll"]),
    (&["Rapid", "Rosy", "Rowdy", "Royal", "Rustic", "Radiant"], &["Rabbit", "Raccoon", "Raven", "Reindeer", "Rhino", "Robin"]),
    (&["Sleepy", "Sly", "Snappy", "Sunny", "Swift", "Silly"], &["Salamander", "Seal", "Sloth", "Sparrow", "Squirrel", "Swan"]),
    (&["Tidy", "Timid", "Tiny", "Tough", "Trusty", "Thoughtful"], &["Tapir", "Tiger", "Toad", "Tortoise", "Toucan", "Turtle"]),
    (&["Upbeat", "Unique", "Urban", "Useful", "Unruffled"], &["Uakari", "Umbrellabird", "Urchin", "Urial"]),
    (&["Valiant", "Vivid", "Velvet", "Vigilant", "Vocal", "Venturous"], &["Vervet", "Vicuna", "Viper", "Vireo", "Vole", "Vulture"]),
    (&["Wandering", "Wise", "Witty", "Wild", "Wobbly", "Woolly"], &["Walrus", "Warthog", "Weasel", "Whale", "Wolf", "Wombat"]),
    (&["Young", "Yawning", "Yellow", "Yodelling", "Youthful"], &["Yak", "Yapok"]),
    (&["Zany", "Zealous", "Zesty", "Zippy"], &["Zebra", "Zebu", "Zorilla"]),
];

/// How many different names there are.
pub fn names_count() -> usize {
    WORDS.iter().map(|(a, b)| a.len() * b.len()).sum()
}

/// The animal name of the device [id] (its lineage file name): the same on every OneCoat.
pub fn animal_name(id: &str) -> String {
    let mut i = (crate::sync::merge::fnv(id.as_bytes()) % names_count() as u64) as usize;
    for (adj, animals) in WORDS {
        let n = adj.len() * animals.len();
        if i < n {
            return format!("{} {}", adj[i / animals.len()], animals[i % animals.len()]);
        }
        i -= n;
    }
    unreachable!("i < names_count()")
}

/// What this user calls the device [id]: his alias for it, else its animal name.
pub fn display_name(id: &str, aliases: &BTreeMap<String, String>) -> String {
    match aliases.get(id).map(|a| a.trim()) {
        Some(a) if !a.is_empty() => a.to_string(),
        _ => animal_name(id),
    }
}

/// The letter on the avatar: the name's first letter, upper case ("?" for none).
pub fn initial(name: &str) -> String {
    name.trim().chars().next().map_or("?".into(), |c| c.to_uppercase().collect())
}

/// "5 minutes ago" for a time [at_ms] seen at [now_ms] (both Unix milliseconds); German with [de].
pub fn ago(now_ms: u64, at_ms: u64, de: bool) -> String {
    let min = now_ms.saturating_sub(at_ms) / 60_000;
    let (hours, days) = (min / 60, min / (60 * 24));
    match (de, min, hours, days) {
        (false, 0, ..) => "just now".into(),
        (true, 0, ..) => "gerade eben".into(),
        (false, 1, ..) => "1 minute ago".into(),
        (true, 1, ..) => "vor 1 Minute".into(),
        (false, m, 0, _) => format!("{m} minutes ago"),
        (true, m, 0, _) => format!("vor {m} Minuten"),
        (false, _, 1, 0) => "1 hour ago".into(),
        (true, _, 1, 0) => "vor 1 Stunde".into(),
        (false, _, h, 0) => format!("{h} hours ago"),
        (true, _, h, 0) => format!("vor {h} Stunden"),
        (false, .., 1) => "yesterday".into(),
        (true, .., 1) => "gestern".into(),
        (false, .., d) => format!("{d} days ago"),
        (true, .., d) => format!("vor {d} Tagen"),
    }
}

/// The hover text of the avatar: who wrote the version of the note shown, and when.
pub fn edited_text(name: &str, own: bool, ago: Option<&str>, de: bool) -> String {
    match (de, own, ago) {
        (false, false, Some(a)) => format!("{name} edited this {a}"),
        (false, false, None) => format!("{name} edited this"),
        (false, true, Some(a)) => format!("You ({name}) edited this {a}"),
        (false, true, None) => format!("You ({name}) edited this"),
        (true, false, Some(a)) => format!("{name} hat das {a} geändert"),
        (true, false, None) => format!("{name} hat das geändert"),
        (true, true, Some(a)) => format!("Du ({name}) hast das {a} geändert"),
        (true, true, None) => format!("Du ({name}) hast das geändert"),
    }
}

/// Who wrote the version of a note shown, for the writer avatar (INTENTIONS 178, 184).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writer {
    /// A OneCoat of the team: its device name, and when (Unix ms; None for an older OneCoat).
    OneCoat { device: String, at: Option<u64> },
    /// No OneCoat wrote it, so an xnotes app did. All xnotes apps look the same: anonymous.
    Xnotes,
}

impl Writer {
    /// The letter on the avatar of an xnotes edit.
    pub fn letter(&self) -> &'static str {
        "X"
    }

    /// The hover text of an xnotes edit (no time: xnotes notes none down).
    pub fn hover(&self, de: bool) -> &'static str {
        if de { "xnotes hat das geändert" } else { "xnotes edited this" }
    }
}
