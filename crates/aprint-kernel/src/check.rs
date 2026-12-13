//! Pure checkers. They read a book and return hole ids; they do not modify it.

use crate::book::Book;
use crate::scale::Constraint;
use crate::units::{Mm, TimeUs};

/// What a checker found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IssueKind {
    HoleTooSmall,
    InterleaveTooShort,
    OverlappingHole,
}

/// One checker finding. `holes` starts with the hole under test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub kind: IssueKind,
    pub holes: Vec<crate::book::HoleId>,
}

/// Runs the length, gap, and overlap checkers.
///
/// Hole length and gap are skipped when the scale has no matching constraint.
/// Overlap always runs. A hole equal to the minimum length is allowed. The gap
/// window is `mm_to_time(min - min * 0.01)` and starts one microsecond after
/// the hole ends. Endpoint contact counts as an overlap.
pub fn check(book: &Book) -> Vec<Issue> {
    let minimums: Vec<Mm> = book
        .scale()
        .constraints()
        .iter()
        .filter_map(|constraint| match constraint {
            Constraint::MinimumHoleLength(mm) => Some(*mm),
            Constraint::MinimumInterHoleLength(_) => None,
        })
        .collect();
    let gaps: Vec<Mm> = book
        .scale()
        .constraints()
        .iter()
        .filter_map(|constraint| match constraint {
            Constraint::MinimumInterHoleLength(mm) => Some(*mm),
            Constraint::MinimumHoleLength(_) => None,
        })
        .collect();

    let mut issues = Vec::new();
    for (id, hole) in book.holes() {
        for minimum in &minimums {
            if book.scale().time_to_mm(hole.length) < *minimum {
                issues.push(Issue {
                    kind: IssueKind::HoleTooSmall,
                    holes: vec![id],
                });
            }
        }
        for minimum in &gaps {
            let shortened = Mm(minimum.0 - minimum.0 * 0.01);
            let window = book.scale().mm_to_time(shortened);
            let origin = TimeUs(hole.start.0.saturating_add(hole.length.0).saturating_add(1));
            let hits = book.holes_intersecting(hole.track, origin, window);
            let mut holes = vec![id];
            for hit in hits {
                if hit != id {
                    holes.push(hit);
                }
            }
            if holes.len() > 1 {
                issues.push(Issue {
                    kind: IssueKind::InterleaveTooShort,
                    holes,
                });
            }
        }
        let hits = book.holes_intersecting(hole.track, hole.start, hole.length);
        if hits.len() > 1 {
            issues.push(Issue {
                kind: IssueKind::OverlappingHole,
                holes: vec![id],
            });
        }
    }
    issues
}
