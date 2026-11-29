//! Fillets and chamfers of exact solids on the kernel's rolling-ball blends, edges named by the
//! points the user picked on them.

use glam::DVec3;
use solidcore_ops::blend::{blend_ordered, Blend, BlendOptions, Corners};
use solidcore_record::brep::{Curve, Edge};

use crate::solid::{refused, KernelError, Solid};

/// What to put along the edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundKind {
    /// A circular fillet of this radius.
    Fillet,
    /// A chamfer at this distance along both faces.
    Chamfer,
}

fn point(p: [f64; 3]) -> DVec3 {
    DVec3::new(p[0], p[1], p[2])
}

/// Distance from `p` to a record edge (lines, circles and ellipses; other curves are not pickable).
fn distance_to_edge(edge: &Edge, p: DVec3) -> f64 {
    let [lo, hi] = edge.interval;
    let sample = |f: &dyn Fn(f64) -> DVec3| -> f64 {
        let n = 128;
        (0..=n).map(|i| (f(lo + (hi - lo) * i as f64 / n as f64) - p).length()).fold(f64::INFINITY, f64::min)
    };
    match &edge.curve {
        Curve::Line { start, end } => {
            let (a, b) = (point(*start), point(*end));
            let d = b - a;
            let (t0, t1) = (lo.min(hi), lo.max(hi));
            let t = ((p - a).dot(d) / d.length_squared().max(1e-300)).clamp(t0, t1);
            (a + d * t - p).length()
        }
        Curve::Circle { frame, radius } => {
            let (o, x, y) = (point(frame.origin), point(frame.x_axis), point(frame.y_axis));
            sample(&|t| o + (x * t.cos() + y * t.sin()) * *radius)
        }
        Curve::Ellipse { frame, radii } => {
            let (o, x, y) = (point(frame.origin), point(frame.x_axis), point(frame.y_axis));
            sample(&|t| o + x * (radii[0] * t.cos()) + y * (radii[1] * t.sin()))
        }
        _ => f64::INFINITY,
    }
}

impl Solid {
    /// The solid with the edges nearest the picked points filleted or chamfered by `size`.
    pub fn round_edges(&self, kind: RoundKind, picks: &[DVec3], size: f64) -> Result<Solid, KernelError> {
        if !(size.is_finite() && size > 0.0) {
            return Err(refused("the size must be positive"));
        }
        let (record, order) = self.body.to_record()?;
        let reach = self.body.tolerance().unwrap_or(1e-6).max(1e-9) * 1e4;
        let mut edges: Vec<usize> = Vec::new();
        for p in picks {
            let nearest = record.edges.iter().enumerate().map(|(i, e)| (i, distance_to_edge(e, *p))).min_by(|a, b| a.1.total_cmp(&b.1));
            match nearest {
                Some((i, d)) if d.is_finite() && d <= reach.max(size * 4.0).max(1e-3) => {
                    if !edges.contains(&i) {
                        edges.push(i);
                    }
                }
                _ => return Err(refused("a picked point is not on a line, circle or ellipse edge of the solid")),
            }
        }
        if edges.is_empty() {
            return Err(refused("no edge picked"));
        }
        let (copy, order) = self.body.copy_with_order(&order)?;
        let blend = match kind {
            RoundKind::Fillet => Blend::Round,
            RoundKind::Chamfer => Blend::Chamfer,
        };
        blend_ordered(&copy, &order, blend, &edges, &[size], &[], Corners::Filled, BlendOptions::default())?;
        Ok(Solid::new(copy))
    }
}
