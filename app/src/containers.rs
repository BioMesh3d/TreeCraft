//! Containers (picture 110). An asset dragged from the Asset Browser into the Generation editor
//! (and File > Append scene / Link scene) arrives as one node: a container holding all the
//! asset's generators, with its own Tree, inside its settings (Params::contents). It isn't
//! connected to anything at first; once linked to the Tree, a trunk or a branch it grows:
//!
//! - on the Tree, its generators grow as a tree of their own, then the result is moved, turned
//!   and sized by the container's Position, Rotation and Scale (the generators stay as they are);
//! - on a trunk or branch, its top generators grow along that generator like its own children,
//!   sized by Scale.
//!
//! Its Properties panel shows only those transforms. A double-click opens it in a tab of its own
//! in the Generation editor, where its generators can be picked and changed like any others; a
//! linked container's generators stay locked there too.

use crate::app::{App, Sel};
use crate::gen::TreeGeo;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// A Link's `src` for a linked container (the whole file, not one generator).
pub const CONTAINER_SRC: u32 = u32::MAX;
/// Generators grown from a container on a trunk or branch get ids from here up.
const FLAT_BASE: u32 = 0x4000_0000;
const FLAT_SPAN: u32 = 4096;

pub fn is_container(n: &Node) -> bool {
    n.p.extra.get("Container").map_or(false, |v| *v > 0.5)
}

fn ex(p: &Params, k: &str, d: f32) -> f32 {
    p.extra.get(k).map_or(d, |v| *v as f32)
}

/// The container's Position, Rotation (degrees) and Scale.
pub fn transform_of(p: &Params) -> (Vec3, Vec3, f32) {
    (
        vec3(ex(p, "Container:Position X", 0.0), ex(p, "Container:Position Y", 0.0), ex(p, "Container:Position Z", 0.0)),
        vec3(ex(p, "Container:Rotation X", 0.0), ex(p, "Container:Rotation Y", 0.0), ex(p, "Container:Rotation Z", 0.0)),
        ex(p, "Container:Scale", 1.0).max(0.001),
    )
}

fn matrix_of(p: &Params) -> Mat4 {
    let (pos, rot, s) = transform_of(p);
    let q = Quat::from_euler(EulerRot::YXZ, rot.y.to_radians(), rot.x.to_radians(), rot.z.to_radians());
    Mat4::from_scale_rotation_translation(Vec3::splat(s), q, pos)
}

/// What a container's tab keeps of the main graph while the container's own generators are
/// being edited (they take the app's place meanwhile).
pub struct EditCtx {
    pub id: u32,
    nodes: Vec<Node>,
    next_id: u32,
    sel: Sel,
    graph_off: Vec2,
    graph_zoom: f32,
    groups: Vec<crate::app::NodeGroup>,
    group_sel: Option<usize>,
    reroutes: HashMap<u32, Vec2>,
    links: HashMap<u32, crate::assets::Link>,
    isolation: Option<Vec<u32>>,
    undo_stack: Vec<crate::undo::Snapshot>,
    redo_stack: Vec<crate::undo::Snapshot>,
    undo_cur: Option<crate::undo::Snapshot>,
    saved_sig: String,
    /// The main scene had unsaved changes when the tab opened.
    pub main_modified: bool,
}

/// Where a container goes: on the Tree (moved, turned and sized by Position, Rotation and
/// Scale), or on a generator (picture 112): its pivot sits on that generator's spine, so it stays
/// on it however it bends.
pub enum Place {
    World(Mat4),
    OnGen { parent: u32, copy: usize, along: f32, around: f32, out: f32, align: bool, rot: Vec3, scale: f32 },
}

/// A container to grow this frame: its id, where it goes, its generators, and whether hidden.
pub struct Pending {
    pub cid: u32,
    pub place: Place,
    pub contents: Vec<Node>,
    pub hidden: bool,
}

/// The settings of a container on a generator: Along its spine (0 base .. 1 tip), Around it
/// (degrees), Out from its middle (units), which copy of it (0 = the first), and whether the
/// container's up follows the spine.
pub fn attach_of(p: &Params) -> (f32, f32, f32, usize, bool) {
    (
        ex(p, "Container:Along", 0.5).clamp(0.0, 1.0),
        ex(p, "Container:Around", 0.0),
        ex(p, "Container:Out", 0.0),
        ex(p, "Container:Copy", 0.0).max(0.0) as usize,
        ex(p, "Container:Align", 0.0) > 0.5,
    )
}

