use std::path::PathBuf;

use windows_numerics::Matrix4x4;

pub const LOGICAL_W: f32 = 540.0;
pub const LOGICAL_H: f32 = 960.0;

/// Calibrated normalized (0..1) 4 corners of the GTA VI smartphone LCD screen:
/// [Top-Left, Top-Right, Bottom-Right, Bottom-Left].
pub const DEFAULT_PHONE_QUAD: [(f32, f32); 4] = [
    (0.4205, 0.1885),
    (0.6075, 0.2055),
    (0.5555, 0.8545),
    (0.3635, 0.8070),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadCalibration {
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
}

impl Default for QuadCalibration {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            scale: 1.0,
        }
    }
}

impl QuadCalibration {
    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(base).join("VodkaTikTok").join("quad.json"))
    }

    pub fn load() -> Self {
        let Some(p) = Self::path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(p) else {
            return Self::default();
        };
        let mut cal = Self::default();
        for part in text.split(['{', '}', ',', '\n', '\r']) {
            if let Some((k, v)) = part.split_once(':') {
                let key = k.trim().trim_matches('"');
                if let Ok(val) = v.trim().parse::<f32>()
                    && val.is_finite()
                {
                    match key {
                        "dx" => cal.dx = val.clamp(-0.35, 0.35),
                        "dy" => cal.dy = val.clamp(-0.35, 0.35),
                        "scale" => cal.scale = val.clamp(0.5, 1.8),
                        _ => {}
                    }
                }
            }
        }
        cal
    }

    pub fn save(&self) {
        let Some(p) = Self::path() else {
            return;
        };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let json = format!(
            "{{\n  \"dx\": {:.5},\n  \"dy\": {:.5},\n  \"scale\": {:.5}\n}}\n",
            self.dx, self.dy, self.scale
        );
        let _ = std::fs::write(p, json);
    }

    pub fn normalized_quad(&self) -> [(f32, f32); 4] {
        self.apply_to(DEFAULT_PHONE_QUAD)
    }

    pub fn apply_to(&self, base: [(f32, f32); 4]) -> [(f32, f32); 4] {
        let cx = 0.25 * base.iter().map(|p| p.0).sum::<f32>();
        let cy = 0.25 * base.iter().map(|p| p.1).sum::<f32>();
        let mut out = [(0.0f32, 0.0f32); 4];
        for (i, (x, y)) in base.iter().enumerate() {
            out[i] = (
                cx + (x - cx) * self.scale + self.dx,
                cy + (y - cy) * self.scale + self.dy,
            );
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Homography {
    /// 3x3 forward homography: logical (0..W, 0..H) -> window-local (x, y).
    pub h: [[f64; 3]; 3],
    /// 3x3 inverse homography: window-local (x, y) -> logical (u, v).
    pub h_inv: [[f64; 3]; 3],
    pub logical_w: f32,
    pub logical_h: f32,
}

impl Default for Homography {
    fn default() -> Self {
        Self::from_quad(
            [
                (0.0, 0.0),
                (LOGICAL_W, 0.0),
                (LOGICAL_W, LOGICAL_H),
                (0.0, LOGICAL_H),
            ],
            LOGICAL_W,
            LOGICAL_H,
        )
        .expect("identity quad always solvable")
    }
}

impl Homography {
    /// Computes projective homography mapping:
    /// (0,0)->dst[0], (w,0)->dst[1], (w,h)->dst[2], (0,h)->dst[3].
    pub fn from_quad(dst: [(f32, f32); 4], logical_w: f32, logical_h: f32) -> Option<Self> {
        let src = [
            (0.0f64, 0.0f64),
            (logical_w as f64, 0.0),
            (logical_w as f64, logical_h as f64),
            (0.0, logical_h as f64),
        ];

        let mut a = [[0.0f64; 9]; 8];
        for i in 0..4 {
            let (u, v) = src[i];
            let (x, y) = (dst[i].0 as f64, dst[i].1 as f64);
            let r0 = i * 2;
            a[r0] = [u, v, 1.0, 0.0, 0.0, 0.0, -x * u, -x * v, x];
            let r1 = i * 2 + 1;
            a[r1] = [0.0, 0.0, 0.0, u, v, 1.0, -y * u, -y * v, y];
        }

        let sol = solve_8x8(a)?;
        let h = [
            [sol[0], sol[1], sol[2]],
            [sol[3], sol[4], sol[5]],
            [sol[6], sol[7], 1.0],
        ];
        let h_inv = invert_3x3(h)?;

        Some(Self {
            h,
            h_inv,
            logical_w,
            logical_h,
        })
    }

    pub fn to_dcomp_matrix(&self) -> Matrix4x4 {
        let h = &self.h;
        Matrix4x4 {
            M11: h[0][0] as f32,
            M12: h[1][0] as f32,
            M13: 0.0,
            M14: h[2][0] as f32,
            M21: h[0][1] as f32,
            M22: h[1][1] as f32,
            M23: 0.0,
            M24: h[2][1] as f32,
            M31: 0.0,
            M32: 0.0,
            M33: 1.0,
            M34: 0.0,
            M41: h[0][2] as f32,
            M42: h[1][2] as f32,
            M43: 0.0,
            M44: h[2][2] as f32,
        }
    }

    pub fn forward(&self, u: f32, v: f32) -> Option<(f32, f32)> {
        let (u, v) = (u as f64, v as f64);
        let h = &self.h;
        let w = h[2][0] * u + h[2][1] * v + h[2][2];
        if w.abs() < 1e-9 {
            return None;
        }
        let x = (h[0][0] * u + h[0][1] * v + h[0][2]) / w;
        let y = (h[1][0] * u + h[1][1] * v + h[1][2]) / w;
        Some((x as f32, y as f32))
    }

    pub fn map_screen_to_webview(&self, sx: f32, sy: f32) -> Option<(f32, f32)> {
        let (sx, sy) = (sx as f64, sy as f64);
        let inv = &self.h_inv;
        let w = inv[2][0] * sx + inv[2][1] * sy + inv[2][2];
        if w.abs() < 1e-9 {
            return None;
        }
        let u = (inv[0][0] * sx + inv[0][1] * sy + inv[0][2]) / w;
        let v = (inv[1][0] * sx + inv[1][1] * sy + inv[1][2]) / w;
        if u >= 0.0 && u <= self.logical_w as f64 && v >= 0.0 && v <= self.logical_h as f64 {
            Some((u as f32, v as f32))
        } else {
            None
        }
    }

    pub fn map_screen_to_webview_clamped(&self, sx: f32, sy: f32) -> Option<(f32, f32)> {
        let (sx, sy) = (sx as f64, sy as f64);
        let inv = &self.h_inv;
        let w = inv[2][0] * sx + inv[2][1] * sy + inv[2][2];
        if w.abs() < 1e-9 {
            return None;
        }
        let u = ((inv[0][0] * sx + inv[0][1] * sy + inv[0][2]) / w) as f32;
        let v = ((inv[1][0] * sx + inv[1][1] * sy + inv[1][2]) / w) as f32;
        Some((u.clamp(0.0, self.logical_w), v.clamp(0.0, self.logical_h)))
    }
}

fn solve_8x8(mut m: [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let mut pivot_row = col;
        let mut max_val = m[col][col].abs();
        for r in (col + 1)..8 {
            let val = m[r][col].abs();
            if val > max_val {
                max_val = val;
                pivot_row = r;
            }
        }
        if max_val < 1e-12 {
            return None;
        }
        if pivot_row != col {
            m.swap(col, pivot_row);
        }
        let pivot = m[col][col];
        for c in col..9 {
            m[col][c] /= pivot;
        }
        for r in 0..8 {
            if r == col {
                continue;
            }
            let factor = m[r][col];
            if factor != 0.0 {
                for c in col..9 {
                    m[r][c] -= factor * m[col][c];
                }
            }
        }
    }
    let mut out = [0.0f64; 8];
    for i in 0..8 {
        out[i] = m[i][8];
    }
    Some(out)
}

fn invert_3x3(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let c00 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let c01 = m[1][2] * m[2][0] - m[1][0] * m[2][2];
    let c02 = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det = m[0][0] * c00 + m[0][1] * c01 + m[0][2] * c02;
    if det.abs() < 1e-14 {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([
        [
            c00 * inv_det,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv_det,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv_det,
        ],
        [
            c01 * inv_det,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv_det,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv_det,
        ],
        [
            c02 * inv_det,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv_det,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv_det,
        ],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perspective_round_trip_matches_corners_and_interior() {
        let quad = [
            (108.0f32, 12.0),
            (462.0, 44.0),
            (363.0, 738.0),
            (4.0, 687.0),
        ];
        let homo = Homography::from_quad(quad, LOGICAL_W, LOGICAL_H).unwrap();
        let src_corners = [
            (0.0, 0.0),
            (LOGICAL_W, 0.0),
            (LOGICAL_W, LOGICAL_H),
            (0.0, LOGICAL_H),
        ];

        for (i, &(u, v)) in src_corners.iter().enumerate() {
            let (sx, sy) = homo.forward(u, v).unwrap();
            assert!((sx - quad[i].0).abs() < 0.01, "corner {i} x mismatch");
            assert!((sy - quad[i].1).abs() < 0.01, "corner {i} y mismatch");
        }

        for &(u, v) in &[(180.0, 340.0), (45.5, 120.25), (310.0, 615.0)] {
            let (sx, sy) = homo.forward(u, v).unwrap();
            let (ru, rv) = homo.map_screen_to_webview(sx, sy).unwrap();
            assert!((ru - u).abs() < 0.01, "interior u mismatch");
            assert!((rv - v).abs() < 0.01, "interior v mismatch");
        }
    }
}
