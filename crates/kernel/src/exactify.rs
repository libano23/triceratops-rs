//! Exact solids from legacy polysurfaces (faces with sampled trims): a closed polysurface whose
//! walls all run along one axis (a prism, a prism with holes, prisms stacked and cut: what
//! ExtrudeCrv, MakeHole and the Booleans of those give, and what a `.3dm` file brings) is rebuilt
//! as the union of one exact prism per layer between its horizontal faces.
//!
//! The cross-section of each layer is read from the walls themselves: the iso-curve of every wall
//! at the middle of the layer, cut to the part the wall's trims leave, is an exact line, arc or
//! NURBS piece, not a sampled outline. The pieces are chained into loops and extruded by the
//! kernel. Polyhedra are sewn from flat sheets and solids of revolution turned from their
//! meridian profile. Any other closed polysurface (lofts, sweeps, offsets, free-form faces read
//! from a file) keeps its faces' surfaces and gets its trims made exact edges ([`crate::freeform`]).
//! The rebuilt solid is accepted only if it has the legacy faces' shape ([`same_shape`]).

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
    // the kernel runs on the caller's thread, on files that may be damaged: a panic is a refusal
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exactify_inner(b))) {
        Ok(r) => r,
        Err(_) => Err(refused("the solid kernel failed on this polysurface")),
    }
}

fn exactify_inner(b: &Brep) -> Result<Brep, KernelError> {
    if !b.closed || b.faces.is_empty() {
        return Err(refused("not a closed polysurface"));
    }
    let diag = b.bounding_box().diagonal().max(1e-9);
    let finish = |solid: Solid| -> Result<Brep, KernelError> {
        let exact = solid.to_brep(tri_geom::brep_boolean::DEFAULT_TOLERANCE)?;
        if same_shape(b, &exact, diag) {
            Ok(exact)
        } else {
            Err(refused("the rebuilt solid is not the polysurface's shape"))
        }
    };
    let cancelled = || tri_geom::job::check().is_err();
    // a mesh turned into faces (many flat faces): sewn straight away, the axes would be tried one per face
    if b.faces.len() > 200 {
        if let Some(solid) = polyhedron(b, diag) {
            if let Ok(exact) = finish(solid) {
                return Ok(exact);
            }
        }
    }
    // a stack of prisms along an axis: each candidate axis in turn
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
        if cancelled() {
            return Err(refused("cancelled"));
        }
        if let Some(roles) = roles_for(b, a, diag) {
            if let Ok(exact) = rebuild(b, a, &roles, diag).and_then(finish) {
                return Ok(exact);
            }
        }
    }
    if let Some(solid) = polyhedron(b, diag) {
        if let Ok(exact) = finish(solid) {
            return Ok(exact);
        }
    }
    if cancelled() {
        return Err(refused("cancelled"));
    }
    if let Some(solid) = revolution(b, diag) {
        if let Ok(exact) = finish(solid) {
            return Ok(exact);
        }
    }
    // any trimmed faces: the surfaces kept, the trims made exact edges, assembled by the kernel
    crate::freeform::freeform(b, diag).and_then(finish)
}

