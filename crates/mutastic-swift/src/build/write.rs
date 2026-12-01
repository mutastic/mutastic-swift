//! Writing a file's mutants into it, every one behind its switch's number, as `ARCHITECTURE.md`'s
//! "Writing the arms" sets out: so one build holds them all, and each test run picks the live one.
//!
//! The sites that share an arm, its shape and bytes, are written together. Arms nest or stand
//! apart, so they're written from the inside out: an arm's original copy holds the arms inside it,
//! written, and each changed copy is the arm's own bytes with only its mutant's change, so two
//! mutants are never live at once. An insert has no arm: its replacement goes at its place, in the
//! original copy of the innermost arm around it. Nothing writes a line break, so a line keeps its
//! number, and one inside a multi-line string's interpolation is never broken.

use std::collections::BTreeMap;
use std::fmt;

use super::sites::{Shape, Site, Span};

/// A mutant to write: its site, and its switch's number, which no other mutant of the build has.
#[derive(Debug, Clone, Copy)]
pub struct Numbered<'a> {
    /// The number `__mutastic.on` is given for it.
    pub number: u32,
    /// What the finder said of it.
    pub site: &'a Site,
}

/// Why a file's mutants can't be written: the finder's output doesn't fit the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unwritable {
    /// Two arms overlap, neither inside the other.
    Overlap(Span, Span),
    /// A mutant's change isn't inside its arm.
    OutsideItsArm(u32),
    /// Bytes past the file's end, or inside a character.
    NotInTheFile(Span),
}

impl fmt::Display for Unwritable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unwritable::Overlap(a, b) => write!(
                f,
                "arms at bytes {}..{} and {}..{} overlap, and neither holds the other",
                a.start, a.end, b.start, b.end
            ),
            Unwritable::OutsideItsArm(number) => {
                write!(f, "mutant {number}'s change isn't inside its arm")
            }
            Unwritable::NotInTheFile(span) => write!(
                f,
                "bytes {}..{} aren't whole characters of the file",
                span.start, span.end
            ),
        }
    }
}

/// The mutants that share an arm.
struct Arm<'a> {
    shape: Shape,
    span: Span,
    mutants: Vec<Numbered<'a>>,
}

/// A file with its mutants written, and where each mutant's own code is in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    /// The file's text.
    pub text: String,
    /// The bytes of the text each mutant's copy, or insert, takes: an error the compiler finds
    /// there is that mutant's.
    pub copies: Vec<(Span, u32)>,
    /// The bytes of the text each arm takes, written, and every mutant in it, its own and those of
    /// the arms inside it: an error in an arm but in no copy is blamed on the arm.
    pub arms: Vec<(Span, Vec<u32>)>,
}

impl Written {
    /// The mutant whose copy holds byte `at` of the text: the innermost, as a copy holds no other.
    pub fn mutant_at(&self, at: usize) -> Option<u32> {
        self.copies
            .iter()
            .filter(|(span, _)| span.start <= at && at < span.end)
            .min_by_key(|(span, _)| span.end - span.start)
            .map(|(_, number)| *number)
    }

    /// The mutants of the innermost arm around byte `at` of the text, inside arms included.
    pub fn arm_at(&self, at: usize) -> Option<&[u32]> {
        self.arms
            .iter()
            .filter(|(span, _)| span.start <= at && at < span.end)
            .min_by_key(|(span, _)| span.end - span.start)
            .map(|(_, numbers)| numbers.as_slice())
    }

    fn push(&mut self, text: &str) {
        self.text.push_str(text);
    }

    /// `text`, as mutant `number`'s copy.
    fn push_copy(&mut self, text: &str, number: u32) {
        let start = self.text.len();
        self.text.push_str(text);
        self.copies.push((
            Span {
                start,
                end: self.text.len(),
            },
            number,
        ));
    }

    /// `other` after what's written, its copies moved to where it now is.
    fn append(&mut self, other: Written) {
        let shift = self.text.len();
        let moved = |span: Span| Span {
            start: span.start + shift,
            end: span.end + shift,
        };
        self.text.push_str(&other.text);
        self.copies.extend(
            other
                .copies
                .into_iter()
                .map(|(span, number)| (moved(span), number)),
        );
        self.arms.extend(
            other
                .arms
                .into_iter()
                .map(|(span, numbers)| (moved(span), numbers)),
        );
    }
}

