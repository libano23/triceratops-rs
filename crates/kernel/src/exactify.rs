//! Exact solids from legacy polysurfaces (faces with sampled trims): a closed polysurface whose
//! walls all run along one axis (a prism, a prism with holes, prisms stacked and cut: what
//! ExtrudeCrv, MakeHole and the Booleans of those give, and what a `.3dm` file brings) is rebuilt
//! as the union of one exact prism per layer between its horizontal faces.
//!
//! The cross-section of each layer is read from the walls themselves: the iso-curve of every wall
//! at the middle of the layer, cut to the part the wall's trims leave, is an exact line, arc or
//! NURBS piece, not a sampled outline. The pieces are chained into loops and extruded by the
//! kernel. The rebuilt solid is accepted only if its volume agrees with the legacy faces'.

use glam::{DVec2, DVec3};
use solidcore_record::{Loop2, Region2, Vec2};
use tri_geom::{Brep, NurbsCurve, NurbsSurface, Plane};

use crate::convert::{close_exactly, record_plane, reversed, segs_of};
use crate::solid::{refused, BooleanOp, KernelError, Solid};

/// A face's role for one extrusion axis.
enum Role {
    /// A planar face across the axis, at this height.
    Cap(f64),
    /// A wall that runs along the axis: its ruling is the u (or v) direction, `lo..hi` in the
    /// parameter and `z0..z1` in height.
    Wall { ruling_u: bool, lo: f64, hi: f64, z0: f64, z1: f64 },
}

/// The legacy solid rebuilt on the kernel, with the exact body attached and faces generated from it.
pub fn exactify(b: &Brep) -> Result<Brep, KernelError> {
    if !b.closed || b.faces.is_empty() {
        return Err(refused("not a closed polysurface"));
    }
    let diag = b.bounding_box().diagonal().max(1e-9);
    let mut axes: Vec<DVec3> = vec![DVec3::Z, DVec3::X, DVec3::Y];
    for f in &b.faces {
        if let Some(n) = planar_normal(&f.surface, diag) {
            axes.push(n);
        }
    }
    let mut tried: Vec<DVec3> = Vec::new();
    for a in axes {
        if tried.iter().any(|t| t.dot(a).abs() > 1.0 - 1e-9) {
            continue;
        }
        tried.push(a);
        if let Some(roles) = roles_for(b, a, diag) {
            let solid = rebuild(b, a, &roles, diag)?;
            let chord = tri_geom::brep_boolean::DEFAULT_TOLERANCE;
            let want = legacy_volumes(b);
            let got = solid.volume()?;
            let off = want.iter().map(|w| ((got - w) / w.max(1e-12)).abs()).fold(f64::INFINITY, f64::min);
            if off > 5e-3 {
                return Err(refused(&format!("the rebuilt solid's volume {got:.4} does not match the polysurface's ({:.4} or {:.4})", want[0], want[1])));
            }
            return solid.to_brep(chord);
        }
    }
    Err(refused("the polysurface is not a stack of prisms along one axis (a revolve, a loft, a free-form face), which the solid kernel cannot rebuild yet"))
}

/// The volumes the legacy faces' tessellation can mean: the signed sum, and the sum of each face's
/// share taken as positive about the box centre (some old polysurfaces have a wall facing inward,
/// which makes the signed sum meaningless).
fn legacy_volumes(b: &Brep) -> [f64; 2] {
    let centre = b.bounding_box().center();
    let (mut signed, mut absolute) = (0.0, 0.0);
    for f in &b.faces {
        let m = f.tessellate(24, 24);
        let c: f64 = (0..m.triangle_count())
            .map(|k| {
                let (p, q, r) = m.triangle(k);
                (p - centre).dot((q - centre).cross(r - centre)) / 6.0
            })
            .sum();
        signed += c;
        absolute += c.abs();
    }
    [signed.abs(), absolute]
}

/// The unit normal of a surface whose control points are all on one plane.
fn planar_normal(s: &NurbsSurface, diag: f64) -> Option<DVec3> {
    let p0 = *s.control_points.first()?;
    let far = s.control_points.iter().copied().max_by(|a, b| (*a - p0).length_squared().total_cmp(&(*b - p0).length_squared()))?;
    let d = far - p0;
    if d.length() < 1e-12 {
        return None;
    }
    let third = s.control_points.iter().copied().max_by(|a, b| (*a - p0).cross(d).length_squared().total_cmp(&(*b - p0).cross(d).length_squared()))?;
    let n = d.cross(third - p0).try_normalize()?;
    s.control_points.iter().all(|p| (*p - p0).dot(n).abs() <= 1e-7 * diag).then_some(n)
}

