//! Exact solids from closed polysurfaces of any trimmed faces (planar, quadric or free-form):
//! the faces' surfaces are kept as they are, and their sampled trims become shared exact edges.
//!
//! Each face's trim loops are walked in 3D and every piece of them is paired with the piece of
//! another face's loop (or of the same face's loop across a seam) that runs along it. Where the
//! partner changes, or the boundary turns a corner, there is a vertex; vertices of all faces
//! that coincide are one, and a vertex that lies on a loop is a vertex of that loop too. Each
//! pair of pieces between the same vertices is one edge, on an exact curve: the surface's own
//! iso-curve where either face's piece runs along one, a line where the piece is straight, else
//! a cubic through its points. The faces, edges and vertices are put together by solidcore's
//! assembly (`solidcore_step::assembly`, as a STEP file's are), which takes each pcurve's closed
//! form where it has one, adds the seams of closed surfaces, raises each edge's tolerance to the
//! gap it has to its faces, orients the shell and puts the record in canonical order; the
//! pcurves with no closed form are the edge's points projected onto the face and interpolated
//! ([`FittedTrims`]). Surfaces are put on clamped knots first: the kernel takes a spline as
//! closed on itself only then.

use std::collections::HashMap;

use glam::{DVec2, DVec3};
use solidcore_ops::pcurve::{TrimFace, Trims};
use solidcore_record::brep::{Curve as RCurve, Curve2, Surface as RSurface};
use solidcore_step::assembly::{Assembly, Bound, Kind};
use tri_geom::{Brep, NurbsCurve, NurbsSurface};

use crate::solid::{refused, KernelError, Solid};

/// Most boundary points over all loops: past this the polysurface is refused (it would be slow).
const MAX_POINTS: usize = 200_000;
/// A boundary turns a corner (a vertex) where its direction turns by more than this (radians).
const CORNER: f64 = 0.45;

fn debug() -> bool {
    std::env::var_os("TRICERATOPS_BOOL_DEBUG").is_some()
}

/// One face's trim loop, densified: points in (u, v) and in 3D, closed (the last joins the first).
struct Lp {
    face: usize,
    uv: Vec<DVec2>,
    p: Vec<DVec3>,
    /// The point is one of the loop's own (not added by densifying or snapping).
    own: Vec<bool>,
}

impl Lp {
    fn n(&self) -> usize {
        self.p.len()
    }
}

/// A piece of a loop between two vertices.
struct Run {
    lp: usize,
    /// Point indices along the loop: `from` to `to` going forward (cyclic; `to` may be `from`
    /// for a whole loop).
    from: usize,
    to: usize,
    va: usize,
    vb: usize,
    partner: usize,
    pts: Vec<DVec3>,
    uvs: Vec<DVec2>,
}

/// An exact solid sewn from the polysurface's faces, or why not.
pub(crate) fn freeform(b: &Brep, diag: f64) -> Result<Solid, KernelError> {
    // surfaces on clamped knots: the kernel takes a spline whose end rows meet as closed only so
    let mut b = b.clone();
    for f in &mut b.faces {
        f.surface = clamped_surface(&f.surface).ok_or_else(|| refused("a face's surface could not be put on clamped knots"))?;
    }
    let b = &b;
    let step = diag / 200.0;
    let match_tol = 2e-3 * diag;
    let mut loops = densified(b, step)?;
    let labels = label(b, &loops, match_tol)?;
    let (runs, verts) = runs_of(&mut loops, labels, step, diag)?;
    let pairs = pair_runs(&runs, match_tol)?;
    assemble(b, &loops, &runs, &verts, &pairs, diag)
}

/// Every face's loops, outer counter-clockwise and holes clockwise in (u, v), with points added
/// so that no segment is longer than `step` in 3D.
fn densified(b: &Brep, step: f64) -> Result<Vec<Lp>, KernelError> {
    let mut out = Vec::new();
    let mut total = 0usize;
    for (fi, f) in b.faces.iter().enumerate() {
        let s = &f.surface;
        for (li, l) in f.effective_loops().into_iter().enumerate() {
            let mut l = l;
            while l.len() > 1 && (l[0] - l[l.len() - 1]).length() < 1e-14 {
                l.pop();
            }
            l.dedup_by(|a, b| (*a - *b).length() < 1e-14);
            if l.len() < 2 {
                return Err(refused("a face has a trim loop of no length"));
            }
            let area: f64 = (0..l.len()).map(|i| l[i].perp_dot(l[(i + 1) % l.len()])).sum::<f64>() * 0.5;
            if (li == 0) != (area > 0.0) {
                l.reverse();
            }
            let mut lp = Lp { face: fi, uv: Vec::new(), p: Vec::new(), own: Vec::new() };
            for i in 0..l.len() {
                let (a, c) = (l[i], l[(i + 1) % l.len()]);
                let probe: Vec<DVec3> = (0..=8).map(|k| s.point_at(a.x + (c.x - a.x) * k as f64 / 8.0, a.y + (c.y - a.y) * k as f64 / 8.0)).collect();
                let len: f64 = probe.windows(2).map(|w| (w[1] - w[0]).length()).sum();
                let n = ((len / step).ceil() as usize).clamp(1, 400);
                for k in 0..n {
                    let t = k as f64 / n as f64;
                    let uv = a + (c - a) * t;
                    lp.uv.push(uv);
                    lp.p.push(s.point_at(uv.x, uv.y));
                    lp.own.push(k == 0);
                }
            }
            total += lp.n();
            if total > MAX_POINTS {
                return Err(refused("the polysurface's trims are too long to rebuild"));
            }
            out.push(lp);
        }
    }
    Ok(out)
}

