//! The loops of a profile on the sketch as it is now.
//!
//! A profile names the curves of its loops as the sketch had them when the profile was
//! written. The sketch can have been changed since, and the stored solid follows the
//! changed one. What [`closed_now`] gives is the loop its curves close now, found on the
//! sketch cut wherever its curves meet; docs/fusion/MAPPING.md "History" has the rules.

use autodesk_core::geom::V2;
use autodesk_core::regions::Piece;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A record of a loop.
pub(crate) struct Side {
    /// The curve it names, when the sketch still has it.
    pub curve: Option<usize>,
    pub along: bool,
    /// Which of how many pieces of that curve, from 1.
    pub piece: usize,
    pub pieces: usize,
}

/// The most curves that a loop does not name and that may close it, beside one for each
/// curve that is gone.
const LENT_CURVES: usize = 12;
/// The most steps a search for a loop takes, and the most loops it tells apart.
const STEPS: usize = 300_000;
const WAYS: usize = 64;

fn near(a: V2, b: V2, tol: f64) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= tol
}

/// A stretch of the sketch between two places where its curves meet.
struct Stretch {
    from: usize,
    to: usize,
    piece: Piece,
    /// The curves it is a part of (several where curves lie on each other), each with
    /// whether it runs as the stretch does.
    of: Vec<(usize, bool)>,
}

/// The sketch cut at every place where two of its curves meet: its stretches, and those
/// that leave each place (index, along).
struct Net {
    stretches: Vec<Stretch>,
    leaving: Vec<Vec<(usize, bool)>>,
}

fn net(curves: &[Piece], tol: f64) -> Net {
    let mut places: Vec<V2> = Vec::new();
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let cell = 8.0 * tol;
    let mut place = |p: V2| -> usize {
        let key = ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(v) = grid.get(&(key.0 + dx, key.1 + dy)).into_iter().flatten().find(|v| near(places[**v], p, 4.0 * tol)) {
                    return *v;
                }
            }
        }
        places.push(p);
        grid.entry(key).or_default().push(places.len() - 1);
        places.len() - 1
    };
    let mut stretches: Vec<Stretch> = Vec::new();
    let mut between: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (k, c) in curves.iter().enumerate() {
        let others: Vec<Piece> = curves.iter().enumerate().filter(|(o, _)| *o != k).map(|(_, o)| o.clone()).collect();
        for piece in c.parts(&others, tol) {
            let (from, to) = (place(piece.at(0.0)), place(piece.at(1.0)));
            let mid = piece.at(0.5);
            if from == to && near(piece.at(0.0), mid, 4.0 * tol) {
                continue;
            }
            let there = between.entry((from.min(to), from.max(to))).or_default();
            match there.iter().find(|s| near(stretches[**s].piece.at(0.5), mid, 4.0 * tol)) {
                Some(&s) => {
                    let quarter = piece.at(0.25);
                    let along = match from == to {
                        true => near(stretches[s].piece.at(0.25), quarter, 4.0 * tol),
                        false => stretches[s].from == from,
                    };
                    stretches[s].of.push((k, along));
                }
                None => {
                    there.push(stretches.len());
                    stretches.push(Stretch { from, to, piece, of: vec![(k, true)] });
                }
            }
        }
    }
    let mut leaving = vec![Vec::new(); places.len()];
    for (n, s) in stretches.iter().enumerate() {
        leaving[s.from].push((n, true));
        leaving[s.to].push((n, false));
    }
    Net { stretches, leaving }
}

/// Twice the signed area a closed way round encloses, from points along its pieces: its
/// sign says which way it runs.
fn turn_of(way: &[Piece]) -> f64 {
    let points: Vec<V2> = way.iter().flat_map(|p| (0..32).map(|k| p.at(k as f64 / 32.0))).collect();
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum()
}

/// A way round through stretches of the net, each along or against it.
type Way = Vec<(usize, bool)>;