fn roles_for(b: &Brep, a: DVec3, diag: f64) -> Option<Vec<Role>> {
    let tol = 1e-7 * diag;
    let mut roles = Vec::new();
    for f in &b.faces {
        let s = &f.surface;
        if let Some(n) = planar_normal(s, diag) {
            if n.dot(a).abs() > 1.0 - 1e-9 {
                roles.push(Role::Cap(s.control_points[0].dot(a)));
                continue;
            }
        }
        let (u0, u1) = s.domain_u();
        let (v0, v1) = s.domain_v();
        let straight = |ruling_u: bool| -> Option<Role> {
            let (lo, hi) = if ruling_u { (u0, u1) } else { (v0, v1) };
            if (ruling_u && s.degree_u != 1) || (!ruling_u && s.degree_v != 1) {
                return None;
            }
            let at = |r: f64, t: f64| if ruling_u { s.point_at(r, t) } else { s.point_at(t, r) };
            let (o0, o1) = if ruling_u { (v0, v1) } else { (u0, u1) };
            for k in 0..=4 {
                let t = o0 + (o1 - o0) * k as f64 / 4.0;
                let (p, q) = (at(lo, t), at(hi, t));
                let along = (q - p).dot(a);
                if ((q - p) - a * along).length() > tol * 10.0 || along.abs() < tol {
                    return None;
                }
                if (at((lo + hi) * 0.5, t) - (p + q) * 0.5).length() > tol * 10.0 {
                    return None;
                }
            }
            let (p, q) = (at(lo, o0), at(hi, o0));
            Some(Role::Wall { ruling_u, lo, hi, z0: p.dot(a), z1: q.dot(a) })
        };
        roles.push(straight(true).or_else(|| straight(false))?);
    }
    Some(roles)
}

fn rebuild(b: &Brep, a: DVec3, roles: &[Role], diag: f64) -> Result<Solid, KernelError> {
    let tol = 1e-7 * diag;
    let mut levels: Vec<f64> = roles.iter().filter_map(|r| if let Role::Cap(z) = r { Some(*z) } else { None }).collect();
    levels.sort_by(|x, y| x.total_cmp(y));
    levels.dedup_by(|x, y| (*x - *y).abs() < tol);
    if levels.len() < 2 {
        return Err(refused("the solid has no two caps to rebuild between"));
    }
    let frame = Plane::from_normal(DVec3::ZERO, a);
    let mut acc: Option<Solid> = None;
    for w in levels.windows(2) {
        let (z_lo, z_hi) = (w[0], w[1]);
        let zm = (z_lo + z_hi) * 0.5;
        let mut pieces: Vec<NurbsCurve> = Vec::new();
        for (f, role) in b.faces.iter().zip(roles) {
            let Role::Wall { ruling_u, lo, hi, z0, z1 } = *role else { continue };
            let (zmin, zmax) = (z0.min(z1), z0.max(z1));
            if zm <= zmin + tol || zm >= zmax - tol {
                continue;
            }
            let r = lo + (hi - lo) * ((zm - z0) / (z1 - z0));
            let iso = if ruling_u { f.surface.isocurve_u(r) } else { f.surface.isocurve_v(r) };
            for (p0, p1) in inside_intervals(f, ruling_u, r) {
                if let Some(piece) = sub_curve(&iso, p0, p1) {
                    pieces.push(piece);
                }
            }
        }
        if pieces.is_empty() {
            return Err(refused("a layer of the solid has no walls"));
        }
        let plane = Plane { origin: a * z_lo, x_axis: frame.x_axis, y_axis: frame.y_axis, z_axis: a };
        let regions = regions_of(pieces, &plane, diag)?;
        let body = solidcore_ops::prism::extrude_planar_regions(&record_plane(&plane), &regions, 0.0, z_hi - z_lo).map_err(KernelError::from)?;
        let layer = Solid::new(body);
        acc = Some(match acc {
            None => layer,
            Some(s) => s.boolean(&layer, BooleanOp::Union)?,
        });
    }
    let stacked = acc.ok_or_else(|| refused("nothing to rebuild"))?;
    // the layers share their walls: faces that continue from one layer into the next are one face
    let backup = stacked.body.copy()?;
    let merged = solidcore_ops::stitch::merge_faces_with(stacked.body, solidcore_ops::stitch::KeptEdges::Native(&[]), solidcore_ops::stitch::MergeOptions::default());
    Ok(Solid::new(match merged {
        Ok(Ok(b)) => b,
        other => {
            if std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some() {
                eprintln!("exactify: faces not merged: {:?}", other.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(|_| "miss")));
            }
            backup
        }
    }))
}

/// The parameter intervals along the wall's profile that lie inside its trims at ruling parameter `r`.
fn inside_intervals(f: &tri_geom::Face, ruling_u: bool, r: f64) -> Vec<(f64, f64)> {
    let loops = f.effective_loops();
    let mut xs: Vec<f64> = Vec::new();
    for l in &loops {
        for i in 0..l.len() {
            let (p, q) = (l[i], l[(i + 1) % l.len()]);
            let (pr, qr, pt, qt) = if ruling_u { (p.x, q.x, p.y, q.y) } else { (p.y, q.y, p.x, q.x) };
            if (pr <= r) != (qr <= r) {
                xs.push(pt + (r - pr) / (qr - pr) * (qt - pt));
            }
        }
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).filter(|(a, b)| b - a > 1e-12).collect()
}

