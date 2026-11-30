//! Pipes along a straight or circular rail as exact solids: a cylinder, or a circle turned about
//! the arc's axis. A free-form rail has no exact pipe here.

use glam::DVec3;
use solidcore_ops::sweep::{revolve, Curve};
use tri_geom::NurbsCurve;

use crate::solid::{refused, KernelError, Solid};

/// The pipe of radius `radius` round `rail`, capped flat at both ends.
pub fn pipe_solid(rail: &NurbsCurve, radius: f64) -> Result<Solid, KernelError> {
    if rail.is_closed() || radius.is_nan() || radius <= 0.0 {
        return Err(refused("a pipe needs an open rail and a radius"));
    }
    let size = rail.bounding_box().diagonal().max(1e-9);
    let (t0, t1) = rail.domain();
    let pts: Vec<DVec3> = (0..=64).map(|i| rail.point_at(t0 + (t1 - t0) * i as f64 / 64.0)).collect();
    let (a, b) = (pts[0], pts[64]);
    let chord = b - a;
    if pts.iter().all(|p| (*p - a).cross(chord).length() <= 1e-7 * size * chord.length().max(1e-12)) {
        return Solid::cylinder(a, chord, radius, chord.length());
    }
    // an arc: all points on a circle about a centre, in one plane
    let m = pts[32];
    let (u, v) = (m - a, b - m);
    let Some(n) = u.cross(v).try_normalize() else { return free_rail(rail, radius) };
    let Ok(centre) = circumcentre(a, m, b) else { return free_rail(rail, radius) };
    let r = (a - centre).length();
    if pts.iter().any(|p| ((*p - centre).length() - r).abs() > 1e-6 * size || (*p - a).dot(n).abs() > 1e-6 * size) {
        return free_rail(rail, radius);
    }
    // the turn from start to end, counter-clockwise about `n` (n is chosen so that it is)
    let axis = if (a - centre).cross(m - centre).dot(n) >= 0.0 { n } else { -n };
    let mut total = 0.0;
    let mut prev = a - centre;
    let basis = axis.any_orthonormal_vector();
    let basis2 = axis.cross(basis);
    let ang = |d: DVec3| d.dot(basis2).atan2(d.dot(basis));
    for p in &pts[1..] {
        let d = *p - centre;
        let mut step = ang(d) - ang(prev);
        while step > std::f64::consts::PI {
            step -= std::f64::consts::TAU;
        }
        while step < -std::f64::consts::PI {
            step += std::f64::consts::TAU;
        }
        total += step;
        prev = d;
    }
    if total <= 1e-6 || total > std::f64::consts::TAU {
        return Err(refused("the rail turns the wrong way round its axis"));
    }
    // the pipe's section: a circle across the rail at its start
    let tangent = axis.cross(a - centre).try_normalize().ok_or_else(|| refused("the rail has no tangent"))?;
    let e = tangent.any_orthonormal_vector();
    let profile = [Curve::Arc { center: a.to_array(), axis: tangent.to_array(), reference: e.to_array(), radius, start: 0.0, end: std::f64::consts::TAU }];
    let body = revolve(&profile, centre.to_array(), axis.to_array(), total, true)?;
    Ok(Solid::new(body))
}

/// The point equidistant from `a`, `m` and `b` (in their plane).
fn circumcentre(a: DVec3, m: DVec3, b: DVec3) -> Result<DVec3, KernelError> {
    let (p, q) = (m - a, b - a);
    let n = p.cross(q);
    if n.length_squared() < 1e-24 {
        return Err(refused("the rail is straight"));
    }
    Ok(a + (q.cross(n) * p.length_squared() + n.cross(p) * q.length_squared()) / (2.0 * n.length_squared()))
}

/// A pipe along a free-form rail: the kernel's curve sweep of a circle, a solid whose wall is a
/// spline surface within the kernel's sweep tolerance.
fn free_rail(rail: &NurbsCurve, radius: f64) -> Result<Solid, KernelError> {
    use solidcore_ops::sweep::{sweep_placed, SweepFrame};
    let (t0, _) = rail.domain();
    let tangent = rail.tangent_at(t0).try_normalize().ok_or_else(|| refused("the rail has no tangent at its start"))?;
    let start = rail.start_point();
    let profile = [Curve::Arc { center: start.to_array(), axis: tangent.to_array(), reference: tangent.any_orthonormal_vector().to_array(), radius, start: 0.0, end: std::f64::consts::TAU }];
    let path = [Curve::Nurbs { degree: rail.degree, points: rail.control_points.iter().zip(&rail.weights).map(|(p, w)| [p.x, p.y, p.z, *w]).collect(), knots: rail.knots.clone() }];
    let (body, _, _) = sweep_placed(&profile, &path, SweepFrame::Follow, true)?;
    Ok(Solid::new(body))
}