/// Picture 112: containers always grow as their asset does, on their own, so they keep its exact
/// shape however they're moved (like an imported mesh). They're taken out of the generators that
/// grow and returned with where they go; containers on nothing don't grow.
pub fn expand(shown: &mut Vec<Node>, _only: &mut Option<HashSet<u32>>) -> Vec<Pending> {
    let mut out = vec![];
    let tree = shown.iter().find(|n| n.kind == Kind::Tree).map(|n| n.id);
    let ids: HashSet<u32> = shown.iter().map(|n| n.id).collect();
    let cons: Vec<Node> = shown.iter().filter(|n| is_container(n)).cloned().collect();
    shown.retain(|n| !is_container(n));
    let in_only = |id: u32| _only.as_ref().map_or(true, |o| o.contains(&id));
    for c in cons {
        let Some(p) = c.parent.filter(|p| ids.contains(p)) else { continue };
        if !in_only(c.id) {
            continue;
        }
        let place = if Some(p) == tree {
            Place::World(matrix_of(&c.p))
        } else {
            let (_, rot, scale) = transform_of(&c.p);
            let (along, around, outd, copy, align) = attach_of(&c.p);
            Place::OnGen { parent: p, copy, along, around, out: outd, align, rot, scale }
        };
        out.push(Pending { cid: c.id, place, contents: c.p.contents.clone(), hidden: c.hidden });
    }
    out
}

/// Where a container's pivot sits and how it's turned, from the grown tree `geo`.
pub fn resolve(geo: &TreeGeo, place: &Place) -> Option<Mat4> {
    match place {
        Place::World(m) => Some(*m),
        Place::OnGen { parent, copy, along, around, out, align, rot, scale } => {
            let hits: Vec<&(u32, usize, Vec<Vec3>, Vec<f32>)> = geo.hits.iter().filter(|h| h.0 == *parent && !h.2.is_empty()).collect();
            let h = hits.iter().find(|h| h.1 == *copy).or_else(|| hits.first())?;
            let (pts, radii) = (&h.2, &h.3);
            // the point `along` of the way up the spine, its direction and radius
            let (p, t, _r) = if pts.len() == 1 {
                (pts[0], Vec3::Y, radii.first().copied().unwrap_or(0.0))
            } else {
                let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
                let goal = total * along;
                let mut acc = 0.0;
                let mut res = (pts[pts.len() - 1], (pts[pts.len() - 1] - pts[pts.len() - 2]).normalize_or(Vec3::Y), radii.last().copied().unwrap_or(0.0));
                for (i, w) in pts.windows(2).enumerate() {
                    let d = w[0].distance(w[1]);
                    if acc + d >= goal && d > 0.0 {
                        let f = (goal - acc) / d;
                        let r0 = radii.get(i).copied().unwrap_or(0.0);
                        let r1 = radii.get(i + 1).copied().unwrap_or(r0);
                        res = (w[0].lerp(w[1], f), (w[1] - w[0]).normalize_or(Vec3::Y), r0 + (r1 - r0) * f);
                        break;
                    }
                    acc += d;
                }
                res
            };
            // around the spine: a direction across it, turned by `around`
            let refv = if t.y.abs() < 0.95 { Vec3::Y } else { Vec3::X };
            let u = refv.cross(t).normalize_or(Vec3::X);
            let v = t.cross(u);
            let a = around.to_radians();
            let radial = u * a.cos() + v * a.sin();
            let pivot = p + radial * *out;
            let up = if *align { Quat::from_rotation_arc(Vec3::Y, t) } else { Quat::IDENTITY };
            let user = Quat::from_euler(EulerRot::YXZ, rot.y.to_radians(), rot.x.to_radians(), rot.z.to_radians());
            Some(Mat4::from_scale_rotation_translation(Vec3::splat(scale.max(0.001)), up * user, pivot))
        }
    }
}

/// Generators grown from a container count as the container (a click on them picks it).
pub fn fold_ids(geo: &mut TreeGeo) {
    let back = |id: u32| if id >= FLAT_BASE { (id - FLAT_BASE) / FLAT_SPAN } else { id };
    for h in &mut geo.hits {
        h.0 = back(h.0);
    }
    for n in &mut geo.nodes {
        n.0 = back(n.0);
    }
    for s in &mut geo.spine_lines {
        s.0 = back(s.0);
    }
    let per: Vec<(u32, usize)> = geo.per_node.iter().filter(|(k, _)| **k >= FLAT_BASE).map(|(k, v)| (*k, *v)).collect();
    for (k, v) in per {
        geo.per_node.remove(&k);
        *geo.per_node.entry(back(k)).or_default() += v;
    }
}