/// The part of `curve` between two parameters.
fn sub_curve(curve: &NurbsCurve, p0: f64, p1: f64) -> Option<NurbsCurve> {
    let (t0, t1) = curve.domain();
    let (a, b) = (p0.max(t0), p1.min(t1));
    if b - a < 1e-12 {
        return None;
    }
    let mut parts = curve.split_at_many(&[a, b]);
    // the pieces run t0..a, a..b, b..t1 (the outer ones missing when a, b are the ends)
    let index = usize::from(a > t0 + 1e-9);
    if parts.len() <= index {
        return None;
    }
    Some(parts.swap_remove(index))
}

/// Closed loops from the pieces (chained at their ends), as regions: outer loops with the loops inside them as holes.
fn regions_of(pieces: Vec<NurbsCurve>, plane: &Plane, diag: f64) -> Result<Vec<Region2>, KernelError> {
    let join = 1e-5 * diag;
    let mut rest = pieces;
    let mut loops: Vec<Vec<NurbsCurve>> = Vec::new();
    while let Some(first) = rest.pop() {
        let mut chain = vec![first];
        loop {
            let (start, end) = (chain[0].start_point(), chain[chain.len() - 1].end_point());
            if (chain.len() > 1 || chain[0].is_closed()) && (start - end).length() <= join {
                break;
            }
            let next = rest.iter().position(|c| (c.start_point() - end).length() <= join || (c.end_point() - end).length() <= join);
            let Some(i) = next else { return Err(refused("the wall pieces of a layer do not close into loops")) };
            let mut c = rest.swap_remove(i);
            if (c.start_point() - end).length() > join {
                c.reverse();
            }
            chain.push(c);
        }
        loops.push(chain);
    }
    let to2 = |p: DVec3| {
        let d = p - plane.origin;
        Vec2::new(d.dot(plane.x_axis), d.dot(plane.y_axis))
    };
    struct L {
        lp: Loop2,
        area: f64,
        poly: Vec<DVec2>,
    }
    let mut built: Vec<L> = Vec::new();
    for chain in &loops {
        let poly: Vec<DVec2> = chain.iter().flat_map(|c| c.tessellate(16)).map(|p| {
            let q = to2(p);
            DVec2::new(q.x, q.y)
        }).collect();
        let area: f64 = (0..poly.len()).map(|i| poly[i].perp_dot(poly[(i + 1) % poly.len()])).sum::<f64>() * 0.5;
        let lp = if chain.len() == 1 && chain[0].is_closed() && crate::convert::full_circle(&chain[0]).is_some() {
            let (c, r) = crate::convert::full_circle(&chain[0]).unwrap();
            Loop2::circle(to2(c), r)
        } else {
            let mut segs = Vec::new();
            for c in chain {
                segs.extend(segs_of(c, &to2)?);
            }
            close_exactly(&mut segs);
            Loop2 { segs }
        };
        built.push(L { lp, area, poly });
    }
    let inside = |p: DVec2, poly: &[DVec2]| -> bool {
        let mut c = false;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                c = !c;
            }
        }
        c
    };
    let depth: Vec<usize> = (0..built.len()).map(|i| (0..built.len()).filter(|&j| j != i && inside(built[i].poly[0], &built[j].poly)).count()).collect();
    let mut regions: Vec<(usize, Region2)> = Vec::new();
    for i in 0..built.len() {
        if depth[i].is_multiple_of(2) {
            let mut lp = std::mem::take(&mut built[i].lp);
            if built[i].area < 0.0 {
                lp = flip(lp);
            }
            regions.push((i, Region2 { outer: lp, holes: Vec::new() }));
        }
    }
    for i in 0..built.len() {
        if !depth[i].is_multiple_of(2) {
            // the smallest outer loop around it
            let parent = regions.iter().enumerate().filter(|(_, (j, _))| depth[*j] + 1 == depth[i] && inside(built[i].poly[0], &built[*j].poly)).min_by(|a, b| built[a.1 .0].area.abs().total_cmp(&built[b.1 .0].area.abs())).map(|(k, _)| k);
            let Some(k) = parent else { return Err(refused("a hole loop has no outer loop")) };
            let mut lp = std::mem::take(&mut built[i].lp);
            if built[i].area > 0.0 {
                lp = flip(lp);
            }
            regions[k].1.holes.push(lp);
        }
    }
    Ok(regions.into_iter().map(|(_, r)| r).collect())
}

fn flip(l: Loop2) -> Loop2 {
    let mut segs: Vec<_> = l.segs.into_iter().map(reversed).collect();
    segs.reverse();
    Loop2 { segs }
}
