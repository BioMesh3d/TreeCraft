//! Procedural textures, image loading, colour adjustments and automatic cutouts.
use crate::model::{ImageBuf, Material};
use macroquad::prelude::*;

fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ seed.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffffff) as f32 / 16777215.0
}

/// Tileable value noise with period (px, py) lattice cells.
fn vnoise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - xi as f32;
    let fy = y - yi as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let w = |a: i32, p: i32| a.rem_euclid(p);
    let a = hash2(w(xi, px), w(yi, py), seed);
    let b = hash2(w(xi + 1, px), w(yi, py), seed);
    let c = hash2(w(xi, px), w(yi + 1, py), seed);
    let d = hash2(w(xi + 1, px), w(yi + 1, py), seed);
    let ab = a + (b - a) * sx;
    let cd = c + (d - c) * sx;
    ab + (cd - ab) * sy
}

fn fbm(x: f32, y: f32, px: i32, py: i32, oct: i32, seed: u32) -> f32 {
    let mut s = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    let mut norm = 0.0;
    for o in 0..oct {
        s += amp * vnoise(x * f, y * f, px * f as i32, py * f as i32, seed + o as u32 * 17);
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / norm
}

pub fn bark_image(n: usize) -> ImageBuf {
    let mut px = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let u = x as f32 / n as f32;
            let v = y as f32 / n as f32;
            // vertical fissures: stretched noise
            let warp = fbm(u * 4.0, v * 2.0, 4, 2, 3, 7) * 0.6;
            let ridge = fbm(u * 10.0 + warp * 3.0, v * 2.0, 10, 2, 4, 11);
            let fiss = (1.0 - (ridge * 2.0 - 1.0).abs()).powf(3.0);
            let grain = fbm(u * 24.0, v * 48.0, 24, 48, 2, 23);
            let t = (0.35 + 0.65 * (1.0 - fiss)) * (0.8 + 0.4 * grain);
            let r = 0.18 + 0.30 * t;
            let g = 0.13 + 0.22 * t;
            let b = 0.09 + 0.15 * t;
            let i = (y * n + x) * 4;
            px[i] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 3] = 255;
        }
    }
    ImageBuf { w: n, h: n, px }
}

pub fn noise_image(n: usize) -> ImageBuf {
    let mut px = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let t = fbm(x as f32 / n as f32 * 8.0, y as f32 / n as f32 * 8.0, 8, 8, 5, 3);
            let c = (t * 255.0) as u8;
            let i = (y * n + x) * 4;
            px[i] = c;
            px[i + 1] = c;
            px[i + 2] = c;
            px[i + 3] = 255;
        }
    }
    ImageBuf { w: n, h: n, px }
}

/// Leaf half-width at height t (0 = stem end at the bottom, 1 = tip).
fn leaf_half_width(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    let base = (t * std::f32::consts::PI).sin().powf(0.75);
    let tip = (1.0 - t).powf(0.35);
    0.40 * base * (0.55 + 0.45 * tip)
}

pub fn leaf_image(n: usize) -> ImageBuf {
    let mut px = vec![0u8; n * n * 4];
    let stem_end = 0.92; // v where the blade starts (stem below)
    let tip_v = 0.03;
    for y in 0..n {
        for x in 0..n {
            let u = (x as f32 + 0.5) / n as f32;
            let v = (y as f32 + 0.5) / n as f32;
            let i = (y * n + x) * 4;
            let du = u - 0.5;
            // stem
            if v > stem_end && du.abs() < 0.012 {
                px[i] = 90;
                px[i + 1] = 110;
                px[i + 2] = 40;
                px[i + 3] = 255;
                continue;
            }
            let t = (stem_end - v) / (stem_end - tip_v);
            let hw = leaf_half_width(t);
            let edge = hw - du.abs();
            if edge <= 0.0 {
                continue;
            }
            // veins
            let mid = (1.0 - (du.abs() / 0.010)).max(0.0);
            let side = {
                let k = (t * 9.0 - du.abs() * 9.0 * 1.4).fract();
                let d = (k - 0.5).abs();
                ((0.06 - d) / 0.06).max(0.0) * (1.0 - du.abs() / hw.max(0.01)).max(0.0)
            };
            let vein = mid.max(side * 0.6);
            let shade = fbm(u * 12.0, v * 12.0, 12, 12, 3, 5);
            let g0 = 0.30 + 0.12 * t + 0.10 * shade;
            let r = (0.16 + 0.06 * shade) + vein * 0.18;
            let g = g0 + vein * 0.20;
            let b = 0.07 + vein * 0.08;
            let a = (edge * n as f32 * 0.9).clamp(0.0, 1.0);
            px[i] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 3] = (a * 255.0) as u8;
        }
    }
    ImageBuf { w: n, h: n, px }
}

pub fn white_image() -> ImageBuf {
    ImageBuf { w: 4, h: 4, px: vec![255u8; 64] }
}

/// Preferences > Render > Max texture resolution (picture 45): larger pictures are scaled down.
static MAX_TEX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(2048);

pub fn set_max_texture(px: u32) {
    MAX_TEX.store(px.clamp(64, 16384), std::sync::atomic::Ordering::Relaxed);
}

/// Pictures already read by `preload` (path -> image), used once.
static PRELOADED: std::sync::Mutex<Vec<(String, ImageBuf)>> = std::sync::Mutex::new(Vec::new());