/// Grow every pending container (placed on the tree already grown in `geo`) into `geo`.
pub fn grow_all(app: &App, geo: &mut TreeGeo, pending: Vec<Pending>, selected: Option<u32>, depth: u32) {
    for pd in pending {
        let Some(m) = resolve(geo, &pd.place) else { continue };
        grow_world(app, geo, pd.cid, m, pd.contents, pd.hidden, depth, selected == Some(pd.cid));
    }
}

/// Grow a container's generators as a tree of their own (as its asset grows), move, turn and
/// size the result by `m`, and add it to `main` (as generator `cid`).
pub fn grow_world(app: &App, main: &mut TreeGeo, cid: u32, m: Mat4, contents: Vec<Node>, hidden: bool, depth: u32, selected: bool) {
    if depth > 4 || hidden {
        return;
    }
    let mut nodes = contents;
    if !nodes.iter().any(|n| n.kind == Kind::Tree) {
        let id = nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        let root_ids: HashSet<u32> = nodes.iter().map(|n| n.id).collect();
        for n in nodes.iter_mut() {
            if n.parent.map_or(true, |p| !root_ids.contains(&p)) {
                n.parent = Some(id);
            }
        }
        nodes.push(Node { id, kind: Kind::Tree, name: "Tree".into(), parent: None, pos: Vec2::ZERO, p: Params::new(Kind::Tree), hidden: false });
    }
    for n in &mut nodes {
        if n.kind == Kind::Leaf && !matches!(crate::gen::deco_kind(n), 4 | 5) {
            let frond = crate::gen::pex(&n.p, "Leaves:Frond", 0.0) > 0.5;
            if (frond && !app.show_other[0]) || (!frond && !app.show_leaves) {
                n.hidden = true;
            }
        }
    }
    // branches or leaves with no trunk of their own grow on a hidden stand-in trunk
    crate::assets::add_stand_in(&mut nodes);
    let mut only = None;
    let inner = expand(&mut nodes, &mut only);
    let ctx = crate::gen::GenCtx { nodes: &nodes, materials: &app.materials, meshes: &app.meshes, selected: None, highlight: false, show_branches: app.show_branches, forces: &[], leaf_collision: 0, only: None };
    let mut sub = crate::gen::generate(&ctx);
    fold_ids(&mut sub);
    grow_all(app, &mut sub, inner, None, depth + 1);
    merge(main, sub, m, cid, selected);
}

fn merge(main: &mut TreeGeo, sub: TreeGeo, m: Mat4, cid: u32, selected: bool) {
    let rot = Mat3::from_mat4(m);
    let s = m.transform_vector3(Vec3::X).length();
    let TreeGeo { mats, tris, verts, spines, leaves, bmin, bmax, bones, hits, per_node, spine_lines, warnings, .. } = sub;
    for (mi, mg) in mats {
        let dst = main.mats.entry(mi).or_default();
        for mut c in mg.chunks {
            for v in &mut c.v {
                v.position = m.transform_point3(v.position);
                let n = (rot * v.normal.truncate()).normalize_or_zero();
                v.normal = n.extend(v.normal.w);
                if selected {
                    v.color[3] = 128;
                }
            }
            dst.chunks.push(c);
        }
    }
    main.tris += tris;
    main.verts += verts;
    main.spines += spines;
    main.leaves += leaves;
    if bmin.x <= bmax.x {
        for k in 0..8 {
            let c = vec3(if k & 1 == 0 { bmin.x } else { bmax.x }, if k & 2 == 0 { bmin.y } else { bmax.y }, if k & 4 == 0 { bmin.z } else { bmax.z });
            let w = m.transform_point3(c);
            main.bmin = main.bmin.min(w);
            main.bmax = main.bmax.max(w);
        }
    }
    for b in bones {
        main.bones.push(b.into_iter().map(|p| m.transform_point3(p)).collect());
    }
    for (_, k, pts, radii) in hits {
        main.hits.push((cid, k, pts.into_iter().map(|p| m.transform_point3(p)).collect(), radii.into_iter().map(|r| r * s).collect()));
    }
    *main.per_node.entry(cid).or_default() += per_node.values().sum::<usize>();
    for (_, pts) in spine_lines {
        main.spine_lines.push((cid, pts.into_iter().map(|p| m.transform_point3(p)).collect()));
    }
    main.warnings.extend(warnings);
}

impl App {
    pub fn selected_container(&self) -> Option<u32> {
        match self.sel {
            Sel::Node(id) if self.node(id).map_or(false, is_container) => Some(id),
            _ => None,
        }
    }