/// An insert's text, at its place, and the arm whose original copy it goes in: a mutant's, behind
/// its number, or a recorder's, which is no mutant's.
struct Insert {
    at: usize,
    text: String,
    number: Option<u32>,
    owner: Option<usize>,
}

/// Code written at a place that isn't a mutant: a recorder of a function's inputs, at its body's
/// start. It goes in the original copy of the innermost arm around it, the code that runs while
/// recording, when no mutant is live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorder {
    /// The byte it goes before.
    pub at: usize,
    pub text: String,
}

/// `source` with every mutant written into it.
pub fn write(source: &str, mutants: &[Numbered<'_>]) -> Result<Written, Unwritable> {
    write_recording(source, mutants, &[])
}

/// `source` with every mutant written into it, and `recorders` at their places.
pub fn write_recording(
    source: &str,
    mutants: &[Numbered<'_>],
    recorders: &[Recorder],
) -> Result<Written, Unwritable> {
    let arms = arms(mutants)?;
    let mut inserts = inserts(mutants, &arms);
    // A recorder first at its place, so a function's inputs are written before anything it does.
    let recorded = recorders.iter().map(|recorder| Insert {
        at: recorder.at,
        text: recorder.text.clone(),
        number: None,
        owner: innermost(&arms, recorder.at),
    });
    inserts.splice(0..0, recorded);
    let whole = Span {
        start: 0,
        end: source.len(),
    };
    Writing {
        source,
        arms: &arms,
        inserts: &inserts,
    }
    .region(whole, None, 0..arms.len())
}

/// The arms, by their bytes, outermost first: sorted by where they start, the longer first.
fn arms<'a>(mutants: &[Numbered<'a>]) -> Result<Vec<Arm<'a>>, Unwritable> {
    let mut grouped: BTreeMap<(usize, std::cmp::Reverse<usize>, Shape), Vec<Numbered<'a>>> =
        BTreeMap::new();
    for mutant in mutants {
        let site = mutant.site;
        if site.shape == Shape::Insert {
            continue;
        }
        if !site.arm.holds(site.change) {
            return Err(Unwritable::OutsideItsArm(mutant.number));
        }
        let key = (site.arm.start, std::cmp::Reverse(site.arm.end), site.shape);
        grouped.entry(key).or_default().push(*mutant);
    }
    let arms: Vec<Arm<'a>> = grouped
        .into_iter()
        .map(|((start, end, shape), mutants)| Arm {
            shape,
            span: Span { start, end: end.0 },
            mutants,
        })
        .collect();
    for (index, arm) in arms.iter().enumerate() {
        let overlapping = arms[index + 1..]
            .iter()
            .take_while(|later| later.span.start < arm.span.end)
            .find(|later| !arm.span.holds(later.span));
        if let Some(later) = overlapping {
            return Err(Unwritable::Overlap(arm.span, later.span));
        }
    }
    Ok(arms)
}

/// Each insert, and the innermost arm strictly around its place.
fn inserts(mutants: &[Numbered<'_>], arms: &[Arm<'_>]) -> Vec<Insert> {
    mutants
        .iter()
        .filter(|mutant| mutant.site.shape == Shape::Insert)
        .map(|mutant| {
            let at = mutant.site.change.start;
            Insert {
                at,
                text: mutant
                    .site
                    .replacement
                    .replace("{n}", &mutant.number.to_string()),
                number: Some(mutant.number),
                owner: innermost(arms, at),
            }
        })
        .collect()
}

/// The innermost arm strictly around byte `at`.
fn innermost(arms: &[Arm<'_>], at: usize) -> Option<usize> {
    arms.iter()
        .rposition(|arm| arm.span.start < at && at < arm.span.end)
}

struct Writing<'s, 'a> {
    source: &'s str,
    arms: &'a [Arm<'a>],
    inserts: &'a [Insert],
}