/// Preferences > General > Use multiple processors (picture 45): read several pictures at once,
/// one per processor, before the materials ask for them.
pub fn preload(paths: Vec<String>) {
    let paths: Vec<String> = paths.into_iter().filter(|p| !p.is_empty()).collect();
    if paths.len() < 2 {
        return;
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(paths.len());
    let chunks: Vec<Vec<String>> = (0..threads).map(|t| paths.iter().skip(t).step_by(threads).cloned().collect()).collect();
    let done: Vec<(String, ImageBuf)> = std::thread::scope(|sc| {
        let hs: Vec<_> = chunks.into_iter().map(|c| sc.spawn(move || c.into_iter().filter_map(|p| decode_file(&p).ok().map(|i| (p, i))).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    if let Ok(mut v) = PRELOADED.lock() {
        v.extend(done);
    }
}

fn decode_file(path: &str) -> Result<ImageBuf, String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    let max = MAX_TEX.load(std::sync::atomic::Ordering::Relaxed);
    let img = if img.width() > max || img.height() > max {
        img.resize(max, max, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(ImageBuf { w: rgba.width() as usize, h: rgba.height() as usize, px: rgba.into_raw() })
}

pub fn load_image_file(path: &str) -> Result<ImageBuf, String> {
    if let Ok(mut v) = PRELOADED.lock() {
        if let Some(i) = v.iter().position(|(p, _)| p == path) {
            return Ok(v.swap_remove(i).1);
        }
    }
    decode_file(path)
}

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d < 1e-6 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    let s = if mx <= 0.0 { 0.0 } else { d / mx };
    (h, s, mx)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - ((h6 % 2.0) - 1.0).abs());
    let (r, g, b) = match h6 as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    (r + m, g + m, b + m)
}

/// Let a texture repeat past 0..1 both ways, so bark tiles along and around branches by its UVs
/// (picture 33; textures start out clamped at their edges).
pub fn set_repeat(t: &Texture2D) {
    let id = t.raw_miniquad_id();
    unsafe { get_internal_gl() }.quad_context.texture_set_wrap(id, macroquad::miniquad::TextureWrap::Repeat, macroquad::miniquad::TextureWrap::Repeat);
}

/// Rebuild a material's base picture and GPU texture when its settings changed.
pub fn refresh_material(m: &mut Material) {
    if m.dirty_base {
        // the Color slot's tick box: off means the colour value alone (plain white picture)
        let color_on = m.slots.first().map(|s| s.enabled).unwrap_or(true);
        m.base = Some(match if color_on { m.source } else { 0 } {
            1 => bark_image(256),
            2 => leaf_image(256),
            3 => noise_image(256),
            4 => {
                if m.file.is_empty() {
                    white_image()
                } else {
                    match load_image_file(&m.file) {
                        Ok(i) => i,
                        Err(_) => white_image(),
                    }
                }
            }
            _ => white_image(),
        });
        m.dirty_base = false;
        m.dirty_tex = true;
    }
    if m.dirty_tex {
        let base = m.base.as_ref().unwrap();
        let mut out = base.clone();
        // the Color slot's Edit Map adjustments (picture 74) come first
        if let Some(a) = m.slots.first().map(|s| s.adjust.clone()) {
            if a != crate::model::MapAdjust::default() {
                out = adjust_image(&out, &a, map_kind(0));
            }
        }
        let br = m.brightness;
        let ct = 1.0 + m.contrast;
        let sat = 1.0 + m.saturation;
        let hue = m.hue;
        let plain = br == 0.0 && m.contrast == 0.0 && m.saturation == 0.0 && hue == 0.0;
        for p in out.px.chunks_mut(4) {
            if !plain {
                let mut r = p[0] as f32 / 255.0;
                let mut g = p[1] as f32 / 255.0;
                let mut b = p[2] as f32 / 255.0;
                r = (r - 0.5) * ct + 0.5 + br;
                g = (g - 0.5) * ct + 0.5 + br;
                b = (b - 0.5) * ct + 0.5 + br;
                let (h, s, v) = rgb_to_hsv(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
                let (r2, g2, b2) = hsv_to_rgb(h + hue, (s * sat).clamp(0.0, 1.0), v);
                p[0] = (r2.clamp(0.0, 1.0) * 255.0) as u8;
                p[1] = (g2.clamp(0.0, 1.0) * 255.0) as u8;
                p[2] = (b2.clamp(0.0, 1.0) * 255.0) as u8;
            }
            if !m.opacity_from_alpha {
                p[3] = 255;
            }
        }
        // Opacity slot: a loaded opacity picture (its brightness) replaces the colour picture's alpha;
        // the Opacity value multiplies it
        let op_img = m.slots.get(1).filter(|s| s.enabled).and_then(|s| s.image.as_ref().map(|i| adjust_image(i, &s.adjust, map_kind(1))));
        if op_img.is_some() || (m.opacity - 1.0).abs() > 1e-4 {
            let (w, h) = (out.w, out.h);
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let mut a = out.px[i + 3] as f32 / 255.0;
                    if let Some(op) = &op_img {
                        let ox = (x * op.w / w.max(1)).min(op.w - 1);
                        let oy = (y * op.h / h.max(1)).min(op.h - 1);
                        let j = (oy * op.w + ox) * 4;
                        a = (op.px[j] as f32 + op.px[j + 1] as f32 + op.px[j + 2] as f32) / (3.0 * 255.0);
                    }
                    out.px[i + 3] = ((a * m.opacity).clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
        }
        let tex = Texture2D::from_rgba8(out.w as u16, out.h as u16, &out.px);
        tex.set_filter(FilterMode::Linear);
        set_repeat(&tex);
        m.tex = Some(tex);
        m.adjusted = Some(out);
        m.dirty_tex = false;
    }
}

/// What a texture slot holds, for its Edit Map adjustments (picture 74): 0 a colour (Color,
/// Subsurface, Custom), 1 a normal map, 2 a single value (Opacity, Roughness, Specular, Metallic,
/// Subsurface%, AO).
pub fn map_kind(slot: usize) -> u8 {
    match slot {
        0 | 6 | 9 => 0,
        2 => 1,
        _ => 2,
    }
}

/// A slot's picture with its Edit Map adjustments applied (picture 74).
/// - Colour maps: sRGB to Linear off takes the picture as linear values and shows them as sRGB
///   (power 1/2.2); Invert / Invert R, G, B; Brightness adds; Contrast scales around the middle by
///   (1 + Contrast); Saturation scales it by (1 + Saturation); Red, Green and Blue add to their
///   channel; then the result is laid into Minimum..Maximum.
/// - Normal maps: Invert R / G / B flip that axis (green: up and down), Invert flips all three,
///   Normalize rescales each texel to unit length.
/// - Value maps: the value is read from Channel (luminance, red, green, blue or alpha), inverted,
///   brightened, contrasted, laid into Minimum..Maximum and written to red, green and blue.
pub fn adjust_image(img: &ImageBuf, a: &crate::model::MapAdjust, kind: u8) -> ImageBuf {
    let mut out = img.clone();
    let range = |v: f32| (a.min + v.clamp(0.0, 1.0) * (a.max - a.min)).clamp(0.0, 1.0);
    let tone = |v: f32| ((v - 0.5) * (1.0 + a.contrast) + 0.5 + a.brightness).clamp(0.0, 1.0);
    for p in out.px.chunks_mut(4) {
        let mut c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        match kind {
            0 => {
                if !a.srgb {
                    for v in &mut c {
                        *v = v.powf(1.0 / 2.2);
                    }
                }
                for k in 0..3 {
                    if a.invert ^ a.invert_rgb[k] {
                        c[k] = 1.0 - c[k];
                    }
                    c[k] = tone(c[k]);
                }
                if a.saturation != 0.0 {
                    let (h, s, v) = rgb_to_hsv(c[0], c[1], c[2]);
                    let (r, g, b) = hsv_to_rgb(h, (s * (1.0 + a.saturation)).clamp(0.0, 1.0), v);
                    c = [r, g, b];
                }
                c[0] += a.red;
                c[1] += a.green;
                c[2] += a.blue;
                for v in &mut c {
                    *v = range(*v);
                }
            }
            1 => {
                for k in 0..3 {
                    if a.invert ^ a.invert_rgb[k] {
                        c[k] = 1.0 - c[k];
                    }
                }
                if a.normalize {
                    let v = vec3(c[0] * 2.0 - 1.0, c[1] * 2.0 - 1.0, c[2] * 2.0 - 1.0).normalize_or(Vec3::Z);
                    c = [v.x * 0.5 + 0.5, v.y * 0.5 + 0.5, v.z * 0.5 + 0.5];
                }
            }
            _ => {
                let mut v = match a.channel {
                    1 => c[0],
                    2 => c[1],
                    3 => c[2],
                    4 => p[3] as f32 / 255.0,
                    _ => c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722,
                };
                if a.invert {
                    v = 1.0 - v;
                }
                v = range(tone(v));
                c = [v, v, v];
            }
        }
        for k in 0..3 {
            p[k] = (c[k].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    out
}

/// Rebuild one slot's GPU picture from its loaded picture and adjustments (not the Color slot,
/// which the material builds).
pub fn refresh_slot(sl: &mut crate::model::MatSlot, slot: usize) {
    if slot == 0 {
        return;
    }
    if let Some(img) = &sl.image {
        let out = adjust_image(img, &sl.adjust, map_kind(slot));
        let t = Texture2D::from_rgba8(out.w as u16, out.h as u16, &out.px);
        t.set_filter(FilterMode::Linear);
        set_repeat(&t);
        sl.tex = Some(t);
    }
}

fn cross2(o: Vec2, a: Vec2, b: Vec2) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn convex_hull(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    pts.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap().then(a.y.partial_cmp(&b.y).unwrap()));
    pts.dedup_by(|a, b| (*a - *b).length() < 1e-6);
    if pts.len() < 3 {
        return pts;
    }
    let mut lower: Vec<Vec2> = vec![];
    for p in &pts {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0.0 {
            lower.pop();
        }
        lower.push(*p);
    }
    let mut upper: Vec<Vec2> = vec![];
    for p in pts.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0.0 {
            upper.pop();
        }
        upper.push(*p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Reduce a convex outline to `n` points: repeatedly drop the corner whose removal
/// adds the least area when its neighbours' edges are extended to meet (keeps coverage).
pub fn reduce_outline(mut poly: Vec<Vec2>, n: usize) -> Vec<Vec2> {
    let n = n.max(3);
    while poly.len() > n {
        let m = poly.len();
        let mut best = (f32::MAX, 0usize, Vec2::ZERO);
        for i in 0..m {
            // replace edge (i, i+1) by extending edges (i-1,i) and (i+1,i+2)
            let a0 = poly[(i + m - 1) % m];
            let a1 = poly[i];
            let b0 = poly[(i + 1) % m];
            let b1 = poly[(i + 2) % m];
            let d1 = a1 - a0;
            let d2 = b0 - b1;
            let den = d1.x * d2.y - d1.y * d2.x;
            if den.abs() < 1e-9 {
                continue;
            }
            let t = ((b1.x - a0.x) * d2.y - (b1.y - a0.y) * d2.x) / den;
            if t < 1.0 {
                continue; // edges diverge; extension would go backwards
            }
            let p = a0 + d1 * t;
            let area = cross2(a1, p, b0).abs() * 0.5;
            if area < best.0 {
                best = (area, i, p);
            }
        }
        if best.0 == f32::MAX {
            // fall back: drop the point with the smallest triangle
            let mut bi = 0;
            let mut ba = f32::MAX;
            for i in 0..m {
                let a = cross2(poly[(i + m - 1) % m], poly[i], poly[(i + 1) % m]).abs();
                if a < ba {
                    ba = a;
                    bi = i;
                }
            }
            poly.remove(bi);
            continue;
        }
        let (_, i, p) = best;
        let j = (i + 1) % m;
        poly[i] = p;
        poly.remove(j);
    }
    poly
}

/// Build a cutout outline around the opaque part of a picture.
pub fn auto_cutout(img: &ImageBuf, points: usize, threshold: f32, margin: f32) -> Vec<Vec2> {
    let res = 96usize;
    let mut pts = vec![];
    for y in 0..res {
        for x in 0..res {
            let u = (x as f32 + 0.5) / res as f32;
            let v = (y as f32 + 0.5) / res as f32;
            if img.alpha_at(u, v) > threshold {
                let h = 0.5 / res as f32;
                pts.push(vec2(u - h, v - h));
                pts.push(vec2(u + h, v - h));
                pts.push(vec2(u + h, v + h));
                pts.push(vec2(u - h, v + h));
            }
        }
    }
    if pts.len() < 3 {
        return crate::model::card_outline();
    }
    let hull = convex_hull(pts);
    let c = hull.iter().fold(Vec2::ZERO, |a, b| a + *b) / hull.len() as f32;
    let grown: Vec<Vec2> = hull.iter().map(|p| *p + (*p - c).normalize_or_zero() * margin).collect();
    let red = reduce_outline(grown, points);
    red.iter().map(|p| vec2(p.x.clamp(-0.05, 1.05), p.y.clamp(-0.05, 1.05))).collect()
}

/// Auto-cutout (picture 97, TreeCraft's own): every separate piece of a picture's alpha becomes
/// its own outline. The alpha is sampled on a 160-step grid; parts closer than `gap` (a share of
/// the picture) join into one piece; pieces smaller than `min_size` (a share of the picture's area)
/// are left out. Each outline is the piece's convex hull, grown by `margin` and cut down to
/// `points` points; the pieces come largest first, each with its pivot at its lowest point.
pub fn auto_cutout_hulls(img: &ImageBuf, threshold: f32, gap: f32, min_size: f32) -> Vec<Vec<Vec2>> {
    auto_cutout_hulls_ex(img, threshold, gap, min_size, true)
}

/// As `auto_cutout_hulls`; with `skip_straight` (picture 100) parts that aren't organic are left
/// out first: solid straight strips (columns or rows at least 3 cells wide, opaque over 92% of
/// their length, like a bark strip packed beside the leaves) and, after, any piece that fills more
/// than 90% of its bounding box (a solid rectangle) while covering more than 2% of the picture.
pub fn auto_cutout_hulls_ex(img: &ImageBuf, threshold: f32, gap: f32, min_size: f32, skip_straight: bool) -> Vec<Vec<Vec2>> {
    let res = CUT_RES;
    let h = 0.5 / res as f32;
    auto_cutout_pieces(img, threshold, gap, min_size, skip_straight)
        .iter()
        .filter_map(|cells| {
            let mut pts = Vec::with_capacity(cells.len() * 4);
            for &c in cells {
                let (u, v) = (((c % res) as f32 + 0.5) / res as f32, ((c / res) as f32 + 0.5) / res as f32);
                pts.extend([vec2(u - h, v - h), vec2(u + h, v - h), vec2(u + h, v + h), vec2(u - h, v + h)]);
            }
            (pts.len() >= 3).then(|| convex_hull(pts))
        })
        .collect()
}

/// The grid auto cutout works on: CUT_RES x CUT_RES cells over the picture.
pub const CUT_RES: usize = 160;

/// Which grid cells hold any pixel more opaque than `threshold` (picture 102: every pixel counts,
/// so fine needle tips thinner than a cell are kept; a sample at each cell's middle missed them).
fn coverage_mask(img: &ImageBuf, threshold: f32, res: usize) -> Vec<bool> {
    let mut mask = vec![false; res * res];
    let (w, h) = (img.w.max(1), img.h.max(1));
    if img.px.len() < w * h * 4 {
        return mask;
    }
    let t = (threshold.clamp(0.0, 1.0) * 255.0) as u8;
    // each pixel marks every cell it covers (one cell for a big picture, several for a small one)
    let span = |i: usize, n: usize| -> (usize, usize) { ((i * res / n).min(res - 1), (((i + 1) * res).div_ceil(n)).clamp(1, res)) };
    for y in 0..h {
        let (cy0, cy1) = span(y, h);
        let row = y * w * 4;
        for x in 0..w {
            if img.px[row + x * 4 + 3] > t {
                let (cx0, cx1) = span(x, w);
                for cy in cy0..cy1.max(cy0 + 1) {
                    for cx in cx0..cx1.max(cx0 + 1) {
                        mask[cy * res + cx] = true;
                    }
                }
            }
        }
    }
    mask
}

/// The separate pieces of a picture's alpha as grid cells (row-major, CUT_RES wide), largest first,
/// with the same rules as auto_cutout_hulls_ex.
pub fn auto_cutout_pieces(img: &ImageBuf, threshold: f32, gap: f32, min_size: f32, skip_straight: bool) -> Vec<Vec<usize>> {
    let res = CUT_RES;
    let mut mask = coverage_mask(img, threshold, res);
    if skip_straight {
        let (cols, rows) = solid_strip_lines(&mask, res);
        for y in 0..res {
            for x in 0..res {
                if cols[x] || rows[y] {
                    mask[y * res + x] = false;
                }
            }
        }
    }
    // joined: the mask grown by the gap, so nearby parts share a piece
    let g = (gap * res as f32).round().max(0.0) as i32;
    let mut joined = mask.clone();
    if g > 0 {
        for y in 0..res as i32 {
            for x in 0..res as i32 {
                if !mask[y as usize * res + x as usize] {
                    continue;
                }
                for dy in -g..=g {
                    for dx in -g..=g {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx >= 0 && ny >= 0 && nx < res as i32 && ny < res as i32 && dx * dx + dy * dy <= g * g {
                            joined[ny as usize * res + nx as usize] = true;
                        }
                    }
                }
            }
        }
    }
    // pieces: 8-connected parts of the grown mask; each keeps the original cells inside it
    let mut label = vec![usize::MAX; res * res];
    let mut pieces: Vec<Vec<usize>> = vec![];
    for start in 0..res * res {
        if !joined[start] || label[start] != usize::MAX {
            continue;
        }
        let id = pieces.len();
        let mut cells = vec![];
        let mut stack = vec![start];
        label[start] = id;
        while let Some(c) = stack.pop() {
            if mask[c] {
                cells.push(c);
            }
            let (cx, cy) = ((c % res) as i32, (c / res) as i32);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx < 0 || ny < 0 || nx >= res as i32 || ny >= res as i32 {
                        continue;
                    }
                    let n = ny as usize * res + nx as usize;
                    if joined[n] && label[n] == usize::MAX {
                        label[n] = id;
                        stack.push(n);
                    }
                }
            }
        }
        pieces.push(cells);
    }
    let min_cells = (min_size * (res * res) as f32).max(1.0) as usize;
    pieces.retain(|p| p.len() >= min_cells);
    if skip_straight {
        // a solid rectangle isn't a leaf: it fills (nearly) all of its bounding box
        pieces.retain(|p| {
            let (mut x0, mut y0, mut x1, mut y1) = (res, res, 0, 0);
            for &c in p {
                let (x, y) = (c % res, c / res);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
            let bbox = ((x1 + 1 - x0) * (y1 + 1 - y0)) as f32;
            !(p.len() as f32 / bbox.max(1.0) > 0.9 && p.len() as f32 > 0.02 * (res * res) as f32)
        });
    }
    pieces.sort_by_key(|p| std::cmp::Reverse(p.len()));
    pieces
}

/// One piece's cutout (picture 102): with Concavity 0 its convex hull (cutout_from_hull); above 0
/// an outline that bends inward around the empty parts. The piece is closed by a disc of
/// (1 - concavity) x 12 cells (gaps narrower than that are bridged), its holes filled, and its
/// outer edge traced; that edge is cut down to `points` points (dropping the points that change
/// it least, by chance weighted for a variant above 0), then pushed outward by how far the cut
/// went inside plus `margin`, so every tip stays inside. Should that outline cross itself, a looser
/// one is tried, then the convex hull.
pub fn cutout_from_piece(cells: &[usize], concavity: f32, points: usize, margin: f32, variant: u32) -> Option<(Vec<Vec2>, Vec2)> {
    let res = CUT_RES;
    let h = 0.5 / res as f32;
    let hull = || {
        let mut pts = Vec::with_capacity(cells.len() * 4);
        for &c in cells {
            let (u, v) = (((c % res) as f32 + 0.5) / res as f32, ((c / res) as f32 + 0.5) / res as f32);
            pts.extend([vec2(u - h, v - h), vec2(u + h, v - h), vec2(u + h, v + h), vec2(u - h, v + h)]);
        }
        convex_hull(pts)
    };
    if cells.is_empty() {
        return None;
    }
    if concavity <= 0.01 {
        return cutout_from_hull(&hull(), points, margin, variant);
    }
    let mut conc = concavity.clamp(0.0, 1.0);
    for _ in 0..3 {
        if let Some(out) = concave_try(cells, conc, points, margin, variant) {
            return Some(out);
        }
        conc *= 0.5;
    }
    cutout_from_hull(&hull(), points, margin, variant)
}

fn concave_try(cells: &[usize], concavity: f32, points: usize, margin: f32, variant: u32) -> Option<(Vec<Vec2>, Vec2)> {
    let res = CUT_RES as i32;
    // (picture 103: a smaller disc than before (12 cells), so the outline follows the alpha closer)
    let rc = ((1.0 - concavity) * 7.0).round().max(1.0) as i32;
    // a padded grid around the piece
    let (mut x0, mut y0, mut x1, mut y1) = (res, res, 0, 0);
    for &c in cells {
        let (x, y) = ((c % CUT_RES) as i32, (c / CUT_RES) as i32);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let pad = rc + 2;
    let (ox, oy) = (x0 - pad, y0 - pad);
    let (gw, gh) = ((x1 - x0 + 1 + 2 * pad) as usize, (y1 - y0 + 1 + 2 * pad) as usize);
    let mut g = vec![false; gw * gh];
    for &c in cells {
        let (x, y) = ((c % CUT_RES) as i32 - ox, (c / CUT_RES) as i32 - oy);
        g[y as usize * gw + x as usize] = true;
    }
    let disc: Vec<(i32, i32)> = (-rc..=rc).flat_map(|dy| (-rc..=rc).map(move |dx| (dx, dy))).filter(|(dx, dy)| dx * dx + dy * dy <= rc * rc).collect();
    let at = |g: &Vec<bool>, x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < gw && (y as usize) < gh && g[y as usize * gw + x as usize];
    // closing: grow then shrink by the disc, which bridges gaps narrower than it
    let mut dil = vec![false; gw * gh];
    for y in 0..gh as i32 {
        for x in 0..gw as i32 {
            if g[y as usize * gw + x as usize] {
                for (dx, dy) in &disc {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < gw && (ny as usize) < gh {
                        dil[ny as usize * gw + nx as usize] = true;
                    }
                }
            }
        }
    }
    let mut closed = vec![false; gw * gh];
    for y in 0..gh as i32 {
        for x in 0..gw as i32 {
            closed[y as usize * gw + x as usize] = g[y as usize * gw + x as usize] || disc.iter().all(|(dx, dy)| at(&dil, x + dx, y + dy));
        }
    }
    // holes filled: whatever the outside can't reach is inside
    let mut outside = vec![false; gw * gh];
    let mut stack: Vec<(i32, i32)> = vec![];
    for x in 0..gw as i32 {
        stack.push((x, 0));
        stack.push((x, gh as i32 - 1));
    }
    for y in 0..gh as i32 {
        stack.push((0, y));
        stack.push((gw as i32 - 1, y));
    }
    while let Some((x, y)) = stack.pop() {
        if x < 0 || y < 0 || x as usize >= gw || y as usize >= gh {
            continue;
        }
        let i = y as usize * gw + x as usize;
        if outside[i] || closed[i] {
            continue;
        }
        outside[i] = true;
        stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    let solid = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < gw && (y as usize) < gh && !outside[y as usize * gw + x as usize];
    // the outer edge: cell sides between solid and outside, joined into loops (corners as points)
    let mut next: std::collections::HashMap<(i32, i32), Vec<(i32, i32)>> = Default::default();
    for y in 0..gh as i32 {
        for x in 0..gw as i32 {
            if !solid(x, y) {
                continue;
            }
            // clockwise on screen (y down): top, right, bottom, left sides
            if !solid(x, y - 1) {
                next.entry((x, y)).or_default().push((x + 1, y));
            }
            if !solid(x + 1, y) {
                next.entry((x + 1, y)).or_default().push((x + 1, y + 1));
            }
            if !solid(x, y + 1) {
                next.entry((x + 1, y + 1)).or_default().push((x, y + 1));
            }
            if !solid(x - 1, y) {
                next.entry((x, y + 1)).or_default().push((x, y));
            }
        }
    }
    let mut best: Vec<(i32, i32)> = vec![];
    let starts: Vec<(i32, i32)> = next.keys().copied().collect();
    let mut used: std::collections::HashSet<((i32, i32), (i32, i32))> = Default::default();
    for s in starts {
        let Some(outs) = next.get(&s).cloned() else { continue };
        for first in outs {
            if used.contains(&(s, first)) {
                continue;
            }
            let mut lp = vec![s];
            let (mut prev, mut cur) = (s, first);
            used.insert((s, first));
            let mut guard = 0;
            while cur != s && guard < 200_000 {
                guard += 1;
                lp.push(cur);
                let cands = next.get(&cur).cloned().unwrap_or_default();
                let pick = if cands.len() <= 1 {
                    cands.first().copied()
                } else {
                    // at a pinch, turn right (keeps the loop around one solid region)
                    let d = (cur.0 - prev.0, cur.1 - prev.1);
                    let right = (-d.1, d.0);
                    cands.iter().copied().find(|c| (c.0 - cur.0, c.1 - cur.1) == right).or(cands.first().copied())
                };
                let Some(nx) = pick else { break };
                used.insert((cur, nx));
                prev = cur;
                cur = nx;
            }
            if lp.len() > best.len() {
                best = lp;
            }
        }
    }
    if best.len() < 4 {
        return None;
    }
    // straight runs collapse to their ends
    let n0 = best.len();
    let raw: Vec<Vec2> = (0..n0)
        .filter(|&i| {
            let (a, b, c) = (best[(i + n0 - 1) % n0], best[i], best[(i + 1) % n0]);
            (b.0 - a.0, b.1 - a.1) != (c.0 - b.0, c.1 - b.1)
        })
        .map(|i| vec2((best[i].0 + ox) as f32 / CUT_RES as f32, (best[i].1 + oy) as f32 / CUT_RES as f32))
        .collect();
    if raw.len() < 3 {
        return None;
    }
    // cut down to `points`: drop the point whose triangle with its neighbours is smallest
    // (weighted by chance for a variant above 0)
    let rnd = |k: u64| -> f32 {
        let mut x = (variant as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ 0x5555;
        x ^= x >> 31;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 29;
        (x >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut poly: Vec<(Vec2, f32)> = raw.iter().enumerate().map(|(k, p)| (*p, if variant == 0 { 1.0 } else { 0.35 + 1.3 * rnd(k as u64 + 11) })).collect();
    let want = points.max(3);
    while poly.len() > want {
        let n = poly.len();
        let mut bi = (f32::MAX, 0usize);
        for i in 0..n {
            let (a, b, c) = (poly[(i + n - 1) % n].0, poly[i].0, poly[(i + 1) % n].0);
            let area = ((b - a).perp_dot(c - a)).abs() * poly[i].1;
            if area < bi.0 {
                bi = (area, i);
            }
        }
        poly.remove(bi.1);
    }
    let simp: Vec<Vec2> = poly.into_iter().map(|p| p.0).collect();
    // how far the cut went inside: the largest distance of an edge point outside the new outline
    let inside = |p: Vec2, poly: &[Vec2]| {
        let mut c = false;
        let n = poly.len();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                c = !c;
            }
        }
        c
    };
    let seg_d = |p: Vec2, a: Vec2, b: Vec2| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        p.distance(a + ab * t)
    };
    // (picture 103: each edge only as far out as the points beside it went inside, not the
    // whole outline by the worst one, so tight parts stay tight)
    let n = simp.len();
    let mut edge_over = vec![0.0f32; n];
    for p in &raw {
        if !inside(*p, &simp) {
            let (e, d) = (0..n).map(|i| (i, seg_d(*p, simp[i], simp[(i + 1) % n]))).fold((0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
            edge_over[e] = edge_over[e].max(d);
        }
    }
    // push every point outward along its corner's bisector (mitred, at most 3x)
    let area: f32 = (0..n).map(|i| simp[i].perp_dot(simp[(i + 1) % n])).sum();
    let s = if area >= 0.0 { 1.0 } else { -1.0 };
    let out: Vec<Vec2> = (0..n)
        .map(|i| {
            let (a, b, c) = (simp[(i + n - 1) % n], simp[i], simp[(i + 1) % n]);
            let n1 = (b - a).perp().normalize_or_zero() * -s;
            let n2 = (c - b).perp().normalize_or_zero() * -s;
            let bis = (n1 + n2).normalize_or(n1);
            let cosh = bis.dot(n1).max(0.34);
            let off = edge_over[(i + n - 1) % n].max(edge_over[i]) + margin;
            let p = b + bis * (off / cosh);
            vec2(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0))
        })
        .collect();
    if out.len() < 3 || !crate::cutout::is_simple(&out) {
        return None;
    }
    // (the side the bisector points: check it went outward, else flip)
    let grew = { let a2: f32 = (0..n).map(|i| out[i].perp_dot(out[(i + 1) % n])).sum(); a2.abs() >= area.abs() };
    if !grew {
        return None;
    }
    let pivot = cut_middle(&out);
    Some((out, pivot))
}

/// The columns and rows of a mask that belong to solid straight strips: opaque over 92% of their
/// length, in runs of 3 or more (a single full line can be a long stem).
fn solid_strip_lines(mask: &[bool], res: usize) -> (Vec<bool>, Vec<bool>) {
    let solid_col: Vec<bool> = (0..res).map(|x| (0..res).filter(|&y| mask[y * res + x]).count() as f32 >= res as f32 * 0.92).collect();
    let solid_row: Vec<bool> = (0..res).map(|y| (0..res).filter(|&x| mask[y * res + x]).count() as f32 >= res as f32 * 0.92).collect();
    let runs = |solid: &[bool]| -> Vec<bool> {
        let mut out = vec![false; solid.len()];
        let mut i = 0;
        while i < solid.len() {
            if solid[i] {
                let mut j = i;
                while j < solid.len() && solid[j] {
                    j += 1;
                }
                if j - i >= 3 {
                    for o in &mut out[i..j] {
                        *o = true;
                    }
                }
                i = j;
            } else {
                i += 1;
            }
        }
        out
    };
    (runs(&solid_col), runs(&solid_row))
}

/// The solid straight strips of a picture (picture 101) as areas in picture units (0..1): each
/// column strip full height, each row strip full width.
pub fn straight_strips(img: &ImageBuf, threshold: f32) -> Vec<Rect> {
    let res = CUT_RES;
    let mask = coverage_mask(img, threshold, res);
    let (cols, rows) = solid_strip_lines(&mask, res);
    let mut out = vec![];
    for (lines, is_col) in [(&cols, true), (&rows, false)] {
        let mut i = 0;
        while i < res {
            if lines[i] {
                let mut j = i;
                while j < res && lines[j] {
                    j += 1;
                }
                let (a, b) = (i as f32 / res as f32, j as f32 / res as f32);
                out.push(if is_col { Rect::new(a, 0.0, b - a, 1.0) } else { Rect::new(0.0, a, 1.0, b - a) });
                i = j;
            } else {
                i += 1;
            }
        }
    }
    out
}

/// Points moved out of the given strips (picture 101: an outline point the margin pushed into a
/// skipped bark strip goes back to the strip's nearest side); the pivot follows as the new lowest
/// point.
pub fn keep_out_of(cut: (Vec<Vec2>, Vec2), strips: &[Rect]) -> (Vec<Vec2>, Vec2) {
    let (mut pts, _) = cut;
    let gap = 0.5 / 160.0;
    for p in pts.iter_mut() {
        for s in strips {
            if s.contains(*p) {
                if s.h >= 0.999 {
                    p.x = if p.x - s.x < s.x + s.w - p.x { s.x - gap } else { s.x + s.w + gap };
                } else {
                    p.y = if p.y - s.y < s.y + s.h - p.y { s.y - gap } else { s.y + s.h + gap };
                }
                *p = vec2(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0));
            }
        }
    }
    let pivot = cut_middle(&pts);
    (pts, pivot)
}

/// Every piece's outline, as `auto_cutout_hulls` finds them, by `cutout_from_hull` (variant 0).
pub fn auto_cutout_islands(img: &ImageBuf, threshold: f32, gap: f32, min_size: f32, points: usize, margin: f32) -> Vec<(Vec<Vec2>, Vec2)> {
    auto_cutout_hulls_ex(img, threshold, gap, min_size, false).iter().filter_map(|h| cutout_from_hull(h, points, margin, 0)).collect()
}

/// The convex hull of a set of points (picture 99: Re-generate falls back on the outline's own).
pub fn hull_of(pts: &[Vec2]) -> Vec<Vec2> {
    convex_hull(pts.to_vec())
}

/// One piece's cutout from its hull (pictures 97, 99): grown by `margin` and cut down to `points`
/// points; the pivot at its lowest point. Variant 0 keeps the points that matter most to the
/// shape; any other number chooses differently (each point's weight scaled by a random factor
/// from 0.35 to 1.65, the margin by 0.6 to 1.4, both from the number), so the same number always
/// gives the same cutout and a person can go back to one they liked.
pub fn cutout_from_hull(hull: &[Vec2], points: usize, margin: f32, variant: u32) -> Option<(Vec<Vec2>, Vec2)> {
    if hull.len() < 3 {
        return None;
    }
    let rnd = |k: u64, salt: u64| -> f32 {
        let mut x = (variant as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9);
        x ^= x >> 31;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 29;
        (x >> 40) as f32 / (1u64 << 24) as f32
    };
    let mg = if variant == 0 { margin } else { margin * (0.6 + 0.8 * rnd(0, 1)) };
    let c = hull.iter().fold(Vec2::ZERO, |a, b| a + *b) / hull.len() as f32;
    let grown: Vec<Vec2> = hull.iter().map(|p| *p + (*p - c).normalize_or_zero() * mg).collect();
    let want = points.max(3);
    let reduced = if variant == 0 {
        reduce_outline(grown, want)
    } else {
        // the same removal of the least useful point, each point's usefulness weighted by chance
        let mut poly: Vec<(Vec2, f32)> = grown.iter().enumerate().map(|(k, p)| (*p, 0.35 + 1.3 * rnd(k as u64 + 7, 2))).collect();
        while poly.len() > want {
            let n = poly.len();
            let mut best = (f32::MAX, 0usize);
            for i in 0..n {
                let (a, b, cc) = (poly[(i + n - 1) % n].0, poly[i].0, poly[(i + 1) % n].0);
                let area = ((b - a).perp_dot(cc - a)).abs() * poly[i].1;
                if area < best.0 {
                    best = (area, i);
                }
            }
            poly.remove(best.1);
        }
        poly.into_iter().map(|p| p.0).collect()
    };
    let out: Vec<Vec2> = reduced.iter().map(|p| vec2(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0))).collect();
    if out.len() < 3 {
        return None;
    }
    // the pivot: the outline's lowest point (largest picture y), where a stem would be
    let pivot = cut_middle(&out);
    Some((out, pivot))
}

/// Ear-clipping triangulation of a simple polygon; returns index triples.
pub fn triangulate(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let mut out = vec![];
    if n < 3 {
        return out;
    }
    let area: f32 = (0..n).map(|i| {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        a.x * b.y - b.x * a.y
    }).sum();
    let mut idx: Vec<usize> = (0..n).collect();
    if area < 0.0 {
        idx.reverse();
    }
    let mut guard = 0;
    while idx.len() > 3 && guard < 10000 {
        guard += 1;
        let m = idx.len();
        let mut found = false;
        for i in 0..m {
            let ia = idx[(i + m - 1) % m];
            let ib = idx[i];
            let ic = idx[(i + 1) % m];
            let (a, b, c) = (poly[ia], poly[ib], poly[ic]);
            if cross2(a, b, c) <= 1e-9 {
                continue;
            }
            let mut inside = false;
            for &j in &idx {
                if j == ia || j == ib || j == ic {
                    continue;
                }
                let p = poly[j];
                if cross2(a, b, p) >= 0.0 && cross2(b, c, p) >= 0.0 && cross2(c, a, p) >= 0.0 {
                    inside = true;
                    break;
                }
            }
            if inside {
                continue;
            }
            out.push([ia, ib, ic]);
            idx.remove(i);
            found = true;
            break;
        }
        if !found {
            // degenerate: fan the rest
            for k in 1..idx.len() - 1 {
                out.push([idx[0], idx[k], idx[k + 1]]);
            }
            return out;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// Where a new cutout's pivot starts (picture 103): the middle of the cutout (the centre of its
/// outline's bounding box), so the marker begins in the view rather than at a far corner.
pub fn cut_middle(pts: &[Vec2]) -> Vec2 {
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    if lo.x > hi.x {
        vec2(0.5, 0.5)
    } else {
        (lo + hi) * 0.5
    }
}