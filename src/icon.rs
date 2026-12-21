use std::sync::OnceLock;
// Antialiased capsule mark on a circular midnight dial.
pub fn pixels() -> &'static [u8] {
    static DATA: OnceLock<Vec<u8>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = vec![];
        for y in 0..64 {
            for x in 0..64 {
                let mut rgba = [0u32; 4];
                for sy in 0..4 {
                    for sx in 0..4 {
                        let u = x as f32 + (sx as f32 + 0.5) / 4.;
                        let v = y as f32 + (sy as f32 + 0.5) / 4.;
                        if (u - 32.).powi(2) + (v - 32.).powi(2) > 31.8 * 31.8 {
                            continue;
                        }
                        let p = (u - v) * 0.7071;
                        let q = (u + v - 64.) * 0.7071;
                        let mut color = [(39. + v * 0.12) as u32, (55. - v * 0.55) as u32, 13];
                        if q * q + (p.abs() - 10.).max(0.).powi(2) < 100. {
                            color = if p > 1. {
                                [172, 246, 112]
                            } else if p < -1. {
                                [250, 251, 245]
                            } else {
                                color
                            };
                            if (q + 5.).abs() < 1.25 && p > 5. && p < 12. {
                                color = [238, 255, 225];
                            }
                        }
                        for i in 0..3 {
                            rgba[i] += color[i];
                        }
                        rgba[3] += 255;
                    }
                }
                out.extend(rgba.map(|a| (a / 16) as u8));
            }
        }
        out
    })
}
pub fn rgba() -> Vec<u8> {
    pixels()
        .chunks_exact(4)
        .flat_map(|p| {
            let a = p[3];
            let c = |i: usize| (p[i] as u32 * 255 / a.max(1) as u32).min(255) as u8;
            [c(2), c(1), c(0), a]
        })
        .collect()
}
