//! Scene tabs (picture 110), like a web browser's: every scene opened (File > Open, Recent
//! files, New, Append from the welcome window...) gets its own tab in the menu bar row. A click
//! picks a tab, dragging one moves it along the row, the x closes it (red under the mouse; the
//! middle button closes too), + opens a new empty scene, and a right-click offers New tab,
//! Duplicate, Close and Close other tabs.
//!
//! The scene shown lives in App's own fields as before; the other tabs keep theirs in a
//! SceneSlot, swapped in and out whole (generators, materials with their pictures, meshes, scene
//! objects, cameras, groups, links, the file, selection, view, and undo history), so switching is
//! instant and each tab keeps its own Undo.

use crate::app::{App, Sel};
use crate::model::*;
use crate::model::Material;
use crate::ui::*;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::PathBuf;

/// One scene's own state.
pub struct SceneSlot {
    nodes: Vec<Node>,
    next_id: u32,
    materials: Vec<Material>,
    meshes: Vec<LeafMesh>,
    scene: Vec<SceneObj>,
    scene_gpos: Vec<Option<Vec2>>,
    cameras: Vec<crate::cameras::ViewCam>,
    groups: Vec<crate::app::NodeGroup>,
    group_sel: Option<usize>,
    reroutes: HashMap<u32, Vec2>,
    winp: std::collections::BTreeMap<String, f64>,
    win_image_path: String,
    win_image: Option<Texture2D>,
    show_height: bool,
    links: HashMap<u32, crate::assets::Link>,
    pub tree_path: Option<PathBuf>,
    sel: Sel,
    scene_sel: Option<usize>,
    mat_cur: usize,
    mesh_cur: usize,
    cam: crate::render::Cam,
    graph_off: Vec2,
    graph_zoom: f32,
    isolation: Option<Vec<u32>>,
    undo_stack: Vec<crate::undo::Snapshot>,
    redo_stack: Vec<crate::undo::Snapshot>,
    undo_cur: Option<crate::undo::Snapshot>,
    saved_sig: String,
    sel_back: Vec<Sel>,
    sel_fwd: Vec<Sel>,
    gpu: Option<crate::render::GpuTree>,
    geo: Option<crate::gen::TreeGeo>,
    geo_stats: (usize, usize, usize, usize),
    per_node: HashMap<u32, usize>,
    bounds: (Vec3, Vec3),
    dirty: bool,
    /// The Generation editor's container tabs (picture 110) and the one being edited.
    container_tabs: Vec<u32>,
    edit: Option<crate::containers::EditCtx>,
    /// Whether it had unsaved changes when it was put away (for its tab's dot).
    pub modified: bool,
}

impl SceneSlot {
    fn empty() -> Self {
        SceneSlot {
            nodes: vec![],
            next_id: 1,
            materials: vec![],
            meshes: vec![],
            scene: vec![],
            scene_gpos: vec![],
            cameras: vec![],
            groups: vec![],
            group_sel: None,
            reroutes: HashMap::new(),
            winp: Default::default(),
            win_image_path: String::new(),
            win_image: None,
            show_height: true,
            links: HashMap::new(),
            tree_path: None,
            sel: Sel::None,
            scene_sel: None,
            mat_cur: 0,
            mesh_cur: 0,
            cam: crate::render::Cam::new(),
            graph_off: Vec2::ZERO,
            graph_zoom: 1.0,
            isolation: None,
            undo_stack: vec![],
            redo_stack: vec![],
            undo_cur: None,
            saved_sig: String::new(),
            sel_back: vec![],
            sel_fwd: vec![],
            gpu: None,
            geo: None,
            geo_stats: (0, 0, 0, 0),
            per_node: HashMap::new(),
            bounds: (Vec3::ZERO, Vec3::ONE),
            dirty: true,
            container_tabs: vec![],
            edit: None,
            modified: false,
        }
    }
}

/// The tabs: `cur`'s slot is an empty stand-in while its scene is the one shown.
pub struct Tabs {
    pub slots: Vec<SceneSlot>,
    pub cur: usize,
    /// A tab being dragged: its index, where the press was, and whether it has moved.
    drag: Option<(usize, f32, bool)>,
    ctx: usize,
    rects: Vec<Rect>,
    /// The shown scene's unsaved-changes mark, looked at twice a second.
    cur_mod: (bool, f64),
}

