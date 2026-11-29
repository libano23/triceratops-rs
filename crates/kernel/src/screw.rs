//! Threads and other helical sweeps as exact solids: a closed profile swept along a helix is the
//! kernel's screw sweep, whose walls are exact screw surfaces and whose Booleans stay on the kernel.

use glam::{DVec2, DVec3};
use solidcore_ops::sweep::{screw_sweep, Curve};
use tri_geom::NurbsCurve;

use crate::solid::{refused, KernelError, Solid};

/// A circular helix: the axis through `origin` along `axis`, `pitch` of rise per turn (negative
/// for a left-handed one), `turns` turns from the curve's start, at `radius`.
#[derive(Clone, Copy, Debug)]
pub struct Helix {
    pub origin: DVec3,
    pub axis: DVec3,
    pub pitch: f64,
    pub turns: f64,
    pub radius: f64,
}

/// The helix a curve follows, if it follows one.
pub fn fit_helix(path: &NurbsCurve) -> Option<Helix> {
    if path.is_closed() {
        return None;
    }
    let n = 400;
    let (t0, t1) = path.domain();
    let pts: Vec<DVec3> = (0..=n).map(|i| path.point_at(t0 + (t1 - t0) * i as f64 / n as f64)).collect();
    let size = path.bounding_box().diagonal().max(1e-9);
    // the axis: the vector area of the polygon, then refined by minimising the roundness error
    let mut area = DVec3::ZERO;
    for w in pts.windows(2) {
        area += w[0].cross(w[1]);
    }
    area += pts[n].cross(pts[0]);
    let mut axis = area.try_normalize()?;
    let mut best = roundness(&pts, axis)?;
    let mut step = 0.1;
    let basis = |a: DVec3| {
        let e = a.any_orthonormal_vector();
        (e, a.cross(e))
    };
    for _ in 0..60 {
        let (e, f) = basis(axis);
        let mut improved = false;
        for d in [e * step, -e * step, f * step, -f * step] {
            let cand = (axis + d).normalize();
            if let Some(err) = roundness(&pts, cand) {
                if err < best {
                    best = err;
                    axis = cand;
                    improved = true;
                }
            }
        }
        if !improved {
            step *= 0.5;
            if step < 1e-9 {
                break;
            }
        }
    }
    let (centre, radius, err) = circle_in_plane(&pts, axis)?;
    if err > 2e-4 * radius.max(size * 0.01) || radius < 1e-9 {
        return None;
    }
    // rise against the unwrapped angle: a line for a helix
    let (e, f) = basis(axis);
    let mut angle = 0.0;
    let mut prev = f64::NAN;
    let (mut sa, mut sh, mut saa, mut sah) = (0.0, 0.0, 0.0, 0.0);
    let mut samples = Vec::with_capacity(pts.len());
    for p in &pts {
        let d = *p - centre;
        let th = d.dot(f).atan2(d.dot(e));
        if prev.is_nan() {
            angle = th;
        } else {
            let mut dth = th - prev;
            while dth > std::f64::consts::PI {
                dth -= std::f64::consts::TAU;
            }
            while dth < -std::f64::consts::PI {
                dth += std::f64::consts::TAU;
            }
            angle += dth;
        }
        prev = th;
        samples.push((angle, d.dot(axis)));
    }
    let m = samples.len() as f64;
    for (a, h) in &samples {
        sa += a;
        sh += h;
        saa += a * a;
        sah += a * h;
    }
    let denom = m * saa - sa * sa;
    if denom.abs() < 1e-12 {
        return None;
    }
    let slope = (m * sah - sa * sh) / denom;
    let icept = (sh - slope * sa) / m;
    let worst = samples.iter().map(|(a, h)| (h - (slope * a + icept)).abs()).fold(0.0, f64::max);
    if worst > 2e-4 * size || slope.abs() < 1e-9 {
        return None;
    }
    let total_angle = samples[samples.len() - 1].0 - samples[0].0;
    let start = centre + axis * (slope * samples[0].0 + icept);
    // turning against the axis: the same helix, seen along the opposite axis, turns the other way round
    let axis = if total_angle < 0.0 { -axis } else { axis };
    Some(Helix { origin: start, axis, pitch: slope * std::f64::consts::TAU, turns: total_angle.abs() / std::f64::consts::TAU, radius })
}

/// The root-mean-square distance of the points' projections from their best-fit circle, about an axis.
fn roundness(pts: &[DVec3], axis: DVec3) -> Option<f64> {
    circle_in_plane(pts, axis).map(|(_, _, e)| e)
}