/// Segment `k` of a loop has no length in 3D (a collapsed side: a pole).
fn degenerate(lp: &Lp, k: usize, diag: f64) -> bool {
    let n = lp.n();
    (lp.p[(k + 1) % n] - lp.p[k]).length() < 1e-9 * diag
}

fn seg_distance(p: DVec3, a: DVec3, b: DVec3) -> (f64, f64) {
    let d = b - a;
    let l2 = d.length_squared();
    let t = if l2 < 1e-300 { 0.0 } else { ((p - a).dot(d) / l2).clamp(0.0, 1.0) };
    ((a + d * t - p).length(), t)
}

/// A uniform grid of loop segments for nearest-segment queries.
struct Grid {
    cell: f64,
    min: DVec3,
    cells: HashMap<(i64, i64, i64), Vec<(usize, usize)>>,
}

impl Grid {
    fn new(loops: &[Lp], cell: f64, reach: f64) -> Grid {
        let mut min = DVec3::splat(f64::INFINITY);
        for l in loops {
            for p in &l.p {
                min = min.min(*p);
            }
        }
        let mut g = Grid { cell, min, cells: HashMap::new() };
        for (li, l) in loops.iter().enumerate() {
            let n = l.n();
            for k in 0..n {
                let (a, b) = (l.p[k], l.p[(k + 1) % n]);
                let (lo, hi) = (a.min(b) - DVec3::splat(reach), a.max(b) + DVec3::splat(reach));
                let (c0, c1) = (g.key(lo), g.key(hi));
                for x in c0.0..=c1.0 {
                    for y in c0.1..=c1.1 {
                        for z in c0.2..=c1.2 {
                            g.cells.entry((x, y, z)).or_default().push((li, k));
                        }
                    }
                }
            }
        }
        g
    }

    fn key(&self, p: DVec3) -> (i64, i64, i64) {
        let q = (p - self.min) / self.cell;
        (q.x.floor() as i64, q.y.floor() as i64, q.z.floor() as i64)
    }

    fn near(&self, p: DVec3) -> &[(usize, usize)] {
        self.cells.get(&self.key(p)).map_or(&[], Vec::as_slice)
    }
}

/// Which loop each segment of each loop runs along (`None` for a collapsed segment).
fn label(b: &Brep, loops: &[Lp], tol: f64) -> Result<Vec<Vec<Option<usize>>>, KernelError> {
    let diag = b.bounding_box().diagonal().max(1e-9);
    let grid = Grid::new(loops, (tol * 4.0).max(diag / 400.0), tol);
    let mut out = Vec::with_capacity(loops.len());
    for (li, l) in loops.iter().enumerate() {
        let s = &b.faces[l.face].surface;
        let (u0, u1) = s.domain_u();
        let (v0, v1) = s.domain_v();
        let far_uv = 0.5 * (u1 - u0).min(v1 - v0);
        let n = l.n();
        let mut labels = Vec::with_capacity(n);
        for k in 0..n {
            if degenerate(l, k, diag) {
                labels.push(None);
                continue;
            }
            let (ua, ub) = (l.uv[k], l.uv[(k + 1) % n]);
            let um = (ua + ub) * 0.5;
            let m = s.point_at(um.x, um.y);
            let mut best: Option<(f64, usize)> = None;
            for &(lj, kj) in grid.near(m) {
                let o = &loops[lj];
                if degenerate(o, kj, diag) {
                    continue;
                }
                let (d, t) = seg_distance(m, o.p[kj], o.p[(kj + 1) % o.n()]);
                if d > tol || best.is_some_and(|(bd, _)| bd <= d) {
                    continue;
                }
                if lj == li {
                    // the same loop: only a far part of it in (u, v), across a seam
                    let gap = (k as i64 - kj as i64).rem_euclid(n as i64).min((kj as i64 - k as i64).rem_euclid(n as i64));
                    let q = o.uv[kj] + (o.uv[(kj + 1) % n] - o.uv[kj]) * t;
                    if gap <= 2 || (q - um).length() < far_uv {
                        continue;
                    }
                }
                best = Some((d, lj));
            }
            match best {
                Some((_, lj)) => labels.push(Some(lj)),
                None => {
                    if debug() {
                        eprintln!("freeform: face {} loop {li} segment {k} at {m:?} has no partner", l.face);
                    }
                    return Err(refused("the polysurface has an open edge: a trim of one face runs along no other face"));
                }
            }
        }
        // a lone segment between two of one partner is that partner's (a corner's rounding)
        for _ in 0..2 {
            for k in 0..n {
                let (p, q) = (labels[(k + n - 1) % n], labels[(k + 1) % n]);
                if p == q && labels[k] != p && p.is_some() && labels[k].is_some() {
                    labels[k] = p;
                }
            }
        }
        out.push(labels);
    }
    Ok(out)
}

/// The turn of the boundary at point `k` (radians).
fn turn(l: &Lp, k: usize, diag: f64) -> f64 {
    let n = l.n();
    let mut a = None;
    for j in 1..n {
        let d = l.p[k] - l.p[(k + n - j) % n];
        if d.length() > 1e-9 * diag {
            a = Some(d);
            break;
        }
    }
    let mut c = None;
    for j in 1..n {
        let d = l.p[(k + j) % n] - l.p[k];
        if d.length() > 1e-9 * diag {
            c = Some(d);
            break;
        }
    }
    match (a, c) {
        (Some(a), Some(c)) => a.angle_between(c),
        _ => 0.0,
    }
}