impl Writing<'_, '_> {
    /// The bytes of `region` with the arms in `inside` written, and the inserts `owner` holds.
    fn region(
        &self,
        region: Span,
        owner: Option<usize>,
        inside: std::ops::Range<usize>,
    ) -> Result<Written, Unwritable> {
        let mut written = Written::default();
        let mut cursor = region.start;
        let mut index = inside.start;
        while index < inside.end {
            let arm = &self.arms[index];
            let descendants = self.descendants(index, inside.end);
            self.gap(&mut written, cursor, arm.span.start, owner)?;
            let mut arm_written = self.arm(index, index + 1..descendants)?;
            let numbers = self.arms[index..descendants]
                .iter()
                .flat_map(|arm| arm.mutants.iter().map(|mutant| mutant.number))
                .collect();
            arm_written.arms.push((
                Span {
                    start: 0,
                    end: arm_written.text.len(),
                },
                numbers,
            ));
            written.append(arm_written);
            cursor = arm.span.end;
            index = descendants;
        }
        self.gap(&mut written, cursor, region.end, owner)?;
        Ok(written)
    }

    /// The index after the last arm inside arm `index`.
    fn descendants(&self, index: usize, limit: usize) -> usize {
        let span = self.arms[index].span;
        (index + 1..limit)
            .find(|&later| !span.holds(self.arms[later].span))
            .unwrap_or(limit)
    }

    /// The file's bytes from `from` to `to`, with the inserts `owner` holds there.
    fn gap(
        &self,
        written: &mut Written,
        from: usize,
        to: usize,
        owner: Option<usize>,
    ) -> Result<(), Unwritable> {
        let mut cursor = from;
        let mut here: Vec<&Insert> = self
            .inserts
            .iter()
            .filter(|insert| insert.owner == owner && from <= insert.at && insert.at <= to)
            .collect();
        here.sort_by_key(|insert| insert.at);
        for insert in here {
            written.push(self.bytes(cursor, insert.at)?);
            match insert.number {
                Some(number) => written.push_copy(&insert.text, number),
                None => written.push(&insert.text),
            }
            cursor = insert.at;
        }
        written.push(self.bytes(cursor, to)?);
        Ok(())
    }

    /// Arm `index` written in its shape: each mutant's copy behind its number, then the original.
    fn arm(&self, index: usize, inside: std::ops::Range<usize>) -> Result<Written, Unwritable> {
        let arm = &self.arms[index];
        let original = self.region(arm.span, Some(index), inside)?;
        let mut copies = Vec::with_capacity(arm.mutants.len());
        for mutant in &arm.mutants {
            let change = mutant.site.change;
            let copy = [
                self.bytes(arm.span.start, change.start)?,
                &mutant.site.replacement,
                self.bytes(change.end, arm.span.end)?,
            ]
            .concat();
            copies.push((mutant.number, copy));
        }
        Ok(match arm.shape {
            Shape::Condition => ternary(&copies, original),
            _ => if_chain(&copies, original),
        })
    }

    fn bytes(&self, from: usize, to: usize) -> Result<&str, Unwritable> {
        self.source
            .get(from..to)
            .ok_or(Unwritable::NotInTheFile(Span {
                start: from,
                end: to,
            }))
    }
}

/// `if __mutastic.on(7) { S7 } else if __mutastic.on(8) { S8 } else { S }`: a statement, or a
/// local's value.
fn if_chain(copies: &[(u32, String)], original: Written) -> Written {
    let mut written = Written::default();
    for (number, copy) in copies {
        written.push(&format!("if __mutastic.on({number}) {{ "));
        written.push_copy(copy, *number);
        written.push(" } else ");
    }
    written.push("{ ");
    written.append(original);
    written.push(" }");
    written
}