impl Tabs {
    pub fn new() -> Self {
        Tabs { slots: vec![SceneSlot::empty()], cur: 0, drag: None, ctx: 0, rects: vec![], cur_mod: (false, -10.0) }
    }
}

/// Swap the shown scene's state with a slot's.
fn swap(app: &mut App, s: &mut SceneSlot) {
    use std::mem::swap as sw;
    sw(&mut app.nodes, &mut s.nodes);
    sw(&mut app.next_id, &mut s.next_id);
    sw(&mut app.materials, &mut s.materials);
    sw(&mut app.meshes, &mut s.meshes);
    sw(&mut app.scene, &mut s.scene);
    sw(&mut app.scene_gpos, &mut s.scene_gpos);
    sw(&mut app.cameras, &mut s.cameras);
    sw(&mut app.groups, &mut s.groups);
    sw(&mut app.group_sel, &mut s.group_sel);
    sw(&mut app.reroutes, &mut s.reroutes);
    sw(&mut app.winp, &mut s.winp);
    sw(&mut app.win_image_path, &mut s.win_image_path);
    sw(&mut app.win_image, &mut s.win_image);
    sw(&mut app.show_height, &mut s.show_height);
    sw(&mut app.links, &mut s.links);
    sw(&mut app.tree_path, &mut s.tree_path);
    sw(&mut app.sel, &mut s.sel);
    sw(&mut app.scene_sel, &mut s.scene_sel);
    sw(&mut app.mat_cur, &mut s.mat_cur);
    sw(&mut app.mesh_cur, &mut s.mesh_cur);
    sw(&mut app.cam, &mut s.cam);
    sw(&mut app.graph_off, &mut s.graph_off);
    sw(&mut app.graph_zoom, &mut s.graph_zoom);
    sw(&mut app.isolation, &mut s.isolation);
    sw(&mut app.undo_stack, &mut s.undo_stack);
    sw(&mut app.redo_stack, &mut s.redo_stack);
    sw(&mut app.undo_cur, &mut s.undo_cur);
    sw(&mut app.saved_sig, &mut s.saved_sig);
    sw(&mut app.sel_back, &mut s.sel_back);
    sw(&mut app.sel_fwd, &mut s.sel_fwd);
    sw(&mut app.gpu, &mut s.gpu);
    sw(&mut app.geo, &mut s.geo);
    sw(&mut app.geo_stats, &mut s.geo_stats);
    sw(&mut app.per_node, &mut s.per_node);
    sw(&mut app.bounds, &mut s.bounds);
    sw(&mut app.dirty, &mut s.dirty);
    sw(&mut app.container_tabs, &mut s.container_tabs);
    sw(&mut app.edit, &mut s.edit);
}

/// A tab's name: its file's name, or Untitled.
fn title_of(path: &Option<PathBuf>) -> String {
    path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into())
}

impl App {
    /// Close the windows that belong to one scene before another is shown.
    fn leave_scene_windows(&mut self) {
        self.cutout = None;
        self.mesh_dialog = None;
        self.mat_dialog = None;
        self.curve_edit = None;
        self.var_edit = None;
        self.color_edit = None;
        self.graph_multi.clear();
        self.mesh_lod = 0;
        self.mesh_editing = false;
        self.look_through(None);
        self.node_pick = None;
    }

    /// Show tab `k` (the shown scene goes back into its own tab).
    pub fn switch_tab(&mut self, k: usize) {
        if k == self.tabs.cur || k >= self.tabs.slots.len() {
            return;
        }
        self.leave_scene_windows();
        let modified = self.is_modified();
        let cur = self.tabs.cur;
        let mut slot = std::mem::replace(&mut self.tabs.slots[cur], SceneSlot::empty());
        swap(self, &mut slot);
        // `slot` now holds the scene that was shown; the app holds stand-in values
        slot.modified = modified;
        self.tabs.slots[cur] = slot;
        let mut next = std::mem::replace(&mut self.tabs.slots[k], SceneSlot::empty());
        swap(self, &mut next);
        self.tabs.cur = k;
        let path = self.win_image_path.clone();
        self.set_win_image(&path);
        self.dirty = true;
    }