/// The vertices (3D points) and the runs between them on every loop. Loops get points inserted
/// where a vertex falls between two of their points.
fn runs_of(loops: &mut [Lp], mut labels: Vec<Vec<Option<usize>>>, step: f64, diag: f64) -> Result<(Vec<Run>, Vec<DVec3>), KernelError> {
    // boundaries: where the partner changes or the boundary turns a corner
    let mut cand: Vec<(usize, usize)> = Vec::new();
    for (li, l) in loops.iter().enumerate() {
        let n = l.n();
        for k in 0..n {
            let (p, q) = (labels[li][(k + n - 1) % n], labels[li][k]);
            if p != q || (q.is_some() && turn(l, k, diag) > CORNER) {
                cand.push((li, k));
            }
        }
    }
    // vertices: the boundaries that coincide, at the best placed point of each cluster
    let join = 0.6 * step;
    let mut parent: Vec<usize> = (0..cand.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for i in 0..cand.len() {
        for j in i + 1..cand.len() {
            let (a, c) = (loops[cand[i].0].p[cand[i].1], loops[cand[j].0].p[cand[j].1]);
            if (a - c).length() <= join {
                let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
                parent[ri.max(rj)] = ri.min(rj);
            }
        }
    }
    let mut cluster_of: HashMap<usize, usize> = HashMap::new();
    let mut verts: Vec<DVec3> = Vec::new();
    let mut best: Vec<(bool, f64)> = Vec::new();
    for (i, &(li, k)) in cand.iter().enumerate() {
        let r = root(&mut parent, i);
        let score = (loops[li].own[k], turn(&loops[li], k, diag));
        let v = *cluster_of.entry(r).or_insert_with(|| {
            verts.push(loops[li].p[k]);
            best.push(score);
            verts.len() - 1
        });
        if (score.0 && !best[v].0) || (score.0 == best[v].0 && score.1 > best[v].1) {
            verts[v] = loops[li].p[k];
            best[v] = score;
        }
    }
    // which vertices each loop's own boundaries are, and where
    let mut own_at: Vec<Vec<(usize, usize)>> = vec![Vec::new(); loops.len()];
    for i in 0..cand.len() {
        let r = root_of(&parent, i);
        own_at[cand[i].0].push((cand[i].1, cluster_of[&r]));
    }
    let foreign = (5e-4 * diag).min(join);
    // a loop with no vertex gets one at its first point
    for li in 0..loops.len() {
        if own_at[li].is_empty() && !verts.iter().any(|v| nearest_on(&loops[li], *v).0 <= foreign) {
            verts.push(loops[li].p[0]);
            own_at[li].push((0, verts.len() - 1));
        }
    }
    // every vertex on a loop is a point of the loop and a boundary of it
    let mut bounds: Vec<Vec<(usize, usize)>> = vec![Vec::new(); loops.len()];
    for li in 0..loops.len() {
        let n = loops[li].n();
        let l = &loops[li];
        // (segment, fraction along it, vertex)
        let mut inserts: Vec<(usize, f64, usize)> = Vec::new();
        let mut put = |k: usize, t: f64, vi: usize| inserts.push(if t > 1.0 - 1e-6 { ((k + 1) % n, 0.0, vi) } else if t < 1e-6 { (k, 0.0, vi) } else { (k, t, vi) });
        // its own vertices, each at the point of the loop nearest it around the boundary found
        for &(k, vi) in &own_at[li] {
            let mut best = (f64::INFINITY, k, 0.0);
            for j in 0..8 {
                let kk = (k + 8 * n + j - 4) % n;
                let (d, t) = seg_distance(verts[vi], l.p[kk], l.p[(kk + 1) % n]);
                if d < best.0 {
                    best = (d, kk, t);
                }
            }
            put(best.1, best.2, vi);
        }
        // other faces' vertices that lie on it, wherever they do
        for (vi, v) in verts.iter().enumerate() {
            if own_at[li].iter().any(|o| o.1 == vi) {
                continue;
            }
            let ds: Vec<(f64, f64)> = (0..n).map(|k| seg_distance(*v, l.p[k], l.p[(k + 1) % n])).collect();
            for k in 0..n {
                let (d, t) = ds[k];
                // a local nearest segment within reach
                if d <= foreign && d < ds[(k + n - 1) % n].0 && d <= ds[(k + 1) % n].0 {
                    put(k, t, vi);
                }
            }
        }
        inserts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        inserts.dedup_by(|a, b| a.0 == b.0 && (a.1 - b.1).abs() < 1e-9);
        let l = &mut loops[li];
        let mut uv = Vec::with_capacity(n + inserts.len());
        let mut p = Vec::with_capacity(n + inserts.len());
        let mut own = Vec::with_capacity(n + inserts.len());
        let mut lab = Vec::with_capacity(n + inserts.len());
        let mut at = 0;
        #[allow(clippy::needless_range_loop)] // the loop's points, their next ones and labels
        for k in 0..n {
            let (a, c) = (l.uv[k], l.uv[(k + 1) % n]);
            uv.push(a);
            p.push(l.p[k]);
            own.push(l.own[k]);
            lab.push(labels[li][k]);
            while at < inserts.len() && inserts[at].0 == k {
                let (_, t, vi) = inserts[at];
                at += 1;
                if t == 0.0 {
                    let last = p.len() - 1;
                    p[last] = verts[vi];
                    bounds[li].push((last, vi));
                } else {
                    bounds[li].push((p.len(), vi));
                    uv.push(a + (c - a) * t);
                    p.push(verts[vi]);
                    own.push(false);
                    lab.push(labels[li][k]);
                }
            }
        }
        l.uv = uv;
        l.p = p;
        l.own = own;
        labels[li] = lab;
    }
    // the runs between a loop's vertices
    let mut runs = Vec::new();
    for (li, l) in loops.iter().enumerate() {
        let bs = &bounds[li];
        if bs.is_empty() {
            return Err(refused("a trim loop has no vertex"));
        }
        let n = l.n();
        for i in 0..bs.len() {
            let (from, va) = bs[i];
            let (to, vb) = bs[(i + 1) % bs.len()];
            let len = if bs.len() == 1 { n } else { (to + n - from) % n };
            let mut count: HashMap<Option<usize>, usize> = HashMap::new();
            for j in 0..len {
                *count.entry(labels[li][(from + j) % n]).or_default() += 1;
            }
            let partner = count.into_iter().max_by_key(|(lab, c)| (*c, lab.is_some())).and_then(|(lab, _)| lab);
            let Some(partner) = partner else { continue }; // a collapsed side: no edge
            let pts: Vec<DVec3> = (0..=len).map(|j| l.p[(from + j) % n]).collect();
            let uvs: Vec<DVec2> = (0..=len).map(|j| l.uv[(from + j) % n]).collect();
            runs.push(Run { lp: li, from, to, va, vb, partner, pts, uvs });
        }
    }
    if debug() {
        for (i, r) in runs.iter().enumerate() {
            eprintln!("freeform: run {i}: loop {} (face {}) {}..{} of {}, vertices {} {}, partner {}", r.lp, loops[r.lp].face, r.from, r.to, loops[r.lp].n(), r.va, r.vb, r.partner);
        }
        for (i, v) in verts.iter().enumerate() {
            eprintln!("freeform: vertex {i} at {v:?}");
        }
    }
    Ok((runs, verts))
}

fn root_of(parent: &[usize], mut i: usize) -> usize {
    while parent[i] != i {
        i = parent[i];
    }
    i
}

/// The distance from `v` to the loop, the segment and the fraction along it.
fn nearest_on(l: &Lp, v: DVec3) -> (f64, usize, f64) {
    let n = l.n();
    let mut best = (f64::INFINITY, 0, 0.0);
    for k in 0..n {
        let (d, t) = seg_distance(v, l.p[k], l.p[(k + 1) % n]);
        if d < best.0 {
            best = (d, k, t);
        }
    }
    best
}

/// The distance from `p` to a polyline.
fn to_polyline(p: DVec3, pts: &[DVec3]) -> f64 {
    pts.windows(2).map(|w| seg_distance(p, w[0], w[1]).0).fold(f64::INFINITY, f64::min)
}

/// Each run with the run of its partner loop that runs along it: the index pairs.
fn pair_runs(runs: &[Run], tol: f64) -> Result<Vec<(usize, usize)>, KernelError> {
    let mut taken = vec![false; runs.len()];
    let mut pairs = Vec::new();
    for i in 0..runs.len() {
        if taken[i] {
            continue;
        }
        let r = &runs[i];
        let mid = r.pts[r.pts.len() / 2];
        let mut best: Option<(f64, usize)> = None;
        for j in 0..runs.len() {
            if j == i || taken[j] {
                continue;
            }
            let o = &runs[j];
            if o.lp != r.partner || o.partner != r.lp {
                continue;
            }
            if !((o.va == r.va && o.vb == r.vb) || (o.va == r.vb && o.vb == r.va)) {
                continue;
            }
            let d = to_polyline(mid, &o.pts).max(to_polyline(o.pts[o.pts.len() / 2], &r.pts));
            if d <= tol && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, j));
            }
        }
        let Some((_, j)) = best else {
            if debug() {
                eprintln!("freeform: run {i} of loop {} ({} to {}, vertices {} {}, partner {}) is unpaired", r.lp, r.from, r.to, r.va, r.vb, r.partner);
            }
            return Err(refused("the faces' trims do not pair up into edges"));
        };
        taken[i] = true;
        taken[j] = true;
        pairs.push((i, j));
    }
    Ok(pairs)
}