/// Which stretches a loop may run through, and what it has to hold.
struct Search<'a> {
    net: &'a Net,
    /// For each stretch, whether a record runs it along and against its direction.
    run: Vec<[bool; 2]>,
    /// For each stretch, a curve the loop does not name that may stand in it, either way.
    lent: Vec<Option<usize>>,
    /// The curves each of which has to give a stretch.
    all_of: BTreeSet<usize>,
    outer: bool,
    // the way tried
    start: usize,
    been: Vec<bool>,
    way: Way,
    paid: Vec<usize>,
    /// The ways found, by the stretches they run through.
    found: BTreeMap<Vec<usize>, Way>,
    steps: usize,
}

impl<'a> Search<'a> {
    fn new(net: &'a Net, run: Vec<[bool; 2]>, lent: Vec<Option<usize>>, all_of: BTreeSet<usize>, outer: bool) -> Search<'a> {
        let mut s = Search {
            net,
            run,
            lent,
            all_of,
            outer,
            start: 0,
            been: vec![false; net.leaving.len()],
            way: Vec::new(),
            paid: Vec::new(),
            found: BTreeMap::new(),
            steps: 0,
        };
        s.trim();
        s
    }

    fn open(&self, s: usize) -> bool {
        self.run[s] != [false; 2] || self.lent[s].is_some()
    }

    /// Takes out the stretches that end where no other goes on: no loop runs through them.
    fn trim(&mut self) {
        loop {
            let ends_there = |v: usize| self.net.leaving[v].iter().filter(|h| self.open(h.0)).count() < 2;
            let loose: Vec<usize> = (0..self.net.stretches.len())
                .filter(|&s| self.open(s) && (ends_there(self.net.stretches[s].from) || ends_there(self.net.stretches[s].to)))
                .collect();
            if loose.is_empty() {
                return;
            }
            for s in loose {
                self.run[s] = [false; 2];
                self.lent[s] = None;
            }
        }
    }

    /// The loops through one of `starts` that take exactly `spend` curves the loop does not
    /// name; `None` when they are too many to try.
    fn ways(&mut self, starts: &[usize], spend: usize) -> Option<Vec<Way>> {
        self.found.clear();
        for &s in starts {
            for along in [true, false] {
                let stretch = &self.net.stretches[s];
                self.start = if along { stretch.from } else { stretch.to };
                self.step(s, along, spend);
            }
        }
        (self.steps <= STEPS && self.found.len() <= WAYS).then(|| self.found.values().cloned().collect())
    }

    fn step(&mut self, s: usize, along: bool, spend: usize) {
        if self.way.iter().any(|h| h.0 == s) {
            return;
        }
        let stretch = &self.net.stretches[s];
        let end = if along { stretch.to } else { stretch.from };
        if self.run[s][usize::from(!along)] {
            self.way.push((s, along));
            self.go(end, spend);
            self.way.pop();
            return;
        }
        let Some(curve) = self.lent[s] else { return };
        let more = !self.paid.contains(&curve);
        if more && spend == 0 {
            return;
        }
        if more {
            self.paid.push(curve);
        }
        self.way.push((s, along));
        self.go(end, spend - usize::from(more));
        self.way.pop();
        if more {
            self.paid.pop();
        }
    }

    fn go(&mut self, at: usize, spend: usize) {
        self.steps += 1;
        if self.steps > STEPS || self.found.len() > WAYS {
            return;
        }
        if at == self.start {
            let held = |k: &usize| self.way.iter().any(|h| self.net.stretches[h.0].of.iter().any(|o| o.0 == *k));
            if spend == 0 && self.all_of.iter().all(held) && (turn_of(&self.net.pieces(&self.way)) < 0.0) == self.outer {
                let mut key: Vec<usize> = self.way.iter().map(|h| h.0).collect();
                key.sort();
                self.found.entry(key).or_insert_with(|| self.way.clone());
            }
            return;
        }
        if self.been[at] {
            return;
        }
        self.been[at] = true;
        let net = self.net;
        for &(s, along) in &net.leaving[at] {
            self.step(s, along, spend);
        }
        self.been[at] = false;
    }
}

impl Net {
    fn pieces(&self, way: &Way) -> Vec<Piece> {
        way.iter()
            .map(|&(s, along)| if along { self.stretches[s].piece.clone() } else { self.stretches[s].piece.reversed() })
            .collect()
    }

