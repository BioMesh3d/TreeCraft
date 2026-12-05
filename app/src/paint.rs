//! Paint mode (pictures 118-119): paint the tree with materials, meshes and vertex colours. Its
//! panel is a brush palette with three tabs - Material, Mesh and Vertex Colors - each with its
//! shapes, its settings and its own Erase switch, then the materials (from the Materials tab) as
//! swatches, the meshes (from the Meshes tab) as a list, and a layers palette like a picture
//! editor's: each layer shown or hidden, with its opacity and blend mode, moved up or down.
//!
//! In the viewport (picture 119, as in ZBrush) a left drag that starts on the tree paints and
//! holds the view still; one that starts off the tree turns the view. A ring shows the brush on
//! the tree under the mouse; Shift + drag erases; [ and ] change the brush size.
//!
//! What's painted is kept on the Tree generator as dabs (model::PaintDab), each fixed to the node
//! it was painted on and on a layer, so it's saved with the tree, undone with Ctrl+Z, and stays on
//! its branch when the tree changes (gen.rs apply_paint draws it).

use crate::app::App;
use crate::model::*;
use crate::props::Rows;
use crate::ui::*;
use macroquad::prelude::*;

pub const BRUSHES: [&str; 3] = ["Material", "Mesh", "Vertex Colors"];

/// The brush alphas (picture 121): the brush's own shape and texture, laid across its face. Round
/// is the plain soft brush; the others are TreeCraft's own patterns, made here from noise.
pub const ALPHAS: [&str; 10] = ["Round", "Clouds", "Speckle", "Spatter", "Cells", "Cracks", "Stripes", "Grain", "Scales", "Lichen"];
const ALPHA_SIZE: usize = 128;