/// `c` on clamped knots over its domain, the same curve.
fn clamped_curve(c: &NurbsCurve) -> Option<NurbsCurve> {
    let p = c.degree;
    let n = c.control_points.len();
    let (a, b) = (c.knots[p], c.knots[n]);
    let mult = |k: &[f64], t: f64| k.iter().filter(|x| (**x - t).abs() < 1e-12).count();
    if c.knots[..=p].iter().all(|k| *k == a) && c.knots[n..].iter().all(|k| *k == b) {
        return Some(c.clone());
    }
    let mut d = c.clone();
    let ma = mult(&d.knots, a);
    d.insert_knot(a, p.saturating_sub(ma));
    let mb = mult(&d.knots, b);
    d.insert_knot(b, p.saturating_sub(mb));
    let k = &d.knots;
    let s = k.iter().position(|x| (*x - a).abs() < 1e-12)?;
    let e = k.iter().rposition(|x| (*x - b).abs() < 1e-12)?;
    if s == 0 || e + 1 < p || e - p + 1 < s {
        return None;
    }
    let mut knots = vec![a];
    knots.extend(k[s..=e].iter().map(|x| if (*x - a).abs() < 1e-12 { a } else if (*x - b).abs() < 1e-12 { b } else { *x }));
    knots.push(b);
    let cps = d.control_points[s - 1..=e - p].to_vec();
    let ws = d.weights[s - 1..=e - p].to_vec();
    let out = NurbsCurve::new(p, cps, ws, knots).ok()?;
    let size = c.bounding_box().diagonal().max(1e-9);
    (0..=8).all(|i| {
        let t = a + (b - a) * i as f64 / 8.0;
        (out.point_at(t) - c.point_at(t)).length() <= 1e-9 * size
    })
    .then_some(out)
}

