//! Normalized 1D curvature profiles ([0, 1] -> [0, 1]) used across all Tree It generators.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    /// Sorted control points [x, y] in [0.0, 1.0].
    pub points: Vec<[f32; 2]>,
    pub inverted: bool,
}

impl Default for Curve {
    fn default() -> Self {
        Self::constant(1.0)
    }
}

impl Curve {
    pub fn new(mut points: Vec<[f32; 2]>) -> Self {
        if points.is_empty() {
            points = vec![[0.0, 1.0], [1.0, 1.0]];
        }
        for p in &mut points {
            p[0] = p[0].clamp(0.0, 1.0);
            p[1] = p[1].clamp(0.0, 1.0);
        }
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        Self {
            points,
            inverted: false,
        }
    }

    pub fn constant(v: f32) -> Self {
        let v = v.clamp(0.0, 1.0);
        Self::new(vec![[0.0, v], [1.0, v]])
    }

    pub fn linear(y0: f32, y1: f32) -> Self {
        Self::new(vec![[0.0, y0], [1.0, y1]])
    }

    pub fn taper_trunk() -> Self {
        Self::new(vec![
            [0.0, 1.0],
            [0.15, 0.72],
            [0.5, 0.45],
            [0.85, 0.18],
            [1.0, 0.04],
        ])
    }

    pub fn taper_branch() -> Self {
        Self::new(vec![[0.0, 1.0], [0.4, 0.6], [0.8, 0.25], [1.0, 0.05]])
    }

    pub fn spruce_length() -> Self {
        Self::new(vec![
            [0.0, 1.0],
            [0.25, 0.85],
            [0.55, 0.58],
            [0.82, 0.30],
            [1.0, 0.08],
        ])
    }

    pub fn flare_base() -> Self {
        Self::new(vec![[0.0, 1.0], [0.12, 0.35], [0.30, 0.05], [1.0, 0.0]])
    }

    pub fn bell() -> Self {
        Self::new(vec![
            [0.0, 0.1],
            [0.3, 0.8],
            [0.5, 1.0],
            [0.7, 0.8],
            [1.0, 0.1],
        ])
    }

    pub fn set_points(&mut self, mut points: Vec<[f32; 2]>) {
        if points.is_empty() {
            return;
        }
        for p in &mut points {
            p[0] = p[0].clamp(0.0, 1.0);
            p[1] = p[1].clamp(0.0, 1.0);
        }
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        self.points = points;
    }

    pub fn invert(&mut self) {
        self.inverted = !self.inverted;
    }

    /// Evaluate curve at normalized t in [0.0, 1.0] using smooth piecewise interpolation.
    #[inline]
    pub fn sample(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let pts = &self.points;
        let raw = if pts.is_empty() {
            1.0
        } else if pts.len() == 1 || t <= pts[0][0] {
            pts[0][1]
        } else if t >= pts[pts.len() - 1][0] {
            pts[pts.len() - 1][1]
        } else {
            let mut val = pts[pts.len() - 1][1];
            for w in pts.windows(2) {
                let (p0, p1) = (w[0], w[1]);
                if t >= p0[0] && t <= p1[0] {
                    let span = (p1[0] - p0[0]).max(1e-6);
                    let u = (t - p0[0]) / span;
                    val = p0[1] + (p1[1] - p0[1]) * u;
                    break;
                }
            }
            val
        };
        if self.inverted {
            1.0 - raw
        } else {
            raw
        }
    }
}