fn hash2(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

fn vnoise2(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash2(xi, yi, s) + (hash2(xi + 1, yi, s) - hash2(xi, yi, s)) * ux;
    let b = hash2(xi, yi + 1, s) + (hash2(xi + 1, yi + 1, s) - hash2(xi, yi + 1, s)) * ux;
    a + (b - a) * uy
}

fn fbm(x: f32, y: f32, s: u32, oct: u32) -> f32 {
    let (mut t, mut amp, mut f, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for k in 0..oct {
        t += vnoise2(x * f, y * f, s + k) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    t / norm
}

/// The nearest and second-nearest distances to scattered points (cells).
fn worley(x: f32, y: f32, s: u32) -> (f32, f32) {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2) = (9.0f32, 9.0f32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (xi + dx, yi + dy);
            let px = cx as f32 + hash2(cx, cy, s);
            let py = cy as f32 + hash2(cx, cy, s + 101);
            let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2)
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Brush alpha `k` at (u, v) across the brush's face (0..1 each way): 0 no paint, 1 full.
pub fn alpha_value(k: usize, u: f32, v: f32) -> f32 {
    match k {
        // Clouds: soft billows
        1 => sstep(0.38, 0.66, fbm(u * 4.0, v * 4.0, 3, 5)),
        // Speckle: many small dots
        2 => 1.0 - sstep(0.12, 0.26, worley(u * 11.0, v * 11.0, 5).0),
        // Spatter: blots of every size
        3 => sstep(0.56, 0.6, fbm(u * 5.0, v * 5.0, 9, 4)).max(1.0 - sstep(0.06, 0.12, worley(u * 18.0, v * 18.0, 13).0)),
        // Cells: patches parted by thin gaps
        4 => sstep(0.04, 0.12, { let w = worley(u * 6.0, v * 6.0, 17); w.1 - w.0 }),
        // Cracks: thin lines between cells
        5 => 1.0 - sstep(0.02, 0.07, { let w = worley(u * 5.0 + fbm(u * 6.0, v * 6.0, 2, 3), v * 5.0, 21); w.1 - w.0 }),
        // Stripes: wavy bands
        6 => sstep(0.35, 0.65, 0.5 + 0.5 * ((u * 9.0 + fbm(u * 3.0, v * 3.0, 4, 3) * 2.5) * std::f32::consts::TAU).sin()),
        // Grain: long fibres along the brush, like bark
        7 => sstep(0.45, 0.72, fbm(u * 26.0, v * 2.5, 31, 4)),
        // Scales: rows of rounded scales
        8 => {
            let row = (v * 7.0).floor();
            let x = u * 7.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
            let (fx, fy) = (x - x.floor() - 0.5, v * 7.0 - row);
            let d = (fx * fx + fy * fy * 0.8).sqrt();
            (1.0 - sstep(0.42, 0.52, d)) * (0.55 + 0.45 * fy)
        }
        // Lichen: round crusts with rings
        9 => {
            let f1 = worley(u * 4.0, v * 4.0, 41).0;
            (1.0 - sstep(0.3, 0.46, f1)) * (0.65 + 0.35 * (f1 * 42.0).cos())
        }
        _ => 1.0,
    }
}

/// How strongly a brush paints at `d` in its own space (the edge at 1), as the paint shader works
/// it out: the soft edge from `hardness`, times the brush alpha across its face.
pub fn brush_alpha_at(k: usize, hardness: f32, d: Vec3) -> f32 {
    let edge = 1.0 - sstep(hardness.min(0.99), 1.0, d.length());
    edge * alpha_value(k, (d.x * 0.5 + 0.5).clamp(0.0, 1.0), (d.y * 0.5 + 0.5).clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

thread_local! {
    static ALPHA_TEX: std::cell::RefCell<Vec<Option<Texture2D>>> = const { std::cell::RefCell::new(Vec::new()) };
    static ALPHA_THUMB: std::cell::RefCell<Vec<Option<Texture2D>>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn alpha_pixels(k: usize, size: usize, thumb: bool) -> Vec<u8> {
    let mut px = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let (u, v) = ((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
            let mut a = alpha_value(k, u, v).clamp(0.0, 1.0);
            if thumb {
                // the palette shows it inside the brush's soft edge
                let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
                a *= 1.0 - sstep(0.6, 1.0, r);
            }
            let c = (a * 255.0).round() as u8;
            let i = (y * size + x) * 4;
            // (thumbnails: white, see-through where the brush doesn't paint - the palette shows
            // them on dark, the brush tip in its colour, picture 122)
            px[i..i + 4].copy_from_slice(&if thumb { [255, 255, 255, c] } else { [c, c, c, c] });
        }
    }
    px
}

/// Brush alpha `k` as a picture for the paint shader (made once).
pub fn alpha_texture(k: usize) -> Texture2D {
    let k = k.min(ALPHAS.len() - 1);
    ALPHA_TEX.with(|c| {
        let mut v = c.borrow_mut();
        if v.len() < ALPHAS.len() {
            v.resize(ALPHAS.len(), None);
        }
        v[k].get_or_insert_with(|| {
            let t = Texture2D::from_rgba8(ALPHA_SIZE as u16, ALPHA_SIZE as u16, &alpha_pixels(k, ALPHA_SIZE, false));
            t.set_filter(FilterMode::Linear);
            t
        })
        .clone()
    })
}

fn alpha_thumb(k: usize) -> Texture2D {
    let k = k.min(ALPHAS.len() - 1);
    ALPHA_THUMB.with(|c| {
        let mut v = c.borrow_mut();
        if v.len() < ALPHAS.len() {
            v.resize(ALPHAS.len(), None);
        }
        v[k].get_or_insert_with(|| Texture2D::from_rgba8(64, 64, &alpha_pixels(k, 64, true))).clone()
    })
}
const MAT_SHAPES: [&str; 3] = ["Round", "Splatter", "Streak (along the branch)"];
const MESH_SHAPES: [&str; 2] = ["Scatter", "Single"];

pub struct PaintUi {
    /// BRUSHES index (the tab).
    pub brush: usize,
    /// The tab's Erase switch (picture 119: no separate eraser tab).
    pub erase: bool,
    pub mat_shape: usize,
    pub mesh_shape: usize,
    /// The brush's radius on the screen (pixels).
    pub size: f32,
    /// Splatter: share of the surface it covers.
    pub strength: f32,
    /// Mesh brush: meshes per dab, and how far apart dabs go (shares of the brush size).
    pub density: i32,
    pub spacing: f32,
    /// Mesh brush: size (tree units), how much it varies, random turn, upright in the world.
    pub scale: f32,
    pub scale_var: f32,
    pub random_turn: bool,
    pub upright: bool,
    /// Mesh brush: use the mesh's own material (its Meshes tab material) instead of the palette's.
    pub mesh_own: bool,
    /// The material painted with, and the mesh (0 card, k mesh k-1).
    pub material: usize,
    pub mesh: usize,
    /// Vertex Colors brush: colour, hardness (the share of the brush at full strength) and flow.
    pub color: [f32; 3],
    pub hardness: f32,
    pub flow: f32,
    /// Material brush (picture 120): its hardness and flow, as the brush's alpha.
    pub mat_hardness: f32,
    pub mat_flow: f32,
    /// Picture 121: the brush alpha (ALPHAS), the AO mask (-1..1), and where the view turns
    /// around in Paint mode (the last painted spot).
    pub alpha: usize,
    pub ao_mask: f32,
    /// model::AO_SOURCES (picture 122).
    pub ao_source: usize,
    pub pivot: Option<Vec3>,
    /// The layer painted on (index into the Tree's paint_layers).
    pub layer: usize,
    drawing: bool,
    last: Vec2,
    /// Under the mouse: the screen point and the brush's radius there in tree units.
    hover: Option<(Vec2, f32)>,
}

impl PaintUi {
    pub fn new() -> Self {
        PaintUi {
            brush: 0,
            erase: false,
            mat_shape: 0,
            mesh_shape: 0,
            size: 40.0,
            strength: 0.6,
            density: 4,
            spacing: 0.6,
            scale: 0.6,
            scale_var: 0.3,
            random_turn: true,
            upright: false,
            mesh_own: true,
            material: 0,
            mesh: 1,
            color: [0.85, 0.25, 0.2],
            hardness: 0.5,
            flow: 0.6,
            mat_hardness: 0.6,
            mat_flow: 0.8,
            alpha: 0,
            ao_mask: 0.0,
            ao_source: 0,
            pivot: None,
            layer: 0,
            drawing: false,
            last: Vec2::ZERO,
            hover: None,
        }
    }
}

/// The node's middle line point nearest `p`: how far along it is (0..1) and the way out from it.
fn anchor_of(app: &App, gen: u32, node: usize, p: Vec3) -> Option<(f32, Vec3)> {
    let g = app.geo.as_ref()?;
    let h = g.hits.iter().find(|h| h.0 == gen && h.1 == node && h.2.len() > 1).or_else(|| g.hits.iter().find(|h| h.0 == gen && h.1 == node))?;
    let pts = &h.2;
    if pts.len() == 1 {
        return Some((0.0, (p - pts[0]).normalize_or(Vec3::Y)));
    }
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>().max(1e-5);
    let (mut best, mut acc) = ((f32::MAX, 0.0f32, Vec3::Y), 0.0f32);
    for w in pts.windows(2) {
        let ab = w[1] - w[0];
        let len = ab.length();
        let f = ((p - w[0]).dot(ab) / ab.length_squared().max(1e-8)).clamp(0.0, 1.0);
        let q = w[0] + ab * f;
        let d = q.distance(p);
        if d < best.0 {
            let out = p - q;
            let tan = ab.normalize_or(Vec3::Y);
            let out = (out - tan * out.dot(tan)).normalize_or(any_perp(tan));
            best = (d, (acc + len * f) / total, out);
        }
        acc += len;
    }
    Some((best.1, best.2))
}

fn any_perp(v: Vec3) -> Vec3 {
    let a = if v.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    v.cross(a).normalize_or(Vec3::Z)
}

/// The Tree generator's layers, with one made when there are none; the active layer kept in range.
fn ensure_layers(app: &mut App) {
    let root = app.root_id();
    if let Some(t) = app.nodes.iter_mut().find(|n| n.id == root) {
        if t.p.paint_layers.is_empty() {
            t.p.paint_layers.push(PaintLayer::new("Layer 1"));
        }
        app.paint.layer = app.paint.layer.min(t.p.paint_layers.len() - 1);
    }
}

impl App {
    /// Tree units per screen pixel at `depth` from the camera.
    fn px_world(&self, depth: f32) -> f32 {
        let fov = self.cam.fov.to_radians();
        let h = if self.cam.ortho { self.cam.view_height() } else { 2.0 * depth.max(0.1) * (fov * 0.5).tan() };
        h / self.viewport.h.max(1.0)
    }

    /// Paint mode's input in the viewport: a left drag that starts on the tree paints (or erases)
    /// and keeps the view still; one that starts off the tree is left to turn the view (picture
    /// 119). Returns true when the mouse was used.
    pub fn paint_input(&mut self, ui: &mut Ui, over: bool, mat: &Mat4) -> bool {
        let m = ui.mouse();
        self.paint.hover = None;
        let under = if over { self.node_under(mat, m) } else { None };
        if over {
            if let Some((_, _, p)) = under {
                let r = self.paint.size * self.px_world(p.distance(self.cam.position()));
                self.paint.hover = Some((m, r));
            }
            // [ and ] change the brush size
            if ui.inp.key(KeyCode::LeftBracket) {
                self.paint.size = (self.paint.size / 1.2).max(4.0);
            }
            if ui.inp.key(KeyCode::RightBracket) {
                self.paint.size = (self.paint.size * 1.2).min(300.0);
            }
        }
        let erase = self.paint.erase || ui.inp.shift;
        if !self.paint.drawing {
            if over && ui.inp.l_pressed && !ui.inp.alt && under.is_some() {
                ensure_layers(self);
                self.paint.drawing = true;
                self.paint.last = m;
                self.paint_dab(mat, m, erase);
                return true;
            }
            return false;
        }
        if !ui.inp.l_down {
            self.paint.drawing = false;
            return true;
        }
        let k = match self.paint.brush {
            1 => self.paint.spacing,
            2 => 0.25,
            _ => 0.35,
        };
        let step = (self.paint.size * k).max(3.0);
        if m.distance(self.paint.last) >= step {
            self.paint.last = m;
            self.paint_dab(mat, m, erase);
        }
        true
    }

    /// One dab of the brush at screen point `m`.
    fn paint_dab(&mut self, mat: &Mat4, m: Vec2, erase: bool) {
        let Some((gen, node, p)) = self.node_under(mat, m) else { return };
        // picture 121: the view turns around where the brush last touched the tree
        self.paint.pivot = Some(p);
        let cam = self.cam.position();
        let r = self.paint.size * self.px_world(p.distance(cam));
        let root = self.root_id();
        let layer = self.paint.layer as u32;
        let kind = self.paint.brush.min(2) as u8;
        if erase {
            // the tab's own paint on the active layer under the brush goes
            let gone: Vec<usize> = match (self.node(root), self.geo.as_ref()) {
                (Some(t), Some(g)) => t.p.paint.iter().enumerate().filter(|(_, d)| d.kind == kind && d.layer == layer && crate::gen::paint_anchor(g, d).map_or(false, |a| a.0.distance(p) < r + d.radius * 0.5)).map(|(k, _)| k).collect(),
                _ => vec![],
            };
            if !gone.is_empty() {
                if let Some(t) = self.nodes.iter_mut().find(|n| n.id == root) {
                    let mut k = 0;
                    t.p.paint.retain(|_| {
                        k += 1;
                        !gone.contains(&(k - 1))
                    });
                }
                self.dirty = true;
            }
            return;
        }
        let base = PaintDab {
            kind,
            gen,
            node: node as u32,
            t: 0.0,
            dir: Vec3::Y,
            radius: r,
            shape: 0,
            strength: 1.0,
            material: self.paint.material,
            mesh: 0,
            scale: 1.0,
            spin: 0.0,
            upright: false,
            seed: macroquad::rand::gen_range(0u32, 1_000_000),
            layer,
            color: [1.0; 3],
            opacity: 1.0,
            hardness: 0.6,
            alpha: 0,
            ao_mask: 0.0,
            ao_source: 0,
        };
        let mut new: Vec<PaintDab> = vec![];
        match kind {
            0 => {
                if self.paint.material >= self.materials.len() {
                    self.set_status("Make a material in the Materials tab first, then pick it in the palette");
                    return;
                }
                let Some((t, dir)) = anchor_of(self, gen, node, p) else { return };
                new.push(PaintDab { t, dir, shape: self.paint.mat_shape as u8, strength: self.paint.strength, hardness: self.paint.mat_hardness, opacity: self.paint.mat_flow, alpha: self.paint.alpha.min(ALPHAS.len() - 1) as u8, ao_mask: self.paint.ao_mask, ao_source: self.paint.ao_source.min(1) as u8, ..base });
            }
            2 => {
                let Some((t, dir)) = anchor_of(self, gen, node, p) else { return };
                new.push(PaintDab { t, dir, strength: self.paint.hardness, color: self.paint.color, opacity: self.paint.flow, ..base });
            }
            _ => {
                let material = self.mesh_brush_material();
                if material >= self.materials.len() {
                    self.set_status("Pick a material for the meshes in the palette (Materials tab)");
                    return;
                }
                let n = if self.paint.mesh_shape == 1 { 1 } else { self.paint.density.max(1) };
                for k in 0..n {
                    // scattered over the brush's disc on the screen
                    let at = if n == 1 || k == 0 && self.paint.mesh_shape == 1 {
                        m
                    } else {
                        let a = macroquad::rand::gen_range(0.0f32, std::f32::consts::TAU);
                        let d = macroquad::rand::gen_range(0.0f32, 1.0).sqrt() * self.paint.size;
                        m + vec2(a.cos(), a.sin()) * d
                    };
                    let Some((g2, n2, p2)) = self.node_under(mat, at) else { continue };
                    let Some((t, dir)) = anchor_of(self, g2, n2, p2) else { continue };
                    let var = 1.0 + self.paint.scale_var * macroquad::rand::gen_range(-1.0f32, 1.0);
                    new.push(PaintDab {
                        gen: g2,
                        node: n2 as u32,
                        t,
                        dir,
                        material,
                        mesh: self.paint.mesh,
                        scale: (self.paint.scale * var).max(0.01),
                        spin: if self.paint.random_turn { macroquad::rand::gen_range(0.0f32, std::f32::consts::TAU) } else { 0.0 },
                        upright: self.paint.upright,
                        seed: macroquad::rand::gen_range(0u32, 1_000_000),
                        ..base.clone()
                    });
                }
            }
        }
        if !new.is_empty() {
            if let Some(t) = self.nodes.iter_mut().find(|n| n.id == root) {
                t.p.paint.extend(new);
            }
            self.dirty = true;
        }
    }

    /// Picture 120: vertex-colour paint shows only while painting vertex colours (whose view
    /// switches to Render > Vertex Colors > Color) or in a Render > Vertex Colors mode.
    pub fn show_vertex_paint(&self) -> bool {
        self.edit_mode == 3 && self.paint.brush == 2 || self.light.mode > 29.5 && self.light.mode < 34.5
    }

    /// The material the Mesh brush paints with: the mesh's own (picture 119: so it keeps its
    /// texture) unless "Use the mesh's material" is off or the mesh has none; else the palette's.
    fn mesh_brush_material(&self) -> usize {
        if self.paint.mesh_own && self.paint.mesh > 0 {
            if let Some(m) = self.meshes.get(self.paint.mesh - 1) {
                if m.ref_material < self.materials.len() {
                    return m.ref_material;
                }
            }
        }
        self.paint.material
    }

    /// The brush ring over the tree under the mouse, and the mode's hint line.
    pub fn draw_paint_cursor(&self) {
        let v = self.viewport;
        let erase = self.paint.erase || is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let col = if erase {
            Color::new(1.0, 0.35, 0.35, 1.0)
        } else {
            match self.paint.brush {
                0 => self.materials.get(self.paint.material).map_or(WHITE, |m| Color::new(m.color[0], m.color[1], m.color[2], 1.0)),
                1 => Color::new(0.35, 0.95, 0.5, 1.0),
                _ => Color::new(self.paint.color[0], self.paint.color[1], self.paint.color[2], 1.0),
            }
        };
        if let Some((p, r)) = self.paint.hover {
            let s = self.paint.size;
            // picture 122: the brush alpha inside the tip, in the brush's colour
            if self.paint.brush == 0 && !erase {
                draw_texture_ex(&alpha_thumb(self.paint.alpha), p.x - s, p.y - s, Color::new(col.r, col.g, col.b, 0.45), DrawTextureParams { dest_size: Some(vec2(s * 2.0, s * 2.0)), ..Default::default() });
            }
            draw_circle_lines(p.x, p.y, s + 1.5, 3.5, Color::new(0.0, 0.0, 0.0, 0.5));
            draw_circle_lines(p.x, p.y, s, 2.0, col);
            let inner = match self.paint.brush {
                0 if self.paint.mat_shape == 1 => Some(self.paint.strength),
                2 => Some(self.paint.hardness),
                _ => None,
            };
            if let Some(f) = inner {
                draw_circle_lines(p.x, p.y, s * f.clamp(0.05, 1.0), 1.0, Color::new(col.r, col.g, col.b, 0.5));
            }
            draw_circle(p.x, p.y, 2.0, col);
            let label = format!("{}{}  {:.2}", if erase { "Erase " } else { "" }, BRUSHES[self.paint.brush.min(2)], r);
            draw_text(&label, p.x + s + 6.0, p.y - 4.0, 15.0, col);
        }
        let t = "Paint: drag on the tree paints, drag off it turns the view, Shift+drag erases, [ ] brush size";
        // (above the status line)
        draw_rectangle(v.x + 38.0, v.y + v.h - 74.0, 690.0, 20.0, Color::new(0.0, 0.0, 0.0, 0.45));
        draw_text(t, v.x + 44.0, v.y + v.h - 59.0, 16.0, self.prefs.color("picked"));
    }
}

/// TM_PAINTTEST=<log> (pictures 118-119, for checking): in an empty scene, grows a trunk with
/// branches, makes two materials, paints the trunk with the first, scatters cards on the branches
/// with the second, paints vertex colours on a second, half-see-through Multiply layer, then
/// erases one spot; log.txt says what each step did.
pub fn paint_test(app: &mut App, frame: usize) {
    let Ok(out) = std::env::var("TM_PAINTTEST") else { return };
    let log = |s: &str| {
        let old = std::fs::read_to_string(&out).unwrap_or_default();
        let _ = std::fs::write(&out, format!("{}{}\n", old, s));
    };
    match frame {
        8 => {
            let mut parent = app.root_id();
            for name in ["Trunk", "Big Branches"] {
                if let Some(makes) = crate::templates::make(&[name.to_string()]) {
                    for mk in makes {
                        if let crate::templates::Make::Gen(t) = mk {
                            let id = app.add_node(t.kind, parent);
                            if let Some(n) = app.nodes.iter_mut().find(|n| n.id == id) {
                                n.name = t.name.clone();
                                crate::templates::apply(&mut n.p, &t);
                            }
                            parent = id;
                        }
                    }
                }
            }
            for (name, c) in [("Bark", [1.0, 1.0, 1.0]), ("Red paint", [0.85, 0.15, 0.12]), ("Green leaves", [0.2, 0.75, 0.25])] {
                let mut m = crate::model::Material::new(name, 0);
                m.color = c;
                // (picture 122: materials aren't Paintable until ticked)
                m.paintable = true;
                // (picture 119: a gradient material used to paint white)
                if name == "Red paint" {
                    m.grad_on = true;
                    m.grad_base = [0.9, 0.1, 0.1];
                    m.grad_color = [0.9, 0.1, 0.1];
                }
                app.materials.push(m);
            }
            app.dirty = true;
            app.regenerate();
            app.frame_tree();
            app.set_edit_mode(3);
        }
        20 => {
            let mat = app.view_matrix();
            let tris0 = app.geo_stats.0;
            let trunk = app.nodes.iter().find(|n| n.kind == Kind::Trunk).map(|n| n.id);
            let branch = app.nodes.iter().find(|n| n.kind == Kind::Branch).map(|n| n.id);
            let spots = |app: &App, id: Option<u32>, n: usize| -> Vec<Vec2> {
                let Some(g) = app.geo.as_ref() else { return vec![] };
                g.hits.iter().filter(|h| Some(h.0) == id && h.2.len() > 1).take(n).filter_map(|h| app.to_screen(&mat, h.2[h.2.len() / 3])).filter(|p| app.viewport.contains(*p)).collect()
            };
            ensure_layers(app);
            app.paint.brush = 0;
            app.paint.material = 1;
            app.paint.size = 60.0;
            let ts = spots(app, trunk, 1);
            for p in &ts {
                app.paint_dab(&mat, *p, false);
            }
            app.paint.brush = 1;
            app.paint.material = 2;
            app.paint.mesh = 0;
            app.paint.scale = 1.5;
            let bs = spots(app, branch, 6);
            for p in &bs {
                app.paint_dab(&mat, *p, false);
            }
            // a second layer: Multiply at 50%, vertex colours on the trunk
            let root = app.root_id();
            if let Some(t) = app.nodes.iter_mut().find(|n| n.id == root) {
                t.p.paint_layers.push(PaintLayer { name: "Shade".into(), visible: true, opacity: 0.5, blend: 1 });
            }
            app.paint.layer = 1;
            app.paint.brush = 2;
            app.paint.color = [0.1, 0.2, 0.9];
            for p in &ts {
                app.paint_dab(&mat, *p + vec2(0.0, 30.0), false);
            }
            // and a material dab there, drawn blended over the tree
            app.paint.brush = 0;
            for p in &ts {
                app.paint_dab(&mat, *p - vec2(0.0, 40.0), false);
            }
            app.paint.layer = 0;
            let dabs = app.node(root).map_or(0, |t| t.p.paint.len());
            log(&format!("painted: {} trunk spot(s), {} branch spot(s) -> {} dab(s) kept on the Tree; triangles before {}", ts.len(), bs.len(), dabs, tris0));
            TEST_SPOT.with(|s| s.set(ts.first().copied()));
        }
        26 => {
            let root = app.root_id();
            let count = |k: u8| app.node(root).map_or(0, |t| t.p.paint.iter().filter(|d| d.kind == k).count());
            log(&format!("after growing: triangles {}; material dabs {}, mesh dabs {}, vertex-colour dabs {}", app.geo_stats.0, count(0), count(1), count(2)));
            if let Some(g) = app.geo.as_ref() {
                // the painted material's colour (its gradient) and the vertex colours
                let blue = g.mats.values().flat_map(|m| m.chunks.iter()).flat_map(|c| c.v.iter()).filter(|v| v.color[2] as i32 - v.color[0] as i32 > 20).count();
                let backs = g.mats.get(&2).map_or(0, |m| m.chunks.iter().map(|c| c.i.len() / 3).sum::<usize>());
                log(&format!("blue-tinted vertices {}, card triangles (with backs) {}, parts drawn over the tree {}", blue, backs, g.paint_parts.len()));
                // picture 120: brush paint is cut to the brush - every corner within 1.5 of its dab's
                // middle (in brush units), and carries the gradient's red as its tint
                for p in g.paint_parts.iter().filter(|p| p.decal) {
                    let vs: Vec<&Vertex> = p.geo.chunks.iter().flat_map(|c| c.v.iter()).collect();
                    let far = vs.iter().map(|v| vec3(v.color[0] as f32, v.color[1] as f32, v.color[2] as f32) / 255.0 * 4.0 - Vec3::splat(2.0)).map(|d| d.length()).fold(0.0f32, f32::max);
                    let inside = vs.iter().filter(|v| (vec3(v.color[0] as f32, v.color[1] as f32, v.color[2] as f32) / 255.0 * 4.0 - Vec3::splat(2.0)).length() < 1.0).count();
                    log(&format!("brush paint: {} triangles, {} of {} corners inside the brush, farthest corner {:.2} brush radii out; tint {:?}, hardness {:.2}, flow {:.2}", vs.len() / 3, inside, vs.len(), far, p.tint, p.hardness, p.flow));
                    // picture 122: none of it on the far side (out of the surface, z, never behind)
                    let behind = vs.iter().filter(|v| (v.color[2] as f32 / 255.0 * 4.0 - 2.0) < -0.75).count();
                    log(&format!("  corners deep behind the brush (far side): {}", behind));
                }
                // the viewport's copy without the vertex paint
                let shown = crate::render::upload_vc(g, false);
                let blue_shown = shown.parts.iter().flat_map(|(_, ms)| ms.iter()).flat_map(|m| m.vertices.iter()).filter(|v| v.color[2] as i32 - v.color[0] as i32 > 20).count();
                log(&format!("vertex paint in the default view: {} blue-tinted vertices (painting vertex colours shows them: {})", blue_shown, app.show_vertex_paint()));
            }
            let s = crate::treefile::write(app);
            let back = crate::treefile::parse(&s).ok().and_then(|d| d.nodes.into_iter().find(|n| n.kind == Kind::Tree)).map_or((0, 0), |t| (t.p.paint.len(), t.p.paint_layers.len()));
            log(&format!("saved and read back: {} dab(s), {} layer(s)", back.0, back.1));
            // erase where the trunk was painted (the Material tab's Erase, on layer 1)
            if let Some(p) = TEST_SPOT.with(|s| s.get()) {
                let mat = app.view_matrix();
                app.paint.brush = 0;
                app.paint_dab(&mat, p, true);
                log(&format!("erased the trunk spot: material dabs left {}, vertex dabs left {}", count_kind(app, 0), count_kind(app, 2)));
            }
            // hide the Shade layer
            if let Some(t) = app.nodes.iter_mut().find(|n| n.id == root) {
                if let Some(l) = t.p.paint_layers.get_mut(1) {
                    l.visible = false;
                }
            }
            app.dirty = true;
        }
        32 => {
            let blue = app.geo.as_ref().map_or(0, |g| g.mats.values().flat_map(|m| m.chunks.iter()).flat_map(|c| c.v.iter()).filter(|v| v.color[2] as i32 - v.color[0] as i32 > 20).count());
            log(&format!("after erasing and hiding the Shade layer: triangles {}, blue-tinted vertices {}", app.geo_stats.0, blue));
            // paint the trunk again, for the picture
            if let Some(p) = TEST_SPOT.with(|s| s.get()) {
                let mat = app.view_matrix();
                app.paint.brush = 0;
                app.paint.material = 1;
                app.paint.size = 45.0;
                // picture 121: the Lichen alpha, more paint in the bark's dark parts
                app.paint.alpha = 9;
                app.paint.ao_mask = 0.7;
                for k in 0..6 {
                    app.paint_dab(&mat, p + vec2(-30.0 + k as f32 * 12.0, k as f32 * 8.0), false);
                }
                app.paint.alpha = 0;
                app.paint.ao_mask = 0.0;
            }
        }
        40 => {
            // the painted parts on their own, as OBJ
            let dir = std::path::Path::new(&out).parent().map(|d| d.to_path_buf()).unwrap_or_default();
            let path = dir.join("painted_only.obj");
            let o = crate::export::ExportOpts { file_type: 1, paint: 2, copy_textures: false, ..Default::default() };
            match app.write_export(&path, &o) {
                Ok(n) => {
                    let s = std::fs::read_to_string(&path).unwrap_or_default();
                    let coloured = s.lines().filter(|l| l.starts_with("v ") && l.split_whitespace().count() == 7).count();
                    let objects: Vec<&str> = s.lines().filter(|l| l.starts_with("o ")).collect();
                    log(&format!("exported only the painted parts: {} part(s) {:?}, {} coloured points", n, objects, coloured));
                }
                Err(e) => log(&format!("export failed: {}", e)),
            }
            let full = crate::export::ExportOpts { file_type: 1, paint: 1, copy_textures: false, ..Default::default() };
            let n = app.write_export(&dir.join("no_paint.obj"), &full).unwrap_or(0);
            log(&format!("exported without paint: {} part(s)", n));
            if let Some(g) = app.geo.as_ref() {
                for p in g.paint_parts.iter().filter(|p| p.decal) {
                    log(&format!("brush paint part: alpha {} ({}), AO mask {:.2}, painted surface material {}", p.alpha, ALPHAS[p.alpha as usize], p.ao_mask, p.base_material));
                }
            }
            // the view turns around the last painted spot: it stays put on the screen
            if let Some(pv) = app.paint.pivot {
                let before = app.to_screen(&app.view_matrix(), pv);
                app.cam.orbit_about(80.0, 25.0, pv);
                let after = app.to_screen(&app.view_matrix(), pv);
                log(&format!("orbit about the painted spot: on screen before {:?}, after {:?}", before, after));
                app.cam.orbit_about(-80.0, -25.0, pv);
            }
            // a material that isn't Paintable leaves the palette
            app.materials[2].paintable = false;
            let shown = app.materials.iter().filter(|m| m.paintable).count();
            log(&format!("paintable materials after unticking one: {} of {}", shown, app.materials.len()));
            app.materials[2].paintable = true;
            // picture 123: look from the other side; the paint must stay hidden behind the trunk
            // (TM_PAINTBACK=0 keeps the front view, for comparing)
            if let Ok(side) = std::env::var("TM_PAINTBACK") {
                // one dab in the middle of the trunk's front, nothing else
                let root = app.root_id();
                if let Some(t) = app.nodes.iter_mut().find(|n| n.id == root) {
                    t.p.paint.clear();
                    t.p.paint_layers.truncate(1);
                }
                app.paint.layer = 0;
                let mat = app.view_matrix();
                let trunk = app.nodes.iter().find(|n| n.kind == Kind::Trunk).map(|n| n.id);
                let spot = app.geo.as_ref().and_then(|g| g.hits.iter().find(|h| Some(h.0) == trunk && h.2.len() > 1).map(|h| h.2[h.2.len() / 4]));
                if let Some(c) = spot {
                    if let Some(s) = app.to_screen(&mat, c) {
                        app.paint.brush = 0;
                        app.paint.material = 1;
                        app.paint.alpha = 0;
                        app.paint.size = 25.0;
                        app.paint_dab(&mat, s, false);
                    }
                }
                if let Some(t) = app.node(root) {
                    for d in t.p.paint.iter() {
                        log(&format!("dab on node {} t {:.2} out {:.2?}; camera looks from {:.2?}", d.node, d.t, d.dir, (app.cam.position() - app.cam.target).normalize()));
                    }
                }
                if let (Some(c), true) = (spot, side != "0") {
                    app.cam.target = c;
                    app.cam.yaw += std::f32::consts::PI;
                    app.cam.pitch = 0.0;
                    app.cam.dist = 12.0;
                } else if let Some(c) = spot {
                    app.cam.target = c;
                    app.cam.pitch = 0.0;
                    app.cam.dist = 12.0;
                }
            }
        }
        _ => {}
    }
}

fn count_kind(app: &App, k: u8) -> usize {
    app.node(app.root_id()).map_or(0, |t| t.p.paint.iter().filter(|d| d.kind == k).count())
}

thread_local! {
    static TEST_SPOT: std::cell::Cell<Option<Vec2>> = const { std::cell::Cell::new(None) };
}

/// The Paint panel in the Properties panel (pictures 118-119).
pub fn paint_rows(rows: &mut Rows, app: &mut App) {
    ensure_layers(app);
    // the brushes: three tabs
    rows.section("Brushes");
    {
        let ui = &mut *rows.ui;
        let (x, y, w) = (rows.x, rows.y, rows.w);
        let bw = (w - 8.0) / 3.0;
        for (k, name) in BRUSHES.iter().enumerate() {
            let r = Rect::new(x + k as f32 * (bw + 4.0), y, bw, 46.0);
            let on = app.paint.brush == k;
            let hot = ui.hover(r);
            draw_round_rect(r, 6.0, if on { C_ACCENT } else if hot { C_BTN_HOT } else { C_BTN });
            let c = vec2(r.x + r.w * 0.5, r.y + 17.0);
            match k {
                0 => {
                    // a brush tip with paint
                    draw_triangle(c + vec2(-4.0, 8.0), c + vec2(4.0, 8.0), c + vec2(0.0, -9.0), Color::new(0.95, 0.75, 0.3, 1.0));
                    draw_rectangle(c.x - 3.0, c.y + 8.0, 6.0, 4.0, WHITE);
                }
                1 => {
                    // a little scattered leaf trio
                    for (dx, dy) in [(-7.0, 2.0), (0.0, -5.0), (7.0, 3.0)] {
                        draw_ellipse(c.x + dx, c.y + dy, 3.5, 6.0, 0.0, Color::new(0.4, 0.9, 0.45, 1.0));
                    }
                }
                _ => {
                    // three colour dots
                    for (dx, dy, cc) in [(-6.0, 3.0, Color::new(0.95, 0.3, 0.3, 1.0)), (6.0, 3.0, Color::new(0.3, 0.55, 1.0, 1.0)), (0.0, -6.0, Color::new(0.4, 0.95, 0.4, 1.0))] {
                        draw_circle(c.x + dx, c.y + dy, 5.0, cc);
                    }
                }
            }
            ui.text_center(name, Rect::new(r.x, r.y + 28.0, r.w, 16.0), 12.0, if on || hot { WHITE } else { C_TEXT });
            ui.record(&format!("paint.brush.{}", name), r);
            if hot {
                ui.tooltip = Some(match k {
                    0 => "Material brush: lay a material over the bark (or leaves) you paint on",
                    1 => "Mesh brush: scatter the picked mesh over the surface you paint on",
                    _ => "Vertex Colors brush: colour the surface itself, softly at the edge",
                }.into());
            }
            if ui.clicked(r) {
                app.paint.brush = k;
            }
        }
        rows.y += 54.0;
    }
    // each tab's Erase switch: Paint | Erase
    {
        let ui = &mut *rows.ui;
        let (x, y, w) = (rows.x, rows.y, rows.w);
        let hw = (w - 4.0) / 2.0;
        for (k, name) in ["Paint", "Erase"].iter().enumerate() {
            let r = Rect::new(x + k as f32 * (hw + 4.0), y, hw, 22.0);
            let on = app.paint.erase == (k == 1);
            let hot = ui.hover(r);
            let col = if on && k == 1 { Color::new(0.75, 0.25, 0.28, 1.0) } else if on { C_ACCENT } else if hot { C_BTN_HOT } else { C_BTN };
            draw_round_rect(r, 4.0, col);
            ui.text_center(name, r, 12.5, if on || hot { WHITE } else { C_TEXT });
            ui.record(&format!("paint.{}", name.to_lowercase()), r);
            if hot {
                ui.tooltip = Some(if k == 1 { "Erase: take this tab's paint off the active layer (Shift + drag does it too)" } else { "Paint with this brush" }.into());
            }
            if ui.clicked(r) {
                app.paint.erase = k == 1;
            }
        }
        rows.y += 28.0;
    }
    let shapes: Vec<String>;
    match app.paint.brush {
        0 => {
            shapes = MAT_SHAPES.iter().map(|s| s.to_string()).collect();
            rows.combo("shape", "Shape", &shapes, &mut app.paint.mat_shape);
            rows.f("size", "Size (pixels)", &mut app.paint.size, 4.0, 300.0, 0);
            rows.f("mhard", "Hardness", &mut app.paint.mat_hardness, 0.0, 0.99, 2);
            rows.f("mflow", "Flow", &mut app.paint.mat_flow, 0.02, 1.0, 2);
            if app.paint.mat_shape == 1 {
                rows.f("strength", "Coverage", &mut app.paint.strength, 0.05, 1.0, 2);
            }
            rows.f("aomask", "AO mask", &mut app.paint.ao_mask, -1.0, 1.0, 2);
            if app.paint.ao_mask != 0.0 {
                let srcs: Vec<String> = AO_SOURCES.iter().map(|s| s.to_string()).collect();
                rows.combo("aosrc", "AO from", &srcs, &mut app.paint.ao_source);
                if app.paint.ao_source == 1 {
                    rows.note("Needs a picture in the bark material's AO slot; without one, no AO effect.");
                }
            }
            alpha_grid(rows, app);
        }
        1 => {
            shapes = MESH_SHAPES.iter().map(|s| s.to_string()).collect();
            rows.combo("mshape", "Shape", &shapes, &mut app.paint.mesh_shape);
            rows.f("size", "Size (pixels)", &mut app.paint.size, 4.0, 300.0, 0);
            if app.paint.mesh_shape == 0 {
                rows.i("density", "Meshes per dab", &mut app.paint.density, 1, 30);
                rows.f("spacing", "Spacing", &mut app.paint.spacing, 0.1, 3.0, 2);
            }
            rows.f("scale", "Mesh size", &mut app.paint.scale, 0.02, 20.0, 2);
            rows.f("scalevar", "Size variation", &mut app.paint.scale_var, 0.0, 1.0, 2);
            rows.b("turn", "Random turn", &mut app.paint.random_turn);
            rows.b("upright", "Upright in the world", &mut app.paint.upright);
            rows.b("own", "Use the mesh's material", &mut app.paint.mesh_own);
        }
        _ => {
            rows.color("vcolor", "Colour", &mut app.paint.color);
            rows.f("size", "Size (pixels)", &mut app.paint.size, 4.0, 300.0, 0);
            rows.f("hardness", "Hardness", &mut app.paint.hardness, 0.0, 0.99, 2);
            rows.f("flow", "Flow", &mut app.paint.flow, 0.02, 1.0, 2);
        }
    }
    // the materials: swatches (the Mesh tab uses them when the mesh has no material of its own)
    let mesh_uses_own = app.paint.brush == 1 && app.mesh_brush_material() != app.paint.material;
    if app.paint.brush == 0 || app.paint.brush == 1 && !mesh_uses_own {
        rows.section("Materials");
        // picture 121: only the materials marked Paintable (Materials tab > Settings > Main)
        let shown: Vec<usize> = (0..app.materials.len()).filter(|k| app.materials[*k].paintable && !app.materials[*k].is_set).collect();
        if app.materials.is_empty() {
            rows.note("No materials yet: make some in the Materials tab.");
        } else if shown.is_empty() {
            rows.note("No paintable materials: tick Paintable in a material's Settings.");
        } else {
            if !shown.contains(&app.paint.material) {
                app.paint.material = shown[0];
            }
            let ui = &mut *rows.ui;
            let (x, w) = (rows.x, rows.w);
            let cell = 38.0;
            let per = ((w + 4.0) / (cell + 4.0)).floor().max(1.0) as usize;
            for (slot, &k) in shown.iter().enumerate() {
                let m = &app.materials[k];
                let (row, col) = (slot / per, slot % per);
                let r = Rect::new(x + col as f32 * (cell + 4.0), rows.y + row as f32 * (cell + 4.0), cell, cell);
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(m.color[0], m.color[1], m.color[2], 1.0));
                if let Some(t) = &m.tex {
                    // tinted with the material's colour, as the viewport shows it
                    draw_texture_ex(t, r.x, r.y, Color::new(m.color[0], m.color[1], m.color[2], 1.0), DrawTextureParams { dest_size: Some(vec2(r.w, r.h)), ..Default::default() });
                }
                let on = app.paint.material == k;
                draw_rectangle_lines(r.x, r.y, r.w, r.h, if on { 3.0 } else { 1.0 }, if on { WHITE } else { C_LINE });
                ui.record(&format!("paint.mat.{}", m.name), r);
                if ui.hover(r) {
                    ui.tooltip = Some(m.name.clone());
                }
                if ui.clicked(r) {
                    app.paint.material = k;
                }
            }
            let nrows = (shown.len() + per - 1) / per;
            rows.y += nrows as f32 * (cell + 4.0) + 4.0;
            let name = app.materials.get(app.paint.material).map(|m| m.name.clone()).unwrap_or_default();
            rows.info("Painting with", &name);
        }
    }
    // the meshes: a list
    if app.paint.brush == 1 {
        rows.section("Meshes");
        let mut names = vec!["Card (plain)".to_string()];
        names.extend(app.meshes.iter().map(|m| m.name.clone()));
        app.paint.mesh = app.paint.mesh.min(names.len() - 1);
        let ui = &mut *rows.ui;
        for (k, n) in names.iter().enumerate() {
            let r = Rect::new(rows.x, rows.y, rows.w, 22.0);
            let on = app.paint.mesh == k;
            let hot = ui.hover(r);
            if on {
                draw_round_rect(r, 4.0, C_ACCENT);
            } else if hot {
                draw_round_rect(r, 4.0, C_BTN_HOT);
            }
            ui.text_fit(n, r.x + 8.0, r.y + 4.0, r.w - 16.0, 12.5, if on { WHITE } else { C_TEXT });
            ui.record(&format!("paint.mesh.{}", n), r);
            if ui.clicked(r) {
                app.paint.mesh = k;
            }
            rows.y += 24.0;
        }
        rows.y += 4.0;
        if mesh_uses_own {
            let name = app.materials.get(app.mesh_brush_material()).map(|m| m.name.clone()).unwrap_or_default();
            rows.info("Material", &name);
        }
    }
    layer_rows(rows, app);
    rows.section("Paint on this tree");
    let (nm, nx, nv) = app.nodes.iter().find(|n| n.kind == Kind::Tree).map_or((0, 0, 0), |t| {
        let c = |k: u8| t.p.paint.iter().filter(|d| d.kind == k).count();
        (c(0), c(1), c(2))
    });
    rows.info("Material dabs", &nm.to_string());
    rows.info("Painted meshes", &nx.to_string());
    rows.info("Colour dabs", &nv.to_string());
    // picture 121: the painted parts on their own, as a mesh file (File > Export... can add them
    // to the whole tree)
    if rows.button("export", "Export painted parts...") {
        let keep = app.export_opts.paint;
        app.export_opts.paint = 2;
        app.export_mesh();
        app.export_opts.paint = keep;
    }
    if rows.button("clear", "Clear all paint") {
        let root = app.root_id();
        if let Some(t) = app.nodes.iter_mut().find(|n| n.id == root) {
            t.p.paint.clear();
        }
        app.dirty = true;
        app.set_status("All paint cleared (Ctrl+Z brings it back)");
    }
    rows.note("Drag on the tree to paint; drag off it to turn the view.");
}

/// The brush alphas (picture 121) as a grid of pictures; a click picks one.
fn alpha_grid(rows: &mut Rows, app: &mut App) {
    // picture 122: the heading names the alpha in use, and its tile is lit
    rows.section(&format!("Brush alpha: {}", ALPHAS[app.paint.alpha.min(ALPHAS.len() - 1)]));
    let ui = &mut *rows.ui;
    let (x, w) = (rows.x, rows.w);
    let cell = 44.0;
    let per = ((w + 4.0) / (cell + 4.0)).floor().max(1.0) as usize;
    for (k, name) in ALPHAS.iter().enumerate() {
        let (row, col) = (k / per, k % per);
        let r = Rect::new(x + col as f32 * (cell + 4.0), rows.y + row as f32 * (cell + 18.0), cell, cell);
        let on = app.paint.alpha == k;
        let hot = ui.hover(r);
        if on {
            draw_rectangle(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 20.0, C_ACCENT);
        }
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.08, 0.08, 0.09, 1.0));
        draw_texture_ex(&alpha_thumb(k), r.x + 2.0, r.y + 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(r.w - 4.0, r.h - 4.0)), ..Default::default() });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, if on { 2.0 } else { 1.0 }, if on { WHITE } else if hot { WHITE } else { C_LINE });
        ui.text_center(name, Rect::new(r.x - 2.0, r.y + r.h + 1.0, r.w + 4.0, 14.0), 10.5, if on { WHITE } else { C_TEXT_DIM });
        ui.record(&format!("paint.alpha.{}", name), r);
        if hot {
            ui.tooltip = Some(format!("Brush alpha: {}", name));
        }
        if ui.clicked(r) {
            app.paint.alpha = k;
        }
    }
    let nrows = (ALPHAS.len() + per - 1) / per;
    rows.y += nrows as f32 * (cell + 18.0) + 2.0;
}