/// `s` on clamped knots over its domain in both directions, the same surface.
fn clamped_surface(s: &NurbsSurface) -> Option<NurbsSurface> {
    let mut s = s.clone();
    for dir in 0..2 {
        let (cu, cv) = (s.count_u, s.count_v);
        let (count, other) = if dir == 0 { (cu, cv) } else { (cv, cu) };
        let (degree, knots) = if dir == 0 { (s.degree_u, s.knots_u.clone()) } else { (s.degree_v, s.knots_v.clone()) };
        let idx = |i: usize, j: usize| if dir == 0 { i * cv + j } else { j * cv + i };
        let mut rows = Vec::with_capacity(other);
        for j in 0..other {
            let c = NurbsCurve::new(degree, (0..count).map(|i| s.control_points[idx(i, j)]).collect(), (0..count).map(|i| s.weights[idx(i, j)]).collect(), knots.clone()).ok()?;
            rows.push(clamped_curve(&c)?);
        }
        let m = rows[0].control_points.len();
        let new_knots = rows[0].knots.clone();
        let (ncu, ncv) = if dir == 0 { (m, cv) } else { (cu, m) };
        let mut cps = vec![DVec3::ZERO; ncu * ncv];
        let mut ws = vec![1.0; ncu * ncv];
        for (j, r) in rows.iter().enumerate() {
            for i in 0..m {
                let at = if dir == 0 { i * ncv + j } else { j * ncv + i };
                cps[at] = r.control_points[i];
                ws[at] = r.weights[i];
            }
        }
        let (ku, kv) = if dir == 0 { (new_knots, s.knots_v.clone()) } else { (s.knots_u.clone(), new_knots) };
        s = NurbsSurface::new(s.degree_u, s.degree_v, ncu, ncv, cps, ws, ku, kv).ok()?;
    }
    Some(s)
}

/// The record curve of a NURBS curve.
fn record_curve(c: &NurbsCurve) -> RCurve {
    if c.weights.iter().all(|w| (*w - 1.0).abs() < 1e-15) {
        RCurve::Spline { knots: c.knots.clone(), points: c.control_points.iter().map(|p| p.to_array()).collect() }
    } else {
        RCurve::RationalSpline { knots: c.knots.clone(), homogeneous: c.control_points.iter().zip(&c.weights).map(|(p, w)| [p.x * w, p.y * w, p.z * w, *w]).collect() }
    }
}

/// The record surface of a face's NURBS surface: a plane where it is a flat parallelogram (its
/// parameters kept), else the spline.
fn record_surface(s: &NurbsSurface, diag: f64) -> RSurface {
    if s.degree_u == 1 && s.degree_v == 1 && s.count_u == 2 && s.count_v == 2 && s.weights.iter().all(|w| (*w - 1.0).abs() < 1e-15) {
        let c = &s.control_points;
        // points[i][j], i along u
        let (p00, p01, p10, p11) = (c[0], c[1], c[2], c[3]);
        if ((p11 - p10) - (p01 - p00)).length() <= 1e-12 * diag {
            let (u0, u1) = (s.knots_u[1], s.knots_u[2]);
            let (v0, v1) = (s.knots_v[1], s.knots_v[2]);
            if u1 > u0 && v1 > v0 {
                let ua = (p10 - p00) / (u1 - u0);
                let va = (p01 - p00) / (v1 - v0);
                // the kernel's plane takes square axes only
                if ua.cross(va).length() > 1e-12 * ua.length() * va.length() && ua.dot(va).abs() <= 1e-12 * ua.length() * va.length() {
                    let o = p00 - ua * u0 - va * v0;
                    return RSurface::Plane { origin: o.to_array(), u_axis: ua.to_array(), v_axis: va.to_array() };
                }
            }
        }
    }
    let (cu, cv) = (s.count_u, s.count_v);
    if s.weights.iter().all(|w| (*w - 1.0).abs() < 1e-15) {
        RSurface::Spline { u_knots: s.knots_u.clone(), v_knots: s.knots_v.clone(), points: (0..cu).map(|i| (0..cv).map(|j| s.control_points[i * cv + j].to_array()).collect()).collect() }
    } else {
        RSurface::RationalSpline {
            u_knots: s.knots_u.clone(),
            v_knots: s.knots_v.clone(),
            homogeneous: (0..cu)
                .map(|i| {
                    (0..cv)
                        .map(|j| {
                            let (p, w) = (s.control_points[i * cv + j], s.weights[i * cv + j]);
                            [p.x * w, p.y * w, p.z * w, w]
                        })
                        .collect()
                })
                .collect(),
        }
    }
}

/// An edge's curve: the record curve, its interval, and points along it from the interval's
/// start to its end (to tell which way a use runs along it).
struct EdgeCurve {
    curve: RCurve,
    interval: [f64; 2],
    /// The run's start vertex is at the interval's start.
    with_run: bool,
    samples: Vec<DVec3>,
}

/// The run runs along an iso-curve of its face: (true for constant u, the constant).
fn iso_of(s: &NurbsSurface, uvs: &[DVec2]) -> Option<(bool, f64)> {
    let (u0, u1) = s.domain_u();
    let (v0, v1) = s.domain_v();
    let first = uvs[0];
    if uvs.iter().all(|q| (q.x - first.x).abs() <= 1e-9 * (u1 - u0)) && (uvs[uvs.len() - 1].y - first.y).abs() > 1e-9 * (v1 - v0) {
        return Some((true, first.x));
    }
    if uvs.iter().all(|q| (q.y - first.y).abs() <= 1e-9 * (v1 - v0)) && (uvs[uvs.len() - 1].x - first.x).abs() > 1e-9 * (u1 - u0) {
        return Some((false, first.y));
    }
    None
}

