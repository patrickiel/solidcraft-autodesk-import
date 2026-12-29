//! The surface a `Sculpt` works with, as a tool SolidCraft has a command for
//! (docs/inventor/FORMAT.md "Sculpt", docs/inventor/MAPPING.md "Sculpt").

use crate::blend;
use crate::brep::{Solid, Surface};
use crate::geom::{cross, dot, mul, sub, unit, V3};

/// How far a point may lie off a plane and still count as on it, mm.
const ON: f64 = 1e-4;

/// How far off a surface a point has to be to tell a side of it, mm.
const CLEAR: f64 = 1e-2;

/// The least cosine between the way to a point and the surface's normal at its foot.
const STRAIGHT: f64 = 0.999;

/// What a surface body is to the solid it works on.
#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    /// A closed body in one piece whose faces look outwards.
    Closed,
    /// One plane face: a point of it and the way the face looks.
    Plane { origin: V3, front: V3 },
    /// Any other open surface.
    Open,
    /// An open surface that divides the body, with a point of the piece that stays.
    Cuts { surface: Box<Solid>, keeps: V3 },
}

/// The plane of each plane face, with the way the face looks.
fn planes(solid: &Solid) -> impl Iterator<Item = (V3, V3)> + '_ {
    solid
        .faces
        .iter()
        .filter_map(|f| match &solid.surfaces[f.surface] {
            Surface::Plane { origin, normal, .. } => {
                let way = if f.forward { 1.0 } else { -1.0 };
                Some((*origin, mul(*normal, way)))
            }
            _ => None,
        })
}

/// What the surface body `solid` is; `closed` says whether it bounds a volume.
pub fn tool(solid: &Solid, closed: bool) -> Result<Tool, &'static str> {
    if !closed {
        return match (planes(solid).next(), solid.faces.len()) {
            (Some((origin, front)), 1) => Ok(Tool::Plane { origin, front }),
            _ => Ok(Tool::Open),
        };
    }
    if solid.solids.len() != 1 {
        return Err("the surface it uses is in several pieces");
    }
    // a plane face with the whole body on one side of it tells which way the faces look
    // (a round face reaches beyond its vertices: a letter cut into a pin's end does not)
    let reach = solid.reach();
    let (mut out, mut inwards) = (false, false);
    for (origin, front) in planes(solid) {
        let off = || reach.iter().map(|&p| dot(sub(p, origin), front));
        let (behind, before) = (off().any(|d| d < -ON), off().any(|d| d > ON));
        out |= behind && !before;
        inwards |= before && !behind;
    }
    match (out, inwards) {
        (true, false) => Ok(Tool::Closed),
        (false, true) => Err("the faces of the surface it uses look inwards"),
        _ => Err("which way the faces of the surface it uses look is not known"),
    }
}

/// The vertex of the finished part `end` that lies farthest from the open `surface` on the
/// side that stays: behind its faces with `behind`, else before them. Only a vertex straight
/// off a face tells its side; `None` when there is none.
pub fn stays(surface: &Solid, end: &Solid, behind: bool) -> Option<V3> {
    let grids: Vec<_> = surface
        .surfaces
        .iter()
        .map(|s| match s {
            Surface::Spline(net) => net.grid(),
            _ => None,
        })
        .collect();
    // the nearest point of a face's surface and the way the face looks there
    let foot = |face: usize, p: V3| {
        let face = &surface.faces[face];
        let (at, normal) = match (&surface.surfaces[face.surface], &grids[face.surface]) {
            (Surface::Spline(net), Some(grid)) => {
                let (_, [u, v]) = net.nearest(grid, p);
                let [at, along_u, along_v] = net.point(grid, u, v);
                (at, unit(cross(along_u, along_v))?)
            }
            (other, _) => blend::nearest(other, p)?,
        };
        Some((at, mul(normal, if face.forward { 1.0 } else { -1.0 })))
    };
    let mut best: Option<(f64, V3)> = None;
    for &p in &end.points {
        let near = (0..surface.faces.len())
            .filter_map(|face| foot(face, p))
            .map(|(at, front)| (dot(sub(p, at), sub(p, at)).sqrt(), dot(sub(p, at), front)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((far, off)) = near else { continue };
        if far > CLEAR && off.abs() > STRAIGHT * far && (off < 0.0) == behind {
            if best.map_or(true, |(b, _)| far > b) {
                best = Some((far, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::Face;

    fn block(name: &str) -> Solid {
        let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let data = std::fs::read(path).expect("fixture");
        crate::stored_solid(&data, None).expect("stored solid")
    }

    #[test]
    fn a_closed_surface_is_a_tool_when_its_faces_look_outwards() {
        let mut body = block("seitenteil.ipt");
        assert_eq!(tool(&body, true), Ok(Tool::Closed));
        for f in &mut body.faces {
            f.forward = !f.forward;
        }
        assert!(tool(&body, true).unwrap_err().contains("look inwards"));
        body.solids.push(Vec::new());
        assert!(tool(&body, true).unwrap_err().contains("several pieces"));
    }

    #[test]
    fn an_open_surface_is_a_plane_when_it_is_one_plane_face() {
        let face = |forward| Face {
            surface: 0,
            forward,
            loops: Vec::new(),
            blends: Vec::new(),
            made: Vec::new(),
            matched: Vec::new(),
        };
        let mut open = Solid {
            surfaces: vec![Surface::Plane {
                origin: [1.0, 2.0, 3.0],
                normal: [0.0, 0.0, 1.0],
                u: [1.0, 0.0, 0.0],
            }],
            faces: vec![face(false)],
            ..Default::default()
        };
        let Ok(Tool::Plane { origin, front }) = tool(&open, false) else {
            panic!("no plane");
        };
        assert_eq!((origin, front[2]), ([1.0, 2.0, 3.0], -1.0));
        // the piece that stays is told by the part's finished solid
        let end = Solid {
            points: vec![[0.0, 0.0, 3.0], [5.0, 0.0, 4.0], [0.0, 5.0, -2.0]],
            ..Default::default()
        };
        assert_eq!(stays(&open, &end, true), Some([5.0, 0.0, 4.0]));
        assert_eq!(stays(&open, &end, false), Some([0.0, 5.0, -2.0]));
        open.faces.push(face(true));
        assert_eq!(tool(&open, false), Ok(Tool::Open));
    }
}