/// The layers palette (picture 119), like a picture editor's: the top layer first, each with its
/// eye (shown or hidden), name, blend mode and opacity; a click makes one the layer painted on.
/// Under it: New, Delete, Up and Down, then the active layer's name, opacity and blend mode.
fn layer_rows(rows: &mut Rows, app: &mut App) {
    rows.section("Layers");
    let root = app.root_id();
    let Some(ti) = app.nodes.iter().position(|n| n.id == root) else { return };
    let before = app.nodes[ti].p.paint_layers.clone();
    let mut layers = before.clone();
    let counts: Vec<usize> = (0..layers.len()).map(|l| app.nodes[ti].p.paint.iter().filter(|d| d.layer as usize == l).count()).collect();
    let mut active = app.paint.layer.min(layers.len().saturating_sub(1));
    {
        let ui = &mut *rows.ui;
        for l in (0..layers.len()).rev() {
            let r = Rect::new(rows.x, rows.y, rows.w, 26.0);
            let on = l == active;
            let hot = ui.hover(r);
            draw_round_rect(r, 4.0, if on { C_ACCENT } else if hot { C_BTN_HOT } else { C_BTN });
            // the eye
            let eye = Rect::new(r.x + 3.0, r.y + 3.0, 20.0, 20.0);
            let ec = if layers[l].visible { WHITE } else { Color::new(1.0, 1.0, 1.0, 0.25) };
            draw_ellipse_lines(eye.x + 10.0, eye.y + 10.0, 7.5, 4.5, 0.0, 1.4, ec);
            if layers[l].visible {
                draw_circle(eye.x + 10.0, eye.y + 10.0, 2.4, ec);
            } else {
                draw_line(eye.x + 3.0, eye.y + 16.0, eye.x + 17.0, eye.y + 4.0, 1.4, ec);
            }
            ui.record(&format!("paint.layer.eye.{}", l), eye);
            let label = format!("{}  ({})", layers[l].name, counts[l]);
            ui.text_fit(&label, r.x + 28.0, r.y + 6.0, r.w - 130.0, 12.5, if on || hot { WHITE } else { C_TEXT });
            let info = format!("{} {:.0}%", BLEND_MODES[(layers[l].blend as usize).min(BLEND_MODES.len() - 1)], layers[l].opacity * 100.0);
            let iw = ui.text_w(&info, 11.5);
            ui.text_fit(&info, r.x + r.w - iw - 8.0, r.y + 7.0, 100.0, 11.5, if on { WHITE } else { C_TEXT_DIM });
            ui.record(&format!("paint.layer.{}", layers[l].name), r);
            if ui.clicked(eye) {
                layers[l].visible = !layers[l].visible;
            } else if ui.clicked(r) {
                active = l;
            }
            rows.y += 28.0;
        }
    }
    // New, Delete, Up, Down
    let mut action = None;
    {
        let ui = &mut *rows.ui;
        let bw = (rows.w - 12.0) / 4.0;
        for (k, name) in ["New", "Delete", "Up", "Down"].iter().enumerate() {
            let r = Rect::new(rows.x + k as f32 * (bw + 4.0), rows.y, bw, 22.0);
            if ui.button(&format!("paint.layer.{}", name.to_lowercase()), r, name) {
                action = Some(k);
            }
        }
        rows.y += 28.0;
    }
    let mut remap: Option<Vec<Option<u32>>> = None;
    match action {
        Some(0) => {
            layers.push(PaintLayer::new(&format!("Layer {}", layers.len() + 1)));
            active = layers.len() - 1;
        }
        Some(1) if layers.len() > 1 => {
            // its paint goes with it
            let gone = active;
            layers.remove(gone);
            remap = Some((0..=layers.len()).map(|l| if l == gone { None } else if l > gone { Some(l as u32 - 1) } else { Some(l as u32) }).collect());
            active = active.min(layers.len() - 1);
        }
        Some(1) => app.set_status("The last layer stays: Clear all paint empties it"),
        Some(2) if active + 1 < layers.len() => {
            layers.swap(active, active + 1);
            remap = Some((0..layers.len()).map(|l| Some(if l == active { active + 1 } else if l == active + 1 { active } else { l } as u32)).collect());
            active += 1;
        }
        Some(3) if active > 0 => {
            layers.swap(active, active - 1);
            remap = Some((0..layers.len()).map(|l| Some(if l == active { active - 1 } else if l == active - 1 { active } else { l } as u32)).collect());
            active -= 1;
        }
        _ => {}
    }
    if let Some(l) = layers.get_mut(active) {
        rows.text("lname", "Layer name", &mut l.name);
        rows.f("lopacity", "Opacity", &mut l.opacity, 0.0, 1.0, 2);
        let modes: Vec<String> = BLEND_MODES.iter().map(|s| s.to_string()).collect();
        let mut b = l.blend as usize;
        rows.combo("lblend", "Blend mode", &modes, &mut b);
        l.blend = b as u8;
        rows.b("lshow", "Shown", &mut l.visible);
    }
    app.paint.layer = active;
    if layers != before || remap.is_some() {
        let t = &mut app.nodes[ti];
        t.p.paint_layers = layers;
        if let Some(map) = remap {
            t.p.paint.retain_mut(|d| match map.get(d.layer as usize).copied().flatten() {
                Some(n) => {
                    d.layer = n;
                    true
                }
                None => false,
            });
        }
        app.dirty = true;
    }
}