fn edge_curve(b: &Brep, loops: &[Lp], r: &Run, o: &Run, verts: &[DVec3], diag: f64) -> Result<EdgeCurve, KernelError> {
    let (pa, pb) = (verts[r.va], verts[r.vb]);
    // an iso-curve of either face
    for run in [r, o] {
        let s = &b.faces[loops[run.lp].face].surface;
        let Some((const_u, c)) = iso_of(s, &run.uvs) else { continue };
        let iso = if const_u { s.isocurve_u(c) } else { s.isocurve_v(c) };
        let (t_start, t_end) = if const_u { (run.uvs[0].y, run.uvs[run.uvs.len() - 1].y) } else { (run.uvs[0].x, run.uvs[run.uvs.len() - 1].x) };
        let (lo, hi) = (t_start.min(t_end), t_start.max(t_end));
        if hi - lo <= 0.0 {
            continue;
        }
        let samples: Vec<DVec3> = (0..=16).map(|k| iso.point_at(lo + (hi - lo) * k as f64 / 16.0)).collect();
        // the run whose iso-curve this is may run either way relative to `r`
        let start_vertex = if run.va == r.va && run.vb == r.vb && r.va != r.vb {
            if t_start < t_end { r.va } else { r.vb }
        } else if r.va != r.vb {
            // `run` is `o`, running the other way round its vertices
            let run_start = run.va;
            if t_start < t_end { run_start } else if run_start == r.va { r.vb } else { r.va }
        } else {
            r.va
        };
        let with_run = if r.va != r.vb { start_vertex == r.va } else { along(&samples, &r.pts) };
        if debug() {
            eprintln!("freeform: edge along an iso-curve ({} = {c})", if const_u { "u" } else { "v" });
        }
        return Ok(EdgeCurve { curve: record_curve(&iso), interval: [lo, hi], with_run, samples });
    }
    // a straight edge
    let chord = pb - pa;
    if r.va != r.vb && chord.length() > 1e-9 * diag && r.pts.iter().all(|p| (*p - pa).cross(chord).length() <= 1e-9 * diag * chord.length()) {
        let samples = (0..=16).map(|k| pa + chord * (k as f64 / 16.0)).collect();
        return Ok(EdgeCurve { curve: RCurve::Line { start: pa.to_array(), end: pb.to_array() }, interval: [0.0, 1.0], with_run: true, samples });
    }
    // a cubic through the run's points, its ends on the vertices
    let src = if o.pts.len() > r.pts.len() * 2 { reversed_if(o, r) } else { r.pts.clone() };
    let mut pts: Vec<DVec3> = Vec::new();
    let want = 48usize;
    let stride = ((src.len() - 1) as f64 / want as f64).max(1.0);
    let mut x: f64 = 0.0;
    while (x.round() as usize) < src.len() - 1 {
        pts.push(src[x.round() as usize]);
        x += stride;
    }
    pts.push(src[src.len() - 1]);
    pts[0] = pa;
    let last = pts.len() - 1;
    pts[last] = pb;
    pts.dedup_by(|a, b| (*a - *b).length() < 1e-9 * diag);
    if pts.len() < 2 {
        return Err(refused("an edge of no length"));
    }
    let curve = NurbsCurve::interpolate(&pts, 3).map_err(|e| refused(&e.to_string()))?;
    let (t0, t1) = curve.domain();
    let samples = (0..=16).map(|k| curve.point_at(t0 + (t1 - t0) * k as f64 / 16.0)).collect();
    Ok(EdgeCurve { curve: record_curve(&curve), interval: [t0, t1], with_run: true, samples })
}

/// `o`'s points running as `r` runs.
fn reversed_if(o: &Run, r: &Run) -> Vec<DVec3> {
    let mut pts = o.pts.clone();
    let forward = if r.va != r.vb { o.va == r.va } else { along(&o.pts, &r.pts) };
    if !forward {
        pts.reverse();
    }
    pts
}

/// Whether polyline `run` runs the way `curve` (points from its start to its end) does: its
/// point a quarter of the way along lies nearer the curve's first half than its second.
fn along(curve: &[DVec3], run: &[DVec3]) -> bool {
    let q = run[run.len() / 4];
    let n = curve.len();
    let d1 = to_polyline(q, &curve[..=n / 2]);
    let d2 = to_polyline(q, &curve[n / 2..]);
    d1 <= d2
}

/// The pcurves of the uses that have no closed form: each edge's points projected onto the
/// face's surface and interpolated on the edge's own parameter (the assembly then measures how
/// far the lifted pcurve lies from the edge and gives the edge that tolerance).
struct FittedTrims;