/// `(__mutastic.on(7) ? (C7) : (__mutastic.on(8) ? (C8) : (C)))`: always a `Bool`, so the type
/// checker has nothing to search.
fn ternary(copies: &[(u32, String)], original: Written) -> Written {
    let mut written = Written::default();
    for (number, copy) in copies {
        written.push(&format!("(__mutastic.on({number}) ? ("));
        written.push_copy(copy, *number);
        written.push(") : ");
    }
    written.push("(");
    written.append(original);
    written.push(")");
    written.push(&")".repeat(copies.len()));
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::sites::Scope;

    fn site(shape: Shape, arm: (usize, usize), change: (usize, usize), replacement: &str) -> Site {
        let span = |(start, end)| Span { start, end };
        Site {
            operator: "mutastic/test".to_owned(),
            line: 1,
            column: 1,
            change: span(change),
            original: String::new(),
            replacement: replacement.to_owned(),
            caret: span(change),
            shape,
            arm: span(arm),
            scope: Scope {
                kind: "function".to_owned(),
                name: "f()".to_owned(),
                span: span(arm),
                inlinable: false,
            },
            closure: None,
            subject: None,
            arid: None,
            equivalent: None,
        }
    }

    fn written(source: &str, sites: &[Site]) -> Written {
        let numbered: Vec<_> = sites
            .iter()
            .zip(1..)
            .map(|(site, number)| Numbered { number, site })
            .collect();
        write(source, &numbered).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn an_inner_arm_is_written_in_the_outer_ones_original_and_left_out_of_its_change() {
        //            0         1         2
        //            0123456789012345678901234
        let source = "for v in a where v > 1 { t += v }";
        let sites = [
            site(Shape::Statement, (0, 33), (19, 20), ">="),
            site(Shape::Statement, (25, 31), (27, 29), "-="),
        ];
        let written = written(source, &sites);
        assert_eq!(
            written.text,
            "if __mutastic.on(1) { for v in a where v >= 1 { t += v } } else { for v in a where v > 1 { if __mutastic.on(2) { t -= v } else { t += v } } }"
        );
        let inner = written.text.find("t -= v").unwrap_or_default();
        assert_eq!(written.mutant_at(inner), Some(2));
        let outer = written.text.find(">= 1").unwrap_or_default();
        assert_eq!(written.mutant_at(outer), Some(1));
        assert_eq!(written.mutant_at(written.text.len() - 1), None);
        let in_the_original = written.text.find("v > 1").unwrap_or_default();
        assert_eq!(written.mutant_at(in_the_original), None);
        assert_eq!(written.arm_at(in_the_original), Some(&[1, 2][..]));
    }

    #[test]
    fn a_condition_is_a_ternary_and_an_insert_goes_where_it_is() {
        let source = "if x > 0, let y = f() { g(y) }";
        let sites = [
            site(Shape::Condition, (3, 8), (5, 6), "<"),
            site(Shape::Insert, (21, 21), (21, 21), ", !__mutastic.on({n})"),
        ];
        assert_eq!(
            written(source, &sites).text,
            "if (__mutastic.on(1) ? (x < 0) : (x > 0)), let y = f(), !__mutastic.on(2) { g(y) }"
        );
    }

    #[test]
    fn a_recorder_goes_at_its_place_in_the_original_and_is_no_mutants() {
        //            0         1         2         3
        //            0123456789012345678901234567890123456
        let source = "func f(n: Int) { if n > 1 { g() } }";
        let sites = [site(Shape::Statement, (17, 33), (22, 23), ">=")];
        let numbered = [Numbered {
            number: 1,
            site: &sites[0],
        }];
        let recorder = Recorder {
            at: 16,
            text: " R;".to_owned(),
        };
        let written = write_recording(source, &numbered, std::slice::from_ref(&recorder))
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            written.text,
            "func f(n: Int) { R; if __mutastic.on(1) { if n >= 1 { g() } } else { if n > 1 { g() } } }"
        );
        let at = written.text.find(" R;").unwrap_or_default();
        assert_eq!(written.mutant_at(at + 1), None);
        assert_eq!(written.arm_at(at + 1), None);
        // Inside an arm, it goes in the original only: the code that runs while recording.
        let inside = Recorder {
            at: 27,
            text: " R;".to_owned(),
        };
        let text = write_recording(source, &numbered, std::slice::from_ref(&inside))
            .unwrap_or_else(|error| panic!("{error}"))
            .text;
        assert_eq!(text.matches(" R;").count(), 1);
        assert!(text.contains("else { if n > 1 { R; g() } }"), "{text}");
    }

    #[test]
    fn no_line_break_is_added() {
        let source = "let a = 1\nlet b = a + 2\n";
        let sites = [site(Shape::Initializer, (18, 23), (20, 21), "-")];
        let text = written(source, &sites).text;
        assert_eq!(text.lines().count(), source.lines().count());
        assert!(text.contains("let b = if __mutastic.on(1) { a - 2 } else { a + 2 }"));
    }

    #[test]
    fn overlapping_arms_are_refused() {
        let sites = [
            site(Shape::Statement, (0, 5), (1, 2), "x"),
            site(Shape::Statement, (3, 8), (4, 5), "y"),
        ];
        let numbered: Vec<_> = sites
            .iter()
            .zip(1..)
            .map(|(site, number)| Numbered { number, site })
            .collect();
        assert!(matches!(
            write("0123456789", &numbered),
            Err(Unwritable::Overlap(..))
        ));
    }
}
