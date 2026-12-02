//! Uniform B-splines (de Boor) and the channel / track types built from them.

pub(super) const MAX_DEGREE: usize = 7;

#[derive(Clone)]
pub(super) struct Spline<const N: usize> {
    degree: usize,
    knots: Vec<f32>,
    pts: Vec<[f32; N]>,
}

impl<const N: usize> Spline<N> {
    pub(super) fn new(degree: usize, knots: Vec<f32>, pts: Vec<[f32; N]>) -> Result<Self, String> {
        if degree > MAX_DEGREE || pts.len() < degree + 1 || knots.len() != pts.len() + degree + 1 {
            return Err("malformed spline channel".into());
        }
        Ok(Self { degree, knots, pts })
    }

    /// de Boor evaluation at `u` (in frames), clamped to the valid knot range.
    pub(super) fn at(&self, u: f32) -> [f32; N] {
        let p = self.degree;
        let n = self.pts.len() - 1;
        let u = u.clamp(self.knots[p], self.knots[n + 1].max(self.knots[p]));
        // Knot span k: the last k in p..=n with knots[k] <= u.
        let mut k = p;
        while k < n && self.knots[k + 1] <= u {
            k += 1;
        }
        let mut d = [[0.0f32; N]; MAX_DEGREE + 1];
        for j in 0..=p {
            d[j] = self.pts[j + k - p];
        }
        for r in 1..=p {
            for j in (r..=p).rev() {
                let left = self.knots[j + k - p];
                let right = self.knots[j + 1 + k - r];
                let span = right - left;
                let a = if span > 1e-9 { (u - left) / span } else { 0.0 };
                for c in 0..N {
                    d[j][c] = (1.0 - a) * d[j - 1][c] + a * d[j][c];
                }
            }
        }
        d[p]
    }
}

#[derive(Clone)]
pub(super) enum Chan<const N: usize> {
    Fixed([f32; N]),
    Spline(Spline<N>),
}

impl<const N: usize> Chan<N> {
    pub(super) fn at(&self, u: f32) -> [f32; N] {
        match self {
            Chan::Fixed(v) => *v,
            Chan::Spline(s) => s.at(u),
        }
    }
}

pub(super) struct Track {
    pub(super) pos: Chan<3>,
    pub(super) rot: Chan<4>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degree1_spline_is_linear() {
        let s = Spline::<1>::new(1, vec![0.0, 0.0, 10.0, 10.0], vec![[0.0], [10.0]]).unwrap();
        assert!((s.at(2.5)[0] - 2.5).abs() < 1e-5);
        assert!((s.at(10.0)[0] - 10.0).abs() < 1e-5);
        assert!((s.at(99.0)[0] - 10.0).abs() < 1e-5); // clamped
    }

    #[test]
    fn clamped_cubic_hits_its_end_points() {
        let knots = vec![0.0, 0.0, 0.0, 0.0, 30.0, 30.0, 30.0, 30.0];
        let s = Spline::<1>::new(3, knots, vec![[1.0], [2.0], [3.0], [4.0]]).unwrap();
        assert!((s.at(0.0)[0] - 1.0).abs() < 1e-5);
        assert!((s.at(30.0)[0] - 4.0).abs() < 1e-5);
        assert!((s.at(15.0)[0] - 2.5).abs() < 1e-5); // evenly spaced control points stay linear
    }
}
