//! The tangent chain of picked edges, spelt out from the edges `model.edges` lists of a body: for a
//! blend that is asked for without its chain ([`crate::history::History::sets_as_one`]).

use serde_json::Value;

type V3 = [f64; 3];

/// How far apart two points of one vertex, or a pick and its edge's middle, may lie (mm).
const SAME_POINT: f64 = 1e-3;

/// The cosine of the largest angle at which one edge still runs on into the next (0.6 degrees).
const SMOOTH: f64 = 0.999_945;

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V3) -> V3 {
    let n = length(a);
    a.map(|x| x / n)
}

/// An edge of `model.edges`.
struct Edge {
    start: V3,
    mid: V3,
    end: V3,
    length: f64,
}

impl Edge {
    fn of(edge: &Value) -> Option<Edge> {
        let point = |key: &str| {
            let p: Vec<f64> = edge[key].as_array()?.iter().filter_map(Value::as_f64).collect();
            V3::try_from(p).ok()
        };
        Some(Edge { start: point("start")?, mid: point("mid")?, end: point("end")?, length: edge["length"].as_f64()? })
    }

    /// Its ends, each with the direction in which the edge leaves there. `None`: it is closed,
    /// or neither a line nor an arc by its three points and its length.
    fn ends(&self) -> Option<[(V3, V3); 2]> {
        let (u, v) = (sub(self.mid, self.start), sub(self.end, self.start));
        if length(v) < SAME_POINT {
            return None;
        }
        let normal = cross(u, v);
        if length(normal) < 1e-7 * dot(v, v).max(1.0) {
            let d = unit(v);
            return ((length(v) - self.length).abs() < 1e-4).then_some([(self.start, d.map(|x| -x)), (self.end, d)]);
        }
        // the circle through the three points
        let (a, b, c) = (dot(u, u), dot(v, v), dot(u, v));
        let k = 2.0 * (a * b - c * c);
        let to_center: V3 = std::array::from_fn(|i| (b * (a - c) * u[i] + a * (b - c) * v[i]) / k);
        let radius = length(to_center);
        let angle = 4.0 * (a.sqrt() / 2.0 / radius).min(1.0).asin();
        if (angle * radius - self.length).abs() > 1e-3 * self.length.max(1.0) {
            return None;
        }
        let along = |p: V3| unit(cross(normal, sub(sub(p, self.start), to_center)));
        Some([(self.start, along(self.start).map(|x| -x)), (self.end, along(self.end))])
    }

    /// Whether `pick` names it: its middle, or a point of a line.
    fn holds(&self, pick: V3) -> bool {
        let straight = (length(sub(self.end, self.start)) - self.length).abs() < 1e-4;
        let by_ends = length(sub(self.start, pick)) + length(sub(self.end, pick));
        length(sub(self.mid, pick)) < 5.0 * SAME_POINT || straight && (by_ends - self.length).abs() < 1e-4
    }
}

/// The middles of the edges among `edges` (one body's, as `model.edges` gives them) that the ones
/// at `picks` run on into smoothly, and those into the next ones. A chain ends at an edge that is
/// neither a line nor an arc.
pub(crate) fn beyond(edges: &[Value], picks: &[V3]) -> Vec<V3> {
    let edges: Vec<Edge> = edges.iter().filter_map(Edge::of).collect();
    let ends: Vec<_> = edges.iter().map(Edge::ends).collect();
    let mut taken = vec![false; edges.len()];
    let mut next: Vec<usize> = picks.iter().filter_map(|p| edges.iter().position(|e| e.holds(*p))).collect();
    next.iter().for_each(|i| taken[*i] = true);
    let mut out = Vec::new();
    while let Some(at) = next.pop() {
        for (point, leaving) in ends[at].iter().flatten() {
            for (other, theirs) in ends.iter().enumerate() {
                let meets = |(p, d): &(V3, V3)| length(sub(*p, *point)) < SAME_POINT && -dot(*d, *leaving) > SMOOTH;
                if !taken[other] && theirs.iter().flatten().any(meets) {
                    taken[other] = true;
                    out.push(edges[other].mid);
                    next.push(other);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_chain_runs_on_over_lines_and_arcs_to_the_first_corner() {
        let h = 0.5_f64.sqrt();
        let edge = |start: V3, mid: V3, end: V3, length: f64| json!({ "start": start, "mid": mid, "end": end, "length": length });
        let quarter = std::f64::consts::FRAC_PI_2;
        // a line, a quarter circle, a line back, then a corner
        let edges = [
            edge([0.0; 3], [5.0, 0.0, 0.0], [10.0, 0.0, 0.0], 10.0),
            edge([11.0, 1.0, 0.0], [10.0 + h, 1.0 - h, 0.0], [10.0, 0.0, 0.0], quarter),
            edge([11.0, 1.0, 0.0], [11.0, 3.0, 0.0], [11.0, 5.0, 0.0], 4.0),
            edge([11.0, 5.0, 0.0], [5.0, 5.0, 0.0], [0.0, 5.0, 0.0], 11.0),
        ];
        let all = vec![[10.0 + h, 1.0 - h, 0.0], [11.0, 3.0, 0.0]];
        assert_eq!(beyond(&edges, &[[5.0, 0.0, 0.0]]), all);
        // a pick beside the middle of a line names it too
        assert_eq!(beyond(&edges, &[[2.0, 0.0, 0.0]]), all);
        assert_eq!(beyond(&edges, &[[5.0, 5.0, 0.0]]), Vec::<V3>::new());
        assert_eq!(beyond(&edges, &[[2.0, 1.0, 0.0]]), Vec::<V3>::new());
        // as long as neither a line nor an arc is: a spline
        let mut other = edges.clone();
        other[1]["length"] = json!(1.7);
        assert_eq!(beyond(&other, &[[5.0, 0.0, 0.0]]), Vec::<V3>::new());
    }
}