/// A point of a record curve.
fn curve_eval(c: &RCurve) -> Option<Box<dyn Fn(f64) -> DVec3>> {
    match c {
        RCurve::Line { start, end } => {
            let (a, b) = (DVec3::from_array(*start), DVec3::from_array(*end));
            Some(Box::new(move |t| a + (b - a) * t))
        }
        RCurve::Circle { frame, radius } => {
            let (o, x, y, r) = (DVec3::from_array(frame.origin), DVec3::from_array(frame.x_axis), DVec3::from_array(frame.y_axis), *radius);
            Some(Box::new(move |t| o + (x * t.cos() + y * t.sin()) * r))
        }
        RCurve::Spline { knots, points } => {
            let degree = knots.len().checked_sub(points.len() + 1)?;
            let c = NurbsCurve::new(degree, points.iter().map(|p| DVec3::from_array(*p)).collect(), vec![1.0; points.len()], knots.clone()).ok()?;
            Some(Box::new(move |t| c.point_at(t)))
        }
        RCurve::RationalSpline { knots, homogeneous } => {
            let degree = knots.len().checked_sub(homogeneous.len() + 1)?;
            let c = NurbsCurve::new(degree, homogeneous.iter().map(|h| DVec3::new(h[0], h[1], h[2]) / h[3]).collect(), homogeneous.iter().map(|h| h[3]).collect(), knots.clone()).ok()?;
            Some(Box::new(move |t| c.point_at(t)))
        }
        _ => None,
    }
}

/// A point's (u, v) on a surface, from a nearby (u, v) when there is one.
type Projector = Box<dyn Fn(DVec3, Option<DVec2>) -> DVec2>;

/// The surface's [`Projector`] (exact on a plane, else the closest point) and its periods in u and v (where it closes on itself).
fn projector(s: &RSurface, domain: [[f64; 2]; 2]) -> Option<(Projector, [Option<f64>; 2])> {
    let plane = |o: DVec3, ua: DVec3, va: DVec3| -> Projector {
        // solve o + u ua + v va = p in the plane (least squares)
        let (a, b, c) = (ua.dot(ua), ua.dot(va), va.dot(va));
        let det = a * c - b * b;
        Box::new(move |p, _| {
            let d = p - o;
            let (x, y) = (d.dot(ua), d.dot(va));
            DVec2::new((c * x - b * y) / det, (a * y - b * x) / det)
        })
    };
    match s {
        RSurface::Plane { origin, u_axis, v_axis } => Some((plane(DVec3::from_array(*origin), DVec3::from_array(*u_axis), DVec3::from_array(*v_axis)), [None, None])),
        RSurface::PlaneThrough { origin, u_point, v_point } => {
            let o = DVec3::from_array(*origin);
            Some((plane(o, DVec3::from_array(*u_point) - o, DVec3::from_array(*v_point) - o), [None, None]))
        }
        _ => {
            let n = crate::faces::nurbs_surface(s, domain).ok()?;
            let (u0, u1) = n.domain_u();
            let (v0, v1) = n.domain_v();
            let size = n.bounding_box().diagonal().max(1e-9);
            let closed_u = (0..=4).all(|k| {
                let v = v0 + (v1 - v0) * k as f64 / 4.0;
                (n.point_at(u0, v) - n.point_at(u1, v)).length() <= 1e-9 * size
            });
            let closed_v = (0..=4).all(|k| {
                let u = u0 + (u1 - u0) * k as f64 / 4.0;
                (n.point_at(u, v0) - n.point_at(u, v1)).length() <= 1e-9 * size
            });
            let periods = [closed_u.then_some(u1 - u0), closed_v.then_some(v1 - v0)];
            Some((
                Box::new(move |p, near| {
                    let (u, v) = match near {
                        Some(q) => {
                            let (u, v) = n.closest_uv_from(p, q.x, q.y);
                            // a start next to the answer can stall: the global search decides
                            if (n.point_at(u, v) - p).length() > 1e-7 * size {
                                let (gu, gv) = n.closest_uv(p);
                                if (n.point_at(gu, gv) - p).length() < (n.point_at(u, v) - p).length() { (gu, gv) } else { (u, v) }
                            } else {
                                (u, v)
                            }
                        }
                        None => n.closest_uv(p),
                    };
                    DVec2::new(u, v)
                }),
                periods,
            ))
        }
    }
}

impl Trims for FittedTrims {
    fn trims(&self, face: &TrimFace<'_>) -> Result<Vec<Vec<Curve2>>, String> {
        let surface = face.nurbs.unwrap_or(face.surface);
        let (project, periods) = projector(surface, face.domain).ok_or("a face surface the fit does not take")?;
        let mut out = Vec::with_capacity(face.loops.len());
        for l in &face.loops {
            let mut pcs = Vec::with_capacity(l.len());
            // the loop's (u, v) so far: each pcurve starts next to where the one before ended
            let mut last: Option<DVec2> = None;
            for u in l {
                if let Some(pc) = &u.pcurve {
                    pcs.push(pc.clone());
                    if let Some([x, y]) = pc.interval().and_then(|[a, b]| solidcore_ops::pcurve::eval(pc, if u.forward { b } else { a })) {
                        last = Some(DVec2::new(x, y));
                    }
                    continue;
                }
                let e = face.edges.get(u.edge as usize).ok_or("an edge past the face's list")?;
                let eval = curve_eval(e.nurbs.unwrap_or(e.curve)).ok_or("an edge curve the fit does not take")?;
                let [t0, t1] = e.interval;
                const N: usize = 64;
                let ts: Vec<f64> = (0..=N).map(|k| t0 + (t1 - t0) * k as f64 / N as f64).collect();
                // walk the way the loop runs, so the start is next to the loop's last point
                let order: Vec<usize> = if u.forward { (0..=N).collect() } else { (0..=N).rev().collect() };
                let mut uv = vec![DVec2::ZERO; N + 1];
                let mut prev = last;
                for &k in &order {
                    let mut q = project(eval(ts[k]), prev);
                    // follow a closed direction across its seam instead of jumping back
                    if let Some(pr) = prev {
                        for (d, per) in periods.iter().enumerate() {
                            if let Some(per) = per {
                                let (c, pc) = if d == 0 { (&mut q.x, pr.x) } else { (&mut q.y, pr.y) };
                                while *c - pc > 0.5 * per {
                                    *c -= per;
                                }
                                while pc - *c > 0.5 * per {
                                    *c += per;
                                }
                            }
                        }
                    }
                    uv[k] = q;
                    prev = Some(q);
                }
                last = prev;
                let pts: Vec<DVec3> = uv.iter().map(|q| DVec3::new(q.x, q.y, 0.0)).collect();
                let params: Vec<f64> = (0..=N).map(|k| k as f64 / N as f64).collect();
                let c = NurbsCurve::interpolate_params(&pts, 3, &params).map_err(|e| e.to_string())?;
                let knots = c.knots.iter().map(|k| t0 + (t1 - t0) * k).collect();
                pcs.push(Curve2::Spline { knots, points: c.control_points.iter().map(|p| [p.x, p.y]).collect() });
            }
            out.push(pcs);
        }
        Ok(out)
    }
}