/// A solid of revolution: its walls are surfaces of revolution about one axis and its other faces
/// are discs or rings across it. The meridian profile is read from the walls (exact arcs, lines
/// and NURBS pieces), closed along the axis, and turned by the kernel.
fn revolution(b: &Brep, diag: f64) -> Option<Solid> {
    let tol = 1e-6 * diag;
    // the axis: through the middle of a planar face, along its normal
    let (o, a) = b.faces.iter().find_map(|f| {
        let n = planar_normal(&f.surface, diag)?;
        let pts: Vec<DVec3> = f.effective_loops().first()?.iter().map(|uv| f.surface.point_at(uv.x, uv.y)).collect();
        let c = pts.iter().copied().sum::<DVec3>() / pts.len() as f64;
        Some((c, n))
    })?;
    let e = a.any_orthonormal_vector();
    let fy = a.cross(e);
    let polar = |p: DVec3| {
        let d = p - o;
        (d.dot(a), d.dot(e), d.dot(fy))
    };
    let radius = |p: DVec3| {
        let (_, x, y) = polar(p);
        x.hypot(y)
    };
    let to_frame = |h: f64, r: f64| o + a * h + e * r;
    let mut pieces: Vec<NurbsCurve> = Vec::new();
    for f in &b.faces {
        let s = &f.surface;
        if let Some(n) = planar_normal(s, diag) {
            if n.dot(a).abs() < 1.0 - 1e-9 {
                return None;
            }
            let pts: Vec<DVec3> = f.effective_loops().iter().flatten().map(|uv| s.point_at(uv.x, uv.y)).collect();
            let h = polar(*pts.first()?).0;
            if pts.iter().any(|p| (polar(*p).0 - h).abs() > tol * 10.0) {
                return None;
            }
            let loops = f.effective_loops();
            let rs: Vec<f64> = loops.iter().map(|l| l.iter().map(|uv| radius(s.point_at(uv.x, uv.y))).fold(f64::INFINITY, f64::min)).collect();
            let rmax = pts.iter().map(|p| radius(*p)).fold(0.0, f64::max);
            let rmin = if loops.len() > 1 { rs.iter().copied().fold(f64::INFINITY, f64::min).min(rmax) } else { 0.0 };
            // the loops must be circles about the axis
            if !loops.iter().all(|l| {
                let rr: Vec<f64> = l.iter().map(|uv| radius(s.point_at(uv.x, uv.y))).collect();
                let (lo, hi) = (rr.iter().copied().fold(f64::INFINITY, f64::min), rr.iter().copied().fold(0.0, f64::max));
                hi - lo <= 1e-3 * hi.max(1e-9)
            }) {
                return None;
            }
            if rmax - rmin > tol {
                pieces.push(NurbsCurve::polyline(vec![to_frame(h, rmin), to_frame(h, rmax)]).ok()?);
            }
            continue;
        }
        // a wall: constant height and radius along one parameter
        let (u0, u1) = s.domain_u();
        let (v0, v1) = s.domain_v();
        let hr = |p: DVec3| (polar(p).0, radius(p));
        let circular = |along_u: bool| -> bool {
            (0..=4).all(|k| {
                let t = if along_u { v0 + (v1 - v0) * k as f64 / 4.0 } else { u0 + (u1 - u0) * k as f64 / 4.0 };
                let at = |c: f64| if along_u { s.point_at(c, t) } else { s.point_at(t, c) };
                let (c0, c1) = if along_u { (u0, u1) } else { (v0, v1) };
                let base = hr(at(c0));
                (1..8).all(|m| {
                    let q = hr(at(c0 + (c1 - c0) * m as f64 / 8.0));
                    (q.0 - base.0).abs() <= tol * 10.0 && (q.1 - base.1).abs() <= tol * 10.0
                })
            })
        };
        let circ_u = if circular(true) { true } else if circular(false) { false } else { return None };
        // the circular parameter that puts the wall's profile in the meridian half-plane (angle 0)
        let (c0, c1) = if circ_u { (u0, u1) } else { (v0, v1) };
        let mid = if circ_u { (v0 + v1) * 0.5 } else { (u0 + u1) * 0.5 };
        let at = |c: f64, t: f64| if circ_u { s.point_at(c, t) } else { s.point_at(t, c) };
        let angle = |c: f64| {
            let (_, x, y) = polar(at(c, mid));
            y.atan2(x)
        };
        let steps = 720;
        let mut found = None;
        for k in 0..steps {
            let (ca, cb) = (c0 + (c1 - c0) * k as f64 / steps as f64, c0 + (c1 - c0) * (k + 1) as f64 / steps as f64);
            let (aa, ab) = (angle(ca), angle(cb));
            if aa.abs() < 1.0 && ab.abs() < 1.0 && (aa <= 0.0) != (ab <= 0.0) {
                let (mut lo, mut hi) = (ca, cb);
                for _ in 0..60 {
                    let m = (lo + hi) * 0.5;
                    if (angle(m) <= 0.0) == (aa <= 0.0) {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                found = Some((lo + hi) * 0.5);
                break;
            }
        }
        let c = found?;
        let iso = if circ_u { s.isocurve_u(c) } else { s.isocurve_v(c) };
        for (p0, p1) in inside_intervals(f, circ_u, c) {
            pieces.push(sub_curve(&iso, p0, p1)?);
        }
    }
    if pieces.is_empty() {
        return None;
    }
    // chain the pieces; ends on the axis are joined along it
    let join = 1e-5 * diag;
    let mut rest = pieces;
    let mut chain = vec![rest.pop()?];
    while !rest.is_empty() {
        let end = chain[chain.len() - 1].end_point();
        let i = rest.iter().position(|c| (c.start_point() - end).length() <= join || (c.end_point() - end).length() <= join)?;
        let mut c = rest.swap_remove(i);
        if (c.start_point() - end).length() > join {
            c.reverse();
        }
        chain.push(c);
    }
    let (start, end) = (chain[0].start_point(), chain[chain.len() - 1].end_point());
    if (start - end).length() > join {
        if radius(start) <= join && radius(end) <= join {
            chain.push(NurbsCurve::polyline(vec![end, start]).ok()?);
        } else {
            return None;
        }
    }
    let mut profile: Vec<solidcore_ops::sweep::Curve> = Vec::new();
    for c in &chain {
        if c.degree == 1 {
            for w in c.control_points.windows(2) {
                if (w[1] - w[0]).length() > 1e-12 {
                    profile.push(solidcore_ops::sweep::Curve::Line { start: w[0].to_array(), end: w[1].to_array() });
                }
            }
        } else {
            profile.push(solidcore_ops::sweep::Curve::Nurbs { degree: c.degree, points: c.control_points.iter().zip(&c.weights).map(|(p, w)| [p.x, p.y, p.z, *w]).collect(), knots: c.knots.clone() });
        }
    }
    let body = solidcore_ops::sweep::revolve(&profile, o.to_array(), a.to_array(), std::f64::consts::TAU, true).ok()?;
    Some(Solid::new(body))
}

/// The planar pieces of a face: a degree-1 surface of several spans (a pyramid's wall, a prism's
/// wall of straight sides) is one flat piece per cell of its knot grid, the trims clipped to the
/// cell. Each piece is its loops as 3D points.
fn flat_pieces(f: &tri_geom::Face, diag: f64) -> Option<Vec<Vec<Vec<DVec3>>>> {
    let s = &f.surface;
    if s.degree_u != 1 || s.degree_v != 1 {
        return None;
    }
    let breaks = |knots: &[f64]| -> Vec<f64> {
        let mut k: Vec<f64> = knots.to_vec();
        k.sort_by(|a, b| a.total_cmp(b));
        k.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        k
    };
    let (bu, bv) = (breaks(&s.knots_u), breaks(&s.knots_v));
    let loops = f.effective_loops();
    let mut out = Vec::new();
    for iu in 0..bu.len().saturating_sub(1) {
        for iv in 0..bv.len().saturating_sub(1) {
            let (u0, u1, v0, v1) = (bu[iu], bu[iu + 1], bv[iv], bv[iv + 1]);
            // the cell must be flat
            let corners = [s.point_at(u0, v0), s.point_at(u1, v0), s.point_at(u1, v1), s.point_at(u0, v1)];
            let n = (corners[2] - corners[0]).cross(corners[3] - corners[1]);
            let flat = n.try_normalize().is_none_or(|n| corners.iter().all(|p| (*p - corners[0]).dot(n).abs() <= 1e-7 * diag) && (s.point_at((u0 + u1) * 0.5, (v0 + v1) * 0.5) - corners[0]).dot(n).abs() <= 1e-7 * diag);
            if !flat {
                return None;
            }
            let mut piece: Vec<Vec<DVec3>> = Vec::new();
            for l in &loops {
                let clipped = clip_to_rect(l, u0, u1, v0, v1);
                if clipped.len() >= 3 {
                    piece.push(clipped.iter().map(|uv| s.point_at(uv.x, uv.y)).collect());
                }
            }
            if piece.is_empty() {
                continue;
            }
            // a sliver or a collapsed cell (a pyramid's apex edge) has no area
            let first = &piece[0];
            let mut m = DVec3::ZERO;
            for k in 0..first.len() {
                m += first[k].cross(first[(k + 1) % first.len()]);
            }
            if m.length() * 0.5 < 1e-10 * diag * diag {
                continue;
            }
            out.push(piece);
        }
    }
    Some(out)
}

/// A polygon in (u, v) clipped to an axis-aligned rectangle (Sutherland-Hodgman).
fn clip_to_rect(poly: &[DVec2], u0: f64, u1: f64, v0: f64, v1: f64) -> Vec<DVec2> {
    let mut pts: Vec<DVec2> = poly.to_vec();
    // (axis, bound, keep the side below the bound)
    for (axis, bound, below) in [(0, u0, false), (0, u1, true), (1, v0, false), (1, v1, true)] {
        let inside = |p: DVec2| {
            let c = if axis == 0 { p.x } else { p.y };
            if below { c <= bound + 1e-12 } else { c >= bound - 1e-12 }
        };
        let mut next = Vec::new();
        for i in 0..pts.len() {
            let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
            match (inside(p), inside(q)) {
                (true, true) => next.push(q),
                (true, false) | (false, true) => {
                    let (cp, cq) = if axis == 0 { (p.x, q.x) } else { (p.y, q.y) };
                    let t = (bound - cp) / (cq - cp);
                    let mut x = p + (q - p) * t;
                    if axis == 0 {
                        x.x = bound;
                    } else {
                        x.y = bound;
                    }
                    next.push(x);
                    if inside(q) {
                        next.push(q);
                    }
                }
                (false, false) => {}
            }
        }
        pts = next;
        if pts.is_empty() {
            break;
        }
    }
    pts
}

/// A solid with only flat pieces, sewn from one sheet per piece with straight edges.
fn polyhedron(b: &Brep, diag: f64) -> Option<Solid> {
    use solidcore_ops::sweep::Curve;
    let mut pieces: Vec<Vec<Vec<DVec3>>> = Vec::new();
    for (fi, f) in b.faces.iter().enumerate() {
        match flat_pieces(f, diag) {
            Some(p) => pieces.extend(p),
            None => {
                if std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some() {
                    eprintln!("exactify: face {fi} is not made of flat pieces (degrees {} {})", f.surface.degree_u, f.surface.degree_v);
                }
                return None;
            }
        }
    }
    let tol = 1e-6 * diag;
    let mut sheets = Vec::new();
    tri_geom::job::stage("sheets");
    tri_geom::job::total(pieces.len() as u64);
    for (pi, piece) in pieces.iter().enumerate() {
        if pi % 64 == 0 && tri_geom::job::checkpoint(pi as u64).is_err() {
            return None;
        }
        let mut curves: Vec<Curve> = Vec::new();
        for l in piece {
            let mut pts: Vec<DVec3> = l.clone();
            // drop repeated and collinear points of a sampled outline
            pts.dedup_by(|a, b| (*a - *b).length() < tol);
            if pts.len() > 1 && (pts[0] - pts[pts.len() - 1]).length() < tol {
                pts.pop();
            }
            let mut i = 0;
            while pts.len() > 3 && i < pts.len() {
                let (p, q, r) = (pts[(i + pts.len() - 1) % pts.len()], pts[i], pts[(i + 1) % pts.len()]);
                if (q - p).cross(r - p).length() <= 1e-9 * (r - p).length().max(1e-12) * diag.max(1.0) + 1e-12 && (q - p).dot(r - q) > 0.0 {
                    pts.remove(i);
                } else {
                    i += 1;
                }
            }
            if pts.len() < 3 || pts.len() > 200 {
                if std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some() {
                    eprintln!("exactify: a piece has {} points", pts.len());
                }
                return None;
            }
            for k in 0..pts.len() {
                let (p, q) = (pts[k], pts[(k + 1) % pts.len()]);
                curves.push(Curve::Line { start: [p.x, p.y, p.z], end: [q.x, q.y, q.z] });
            }
        }
        match solidcore_ops::sweep::planar_faces(&curves) {
            Ok(sheet) => sheets.push(sheet),
            Err(e) => {
                if std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some() {
                    eprintln!("exactify: a planar face was refused: {e}");
                }
                return None;
            }
        }
    }
    tri_geom::job::stage("sewing");
    let refs: Vec<&solidcore_ops::body::Body> = sheets.iter().collect();
    let sewn = match solidcore_ops::stitch::sew(&refs, 1e-5 * diag) {
        Ok(s) => s,
        Err(e) => {
            if std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some() {
                eprintln!("exactify: sewing failed: {e}");
            }
            return None;
        }
    };
    if std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some() {
        eprintln!("exactify: sewn closed {} open edges {:?}", sewn.closed, sewn.open_edges);
    }
    (sewn.closed && sewn.open_edges.is_empty()).then(|| Solid::new(sewn.body))
}

/// Whether the rebuilt solid is the legacy polysurface: points sampled on each lie on the other
/// (to the tessellation's accuracy). It does not depend on how the legacy faces are oriented,
/// which some old polysurfaces get wrong.
fn same_shape(legacy: &Brep, exact: &Brep, diag: f64) -> bool {
    tri_geom::job::stage("checking the shape");
    let ma = legacy.tessellate(16, 16);
    // the kernel's own mesh of the rebuilt solid: the face tessellation of curved trimmed faces can drop area
    let mb = crate::mesh::export_mesh(exact).unwrap_or_else(|| exact.tessellate(64, 64));
    let tol = 4e-3 * diag;
    let near = |from: &tri_geom::Mesh, to: &tri_geom::Mesh| {
        let step = (from.vertices.len() / 300).max(1);
        from.vertices.iter().step_by(step).all(|p| (0..to.triangle_count()).any(|k| {
            let (a, b, c) = to.triangle(k);
            point_triangle(*p, a, b, c) <= tol
        }))
    };
    // legacy tessellations can have gaps, so only the legacy faces' points must lie on the rebuilt
    // solid, and the two must fill the same box
    let on = near(&ma, &mb);
    // the boxes of the surfaces themselves, not of their control nets (which reach past a
    // periodic or trimmed surface)
    let mesh_box = |m: &tri_geom::Mesh| m.vertices.iter().fold((DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let ((la_min, la_max), (lb_min, lb_max)) = (mesh_box(&legacy.tessellate(64, 64)), mesh_box(&mb));
    let same_box = (la_min - lb_min).abs().max_element() <= tol && (la_max - lb_max).abs().max_element() <= tol;
    if std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some() {
        eprintln!("exactify: legacy points on the rebuilt solid {on}, same box {same_box} (tolerance {tol})");
    }
    on && same_box
}

/// The distance from `p` to the triangle `abc`.
fn point_triangle(p: DVec3, a: DVec3, b: DVec3, c: DVec3) -> f64 {
    let n = (b - a).cross(c - a);
    let nn = n.length_squared();
    if nn < 1e-300 {
        return f64::INFINITY;
    }
    let q = p - n * ((p - a).dot(n) / nn);
    let inside = |u: DVec3, v: DVec3, w: DVec3| (v - u).cross(q - u).dot(n) >= -1e-12 * nn.sqrt() * (w - u).length().max(1.0);
    if inside(a, b, c) && inside(b, c, a) && inside(c, a, b) {
        return (p - q).length();
    }
    let seg = |u: DVec3, v: DVec3| {
        let d = v - u;
        let t = ((p - u).dot(d) / d.length_squared().max(1e-300)).clamp(0.0, 1.0);
        (p - (u + d * t)).length()
    };
    seg(a, b).min(seg(b, c)).min(seg(c, a))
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