    /// A tab for an empty new scene, shown at once (to the right of the current one).
    pub fn new_tab(&mut self) {
        self.leave_scene_windows();
        let modified = self.is_modified();
        let cur = self.tabs.cur;
        let mut slot = SceneSlot::empty();
        swap(self, &mut slot);
        slot.modified = modified;
        self.tabs.slots[cur] = slot;
        self.tabs.slots.insert(cur + 1, SceneSlot::empty());
        self.tabs.cur = cur + 1;
        self.start_empty_scene();
    }

    /// An empty scene in the shown tab (what File > New made before tabs).
    fn start_empty_scene(&mut self) {
        self.new_tree();
        self.tree_path = None;
        self.winp.clear();
        self.look_through(None);
        self.cameras.clear();
        self.scene.clear();
        self.scene_gpos.clear();
        self.links.clear();
        self.set_win_image("");
        self.cam = crate::render::Cam::new();
        self.graph_zoom = 1.0;
        self.regenerate();
        self.undo_reset();
    }

    /// The shown scene hasn't been saved anywhere and has no changes: an opened file can take
    /// its place instead of a new tab.
    pub(crate) fn scene_is_fresh(&self) -> bool {
        self.tree_path.is_none() && !self.is_modified()
    }

    /// Open a tree file in its own tab (or show its tab when it's open already; an untouched
    /// Untitled scene is replaced).
    pub fn open_in_tab(&mut self, path: PathBuf) {
        let same = |p: &Option<PathBuf>| p.as_ref().map_or(false, |q| q == &path);
        if same(&self.tree_path) {
            self.set_status(&format!("{} is open already", path.display()));
            return;
        }
        if let Some(k) = self.tabs.slots.iter().position(|s| same(&s.tree_path)) {
            self.switch_tab(k);
            self.set_status(&format!("{} is open already in this tab", path.display()));
            return;
        }
        self.leave_container_edit();
        if !self.scene_is_fresh() {
            self.new_tab();
        }
        self.open_path(path);
        if self.tree_path.is_none() {
            // it couldn't be opened: an empty tab made for it goes again
            if self.tabs.slots.len() > 1 && self.scene_is_fresh() {
                self.close_tab_now(self.tabs.cur);
            }
        }
    }

    /// File > Open: pick a tree file, opened in its own tab.
    pub fn open_tree_tab(&mut self) {
        let Some(path) = crate::prefs::file_dialog().set_title("Open tree").add_filter("TreeCraft model", &["tcm", "tctree"]).pick_file() else { return };
        self.open_in_tab(path);
    }

    /// Close tab `k`, asking to save its changes first. The last tab becomes an empty scene.
    pub fn close_tab(&mut self, k: usize) {
        if k >= self.tabs.slots.len() {
            return;
        }
        self.switch_tab(k);
        self.leave_container_edit();
        if !self.confirm_discard() {
            return;
        }
        self.close_tab_now(self.tabs.cur);
    }

    /// Close the shown tab without asking.
    fn close_tab_now(&mut self, k: usize) {
        if k != self.tabs.cur {
            return;
        }
        if self.tabs.slots.len() <= 1 {
            self.start_empty_scene();
            return;
        }
        self.leave_scene_windows();
        // the neighbour (the one to the right, else to the left) is shown; this scene is dropped
        let next = if k + 1 < self.tabs.slots.len() { k + 1 } else { k - 1 };
        let mut slot = std::mem::replace(&mut self.tabs.slots[next], SceneSlot::empty());
        swap(self, &mut slot);
        drop(slot);
        self.tabs.slots.remove(k);
        self.tabs.cur = if next > k { next - 1 } else { next };
        let path = self.win_image_path.clone();
        self.set_win_image(&path);
        self.dirty = true;
    }

    /// Duplicate tab `k`: a new Untitled tab with a copy of its scene, beside it.
    pub fn duplicate_tab(&mut self, k: usize) {
        self.switch_tab(k);
        self.leave_container_edit();
        let text = crate::treefile::write(self);
        let name = title_of(&self.tree_path);
        let cam = self.cam;
        self.new_tab();
        match crate::treefile::read(self, &text) {
            Ok(()) => {
                for m in &mut self.materials {
                    crate::textures::refresh_material(m);
                }
                self.cam = cam;
                self.tree_path = None;
                self.regenerate();
                self.undo_reset();
                // it's a copy nobody has saved yet
                self.saved_sig = String::new();
                self.set_status(&format!("Duplicated {} into a new tab (not saved yet)", name));
            }
            Err(e) => self.set_status(&format!("Couldn't duplicate: {}", e)),
        }
    }