/// Best circle (Kåsa) through the points projected onto the plane across `axis`: (centre, radius,
/// worst deviation).
fn circle_in_plane(pts: &[DVec3], axis: DVec3) -> Option<(DVec3, f64, f64)> {
    let e = axis.any_orthonormal_vector();
    let f = axis.cross(e);
    let q: Vec<DVec2> = pts.iter().map(|p| DVec2::new(p.dot(e), p.dot(f))).collect();
    let m = q.len() as f64;
    let (mx, my) = (q.iter().map(|p| p.x).sum::<f64>() / m, q.iter().map(|p| p.y).sum::<f64>() / m);
    let (mut suu, mut svv, mut suv, mut suuu, mut svvv, mut suvv, mut svuu) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in &q {
        let (u, v) = (p.x - mx, p.y - my);
        suu += u * u;
        svv += v * v;
        suv += u * v;
        suuu += u * u * u;
        svvv += v * v * v;
        suvv += u * v * v;
        svuu += v * u * u;
    }
    let det = suu * svv - suv * suv;
    if det.abs() < 1e-18 {
        return None;
    }
    let (uc, vc) = ((suuu + suvv) * svv - (svvv + svuu) * suv, (svvv + svuu) * suu - (suuu + suvv) * suv);
    let (uc, vc) = (uc / (2.0 * det), vc / (2.0 * det));
    let radius = (uc * uc + vc * vc + (suu + svv) / m).sqrt();
    let cx = DVec2::new(mx + uc, my + vc);
    let worst = q.iter().map(|p| ((*p - cx).length() - radius).abs()).fold(0.0, f64::max);
    // the centre in space: on the axis line, at the mean height
    let h = pts.iter().map(|p| p.dot(axis)).sum::<f64>() / m;
    Some((e * cx.x + f * cx.y + axis * h, radius, worst))
}

/// The closed `profile`, drawn in a plane through the axis of `helix` at the helix's start, swept
/// along it as a screw: the thread. The solid is capped at both ends.
pub fn screw_solid(profile: &NurbsCurve, helix: &Helix) -> Result<Solid, KernelError> {
    if !profile.is_closed() {
        return Err(refused("the profile is not closed"));
    }
    // the kernel sweeps a profile drawn in a plane through the axis
    let size = profile.bounding_box().diagonal().max(1e-9);
    let cps: Vec<DVec3> = profile.control_points.clone();
    let c0 = cps[0];
    let far = cps.iter().copied().max_by(|a, b| (*a - c0).length_squared().total_cmp(&(*b - c0).length_squared())).unwrap_or(c0);
    let third = cps.iter().copied().max_by(|a, b| (*a - c0).cross(far - c0).length_squared().total_cmp(&(*b - c0).cross(far - c0).length_squared())).unwrap_or(c0);
    let n = (far - c0).cross(third - c0).try_normalize().ok_or_else(|| refused("the profile has no plane"))?;
    let in_plane = cps.iter().all(|p| (*p - c0).dot(n).abs() <= 1e-7 * size);
    let slack = 1e-3 * size.max(helix.radius);
    if !in_plane || n.dot(helix.axis).abs() > 1e-3 || (helix.origin - c0).dot(n).abs() > slack {
        return Err(refused("the profile is not in a plane through the axis of the helix"));
    }
    // the fitted helix is a curve's, good to its fit: lay its axis exactly in the profile's plane
    let axis = (helix.axis - n * helix.axis.dot(n)).try_normalize().ok_or_else(|| refused("the axis lies across the profile"))?;
    let origin = helix.origin - n * (helix.origin - c0).dot(n);
    let mut curves: Vec<Curve> = Vec::new();
    if profile.degree == 1 {
        for w in cps.windows(2) {
            if (w[1] - w[0]).length() > 1e-12 {
                curves.push(Curve::Line { start: w[0].to_array(), end: w[1].to_array() });
            }
        }
    } else {
        curves.push(Curve::Nurbs { degree: profile.degree, points: cps.iter().zip(&profile.weights).map(|(p, w)| [p.x, p.y, p.z, *w]).collect(), knots: profile.knots.clone() });
    }
    // the kernel turns the profile where it stands about the axis
    let body = screw_sweep(&curves, origin.to_array(), axis.to_array(), helix.pitch, helix.turns.abs(), None, 1e-5 * size.max(1e-3))?;
    Ok(Solid::new(body))
}