    fn curves<'a>(&'a self, way: &'a Way) -> impl Iterator<Item = usize> + 'a {
        way.iter().flat_map(|h| self.stretches[h.0].of.iter().map(|o| o.0))
    }
}

/// The loop of the records `sides` on the sketch's curves as they are now, or `None` when
/// they do not close it in one way alone. `new` says of a curve whether it is younger than
/// the profile. The first of these that finds a loop decides:
///
/// 1. More records name a curve that is gone than one that is there: as many whole new
///    curves as the loop has records close one alone, which the curves left lie at.
/// 2. Stretches of every curve still there, run as the records say, and of as few new
///    curves as close it.
/// 3. Stretches of the curves still there alone, of as many of them as close one, half
///    of them at least: the others bound nothing any more.
/// 4. As 2 with any curve of the sketch.
///
/// Of several loops the one whose pieces fit the most records is taken, if it is one.
pub(crate) fn closed_now(sides: &[Side], outer: bool, new: &dyn Fn(usize) -> bool, curves: &[Piece], tol: f64) -> Option<Vec<Piece>> {
    let net = net(curves, tol);
    let named: BTreeSet<usize> = sides.iter().filter_map(|s| s.curve).collect();
    let gone = sides.iter().filter(|s| s.curve.is_none()).count();
    let every: Vec<usize> = (0..net.stretches.len()).collect();
    let none = vec![[false; 2]; net.stretches.len()];
    let lent = |may: &dyn Fn(usize) -> bool| -> Vec<Option<usize>> {
        net.stretches.iter().map(|s| s.of.iter().map(|o| o.0).find(|k| !named.contains(k) && may(*k))).collect()
    };
    if 2 * gone > sides.len() {
        let mut search = Search::new(&net, none, lent(new), BTreeSet::new(), outer);
        let mut ways = search.ways(&every, sides.len())?;
        // of whole curves: every stretch of each is in it; and each curve left meets it
        let ends = |s: &Stretch| [s.from, s.to];
        ways.retain(|w| {
            let at: BTreeSet<usize> = w.iter().flat_map(|h| ends(&net.stretches[h.0])).collect();
            let met = |k: &usize| net.stretches.iter().any(|s| s.of.iter().any(|o| o.0 == *k) && ends(s).iter().any(|v| at.contains(v)));
            if !named.iter().all(met) {
                return false;
            }
            let on: BTreeSet<usize> = w.iter().map(|h| h.0).collect();
            let used: BTreeSet<usize> = on.iter().filter_map(|s| search.lent[*s]).collect();
            net.stretches.iter().enumerate().all(|(n, s)| on.contains(&n) || !s.of.iter().any(|o| used.contains(&o.0)))
        });
        if !ways.is_empty() {
            return the_one(ways, sides, &net, curves, tol);
        }
    }
    let first = *named.first()?;
    let run: Vec<[bool; 2]> = net
        .stretches
        .iter()
        .map(|s| [true, false].map(|along| s.of.iter().any(|&(k, same)| sides.iter().any(|r| r.curve == Some(k) && r.along == (same == along)))))
        .collect();
    let starts: Vec<usize> = every.iter().copied().filter(|&s| net.stretches[s].of.iter().any(|o| o.0 == first)).collect();
    let with = |may: &dyn Fn(usize) -> bool| -> Option<Vec<Way>> {
        let mut search = Search::new(&net, run.clone(), lent(may), named.clone(), outer);
        for spend in 0..=LENT_CURVES + gone {
            let ways = search.ways(&starts, spend)?;
            if !ways.is_empty() {
                return Some(ways);
            }
        }
        Some(Vec::new())
    };
    let mut ways = with(new)?;
    if ways.is_empty() {
        let mut search = Search::new(&net, run.clone(), vec![None; net.stretches.len()], BTreeSet::new(), outer);
        ways = search.ways(&every, 0)?;
        let held = |w: &Way| net.curves(w).filter(|k| named.contains(k)).collect::<BTreeSet<_>>().len();
        let most = ways.iter().map(held).max().unwrap_or(0);
        ways.retain(|w| held(w) == most && 2 * most >= named.len());
    }
    if ways.is_empty() {
        ways = with(&|_| true)?;
    }
    the_one(ways, sides, &net, curves, tol)
}

/// A short line across the middle of a piece.
fn across(p: &Piece, half: f64) -> Piece {
    let (m, a, b) = (p.at(0.5), p.at(0.49), p.at(0.51));
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(f64::MIN_POSITIVE);
    let n = [-(b[1] - a[1]) / l * half, (b[0] - a[0]) / l * half];
    Piece::Line([m[0] - n[0], m[1] - n[1]], [m[0] + n[0], m[1] + n[1]])
}

/// The way whose pieces are the most of the records' (as many pieces of the curve, that one
/// of them, when it is cut by the way's other curves), if one is.
fn the_one(ways: Vec<Way>, sides: &[Side], net: &Net, curves: &[Piece], tol: f64) -> Option<Vec<Piece>> {
    let fits = |way: &Way| {
        let on: BTreeSet<usize> = net.curves(way).collect();
        let fit = |r: &&Side| {
            let Some(k) = r.curve.filter(|k| on.contains(k)) else { return false };
            let others: Vec<Piece> = on.iter().filter(|o| **o != k).map(|o| curves[*o].clone()).collect();
            let parts = curves[k].parts(&others, tol);
            parts.len() == r.pieces
                && way.iter().map(|h| &net.stretches[h.0]).filter(|s| s.of.iter().any(|o| o.0 == k)).any(|s| {
                    r.pieces == 1 || parts[r.piece - 1].parts(&[across(&s.piece, 20.0 * tol)], tol).len() > 1
                })
        };
        sides.iter().filter(fit).count()
    };
    let told: Vec<usize> = ways.iter().map(fits).collect();
    let most = told.iter().max()?;
    let mut best = ways.iter().zip(&told).filter(|(_, n)| *n == most);
    match (best.next(), best.next()) {
        (Some((way, _)), None) => Some(net.pieces(way)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 1e-6;

    fn line(a: V2, b: V2) -> Piece {
        Piece::Line(a, b)
    }

    /// The four sides of a box, clockwise as an outline runs.
    fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> [Piece; 4] {
        [line([x0, y0], [x0, y1]), line([x0, y1], [x1, y1]), line([x1, y1], [x1, y0]), line([x1, y0], [x0, y0])]
    }

    fn side(curve: usize) -> Side {
        Side { curve: Some(curve), along: true, piece: 1, pieces: 1 }
    }

    fn gone() -> Side {
        Side { curve: None, along: true, piece: 1, pieces: 1 }
    }

    /// The area the loop found encloses; `new`: the first young curve.
    fn found(sides: &[Side], outer: bool, new: usize, curves: &[Piece]) -> Option<f64> {
        let way = closed_now(sides, outer, &|k| k >= new, curves, TOL)?;
        for (n, p) in way.iter().enumerate() {
            assert!(near(p.at(1.0), way[(n + 1) % way.len()].at(0.0), 1e-5), "not end to end");
        }
        // lines alone: their corners give the area
        let area = way.iter().map(|p| (p.at(0.0), p.at(1.0))).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>() / 2.0;
        Some((area * 1e6).round() / 1e6)
    }

    #[test]
    fn a_loop_that_lost_most_curves_is_the_new_one_the_rest_lies_at() {
        // one side left; a new box ends on it, another stands away from it
        let mut curves = vec![line([0.0, 0.0], [0.0, 10.0])];
        curves.extend(rectangle(0.0, 2.0, 5.0, 8.0));
        curves.extend(rectangle(20.0, 0.0, 21.0, 1.0));
        let sides = [side(0), gone(), gone(), gone()];
        assert_eq!(found(&sides, true, 1, &curves), Some(-30.0));
        // no new curve: the one side closes nothing alone
        assert_eq!(found(&sides, true, 1, &curves[..1]), None);
        // two new boxes at it: not told apart
        let mut two = curves[..1].to_vec();
        two.extend(rectangle(0.0, 10.0, 5.0, 15.0));
        two.extend(rectangle(-5.0, -5.0, 0.0, 0.0));
        assert_eq!(found(&sides, true, 1, &two), None);
    }

    #[test]
    fn a_new_curve_across_the_loop_takes_its_side() {
        // a step drawn into the upper right corner; the sides it meets are used in part
        let mut curves = rectangle(0.0, 0.0, 10.0, 10.0).to_vec();
        curves.push(line([6.0, 12.0], [6.0, 6.0]));
        curves.push(line([6.0, 6.0], [12.0, 6.0]));
        let sides = [side(0), side(1), side(2), side(3)];
        // both the whole box and the box without the corner close: no new curve is fewer
        assert_eq!(found(&sides, true, 4, &curves), Some(-100.0));
        // with the corner's sides cut back only the step closes it
        curves[1] = line([0.0, 10.0], [8.0, 10.0]);
        curves[2] = line([10.0, 8.0], [10.0, 0.0]);
        assert_eq!(found(&sides, true, 4, &curves), Some(-84.0));
        // a hole runs the other way round, and is not the outline
        assert_eq!(found(&sides, false, 4, &curves), None);
        let back: Vec<Side> = (0..4).map(|k| Side { along: false, ..side(k) }).collect();
        assert_eq!(found(&back, false, 4, &curves), Some(84.0));
    }

    #[test]
    fn a_curve_that_bounds_nothing_any_more_is_left_out() {
        // the top side was moved away from the others, an older line closes the box
        let mut curves = rectangle(0.0, 0.0, 10.0, 10.0).to_vec();
        curves.push(line([2.0, 20.0], [8.0, 20.0]));
        let five = |last: usize| [side(0), side(1), side(2), side(3), side(last)];
        assert_eq!(found(&five(4), true, 5, &curves), Some(-100.0));
        // fewer than half of the curves left close one: not this loop
        for n in 0..5 {
            curves.push(line([30.0 + n as f64, 20.0], [30.0 + n as f64, 25.0]));
        }
        let ten: Vec<Side> = (0..10).map(side).collect();
        assert_eq!(found(&ten, true, 10, &curves), None);
    }

    #[test]
    fn curves_on_each_other_are_one_stretch() {
        let mut curves = rectangle(0.0, 0.0, 10.0, 10.0).to_vec();
        curves.push(line([0.0, 10.0], [4.0, 10.0]));
        curves.push(line([0.0, 10.0], [10.0, 10.0]));
        let sides = [side(0), side(1), side(2), side(3), side(4)];
        assert_eq!(found(&sides, true, 5, &curves), Some(-100.0));
    }

    #[test]
    fn of_several_loops_the_one_the_records_fit_or_none() {
        // two steps close the open side with one curve each
        let mut curves = rectangle(0.0, 0.0, 10.0, 10.0).to_vec();
        curves[2] = line([8.0, 12.0], [8.0, -2.0]);
        curves.push(line([5.0, 12.0], [5.0, -2.0]));
        let sides = [side(0), side(1), side(3), gone()];
        assert_eq!(found(&sides, true, 2, &curves), None);
        // the record says the upper side is cut, and which piece it is
        let two = [side(0), Side { piece: 1, pieces: 2, ..side(1) }, side(3), gone()];
        assert_eq!(found(&two, true, 2, &curves), None);
        curves[4] = line([5.0, 10.0], [5.0, 0.0]);
        curves[2] = line([10.0, 10.0], [10.0, 0.0]);
        // one of them cuts the sides, the other ends with them: whole sides fit
        assert_eq!(found(&sides, true, 2, &curves), Some(-100.0));
    }
}