    /// Before TreeCraft closes: every tab with unsaved changes asks. False: stay open.
    pub fn confirm_discard_all(&mut self) -> bool {
        let n = self.tabs.slots.len();
        let start = self.tabs.cur;
        for k in std::iter::once(start).chain((0..n).filter(|&k| k != start)) {
            if k != self.tabs.cur {
                if !self.tabs.slots[k].modified {
                    continue;
                }
                self.switch_tab(k);
            }
            self.leave_container_edit();
            if !self.confirm_discard() {
                return false;
            }
        }
        true
    }

    /// The tabs in the menu bar row, from `x0` to `x1`.
    pub fn draw_scene_tabs(&mut self, ui: &mut Ui, x0: f32, x1: f32) {
        let n = self.tabs.slots.len();
        let m = ui.mouse();
        let plus_w = 26.0;
        let avail = (x1 - x0 - plus_w - 8.0).max(80.0);
        let tw = (avail / n as f32).clamp(70.0, 210.0);
        let (ty, th) = (2.0, 22.0);
        let mut rects = vec![];
        for k in 0..n {
            rects.push(Rect::new(x0 + k as f32 * tw, ty, tw - 2.0, th));
        }
        self.tabs.rects = rects.clone();
        if get_time() - self.tabs.cur_mod.1 > 0.5 {
            self.tabs.cur_mod = (self.is_modified(), get_time());
        }
        let cur_mod = self.tabs.cur_mod.0;
        let free = ui.popup.is_none() && !ui.blocked;
        // dragging a tab along the row
        if let Some((k, start, mut moved)) = self.tabs.drag {
            if ui.inp.l_down {
                if !moved && (m.x - start).abs() > 6.0 {
                    moved = true;
                }
                let mut k = k;
                if moved {
                    let slot = ((m.x - x0) / tw).floor().clamp(0.0, (n - 1) as f32) as usize;
                    if slot != k {
                        let s = self.tabs.slots.remove(k);
                        self.tabs.slots.insert(slot, s);
                        // the shown tab's index follows the move
                        let c = self.tabs.cur;
                        self.tabs.cur = if c == k {
                            slot
                        } else if k < c && slot >= c {
                            c - 1
                        } else if k > c && slot <= c {
                            c + 1
                        } else {
                            c
                        };
                        k = slot;
                    }
                }
                self.tabs.drag = Some((k, start, moved));
            } else {
                self.tabs.drag = None;
            }
        }
        let mut action: Option<(u8, usize)> = None;
        for k in 0..n {
            let r = rects[k];
            let on = k == self.tabs.cur;
            let hot = free && r.contains(m);
            let (path, modified) = if on { (self.tree_path.clone(), cur_mod) } else { (self.tabs.slots[k].tree_path.clone(), self.tabs.slots[k].modified) };
            let bg = if on { C_PANEL } else if hot { Color::new(0.21, 0.21, 0.22, 1.0) } else { Color::new(0.14, 0.14, 0.15, 1.0) };
            draw_round_rect(r, 5.0, bg);
            if on {
                draw_rectangle(r.x + 3.0, r.y, r.w - 6.0, 2.0, C_ACCENT2);
            } else if k + 1 != self.tabs.cur && k + 1 < n {
                draw_line(r.x + r.w + 1.0, r.y + 5.0, r.x + r.w + 1.0, r.y + r.h - 5.0, 1.0, C_LINE);
            }
            // a small tree mark, the name, a dot for unsaved changes, and the x
            draw_circle(r.x + 11.0, r.y + 9.0, 4.0, if on { Color::new(0.45, 0.75, 0.40, 1.0) } else { Color::new(0.40, 0.55, 0.38, 0.8) });
            draw_rectangle(r.x + 10.0, r.y + 11.0, 2.0, 6.0, Color::new(0.55, 0.42, 0.30, 1.0));
            let xr = Rect::new(r.x + r.w - 20.0, r.y + 3.0, 16.0, 16.0);
            let name = format!("{}{}", title_of(&path), if modified { " *" } else { "" });
            ui.text_fit(&name, r.x + 20.0, r.y + 4.0, r.w - 44.0, 12.5, if on { WHITE } else { C_TEXT_DIM });
            let x_hot = free && xr.contains(m);
            if x_hot {
                draw_round_rect(xr, 3.0, Color::new(0.85, 0.22, 0.22, 1.0));
            }
            let xc = if x_hot { WHITE } else if on || hot { C_TEXT } else { C_TEXT_FAINT };
            let (cx, cy) = (xr.x + 8.0, xr.y + 8.0);
            draw_line(cx - 3.5, cy - 3.5, cx + 3.5, cy + 3.5, 1.5, xc);
            draw_line(cx - 3.5, cy + 3.5, cx + 3.5, cy - 3.5, 1.5, xc);
            ui.record(&format!("scenetab.{}", k), r);
            if hot {
                ui.tooltip = Some(match &path {
                    Some(p) => format!("{}{}\nClick to show; drag to move; middle-click or x to close; right-click for more", p.display(), if modified { "\n(unsaved changes)" } else { "" }),
                    None => "Untitled (not saved yet)\nClick to show; drag to move; middle-click or x to close; right-click for more".into(),
                });
            }
            if x_hot {
                ui.tooltip = Some("Close this tab".into());
            }
            if free && ui.inp.l_pressed && r.contains(m) {
                if x_hot {
                    action = Some((2, k));
                } else {
                    action = Some((1, k));
                    self.tabs.drag = Some((k, m.x, false));
                }
                ui.inp.l_pressed = false;
            }
            if free && ui.inp.m_pressed && r.contains(m) {
                action = Some((2, k));
                ui.inp.m_pressed = false;
            }
            if free && ui.inp.r_pressed && r.contains(m) {
                self.tabs.ctx = k;
                ui.open_menu(
                    hid("scenetab.ctx"),
                    Rect::new(m.x, m.y, 10.0, 0.0),
                    vec![MenuItem::leaf("New tab"), MenuItem::leaf("Duplicate"), MenuItem::sep(), MenuItem::leaf("Close"), MenuItem::leaf("Close other tabs")],
                );
                ui.inp.r_pressed = false;
            }
        }
        // + : a new empty scene
        let pr = Rect::new(x0 + n as f32 * tw + 2.0, ty + 2.0, plus_w - 6.0, th - 4.0);
        let p_hot = free && pr.contains(m);
        if p_hot {
            draw_round_rect(pr, 4.0, Color::new(1.0, 1.0, 1.0, 0.10));
            ui.tooltip = Some("New tab (an empty scene)".into());
        }
        let pc = if p_hot { WHITE } else { C_TEXT_DIM };
        draw_line(pr.x + pr.w * 0.5 - 5.0, pr.y + pr.h * 0.5, pr.x + pr.w * 0.5 + 5.0, pr.y + pr.h * 0.5, 1.6, pc);
        draw_line(pr.x + pr.w * 0.5, pr.y + pr.h * 0.5 - 5.0, pr.x + pr.w * 0.5, pr.y + pr.h * 0.5 + 5.0, 1.6, pc);
        ui.record("scenetab.new", pr);
        if free && ui.inp.l_pressed && pr.contains(m) {
            action = Some((0, 0));
            ui.inp.l_pressed = false;
        }
        if let Some(path) = ui.take_menu_result("scenetab.ctx") {
            let k = self.tabs.ctx;
            action = match path.first().copied() {
                Some(0) => Some((0, 0)),
                Some(1) => Some((3, k)),
                Some(3) => Some((2, k)),
                Some(4) => Some((4, k)),
                _ => None,
            };
        }
        match action {
            Some((0, _)) => {
                self.leave_container_edit();
                self.new_tab();
            }
            Some((1, k)) => {
                self.leave_container_edit();
                self.switch_tab(k);
            }
            Some((2, k)) => {
                self.tabs.drag = None;
                self.close_tab(k);
            }
            Some((3, k)) => {
                self.leave_container_edit();
                self.duplicate_tab(k);
            }
            Some((4, k)) => {
                // close every other tab, the ones to the right first
                let mut keep = k;
                let mut i = self.tabs.slots.len();
                while i > 0 {
                    i -= 1;
                    if i == keep {
                        continue;
                    }
                    let before = self.tabs.slots.len();
                    self.close_tab(i);
                    if self.tabs.slots.len() == before {
                        break; // the person cancelled
                    }
                    if i < keep {
                        keep -= 1;
                    }
                }
                self.switch_tab(keep.min(self.tabs.slots.len() - 1));
            }
            _ => {}
        }
    }
}
