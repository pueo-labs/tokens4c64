use std::collections::BTreeSet;
const DEVELOPMENT: &str = include_str!("development.txt");
const HELD_OUT: &str = include_str!("held-out.txt");

#[derive(Debug, Clone, Copy)]
enum Policy {
    Plain,
    Shortest,
    Unique,
}

fn offer<'a>(words: &[&'a str], draft: &str, policy: Policy) -> Option<&'a str> {
    let prefix = draft.rsplit(|c: char| !c.is_ascii_uppercase()).next()?;
    if prefix.len() < 2 {
        return None;
    }
    let mut matches = words.iter().filter_map(|w| w.strip_prefix(prefix));
    let suffix = match policy {
        Policy::Plain => return None,
        Policy::Shortest => matches.min_by_key(|s| s.len())?,
        Policy::Unique => {
            let first = matches.next()?;
            if first.len() < 3 || matches.next().is_some() {
                return None;
            }
            first
        }
    };
    (!suffix.is_empty() && suffix.len() + draft.len() <= 32).then_some(suffix)
}

#[derive(Debug, Default)]
struct Stats {
    offers: usize,
    letters: usize,
    keys: usize,
    accepts: usize,
    deletes: usize,
    no_gain: usize,
    wrong: usize,
}

fn simulate(
    line: &str,
    words: &[&str],
    policy: Policy,
    skip: Option<usize>,
    stats: &mut Stats,
) -> Vec<u8> {
    let mut draft = String::new();
    let mut keys = Vec::new();
    let mut remaining = line;
    let mut decided = false;
    while let Some(&ch) = remaining.as_bytes().first() {
        remaining = &remaining[1..];
        if ch == b'~' {
            draft.pop().unwrap();
            keys.push(20);
            stats.deletes += 1;
            continue;
        }
        draft.push(ch as char);
        keys.push(ch);
        assert!(draft.len() <= 32);
        if !ch.is_ascii_uppercase() {
            decided = false;
            continue;
        }
        if decided {
            continue;
        }
        let Some(suffix) = offer(words, &draft, policy) else {
            continue;
        };
        if suffix.len() == 1 {
            stats.no_gain += 1;
            continue;
        }
        let target = remaining
            .split(|c: char| !c.is_ascii_uppercase())
            .next()
            .unwrap();
        if suffix != target {
            stats.wrong += 1;
            continue;
        }
        decided = true;
        stats.offers += 1;
        if skip == Some(stats.offers % 2) {
            continue;
        }
        keys.push(0x87);
        stats.accepts += 1;
        remaining = &remaining[suffix.len()..];
        draft.push_str(suffix);
    }
    keys.extend([13, 0x85]);
    stats.keys += keys.len();
    stats.letters += 1;
    keys
}

// Replay plain keys on the native desk. Expand simulated F5 independently
// on the host and compare the exact draft before sending the letter.
fn expand(keys: &[u8], words: &[&str], policy: Policy) -> Vec<u8> {
    let mut draft = String::new();
    let mut expanded = Vec::new();
    for &key in keys {
        match key {
            0x87 => {
                let suffix = offer(words, &draft, policy).expect("no live offer");
                expanded.extend(suffix.bytes());
                draft.push_str(suffix);
                continue;
            }
            20 => {
                draft.pop().unwrap();
            }
            13 | 0x85 => (),
            32..=90 => draft.push(key as char),
            _ => panic!("invalid key"),
        }
        expanded.push(key);
    }
    expanded
}

#[test]
fn ordinary_keys_still_air_every_letter() {
    for line in DEVELOPMENT.lines().chain(HELD_OUT.lines()) {
        let keys = simulate(line, &[], Policy::Plain, None, &mut Stats::default());
        let desk = super::replay(&keys);
        let mut sent = Vec::new();
        for ch in line.bytes() {
            if ch == b'~' {
                sent.pop().unwrap();
            } else {
                sent.push(ch % 64)
            }
        }
        assert_eq!(desk.rows()[2], sent, "{line}");
    }
}

#[test]
fn ambiguity_and_capacity() {
    let words = ["LIGHTHOUSE", "LIGHTS", "VALLEY"];
    assert_eq!(offer(&words, "LI", Policy::Unique), None);
    assert_eq!(offer(&words, "LI", Policy::Shortest), Some("GHTS"));
    assert_eq!(offer(&words, "LIGHTH", Policy::Unique), Some("OUSE"));
    assert_eq!(offer(&words, "V", Policy::Unique), None);
    assert_eq!(offer(&words, "VALL", Policy::Unique), None);
    assert_eq!(
        offer(&words, &format!("{}VA", " ".repeat(26)), Policy::Unique),
        Some("LLEY")
    );
    assert_eq!(
        offer(&words, &format!("{}VA", " ".repeat(27)), Policy::Unique),
        None
    );
}

#[test]
fn compare_entry() {
    let vocabulary: BTreeSet<_> = DEVELOPMENT.split_whitespace().collect();
    let words: Vec<_> = vocabulary
        .iter()
        .copied()
        .filter(|w| w.len() >= 5)
        .collect();
    let table_bytes: usize = words.iter().map(|w| w.len() + 1).sum();
    assert_eq!((words.len(), table_bytes), (58, 430));
    for (name, text) in [("development", DEVELOPMENT), ("held", HELD_OUT)] {
        assert_eq!(text.lines().count(), 40);
        for all in [true, false] {
            let mut totals = Vec::new();
            for policy in [Policy::Plain, Policy::Shortest, Policy::Unique] {
                for skip in [None, Some(0), Some(1)] {
                    if matches!(policy, Policy::Plain) && skip.is_some() {
                        continue;
                    }
                    let mut stats = Stats::default();
                    for line in text.lines() {
                        let known = line
                            .split(|c: char| !c.is_ascii_uppercase())
                            .filter(|s| !s.is_empty())
                            .all(|s| vocabulary.contains(s));
                        if all || known {
                            let plain =
                                simulate(line, &[], Policy::Plain, None, &mut Stats::default());
                            let trial = simulate(line, &words, policy, skip, &mut stats);
                            assert_eq!(expand(&trial, &words, policy), plain, "{line}");
                        }
                    }
                    println!("{name} all={all} {policy:?} ignore={skip:?} {stats:?}");
                    totals.push(stats.keys);
                }
            }
            if name == "held" {
                let expected = if all {
                    [859, 626, 742, 743, 660, 761, 758]
                } else {
                    [662, 440, 549, 553, 471, 570, 563]
                };
                assert_eq!(totals, expected);
            }
        }
    }
}

#[path = "completion.rs"]
mod completion;