    /// Make a container from an asset or tree file: one node holding all its generators (and
    /// their own Tree), with the materials and meshes they use brought into this tree. `parent`
    /// None leaves it unconnected (it grows once linked to the Tree, a trunk or a branch).
    pub fn import_container(&mut self, path: &Path, parent: Option<u32>, at: Option<Vec2>, method: usize, relative: bool) -> Result<u32, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let doc = crate::treefile::parse(&text)?;
        if !doc.nodes.iter().any(|n| n.kind != Kind::Tree) {
            return Err("it has no generators".into());
        }
        let (mmap, xmap) = self.bring_materials(&doc, method != 1);
        let mut contents = doc.nodes.clone();
        for n in &mut contents {
            crate::assets::remap_params(&mut n.p, &mmap, &xmap);
        }
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Container".into());
        let id = self.next_id;
        self.next_id += 1;
        let parent = parent.map(|p| self.fit_container_parent(p));
        let pos = at.unwrap_or_else(|| {
            let base = parent.and_then(|p| self.node(p)).map_or(Vec2::ZERO, |n| n.pos);
            let kids = self.nodes.iter().filter(|n| n.parent == parent).count() as f32;
            base + vec2(90.0 + kids * 40.0, -110.0)
        });
        let mut p = Params::new(Kind::Branch);
        p.extra.insert("Container".into(), 1.0);
        p.contents = contents;
        let link_path = match (relative, self.tree_path.as_ref().and_then(|t| t.parent())) {
            (true, Some(dir)) => crate::assets::relative_to(dir, path).unwrap_or_else(|| path.display().to_string()),
            _ => path.display().to_string(),
        };
        p.source = link_path.clone();
        let uname = self.unique_node_name(&name, id);
        self.nodes.push(Node { id, kind: Kind::Branch, name: uname, parent, pos, p: p.clone(), hidden: false });
        if method == crate::assets::LINK {
            self.links.insert(id, crate::assets::Link { path: link_path.clone(), src: CONTAINER_SRC, base: p });
            self.assets.note_link_time(&link_path, path);
        }
        self.select(Sel::Node(id));
        self.dirty = true;
        Ok(id)
    }

    /// A container grows on the Tree, a trunk or a branch: from `want` up to the first of those.
    fn fit_container_parent(&self, want: u32) -> u32 {
        let mut cur = Some(want);
        while let Some(id) = cur {
            let Some(n) = self.node(id) else { break };
            if !is_container(n) && n.kind != Kind::Leaf {
                return id;
            }
            cur = n.parent;
        }
        self.root_id()
    }

    /// Open a container's generators in its own tab of the Generation editor.
    pub fn open_container_tab(&mut self, id: u32) {
        if self.edit.as_ref().map_or(false, |e| e.id == id) {
            self.tab = 0;
            return;
        }
        self.leave_container_edit();
        let Some(c) = self.node(id).cloned() else { return };
        if !is_container(&c) {
            return;
        }
        let mut contents = c.p.contents.clone();
        if !contents.iter().any(|n| n.kind == Kind::Tree) {
            let tid = contents.iter().map(|n| n.id).max().unwrap_or(0) + 1;
            let ids: HashSet<u32> = contents.iter().map(|n| n.id).collect();
            for n in contents.iter_mut() {
                if n.parent.map_or(true, |p| !ids.contains(&p)) {
                    n.parent = Some(tid);
                }
            }
            contents.push(Node { id: tid, kind: Kind::Tree, name: "Tree".into(), parent: None, pos: Vec2::ZERO, p: Params::new(Kind::Tree), hidden: false });
        }
        let main_modified = self.is_modified();
        let linked = self.links.get(&id).map(|l| l.path.clone());
        let ctx = EditCtx {
            id,
            nodes: std::mem::replace(&mut self.nodes, contents),
            next_id: self.next_id,
            sel: self.sel,
            graph_off: self.graph_off,
            graph_zoom: self.graph_zoom,
            groups: std::mem::take(&mut self.groups),
            group_sel: self.group_sel.take(),
            reroutes: std::mem::take(&mut self.reroutes),
            links: std::mem::take(&mut self.links),
            isolation: self.isolation.take(),
            undo_stack: std::mem::take(&mut self.undo_stack),
            redo_stack: std::mem::take(&mut self.redo_stack),
            undo_cur: self.undo_cur.take(),
            saved_sig: std::mem::take(&mut self.saved_sig),
            main_modified,
        };
        self.next_id = self.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        // a linked container's generators stay as the library file has them
        if let Some(path) = linked {
            for n in &self.nodes {
                if n.kind != Kind::Tree {
                    self.links.insert(n.id, crate::assets::Link { path: path.clone(), src: n.id, base: n.p.clone() });
                }
            }
        }
        self.edit = Some(ctx);
        if !self.container_tabs.contains(&id) {
            self.container_tabs.push(id);
        }
        self.sel = Sel::None;
        self.graph_multi.clear();
        self.graph_off = Vec2::ZERO;
        self.graph_zoom = 1.0;
        self.tab = 0;
        self.curve_edit = None;
        self.var_edit = None;
        self.undo_reset();
        self.dirty = true;
        self.frame_tree_soon();
        self.set_status(&format!("Editing the generators inside {}: changes go into the container. The Generation tab goes back to the whole tree.", c.name));
    }

    /// Back to the whole tree: the edited generators go into their container.
    pub fn leave_container_edit(&mut self) {
        let Some(ctx) = self.edit.take() else { return };
        let contents = std::mem::replace(&mut self.nodes, ctx.nodes);
        self.next_id = ctx.next_id;
        self.sel = ctx.sel;
        self.graph_off = ctx.graph_off;
        self.graph_zoom = ctx.graph_zoom;
        self.groups = ctx.groups;
        self.group_sel = ctx.group_sel;
        self.reroutes = ctx.reroutes;
        self.links = ctx.links;
        self.isolation = ctx.isolation;
        self.undo_stack = ctx.undo_stack;
        self.redo_stack = ctx.redo_stack;
        self.undo_cur = ctx.undo_cur;
        self.saved_sig = ctx.saved_sig;
        let linked = self.links.contains_key(&ctx.id);
        if !linked {
            if let Some(c) = self.nodes.iter_mut().find(|n| n.id == ctx.id) {
                if c.p.contents != contents {
                    c.p.contents = contents;
                }
            }
        }
        self.graph_multi.clear();
        self.curve_edit = None;
        self.var_edit = None;
        self.dirty = true;
    }

    fn frame_tree_soon(&mut self) {
        self.regenerate();
        self.frame_tree();
    }

    /// The container tabs after Generation / Materials / Meshes; returns where the next tab goes.
    pub fn draw_container_tabs(&mut self, ui: &mut Ui, mut x: f32, y: f32, right: f32) {
        // tabs of containers that are gone close
        let edit_id = self.edit.as_ref().map(|e| e.id);
        let main_nodes: Vec<(u32, String)> = match &self.edit {
            Some(e) => e.nodes.iter().filter(|n| is_container(n)).map(|n| (n.id, n.name.clone())).collect(),
            None => self.nodes.iter().filter(|n| is_container(n)).map(|n| (n.id, n.name.clone())).collect(),
        };
        self.container_tabs.retain(|id| main_nodes.iter().any(|(k, _)| k == id));
        let mut open: Option<u32> = None;
        let mut close: Option<u32> = None;
        for id in self.container_tabs.clone() {
            let name = main_nodes.iter().find(|(k, _)| *k == id).map(|(_, n)| n.clone()).unwrap_or_default();
            let w = (ui.text_w(&name, 12.5) + 46.0).min(200.0);
            if x + w > right {
                break;
            }
            let tr = Rect::new(x, y, w, 26.0);
            let on = edit_id == Some(id) && self.tab == 0;
            let hot = ui.hover(tr);
            let pill = Rect::new(tr.x + 2.0, tr.y + 2.0, tr.w - 4.0, tr.h - 4.0);
            // the same look as the Generation tab (picture 111)
            if on {
                draw_round_rect(pill, 4.0, C_ACCENT);
                draw_rectangle(pill.x + 3.0, pill.y, pill.w - 6.0, 2.0, Color::new(1.0, 1.0, 1.0, 0.85));
            } else if hot {
                draw_round_rect(pill, 4.0, C_BTN_HOT);
            }
            box_icon(pill.x + 10.0, pill.y + pill.h * 0.5, if on || hot { WHITE } else { C_TEXT_DIM });
            ui.text_fit(&name, pill.x + 20.0, pill.y + 4.0, pill.w - 40.0, 12.5, if on || hot { WHITE } else { C_TEXT_DIM });
            let xr = Rect::new(pill.x + pill.w - 17.0, pill.y + 3.0, 15.0, 15.0);
            let xh = ui.hover(xr);
            if xh {
                draw_round_rect(xr, 3.0, Color::new(0.85, 0.22, 0.22, 1.0));
                ui.tooltip = Some("Close this tab (the container keeps its changes)".into());
            } else if hot {
                ui.tooltip = Some(format!("The generators inside {} - change them here", name));
            }
            let xc = if xh || on { WHITE } else { C_TEXT_DIM };
            draw_line(xr.x + 4.0, xr.y + 4.0, xr.x + 11.0, xr.y + 11.0, 1.4, xc);
            draw_line(xr.x + 4.0, xr.y + 11.0, xr.x + 11.0, xr.y + 4.0, 1.4, xc);
            ui.record(&format!("ctab:{}", name), tr);
            if ui.inp.l_pressed && hot {
                if xh {
                    close = Some(id);
                } else {
                    open = Some(id);
                }
                ui.inp.l_pressed = false;
            }
            x += w;
        }
        if let Some(id) = close {
            if edit_id == Some(id) {
                self.leave_container_edit();
            }
            self.container_tabs.retain(|k| *k != id);
        } else if let Some(id) = open {
            self.open_container_tab(id);
        }
    }

    /// A double-click on a container in the Generation editor opens its tab (before the graph
    /// sees the click, which would rename it).
    pub fn container_graph_input(&mut self, ui: &mut Ui) {
        if self.gen_body.w < 1.0 || !ui.inp.l_double || ui.blocked || ui.popup.is_some() {
            return;
        }
        let m = ui.mouse();
        if !self.gen_body.contains(m) {
            return;
        }
        let hit = self.graph_hits.iter().find(|(_, r)| r.contains(m)).map(|(id, _)| *id);
        if let Some(id) = hit.filter(|id| self.node(*id).map_or(false, is_container)) {
            self.open_container_tab(id);
            ui.inp.l_double = false;
            ui.inp.l_pressed = false;
        }
    }

    /// The box mark on containers in the Generation editor, and the editing note over the graph.
    pub fn draw_container_marks(&mut self, ui: &mut Ui) {
        if self.gen_body.w < 1.0 {
            return;
        }
        let body = self.gen_body;
        for (id, r) in &self.graph_hits {
            let Some(n) = self.nodes.iter().find(|n| n.id == *id) else { continue };
            if !is_container(n) {
                continue;
            }
            let c = vec2(r.x + r.w * 0.5, r.y + r.h * 0.5);
            if !body.contains(c) {
                continue;
            }
            // picked: a ring in the Node Editor's selection colour, like any picked generator
            let picked = self.sel == Sel::Node(*id) || self.graph_multi.contains(id);
            if picked {
                let rad = r.w.max(r.h) * 0.5 + 4.0;
                draw_circle_lines(c.x, c.y, rad, 3.0, self.prefs.color("node_selected"));
                draw_circle_lines(c.x, c.y, rad + 4.0, 1.5, Color::new(1.0, 1.0, 1.0, 0.35));
            }
            // a square box over the node's icon: it holds generators
            let s = (r.w.min(r.h) * 0.30).max(7.0);
            draw_rectangle(c.x - s, c.y - s, s * 2.0, s * 2.0, Color::new(0.20, 0.15, 0.08, 0.95));
            draw_rectangle_lines(c.x - s, c.y - s, s * 2.0, s * 2.0, 2.0, C_ORANGE);
            draw_rectangle_lines(c.x - s * 0.45, c.y - s * 0.45, s * 0.9, s * 0.9, 1.5, C_ORANGE);
            if n.parent.is_none() && body.contains(vec2(c.x, r.y + r.h + 14.0)) {
                ui.text_center("not connected", Rect::new(c.x - 60.0, r.y + r.h + 4.0, 120.0, 14.0), 10.5, Color::new(1.0, 0.75, 0.45, 0.9));
            }
        }

    }

    /// A picked container's Properties: its source, what it holds, Position, Rotation and Scale,
    /// and Open contents / Unpack.
    pub fn draw_container_panel(&mut self, ui: &mut Ui, panel: Rect) {
        let Some(id) = self.selected_container() else { return };
        let Some(idx) = self.nodes.iter().position(|n| n.id == id) else { return };
        draw_rectangle(panel.x, panel.y, panel.w, panel.h, C_PANEL);
        ui.record("container.panel", panel);
        let x = panel.x + 10.0;
        let w = panel.w - 20.0;
        let mut y = panel.y + 10.0;
        let n = self.nodes[idx].clone();
        box_icon(x + 8.0, y + 11.0, C_ORANGE);
        ui.text_fit(&n.name, x + 22.0, y, w - 22.0, 16.0, WHITE);
        y += 20.0;
        let linked = self.links.contains_key(&id);
        ui.text_fit(&format!("Container{}", if linked { " (linked)" } else { "" }), x + 22.0, y, w - 22.0, 11.5, C_TEXT_DIM);
        y += 24.0;
        let gens = n.p.contents.iter().filter(|c| c.kind != Kind::Tree).count();
        let src = Path::new(&n.p.source).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "-".into());
        ui.text_fit(&format!("Holds {} generator(s) from {}", gens, src), x, y, w, 12.0, C_TEXT);
        y += 18.0;
        let parent = n.parent.and_then(|p| self.node(p)).map(|p| (p.name.clone(), p.kind));
        let on_gen = matches!(&parent, Some((_, k)) if *k != Kind::Tree);
        let place = match &parent {
            None => "Not connected: it grows once linked to the Tree, a trunk or a branch (drag from its socket in the Generation editor).".to_string(),
            Some((pn, Kind::Tree)) => format!("Grows on {} just as its asset does, placed by Position, Rotation and Scale.", pn),
            Some((pn, _)) => format!("Grows just as its asset does, with its pivot on {}: Along its length (0 base, 1 tip), Around it and Out from its middle, so it stays on it however it bends.", pn),
        };
        for line in wrap(ui, &place, w, 11.5) {
            ui.text(&line, x, y, 11.5, if parent.is_none() { Color::new(1.0, 0.75, 0.45, 1.0) } else { C_TEXT_DIM });
            y += 15.0;
        }
        y += 8.0;
        // the transforms: the only settings a container has (picture 112: on a generator its
        // pivot is placed on that generator instead of by Position)
        ui.text("Transform", x, y, 13.0, C_TEXT);
        draw_line(x, y + 18.0, x + w, y + 18.0, 1.0, C_LINE);
        y += 26.0;
        let copies = n.parent.and_then(|p| self.per_node.get(&p).copied()).unwrap_or(1).max(1);
        let rows: Vec<(&str, &str, f32, f32, f32, usize)> = if on_gen {
            vec![
                ("Along", "Along", 0.5, 0.0, 1.0, 3),
                ("Around", "Around", 0.0, 0.0, 360.0, 1),
                ("Out", "Out", 0.0, 0.0, 10.0, 2),
                ("On copy", "Copy", 0.0, 0.0, (copies - 1) as f32, 0),
                ("Rotation X", "Rotation X", 0.0, -180.0, 180.0, 1),
                ("Rotation Y", "Rotation Y", 0.0, -180.0, 180.0, 1),
                ("Rotation Z", "Rotation Z", 0.0, -180.0, 180.0, 1),
                ("Scale", "Scale", 1.0, 0.05, 10.0, 3),
            ]
        } else {
            vec![
                ("Position X", "Position X", 0.0, -100.0, 100.0, 2),
                ("Position Y", "Position Y", 0.0, -100.0, 100.0, 2),
                ("Position Z", "Position Z", 0.0, -100.0, 100.0, 2),
                ("Rotation X", "Rotation X", 0.0, -180.0, 180.0, 1),
                ("Rotation Y", "Rotation Y", 0.0, -180.0, 180.0, 1),
                ("Rotation Z", "Rotation Z", 0.0, -180.0, 180.0, 1),
                ("Scale", "Scale", 1.0, 0.05, 10.0, 3),
            ]
        };
        let lw = 78.0;
        let fw = w - lw - 4.0;
        let mut changed = false;
        let tips = |k: &str| match k {
            "Along" => "Where its pivot sits along the generator it's on: 0 at the base, 1 at the tip",
            "Around" => "Where its pivot sits around that generator (degrees); matters when Out is above 0",
            "Out" => "How far its pivot sits from the middle of that generator (0: on its spine)",
            "Copy" => "Which copy of that generator it sits on (0 = the first)",
            _ => "",
        };
        for (label, key, d, lo, hi, dec) in rows {
            let k = format!("Container:{}", key);
            let mut v = self.nodes[idx].p.extra.get(&k).map_or(d, |v| *v as f32);
            let before = v;
            ui.text(label, x, y + 3.0, 12.0, C_TEXT_DIM);
            let sr = Rect::new(x + lw, y, fw, 20.0);
            ui.slider(&format!("container.{}", label), sr, &mut v, lo, hi, dec);
            if !tips(key).is_empty() && ui.hover(Rect::new(x, y, w, 20.0)) {
                ui.tooltip = Some(tips(key).into());
            }
            if key == "Copy" {
                v = v.round().clamp(0.0, (copies - 1) as f32);
            }
            if key == "Scale" {
                v = v.max(0.001);
            }
            if v != before {
                self.nodes[idx].p.extra.insert(k, v as f64);
                changed = true;
            }
            y += 25.0;
        }
        if on_gen {
            let mut align = self.nodes[idx].p.extra.get("Container:Align").map_or(false, |v| *v > 0.5);
            let cb = Rect::new(x + lw, y + 2.0, 16.0, 16.0);
            if ui.checkbox("container.align", cb, &mut align) {
                self.nodes[idx].p.extra.insert("Container:Align".into(), if align { 1.0 } else { 0.0 });
                changed = true;
            }
            ui.text("Up along the generator", x + lw + 22.0, y + 3.0, 12.0, C_TEXT);
            if ui.hover(Rect::new(x, y, w, 20.0)) {
                ui.tooltip = Some("Off: it stands upright as its asset does. On: its up follows the generator's direction at its pivot".into());
            }
            y += 26.0;
        }
        if changed {
            // a linked container's transforms are its own: the lock covers only its generators
            let ex = self.nodes[idx].p.extra.clone();
            if let Some(l) = self.links.get_mut(&id) {
                l.base.extra = ex;
            }
            self.dirty = true;
        }
        if ui.button("container.reset", Rect::new(x, y, 120.0, 22.0), "Reset transform") {
            let p = &mut self.nodes[idx].p;
            p.extra.retain(|k, _| !k.starts_with("Container:") || k == "Container");
            if let Some(l) = self.links.get_mut(&id) {
                l.base.extra = p.extra.clone();
            }
            self.dirty = true;
        }
        y += 34.0;
        let note = "Only its place, turn and size change here; it keeps its asset's exact shape, like an imported mesh. Double-click it in the Generation editor (or Open contents) to change them in their own tab.";
        for line in wrap(ui, note, w, 11.5) {
            ui.text(&line, x, y, 11.5, C_TEXT_FAINT);
            y += 15.0;
        }
        y += 8.0;
        let bw = (w - 6.0) * 0.5;
        if ui.button("container.open", Rect::new(x, y, bw, 26.0), "Open contents") {
            self.open_container_tab(id);
            return;
        }
        let ur = Rect::new(x + bw + 6.0, y, bw, 26.0);
        if ui.button_ex("container.unpack", ur, "Unpack", false, !linked) && !linked {
            self.unpack_container(id);
            return;
        }
        if ui.hover(ur) {
            ui.tooltip = Some(if linked { "A linked container can't be unpacked: Make local first".into() } else { "Put its generators into this tree as ordinary generators (on the container's parent) and remove the container".into() });
        }
    }

    /// Unpack: the container's generators join the tree as ordinary ones on its parent.
    pub fn unpack_container(&mut self, id: u32) {
        let Some(c) = self.node(id).cloned() else { return };
        let Some(parent) = c.parent else {
            self.set_status("Connect the container first: its generators need something to grow on");
            return;
        };
        let ctree = c.p.contents.iter().find(|n| n.kind == Kind::Tree).map(|n| n.id);
        let cids: HashSet<u32> = c.p.contents.iter().map(|n| n.id).collect();
        let mut map: HashMap<u32, u32> = HashMap::new();
        for n in c.p.contents.iter().filter(|n| n.kind != Kind::Tree) {
            map.insert(n.id, self.next_id);
            self.next_id += 1;
        }
        let on_tree = self.node(parent).map_or(false, |p| p.kind == Kind::Tree);
        for n in c.p.contents.iter().filter(|n| n.kind != Kind::Tree) {
            let mut k = n.clone();
            let root = n.parent.map_or(true, |q| Some(q) == ctree || !cids.contains(&q));
            k.id = map[&n.id];
            k.parent = if root { Some(parent) } else { n.parent.and_then(|q| map.get(&q).copied()) };
            if root && !on_tree && k.kind == Kind::Trunk {
                k.kind = Kind::Branch;
            }
            k.pos = n.pos + c.pos + vec2(0.0, 100.0);
            k.name = self.unique_node_name(&n.name, k.id);
            self.nodes.push(k);
        }
        self.nodes.retain(|n| n.id != id);
        self.links.remove(&id);
        self.select(Sel::None);
        self.dirty = true;
        self.set_status(&format!("Unpacked {}: {} generator(s) now in the tree", c.name, map.len()));
    }
}

/// Text broken into lines that fit `w`.
fn wrap(ui: &Ui, s: &str, w: f32, size: f32) -> Vec<String> {
    let mut out = vec![];
    let mut line = String::new();
    for word in s.split_whitespace() {
        let t = if line.is_empty() { word.to_string() } else { format!("{} {}", line, word) };
        if ui.text_w(&t, size) > w && !line.is_empty() {
            out.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = t;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// A small box (a container's mark).
pub fn box_icon(x: f32, y: f32, c: Color) {
    draw_rectangle_lines(x - 6.0, y - 6.0, 12.0, 12.0, 1.6, c);
    draw_line(x - 6.0, y - 1.0, x + 6.0, y - 1.0, 1.2, c);
    draw_line(x, y - 6.0, x, y - 1.0, 1.2, c);
}