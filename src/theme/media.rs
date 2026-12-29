use rune::Pixels;
use rune::color::{self, Color};

pub fn dominant_color_from_rgba(w: u32, h: u32, data: &[u8]) -> Option<Color> {
    if w == 0 || h == 0 || data.len() < 4 {
        return None;
    }
    let step_x = (w / 20).max(1) as usize;
    let step_y = (h / 20).max(1) as usize;
    let (mut rs, mut gs, mut bs, mut weight_sum) = (0f64, 0f64, 0f64, 0f64);
    let (mut frs, mut fgs, mut fbs, mut fn_) = (0f64, 0f64, 0f64, 0f64);
    let mut y = 0usize;
    while y < h as usize {
        let mut x = 0usize;
        while x < w as usize {
            let i = (y * w as usize + x) * 4;
            if let (Some(&r8), Some(&g8), Some(&b8), Some(&a8)) = (
                data.get(i),
                data.get(i + 1),
                data.get(i + 2),
                data.get(i + 3),
            ) && a8 > 128
            {
                let r = color::srgb_decode(r8 as f32 / 255.0);
                let g = color::srgb_decode(g8 as f32 / 255.0);
                let b = color::srgb_decode(b8 as f32 / 255.0);
                frs += r as f64;
                fgs += g as f64;
                fbs += b as f64;
                fn_ += 1.0;

                let mx = r.max(g).max(b);
                let mn = r.min(g).min(b);
                let sat = mx - mn;
                if mx > 0.04 && mn < 0.88 && sat > 0.05 {
                    let lum = 0.5 * (mx + mn);
                    let mid = 1.0 - (lum - 0.45).abs().min(0.45);
                    let wgt = (sat * sat * (0.4 + mid)) as f64;
                    rs += r as f64 * wgt;
                    gs += g as f64 * wgt;
                    bs += b as f64 * wgt;
                    weight_sum += wgt;
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    if weight_sum > 0.0 {
        Some(Color {
            r: (rs / weight_sum) as f32,
            g: (gs / weight_sum) as f32,
            b: (bs / weight_sum) as f32,
            a: 1.0,
        })
    } else if fn_ > 0.0 {
        Some(Color {
            r: (frs / fn_) as f32,
            g: (fgs / fn_) as f32,
            b: (fbs / fn_) as f32,
            a: 1.0,
        })
    } else {
        None
    }
}

/// Sample the most vibrant/saturated color from thumbnail pixels (works for both RGBA and mip-backed decoded images).
pub fn sample_dominant_color(px: &Pixels) -> Option<Color> {
    if let Some(opt) = px.with_rgba(dominant_color_from_rgba) {
        return opt;
    }
    let (w, h, rgba) = px.to_rgba()?;
    dominant_color_from_rgba(w, h, &rgba)
}

pub fn is_good_thumbnail(px: &Pixels) -> bool {
    let (w, h) = px.size();
    if w < 200 || h < 120 {
        return false;
    }
    let ratio = w as f32 / h as f32;
    (0.35..=4.0).contains(&ratio)
}
