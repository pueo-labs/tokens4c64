//! Offline assistance experiment. Production key handling remains unchanged.
use super::{Policy, offer};
use lateline::Desk;
use std::collections::BTreeSet;

const LETTERS: &str = include_str!("replication.txt");
const ACCEPT: u8 = 0x87;
const DELETE: u8 = 20;
const RETURN: u8 = 13;
const AIR: u8 = 0x85;
const CANCEL: u8 = 0x86;

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !c.is_ascii_uppercase())
        .filter(|s| !s.is_empty())
}

fn table() -> Vec<&'static str> {
    LETTERS
        .lines()
        .take(30)
        .flat_map(words)
        .filter(|w| w.len() >= 4)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[derive(Default)]
struct Trial {
    desk: Desk,
    suffix: Option<&'static str>,
}

impl Trial {
    fn key(&mut self, key: u8, policy: Policy, dict: &[&'static str]) {
        let old = self.suffix.take();
        if key == ACCEPT {
            if let Some(rest) = old {
                assert!(self.desk.rows()[0].len() + rest.len() <= 32);
                for b in rest.bytes() {
                    self.desk.key(b)
                }
            }
            return;
        }
        self.desk.key(key);
        if key.is_ascii_uppercase() {
            // Convert the actual screen bytes back to the input alphabet.
            let draft: String = self.desk.rows()[0]
                .iter()
                .map(|&b| char::from(if b < 32 { b + 64 } else { b }))
                .collect();
            self.suffix = offer(dict, &draft, policy);
        }
    }
}

#[derive(Default, Debug)]
struct Counts {
    lines: usize,
    typed: usize,
    accepts: usize,
    deletes: usize,
    corrections: usize,
    no_saving: usize,
    offers: usize,
}

fn run(
    line: &str,
    index: usize,
    dict: &[&'static str],
    policy: Policy,
    alternate: bool,
    c: &mut Counts,
) {
    let mut trial = Trial::default();
    c.lines += 1;
    let mut pos = 0;
    let mut skip_word = false;
    let previous = c.corrections;
    while pos < line.len() {
        let b = line.as_bytes()[pos];
        if !b.is_ascii_uppercase() {
            skip_word = false
        }
        trial.key(b, policy, dict);
        c.typed += 1;
        pos += 1;
        if pos == 2 && (index + 1).is_multiple_of(5) {
            trial.key(b'X', policy, dict);
            trial.key(DELETE, policy, dict);
            c.typed += 1;
            c.deletes += 1;
            c.corrections += 1;
        }
        if let Some(rest) = trial.suffix {
            if rest.len() == 1 {
                c.no_saving += 1
            }
            let remaining = &line[pos..];
            let exact = remaining
                .strip_prefix(rest)
                .is_some_and(|tail| !tail.as_bytes().first().is_some_and(u8::is_ascii_uppercase));
            if exact && rest.len() > 1 && !skip_word {
                c.offers += 1;
                if alternate && c.offers % 2 == 1 {
                    skip_word = true
                } else {
                    trial.key(ACCEPT, policy, dict);
                    pos += rest.len();
                    c.accepts += 1
                }
            }
        }
    }
    assert_eq!(
        c.corrections - previous,
        usize::from((index + 1).is_multiple_of(5))
    );
    let expected: Vec<_> = line.bytes().map(|b| b % 64).collect();
    assert_eq!(trial.desk.rows(), [expected.as_slice(), &[], &[]]);
    trial.key(RETURN, policy, dict);
    trial.key(ACCEPT, policy, dict);
    assert_eq!(
        trial.desk.rows(),
        [expected.as_slice(), expected.as_slice(), &[]]
    );
    trial.key(AIR, policy, dict);
    assert_eq!(trial.desk.rows(), [&[][..], &[], expected.as_slice()]);
    c.typed += 2;
}

#[test]
fn entry_cost() {
    let dict = table();
    let bytes = dict.iter().map(|w| w.len() + 1).sum::<usize>() + 1;
    println!("{} words in {bytes} bytes", dict.len());
    assert!(bytes <= 512);
    assert_eq!(LETTERS.lines().count(), 80);
    let mut totals = Vec::new();
    for split in 0..2 {
        for group in ["known", "other", "stress"] {
            for (policy, alternate) in [
                (Policy::Plain, false),
                (Policy::Shortest, false),
                (Policy::Shortest, true),
                (Policy::Unique, false),
                (Policy::Unique, true),
            ] {
                let mut counts = Counts::default();
                for (i, line) in LETTERS.lines().enumerate().skip(40 * split).take(40) {
                    assert!(line.len() <= 32 && line.bytes().all(|b| (32..=90).contains(&b)));
                    let known = words(line)
                        .filter(|s| s.len() >= 4)
                        .all(|s| dict.contains(&s));
                    let kind = if i % 40 >= 30 {
                        "stress"
                    } else if known {
                        "known"
                    } else {
                        "other"
                    };
                    if group == kind {
                        run(line, i, &dict, policy, alternate, &mut counts)
                    }
                }
                if split == 1 {
                    totals.push(counts.typed + counts.accepts + counts.deletes);
                }
                println!(
                    "{split} {group} {policy:?} {alternate} {} {counts:?}",
                    counts.typed + counts.accepts + counts.deletes
                );
            }
        }
    }
    // Off, shortest (best, alternate), unique (best, alternate).
    assert_eq!(
        totals,
        [
            407, 327, 371, 353, 382, 222, 188, 205, 195, 209, 198, 197, 198, 198, 198
        ]
    );
}

#[test]
fn no_stale_acceptance() {
    let dict = table();
    for policy in [Policy::Shortest, Policy::Unique] {
        for stop in [DELETE, RETURN, CANCEL, b' ', b'!', b'X'] {
            let mut t = Trial::default();
            for b in b"WE" {
                t.key(*b, policy, &dict)
            }
            assert_eq!(t.suffix, Some("ATHER"));
            t.key(stop, policy, &dict);
            let before = t.desk.rows().map(<[u8]>::to_vec);
            t.key(ACCEPT, policy, &dict);
            assert_eq!(t.desk.rows(), before.each_ref().map(Vec::as_slice));
        }
        for n in 25..=30 {
            let mut t = Trial::default();
            for b in std::iter::repeat_n(b' ', n).chain(*b"WE") {
                t.key(b, policy, &dict)
            }
            t.key(ACCEPT, policy, &dict);
            assert_eq!(t.desk.rows()[0].len(), if n == 25 { 32 } else { n + 2 });
            assert!(t.desk.rows()[1].is_empty());
        }
    }
}

#[test]
fn ignoring_all_hints_preserves_every_row_after_every_key() {
    let dict = table();
    for policy in [Policy::Shortest, Policy::Unique] {
        let mut actual = Trial::default();
        let mut expected = Desk::default();
        for line in LETTERS.lines() {
            for key in line.bytes().chain([RETURN, AIR]) {
                actual.key(key, policy, &dict);
                expected.key(key);
                assert_eq!(actual.desk.rows(), expected.rows());
            }
            actual.key(ACCEPT, policy, &dict);
            assert_eq!(actual.desk.rows(), expected.rows());
        }
    }
}

#[test]
fn only_the_current_offer_can_be_accepted() {
    let dict = table();
    for policy in [Policy::Shortest, Policy::Unique] {
        let mut t = Trial::default();
        for key in b"RAIN\r\x85W\rE" {
            t.key(*key, policy, &dict)
        }
        assert_eq!(t.suffix, Some("ATHER"));
        for key in [ACCEPT, ACCEPT, AIR] {
            t.key(key, policy, &dict)
        }
        let [draft, preview, on_air] = t.desk.rows();
        assert_eq!(draft, [23, 5, 1, 20, 8, 5, 18]);
        assert!(preview.is_empty());
        assert_eq!(on_air, [18, 1, 9, 14]);
    }
}