fn assemble(b: &Brep, loops: &[Lp], runs: &[Run], verts: &[DVec3], pairs: &[(usize, usize)], diag: f64) -> Result<Solid, KernelError> {
    let tol = (1e-6 * diag).clamp(1e-7, 1e-4);
    let trims = FittedTrims;
    let mut asm = Assembly::new(tol, Some(&trims));
    let bad = |e: String| refused(&format!("the solid kernel could not assemble the faces: {e}"));
    let mut vid = Vec::with_capacity(verts.len());
    for v in verts {
        vid.push(asm.add_vertex(v.to_array()).map_err(bad)?);
    }
    // each run's edge and whether the run goes along it
    let mut use_of: Vec<Option<(u32, bool)>> = vec![None; runs.len()];
    for (pi, &(i, j)) in pairs.iter().enumerate() {
        let (r, o) = (&runs[i], &runs[j]);
        if r.lp == o.lp {
            // a seam of a closed surface: left out, the assembly puts the surface's own seam in
            continue;
        }
        let ec = edge_curve(b, loops, r, o, verts, diag)?;
        let (start, end) = if ec.with_run { (r.va, r.vb) } else { (r.vb, r.va) };
        let (e, as_given) = asm.add_edge(pi as u64, ec.curve, ec.interval, [vid[start], vid[end]]).map_err(bad)?;
        // the edge's start vertex
        let es = if as_given { start } else { end };
        let ee = if as_given { end } else { start };
        for k in [i, j] {
            let run = &runs[k];
            let fwd = if es != ee { run.va == es } else { along(&ec.samples, &run.pts) };
            use_of[k] = Some((e, fwd));
        }
    }
    // faces: their loops' uses in order
    let mut by_loop: Vec<Vec<usize>> = vec![Vec::new(); loops.len()];
    for (k, r) in runs.iter().enumerate() {
        by_loop[r.lp].push(k);
    }
    let mut faces = Vec::new();
    for (fi, f) in b.faces.iter().enumerate() {
        let mut bounds = Vec::new();
        for (li, l) in loops.iter().enumerate() {
            if l.face != fi {
                continue;
            }
            let mut ks = by_loop[li].clone();
            ks.sort_by_key(|k| runs[*k].from);
            // the loop cut at its seams: each piece between them closes on itself
            let cut = ks.iter().position(|k| use_of[*k].is_none()).unwrap_or(0);
            ks.rotate_left(cut);
            let mut piece: Vec<usize> = Vec::new();
            let mut pieces: Vec<Vec<usize>> = Vec::new();
            for &k in &ks {
                if use_of[k].is_none() {
                    if !piece.is_empty() {
                        pieces.push(std::mem::take(&mut piece));
                    }
                } else {
                    piece.push(k);
                }
            }
            if !piece.is_empty() {
                pieces.push(piece);
            }
            if pieces.is_empty() {
                return Err(refused("a trim loop has no edge"));
            }
            for piece in pieces {
                if runs[piece[0]].va != runs[piece[piece.len() - 1]].vb {
                    return Err(refused("a face crosses its surface's seam in a way the kernel cannot rebuild"));
                }
                bounds.push(Bound::Edges(piece.iter().map(|k| use_of[*k].unwrap_or((0, true))).collect()));
            }
        }
        let outer = (bounds.len() == 1 || f.loops.len() > 1).then_some(0);
        let surface = record_surface(&f.surface, diag);
        faces.push(asm.add_face(fi as u64, surface, bounds, outer, true).map_err(bad)?);
    }
    let shell: Vec<(u32, bool)> = faces.iter().map(|f| (*f, true)).collect();
    let made = asm.finish(0, "exactify".into(), vec![shell], Kind::Solid).map_err(bad)?;
    if debug() {
        eprintln!("freeform: assembled, notes {:?}", made.notes);
    }
    let mut record = made.brep;
    let body = |r: &solidcore_record::brep::Brep| -> Result<Solid, KernelError> {
        let (body, _) = solidcore_ops::body::Body::from_record(r, true).or_else(|_| solidcore_ops::body::Body::from_record(r, false)).map_err(KernelError::from)?;
        Ok(Solid::new(body))
    };
    let mut solid = body(&record)?;
    if solid.volume()? < 0.0 {
        for s in &mut record.shells {
            if let solidcore_record::brep::Shell::Faces { faces, .. } = s {
                for f in faces {
                    f.forward = !f.forward;
                }
            }
        }
        record = record.canonical().map_err(|e| refused(&e.to_string()))?.brep;
        solid = body(&record)?;
    }
    Ok(solid)
}
