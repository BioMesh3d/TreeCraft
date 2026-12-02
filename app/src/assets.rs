//! The asset library (picture 107), in the manner of Blender's asset libraries and Asset Browser.
//!
//! - Preferences > Asset Libraries lists folders (each with a name, a path, an import method and
//!   Relative Path). Every .tcm file in a library folder (and its sub-folders) is an asset; the
//!   sub-folders are its catalogs ("Leaves/Clusters").
//! - Window > Asset Browser (Shift+F1) shows them as pictures, sorted into catalogs, with a
//!   search. Drag one into the Generation editor (onto a generator to grow on it, or onto empty
//!   space) or into the viewport, or double-click it: its generators, with the materials and
//!   meshes they use, join the open tree.
//! - Append copies them (they can be changed like any generator). Link keeps them tied to the
//!   library file: their settings can't be changed here, they follow the file when it changes
//!   (each time the tree opens, and when the Browser sees the file change), and Make local turns
//!   them into ordinary generators.
//! - Assets > Save selection as asset writes the picked generators (and everything under them)
//!   into a library, with a name, catalog, description, tags and author, and a picture.

use crate::app::{App, Sel};
use crate::model::*;
use crate::model::Material;
use crate::treefile::TreeDoc;
use crate::ui::*;
use macroquad::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// How an asset joins the tree: Append (reusing materials and meshes the tree already has),
/// Append with separate copies of them, or Link.
pub const IMPORT_METHODS: [&str; 3] = ["Append", "Append (separate copies)", "Link"];
pub const LINK: usize = 2;
const BROWSER_IMPORT: [&str; 4] = ["Follow library", "Append", "Append (separate copies)", "Link"];
const PREVIEW_PX: u32 = 192;

/// One asset library: a folder of .tcm files.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetLib {
    pub name: String,
    pub path: String,
    pub enabled: bool,
    /// IMPORT_METHODS index.
    pub import: usize,
    /// Linked assets are remembered relative to the tree file (when it's saved).
    pub relative: bool,
}

impl AssetLib {
    /// The library every TreeCraft starts with: Documents/TreeCraft/Assets.
    pub fn user_default() -> Self {
        AssetLib { name: "User Library".into(), path: default_lib_path(), enabled: true, import: 0, relative: true }
    }
    pub fn to_line(&self) -> String {
        format!("{}|{}|{}|{}|{}", self.name.replace('|', "/"), self.path.replace('|', "/"), self.enabled, self.import, self.relative)
    }
    pub fn from_line(v: &str) -> Option<Self> {
        let p: Vec<&str> = v.split('|').collect();
        if p.len() < 2 {
            return None;
        }
        Some(AssetLib {
            name: p[0].to_string(),
            path: p[1].to_string(),
            enabled: p.get(2).map_or(true, |s| *s == "true"),
            import: p.get(3).and_then(|s| s.parse().ok()).unwrap_or(0).min(2),
            relative: p.get(4).map_or(true, |s| *s == "true"),
        })
    }
}

pub fn default_lib_path() -> String {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    home.join("Documents").join("TreeCraft").join("Assets").display().to_string()
}

/// A linked generator: the asset file it comes from, its id there, and the settings it must keep.
#[derive(Clone, Debug)]
pub struct Link {
    pub path: String,
    pub src: u32,
    pub base: Params,
}

#[derive(Clone)]
pub struct AssetItem {
    pub name: String,
    pub path: PathBuf,
    pub lib: usize,
    /// The sub-folder inside the library ("" = none), with '/' between folders.
    pub catalog: String,
    pub mtime: u64,
    pub size: u64,
}

/// What an asset file says about itself (read quickly, without the whole tree).
#[derive(Clone, Default)]
pub struct AssetMeta {
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
    pub gens: usize,
    pub summary: String,
}

enum Preview {
    Ready(Texture2D),
    Failed,
}

/// Save selection as asset: the form.
pub struct SaveForm {
    pub roots: Vec<u32>,
    pub name: String,
    pub catalog: String,
    pub description: String,
    pub tags: String,
    pub author: String,
    pub lib: usize,
    pub focus: [bool; 5],
}

pub struct AssetUi {
    pub open: bool,
    win: Rect,
    win_drag: u8,
    last_m: Vec2,
    pub items: Vec<AssetItem>,
    scanned_at: f64,
    scan_sig: String,
    /// 0 = every library, k = library k-1.
    pub lib_filter: usize,
    /// None = every catalog, Some("") = files at a library's top level.
    pub catalog: Option<String>,
    pub search: String,
    search_focus: bool,
    pub thumb: f32,
    pub list_view: bool,
    /// BROWSER_IMPORT index: 0 follows each library's own method.
    pub import_override: usize,
    pub sel: Option<PathBuf>,
    scroll: f32,
    side_w: f32,
    side_drag: bool,
    previews: HashMap<PathBuf, (u64, Preview)>,
    metas: HashMap<PathBuf, (u64, AssetMeta)>,
    want: Vec<PathBuf>,
    /// An asset being dragged: its file, where the press was, and whether it has moved enough.
    pub drag_item: Option<(PathBuf, Vec2, bool)>,
    pub save: Option<SaveForm>,
    sidecar_jobs: Vec<PathBuf>,
    last_click: Option<(PathBuf, f64)>,
    ctx_item: Option<PathBuf>,
    link_mtimes: HashMap<String, u64>,
    link_warned: f64,
}

impl AssetUi {
    pub fn new() -> Self {
        AssetUi {
            open: std::env::var("TM_ASSETS").is_ok(),
            win: Rect::new(0.0, 0.0, 0.0, 0.0),
            win_drag: 0,
            last_m: Vec2::ZERO,
            items: vec![],
            scanned_at: -100.0,
            scan_sig: String::new(),
            lib_filter: 0,
            catalog: None,
            search: String::new(),
            search_focus: false,
            thumb: 96.0,
            list_view: false,
            import_override: 0,
            sel: None,
            scroll: 0.0,
            side_w: 170.0,
            side_drag: false,
            previews: HashMap::new(),
            metas: HashMap::new(),
            want: vec![],
            drag_item: None,
            save: None,
            sidecar_jobs: vec![],
            last_click: None,
            ctx_item: None,
            link_mtimes: HashMap::new(),
            link_warned: -10.0,
        }
    }

    /// Remember a linked file's date, to notice when it changes.
    pub fn note_link_time(&mut self, lp: &str, path: &Path) {
        self.link_mtimes.insert(lp.to_string(), file_mtime(path));
    }

    /// A name, search or form field is being typed into (no shortcuts meanwhile).
    pub fn typing(&self) -> bool {
        self.search_focus || self.save.as_ref().map_or(false, |s| s.focus.iter().any(|f| *f))
    }

    fn scan(&mut self, libs: &[AssetLib]) {
        let mut items = vec![];
        for (li, lib) in libs.iter().enumerate() {
            if !lib.enabled || lib.path.trim().is_empty() {
                continue;
            }
            let root = PathBuf::from(lib.path.trim());
            walk(&root, &root, li, 0, &mut items);
        }
        items.sort_by(|a, b| (a.catalog.to_lowercase(), a.name.to_lowercase()).cmp(&(b.catalog.to_lowercase(), b.name.to_lowercase())));
        self.items = items;
        self.scanned_at = get_time();
    }

    /// Every catalog with the number of assets in it (sub-catalogs' assets counted too), parents
    /// before their children.
    fn catalogs(&self, lib_filter: usize) -> Vec<(String, usize)> {
        let mut all: Vec<String> = vec![];
        for it in self.items.iter().filter(|it| lib_filter == 0 || it.lib + 1 == lib_filter) {
            let mut acc = String::new();
            for part in it.catalog.split('/').filter(|s| !s.is_empty()) {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(part);
                if !all.contains(&acc) {
                    all.push(acc.clone());
                }
            }
        }
        all.sort_by_key(|c| c.to_lowercase());
        all.into_iter()
            .map(|c| {
                let n = self.items.iter().filter(|it| (lib_filter == 0 || it.lib + 1 == lib_filter) && (it.catalog == c || it.catalog.starts_with(&format!("{}/", c)))).count();
                (c, n)
            })
            .collect()
    }

    fn shown(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        (0..self.items.len())
            .filter(|&i| {
                let it = &self.items[i];
                if self.lib_filter != 0 && it.lib + 1 != self.lib_filter {
                    return false;
                }
                match &self.catalog {
                    Some(c) if c.is_empty() => {
                        if !it.catalog.is_empty() {
                            return false;
                        }
                    }
                    Some(c) => {
                        if !(it.catalog == *c || it.catalog.starts_with(&format!("{}/", c))) {
                            return false;
                        }
                    }
                    None => {}
                }
                if q.is_empty() {
                    return true;
                }
                let meta = self.metas.get(&it.path).map(|m| &m.1);
                let mut hay = format!("{} {}", it.name, it.catalog).to_lowercase();
                if let Some(m) = meta {
                    hay.push_str(&format!(" {} {} {}", m.description, m.author, m.tags.join(" ")).to_lowercase());
                }
                q.split_whitespace().all(|w| hay.contains(w))
            })
            .collect()
    }
}

fn walk(root: &Path, dir: &Path, lib: usize, depth: usize, out: &mut Vec<AssetItem>) {
    if depth > 8 || out.len() > 5000 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            walk(root, &p, lib, depth + 1, out);
        } else if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("tcm") || x.eq_ignore_ascii_case("tctree")) {
            let catalog = p.parent().and_then(|d| d.strip_prefix(root).ok()).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            out.push(AssetItem { name: p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), path: p.clone(), lib, catalog, mtime: mtime_of(&md), size: md.len() });
        }
    }
}

fn mtime_of(md: &std::fs::Metadata) -> u64 {
    md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

fn file_mtime(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| mtime_of(&m)).unwrap_or(0)
}

/// Where a picture of an asset made by TreeCraft is kept (not in the library itself).
fn cache_path(p: &Path, mtime: u64) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    p.to_string_lossy().hash(&mut h);
    mtime.hash(&mut h);
    Some(PathBuf::from(base).join("TreeCraft").join("asset_previews").join(format!("{:016x}.png", h.finish())))
}

/// The picture saved beside an asset written by Save selection as asset.
fn sidecar_path(p: &Path) -> PathBuf {
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    p.with_file_name(format!("{}.preview.png", stem))
}

fn load_png(p: &Path) -> Option<Texture2D> {
    let img = image::open(p).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let t = Texture2D::from_rgba8(w as u16, h as u16, img.as_raw());
    t.set_filter(FilterMode::Linear);
    Some(t)
}

/// The [asset] section and a count of the generators, read line by line (fast: no meshes or
/// pictures are made).
fn quick_meta(text: &str) -> AssetMeta {
    let mut m = AssetMeta::default();
    let mut section = "";
    let mut kinds: HashMap<&str, usize> = HashMap::new();
    let (mut mats, mut meshes) = (0, 0);
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('[') {
            section = line;
            if line == "[material]" {
                mats += 1;
            } else if line == "[mesh]" {
                meshes += 1;
            }
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        match (section, k) {
            ("[node]", "kind") if v != "Tree" => *kinds.entry(v).or_default() += 1,
            ("[asset]", "description") => m.description = v.replace("\\n", " "),
            ("[asset]", "author") => m.author = v.to_string(),
            ("[asset]", "tags") => m.tags = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
            _ => {}
        }
    }
    m.gens = kinds.values().sum();
    let mut parts: Vec<String> = ["Trunk", "Branch", "Leaf"].iter().filter_map(|k| kinds.get(k).map(|n| format!("{} {}", n, k.to_lowercase()))).collect();
    if parts.is_empty() {
        parts.push("no generators".into());
    }
    m.summary = format!("{} generator(s): {}  -  {} material(s), {} mesh(es)", m.gens, parts.join(", "), mats, meshes);
    m
}

/// Material and mesh numbers in a generator's settings, through the given renumbering (old index
/// -> new index; leaf meshes count from 1, 0 being the plain card).
pub(crate) fn remap_params(p: &mut Params, mats: &[usize], meshes: &[usize]) {
    let fm = |v: &mut usize| {
        if *v < mats.len() {
            *v = mats[*v];
        }
    };
    fm(&mut p.material);
    fm(&mut p.leaf_material);
    for (k, _) in p.mat_list.iter_mut().chain(p.ext_list.iter_mut()) {
        fm(k);
    }
    if p.leaf_mesh >= 1 && p.leaf_mesh - 1 < meshes.len() {
        p.leaf_mesh = meshes[p.leaf_mesh - 1].wrapping_add(1);
    }
}

/// Mesh and material numbers inside a material (cutout and extra meshes from 1, set members from
/// 0).
fn remap_material(m: &mut Material, mats: &[usize], meshes: &[usize]) {
    let f1 = |v: &mut usize| {
        if *v >= 1 && *v - 1 < meshes.len() {
            *v = if meshes[*v - 1] == NO_MATERIAL { 0 } else { meshes[*v - 1] + 1 };
        }
    };
    f1(&mut m.cutout_mesh);
    for r in m.mesh_rows.iter_mut() {
        f1(r);
    }
    m.set_members.retain(|(k, _)| *k < mats.len() && mats[*k] != NO_MATERIAL);
    for (k, _) in m.set_members.iter_mut() {
        *k = mats[*k];
    }
}

/// Inside a mesh: its reference material (from 0) and More (from 1).
fn remap_mesh(x: &mut LeafMesh, mats: &[usize], meshes: &[usize]) {
    if x.ref_material < mats.len() && mats[x.ref_material] != NO_MATERIAL {
        x.ref_material = mats[x.ref_material];
    }
    if x.more >= 1 && x.more - 1 < meshes.len() && meshes[x.more - 1] != NO_MATERIAL {
        x.more = meshes[x.more - 1] + 1;
    } else {
        x.more = 0;
    }
}

fn same_material(a: &Material, b: &Material) -> bool {
    a.name == b.name && a.file == b.file && a.source == b.source && a.color.iter().zip(b.color.iter()).all(|(x, y)| (x - y).abs() < 1e-4) && a.slots.iter().map(|s| &s.file).eq(b.slots.iter().map(|s| &s.file))
}

fn same_mesh(a: &LeafMesh, b: &LeafMesh) -> bool {
    a.name == b.name && a.lods[0].file == b.lods[0].file && a.lods[0].outline == b.lods[0].outline && a.scale == b.scale
}

/// Which materials only trunks and branches use, and which leaves use (as App::regenerate works
/// it out), so the picture draws bark solid and leaves cut out.
fn mark_material_use(nodes: &[Node], mats: &mut [Material]) {
    let mut bark = HashSet::new();
    let mut leafy = HashSet::new();
    for n in nodes {
        if n.kind == Kind::Leaf {
            leafy.insert(n.p.leaf_material);
        } else if n.kind.makes_spines() {
            bark.insert(n.p.material);
            for (m, _) in n.p.mat_list.iter().chain(n.p.ext_list.iter()) {
                bark.insert(*m);
            }
        }
    }
    for (i, m) in mats.iter_mut().enumerate() {
        m.branch_only = bark.contains(&i) && !leafy.contains(&i);
        m.leaf_use = leafy.contains(&i);
    }
}

/// For an asset that grows on something (branches or leaves straight under the Tree), a hidden
/// trunk to grow on in its picture.
pub(crate) fn add_stand_in(nodes: &mut Vec<Node>) {
    let Some(tree) = nodes.iter().find(|n| n.kind == Kind::Tree).map(|n| n.id) else { return };
    let ids: HashSet<u32> = nodes.iter().map(|n| n.id).collect();
    let roots: Vec<usize> = (0..nodes.len()).filter(|&i| nodes[i].kind != Kind::Tree && nodes[i].parent.map_or(true, |p| p == tree || !ids.contains(&p))).collect();
    if roots.is_empty() || roots.iter().all(|&i| nodes[i].kind == Kind::Trunk) {
        return;
    }
    let id = nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
    let mut p = Params::new(Kind::Trunk);
    p.len_abs = 6.0;
    p.radius_abs = 0.25;
    nodes.push(Node { id, kind: Kind::Trunk, name: "(stand-in)".into(), parent: Some(tree), pos: Vec2::ZERO, p, hidden: true });
    for i in roots {
        if nodes[i].kind != Kind::Trunk {
            nodes[i].parent = Some(id);
        }
    }
}

/// `to` written relative to the folder `from` ("../Assets/oak.tcm"), when both are on one drive.
pub(crate) fn relative_to(from: &Path, to: &Path) -> Option<String> {
    let a: Vec<String> = from.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    let b: Vec<_> = to.components().collect();
    let bl: Vec<String> = b.iter().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    if a.is_empty() || bl.is_empty() || a[0] != bl[0] {
        return None;
    }
    let common = a.iter().zip(bl.iter()).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = std::iter::repeat("..".to_string()).take(a.len() - common).collect();
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().to_string()));
    Some(parts.join("/"))
}

/// A file or folder name made safe ("Leaf cluster: big" -> "Leaf cluster_ big").
fn safe_name(s: &str) -> String {
    let t: String = s.trim().chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    let t = t.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    if t.is_empty() {
        "Asset".into()
    } else {
        t
    }
}

fn open_in_explorer(p: &Path, select: bool) {
    #[cfg(target_os = "windows")]
    {
        let _ = if select { std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn() } else { std::process::Command::new("explorer").arg(p).spawn() };
    }
    #[cfg(target_os = "macos")]
    {
        let _ = if select { std::process::Command::new("open").arg("-R").arg(p).spawn() } else { std::process::Command::new("open").arg(p).spawn() };
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = if select { p.parent().unwrap_or(p) } else { p };
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

impl App {
    /// The Asset Browser (and its Save form) keeps the mouse while over it or while an asset is
    /// dragged out of it.
    pub fn asset_takes_input(&self, mx: f32, my: f32) -> bool {
        if self.assets.save.is_some() {
            return true;
        }
        if !self.assets.open {
            return false;
        }
        let r = self.assets.win;
        let inside = r.w > 10.0 && mx >= r.x - 6.0 && mx <= r.x + r.w + 6.0 && my >= r.y - 6.0 && my <= r.y + r.h + 6.0;
        inside || self.assets.win_drag != 0 || self.assets.side_drag || self.assets.drag_item.is_some()
    }

    fn import_method(&self, lib: usize) -> usize {
        if self.assets.import_override > 0 {
            self.assets.import_override - 1
        } else {
            self.prefs.asset_libs.get(lib).map_or(0, |l| l.import.min(2))
        }
    }

    /// Bring an asset file's materials and meshes into the tree: (material renumbering, mesh
    /// renumbering). `reuse`: one the tree already has (same name, picture and colour) is used
    /// instead of a copy.
    pub(crate) fn bring_materials(&mut self, doc: &TreeDoc, reuse: bool) -> (Vec<usize>, Vec<usize>) {
        let mut mmap = vec![0usize; doc.materials.len()];
        let mut new_m = vec![];
        for (i, m) in doc.materials.iter().enumerate() {
            let same = if reuse { self.materials.iter().position(|x| same_material(x, m)) } else { None };
            mmap[i] = match same {
                Some(j) => j,
                None => {
                    new_m.push(i);
                    self.materials.len() + new_m.len() - 1
                }
            };
        }
        let mut xmap = vec![0usize; doc.meshes.len()];
        let mut new_x = vec![];
        for (i, x) in doc.meshes.iter().enumerate() {
            let same = if reuse { self.meshes.iter().position(|y| same_mesh(y, x)) } else { None };
            xmap[i] = match same {
                Some(j) => j,
                None => {
                    new_x.push(i);
                    self.meshes.len() + new_x.len() - 1
                }
            };
        }
        let start = self.materials.len();
        for &i in &new_m {
            let mut m = doc.materials[i].clone();
            remap_material(&mut m, &mmap, &xmap);
            m.dirty_base = true;
            m.dirty_tex = true;
            self.materials.push(m);
        }
        crate::treefile::load_slot_images(&mut self.materials[start..]);
        for m in &mut self.materials[start..] {
            crate::textures::refresh_material(m);
        }
        for &i in &new_x {
            let mut x = doc.meshes[i].clone();
            remap_mesh(&mut x, &mmap, &xmap);
            self.meshes.push(x);
        }
        (mmap, xmap)
    }

    /// Where an asset's top generators go when nothing says: the picked generator, else the
    /// first trunk, else the Tree.
    fn default_asset_parent(&self) -> u32 {
        if let Sel::Node(id) = self.sel {
            if self.node(id).is_some() {
                return id;
            }
        }
        self.nodes.iter().find(|n| n.kind == Kind::Trunk).map(|n| n.id).unwrap_or_else(|| self.root_id())
    }

    /// A parent `kind` may grow on, starting from `want` and going up: trunks always grow on the
    /// Tree; a leaf generator only carries leaves.
    fn fit_parent(&self, want: u32, kind: Kind) -> u32 {
        if kind == Kind::Trunk {
            return self.root_id();
        }
        let mut cur = Some(want);
        while let Some(id) = cur {
            let Some(n) = self.node(id) else { break };
            if n.kind.can_parent() && !(n.kind == Kind::Leaf && kind != Kind::Leaf) {
                return id;
            }
            cur = n.parent;
        }
        self.root_id()
    }

    fn resolve_link_path(&self, lp: &str) -> PathBuf {
        let p = PathBuf::from(lp);
        if p.is_absolute() {
            return p;
        }
        match self.tree_path.as_ref().and_then(|t| t.parent()) {
            Some(d) => d.join(p),
            None => p,
        }
    }

    /// Add an asset file's generators to the tree. `parent`: the generator its top generators
    /// grow on (None: default_asset_parent); `at`: where they go in the Generation editor.
    pub fn import_asset(&mut self, path: &Path, parent: Option<u32>, at: Option<Vec2>, method: usize, relative: bool) -> Result<Vec<u32>, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let doc = crate::treefile::parse(&text)?;
        let tree_src = doc.nodes.iter().find(|n| n.kind == Kind::Tree).map(|n| n.id);
        let src: Vec<Node> = doc.nodes.iter().filter(|n| n.kind != Kind::Tree).cloned().collect();
        if src.is_empty() {
            return Err("the asset has no generators".into());
        }
        let ids: HashSet<u32> = src.iter().map(|n| n.id).collect();
        let is_root = |n: &Node| n.parent.map_or(true, |p| Some(p) == tree_src || !ids.contains(&p));
        let (mmap, xmap) = self.bring_materials(&doc, method != 1);
        let want = parent.filter(|p| self.node(*p).is_some()).unwrap_or_else(|| self.default_asset_parent());
        let mut map: HashMap<u32, u32> = HashMap::new();
        for n in &src {
            map.insert(n.id, self.next_id);
            self.next_id += 1;
        }
        // where they go in the graph: the top generators' middle at `at`, else above their parent
        let roots: Vec<&Node> = src.iter().filter(|n| is_root(n)).collect();
        let rc = roots.iter().map(|n| n.pos).fold(Vec2::ZERO, |a, b| a + b) / roots.len().max(1) as f32;
        let first_parent = self.fit_parent(want, roots.first().map_or(Kind::Branch, |n| n.kind));
        let target = at.unwrap_or_else(|| {
            let pp = self.node(first_parent).map_or(Vec2::ZERO, |n| n.pos);
            let kids = self.nodes.iter().filter(|n| n.parent == Some(first_parent)).count() as f32;
            pp + vec2(60.0 + kids * 40.0, -110.0)
        });
        let offset = target - rc;
        let link_path = match (relative, self.tree_path.as_ref().and_then(|t| t.parent())) {
            (true, Some(dir)) => relative_to(dir, path).unwrap_or_else(|| path.display().to_string()),
            _ => path.display().to_string(),
        };
        let mut new_ids = vec![];
        let mut first_root = None;
        for n in &src {
            let mut k = n.clone();
            k.id = map[&n.id];
            k.parent = if is_root(n) { Some(self.fit_parent(want, n.kind)) } else { n.parent.map(|p| map[&p]) };
            k.pos = n.pos + offset;
            remap_params(&mut k.p, &mmap, &xmap);
            k.name = self.unique_node_name(&n.name, k.id);
            if method == LINK {
                self.links.insert(k.id, Link { path: link_path.clone(), src: n.id, base: k.p.clone() });
            }
            if is_root(n) && first_root.is_none() {
                first_root = Some(k.id);
            }
            new_ids.push(k.id);
            self.nodes.push(k);
        }
        if method == LINK {
            self.assets.link_mtimes.insert(link_path, file_mtime(path));
        }
        if let Some(id) = first_root {
            self.select(Sel::Node(id));
        }
        self.dirty = true;
        Ok(new_ids)
    }

    /// Add the asset and say so in the status line.
    fn add_asset(&mut self, path: &Path, lib: usize, parent: Option<u32>, at: Option<Vec2>, method: Option<usize>) {
        let method = method.unwrap_or_else(|| self.import_method(lib));
        let relative = self.prefs.asset_libs.get(lib).map_or(true, |l| l.relative);
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // picture 110: the asset arrives as one container node holding its generators
        match self.import_container(path, parent, at, method, relative) {
            Ok(id) => {
                let how = if method == LINK { "Linked" } else { "Appended" };
                let on = self.node(id).and_then(|n| n.parent).and_then(|p| self.node(p)).map(|p| p.name.clone());
                match on {
                    Some(on) => self.set_status(&format!("{} {} as a container on {}. Double-click it in the Generation editor to change its generators.", how, name, on)),
                    None => self.set_status(&format!("{} {} as a container, not connected yet: link it to the Tree, a trunk or a branch to make it grow. Double-click it to change its generators.", how, name)),
                }
            }
            Err(e) => self.set_status(&format!("Couldn't add {}: {}", name, e)),
        }
    }

    /// File > Append scene... / Link scene... (picture 109): another tree file's generators (with
    /// their materials and meshes) join this tree as nodes in the Generation editor; its trunks
    /// grow on the Tree. Linked ones keep the file's settings and follow it, like linked assets.
    pub fn add_scene_file(&mut self, link: bool) {
        let title = if link { "Link scene" } else { "Append scene" };
        let Some(path) = crate::prefs::file_dialog().set_title(title).add_filter("TreeCraft model", &["tcm", "tctree"]).pick_file() else { return };
        if link && self.tree_path.as_ref().map_or(false, |p| p == &path) {
            self.set_status("A tree can't be linked into itself: pick another file, or use Append scene");
            return;
        }
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let method = if link { LINK } else { 0 };
        // picture 110: the whole scene as one container node, on the Tree
        let root = self.root_id();
        match self.import_container(&path, Some(root), None, method, true) {
            Ok(id) => {
                let gens = self.node(id).map_or(0, |n| n.p.contents.iter().filter(|c| c.kind != Kind::Tree).count());
                self.set_status(&format!("{} scene {} as a container on the Tree ({} generator(s)); double-click it in the Generation editor to change them{}", if link { "Linked" } else { "Appended" }, name, gens, if link { " (linked: Make local first)" } else { "" }));
            }
            Err(e) => self.set_status(&format!("Couldn't add {}: {}", name, e)),
        }
    }

    /// Linked generators take their settings from their library files again. Materials and
    /// meshes a file now uses that the tree doesn't have yet come along.
    pub fn refresh_links(&mut self, report: bool) {
        let mut paths: Vec<String> = self.links.values().map(|l| l.path.clone()).collect();
        paths.sort();
        paths.dedup();
        let (mut missing, mut updated) = (vec![], 0);
        for lp in paths {
            let full = self.resolve_link_path(&lp);
            let doc = match std::fs::read_to_string(&full).map_err(|e| e.to_string()).and_then(|t| crate::treefile::parse(&t)) {
                Ok(d) => d,
                Err(_) => {
                    missing.push(lp.clone());
                    continue;
                }
            };
            self.assets.link_mtimes.insert(lp.clone(), file_mtime(&full));
            let (mmap, xmap) = self.bring_materials(&doc, true);
            let ids: Vec<u32> = self.links.iter().filter(|(_, l)| l.path == lp).map(|(id, _)| *id).collect();
            for id in ids {
                let src = self.links[&id].src;
                if src == crate::containers::CONTAINER_SRC {
                    let mut c = doc.nodes.clone();
                    for k in &mut c {
                        remap_params(&mut k.p, &mmap, &xmap);
                    }
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                        if n.p.contents != c {
                            n.p.contents = c;
                            updated += 1;
                        }
                        let p = n.p.clone();
                        if let Some(l) = self.links.get_mut(&id) {
                            l.base = p;
                        }
                    }
                    continue;
                }
                let Some(sn) = doc.nodes.iter().find(|n| n.id == src) else { continue };
                let mut p = sn.p.clone();
                remap_params(&mut p, &mmap, &xmap);
                if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                    if n.p != p {
                        n.p = p.clone();
                        updated += 1;
                    }
                }
                if let Some(l) = self.links.get_mut(&id) {
                    l.base = p;
                }
            }
        }
        if updated > 0 {
            self.dirty = true;
        }
        if !missing.is_empty() {
            self.set_status(&format!("Linked asset file(s) not found, kept as they were: {}", missing.join(", ")));
        } else if report || updated > 0 {
            self.set_status(&format!("Linked assets reloaded: {} generator(s) changed", updated));
        }
    }

    /// The linked generators keep their library settings: a change made here is undone.
    pub fn enforce_links(&mut self) {
        if self.links.is_empty() {
            return;
        }
        let mut reverted = None;
        for n in &mut self.nodes {
            if let Some(l) = self.links.get(&n.id) {
                // a linked container (picture 110): only its generators are locked
                if l.src == crate::containers::CONTAINER_SRC {
                    if n.p.contents != l.base.contents {
                        n.p.contents = l.base.contents.clone();
                        reverted = Some(n.name.clone());
                        REVERTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                    continue;
                }
                if n.p != l.base {
                    n.p = l.base.clone();
                    reverted = Some(n.name.clone());
                    REVERTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
        if let Some(name) = reverted {
            self.dirty = true;
            if get_time() - self.assets.link_warned > 2.0 {
                self.assets.link_warned = get_time();
                self.set_status(&format!("{} is linked from an asset library: its settings come from the library file. Make local to change it.", name));
            }
        }
    }

    /// Make local: the generator (and the linked generators under it) become ordinary ones.
    pub fn make_local(&mut self, id: u32) {
        let mut stack = vec![id];
        let mut n = 0;
        while let Some(c) = stack.pop() {
            if self.links.remove(&c).is_some() {
                n += 1;
            }
            stack.extend(self.nodes.iter().filter(|k| k.parent == Some(c)).map(|k| k.id));
        }
        self.set_status(&format!("{} generator(s) made local: they can be changed now", n));
    }

    /// The selected generator's linked note at the foot of the Properties panel.
    pub fn draw_link_banner(&mut self, ui: &mut Ui, panel: Rect) {
        let Sel::Node(id) = self.sel else { return };
        let Some(l) = self.links.get(&id).cloned() else { return };
        let r = Rect::new(panel.x + 6.0, panel.y + panel.h - 74.0, panel.w - 12.0, 68.0);
        draw_round_rect(r, 5.0, Color::new(0.16, 0.20, 0.30, 0.97));
        draw_round_rect_lines(r, 5.0, 1.0, C_ACCENT);
        link_icon(r.x + 14.0, r.y + 14.0, 1.0, C_ACCENT2);
        let name = Path::new(&l.path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let found = self.resolve_link_path(&l.path).exists();
        ui.text_fit(&format!("Linked from asset \"{}\"{}", name, if found { "" } else { " (file not found)" }), r.x + 28.0, r.y + 6.0, r.w - 34.0, 12.5, WHITE);
        ui.text_fit("Its settings come from the library file and can't be changed here.", r.x + 28.0, r.y + 22.0, r.w - 34.0, 11.0, C_TEXT_DIM);
        let lb = Rect::new(r.x + 8.0, r.y + 40.0, 110.0, 22.0);
        if ui.button("link.local", lb, "Make local") {
            self.make_local(id);
        }
        if ui.hover(lb) {
            ui.tooltip = Some("Turn this generator (and the linked ones under it) into ordinary generators you can change; it stops following the library file".into());
        }
        if ui.button("link.reload", Rect::new(r.x + 124.0, r.y + 40.0, 80.0, 22.0), "Reload") {
            self.refresh_links(true);
        }
        if found && ui.button("link.show", Rect::new(r.x + 210.0, r.y + 40.0, (r.w - 218.0).max(60.0), 22.0), "Show file") {
            open_in_explorer(&self.resolve_link_path(&l.path), true);
        }
        ui.record("link.banner", r);
    }

    /// A small chain mark on linked generators in the Generation editor.
    pub fn draw_link_badges(&mut self) {
        if self.links.is_empty() || self.gen_body.w < 1.0 {
            return;
        }
        let body = self.gen_body;
        for (id, r) in &self.graph_hits {
            if !self.links.contains_key(id) {
                continue;
            }
            let (x, y) = (r.x + r.w - 2.0, r.y + 2.0);
            if !body.contains(vec2(x, y)) {
                continue;
            }
            draw_circle(x, y, 8.0, Color::new(0.10, 0.12, 0.18, 0.95));
            link_icon(x, y, 0.8, C_ACCENT2);
        }
    }

    /// The pictures of assets the Browser showed without one, one per frame: drawn off screen
    /// from the asset's own generators, materials and meshes, and kept (beside the asset for
    /// ones TreeCraft saved, else in TreeCraft's own folder).
    pub fn render_asset_previews(&mut self) {
        let sidecar = self.assets.sidecar_jobs.pop();
        let job = match sidecar.clone() {
            Some(p) => Some(p),
            None if self.assets.open => self.assets.want.first().cloned(),
            None => None,
        };
        self.assets.want.clear();
        let Some(path) = job else { return };
        let mtime = file_mtime(&path);
        let doc = match std::fs::read_to_string(&path) {
            Ok(t) => {
                self.assets.metas.insert(path.clone(), (mtime, quick_meta(&t)));
                crate::treefile::parse(&t)
            }
            Err(e) => Err(e.to_string()),
        };
        let px = doc.ok().and_then(|d| self.render_doc_pixels(d, PREVIEW_PX));
        match px {
            Some(px) => {
                let tex = Texture2D::from_rgba8(PREVIEW_PX as u16, PREVIEW_PX as u16, &px);
                tex.set_filter(FilterMode::Linear);
                let out = if sidecar.is_some() { Some(sidecar_path(&path)) } else { cache_path(&path, mtime) };
                if let Some(out) = out {
                    if let Some(dir) = out.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = image::save_buffer(&out, &px, PREVIEW_PX, PREVIEW_PX, image::ColorType::Rgba8);
                }
                self.assets.previews.insert(path, (mtime, Preview::Ready(tex)));
            }
            None => {
                self.assets.previews.insert(path, (mtime, Preview::Failed));
            }
        }
    }

    /// An asset's tree drawn into a square picture (RGBA, top row first), framed from the
    /// viewport's usual angle; None when it draws nothing.
    fn render_doc_pixels(&mut self, mut doc: TreeDoc, size: u32) -> Option<Vec<u8>> {
        let gm = self.gm.clone()?;
        crate::treefile::load_slot_images(&mut doc.materials);
        for m in &mut doc.materials {
            crate::textures::refresh_material(m);
        }
        mark_material_use(&doc.nodes, &mut doc.materials);
        add_stand_in(&mut doc.nodes);
        let ctx = crate::gen::GenCtx { nodes: &doc.nodes, materials: &doc.materials, meshes: &doc.meshes, selected: None, highlight: false, show_branches: true, forces: &[], leaf_collision: 0, only: None };
        let geo = crate::gen::generate(&ctx);
        if geo.tris == 0 || geo.bmin.x > geo.bmax.x {
            return None;
        }
        let mut gpu = crate::render::upload(&geo);
        for (mi, meshes) in &mut gpu.parts {
            let tex = doc.materials.get(*mi).and_then(|m| m.tex.clone());
            for mesh in meshes.iter_mut() {
                mesh.texture = tex.clone();
            }
        }
        let rt = render_target_ex(size, size, macroquad::texture::RenderTargetParams { sample_count: 1, depth: true });
        rt.texture.set_filter(FilterMode::Linear);
        let mut cam = crate::render::Cam::new();
        cam.yaw = 0.6;
        cam.pitch = 0.14;
        cam.frame(geo.bmin, geo.bmax);
        cam.dist *= 0.92;
        set_camera(&cam.camera3d(None, 1.0, Some(rt.clone())));
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        let mut light = self.light.clone();
        light.mode = 0.0;
        light.wind = 0.0;
        light.shading = 0.0;
        light.overdraw = false;
        light.sel_fill = [0.0; 4];
        light.checker = false;
        crate::app::draw_gpu(&gpu, &doc.materials, &gm, &light, cam.position());
        unsafe { get_internal_gl() }.flush();
        gl_use_default_material();
        set_default_camera();
        let img = rt.texture.get_texture_data();
        let row = size as usize * 4;
        if img.bytes.len() < row * size as usize {
            return None;
        }
        let mut out = vec![0u8; row * size as usize];
        for y in 0..size as usize {
            let src = (size as usize - 1 - y) * row;
            out[y * row..(y + 1) * row].copy_from_slice(&img.bytes[src..src + row]);
        }
        if !out.chunks(4).any(|p| p[3] > 0) {
            return None;
        }
        Some(out)
    }

    /// Assets > Save selection as asset: the form, with the picked generators (or the whole tree).
    pub fn open_save_asset(&mut self) {
        let mut roots: Vec<u32> = vec![];
        if let Sel::Node(id) = self.sel {
            roots.push(id);
        }
        for id in &self.graph_multi {
            if !roots.contains(id) {
                roots.push(*id);
            }
        }
        roots.retain(|id| self.node(*id).map_or(false, |n| n.kind != Kind::Tree));
        // a root under another picked root comes along with it anyway
        let picked = roots.clone();
        roots.retain(|id| {
            let mut cur = self.node(*id).and_then(|n| n.parent);
            while let Some(p) = cur {
                if picked.contains(&p) {
                    return false;
                }
                cur = self.node(p).and_then(|n| n.parent);
            }
            true
        });
        let whole = roots.is_empty();
        if whole {
            let root = self.root_id();
            roots = self.nodes.iter().filter(|n| n.parent == Some(root) && n.kind != Kind::Tree).map(|n| n.id).collect();
        }
        if roots.is_empty() {
            self.set_status("There are no generators to save as an asset");
            return;
        }
        let name = if whole {
            self.tree_path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Tree".into())
        } else {
            self.node(roots[0]).map(|n| n.name.clone()).unwrap_or_default()
        };
        if self.prefs.asset_libs.is_empty() {
            self.prefs.asset_libs.push(AssetLib::user_default());
            self.prefs.save();
        }
        let lib = if self.assets.lib_filter > 0 { self.assets.lib_filter - 1 } else { 0 }.min(self.prefs.asset_libs.len() - 1);
        let catalog = self.assets.catalog.clone().unwrap_or_default();
        self.assets.save = Some(SaveForm { roots, name, catalog, description: String::new(), tags: String::new(), author: String::new(), lib, focus: [true, false, false, false, false] });
    }

    /// Write the form's generators (and all under them), the materials and meshes they use, and
    /// an [asset] section into the library; its picture is made next frame.
    fn save_asset(&mut self, f: &SaveForm) -> Result<PathBuf, String> {
        let lib = self.prefs.asset_libs.get(f.lib).cloned().ok_or("no asset library")?;
        if lib.path.trim().is_empty() {
            return Err("the library has no folder (Preferences > Asset Libraries)".into());
        }
        let mut dir = PathBuf::from(lib.path.trim());
        for part in f.catalog.split(['/', '\\']).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            dir.push(safe_name(part));
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{}.tcm", safe_name(&f.name)));
        if path.exists() && std::env::var("TM_ASSET_SAVE").is_err() {
            let ok = rfd::MessageDialog::new()
                .set_title("Save as asset")
                .set_description(format!("{} is already in the library.\n\nReplace it?", path.display()))
                .set_level(rfd::MessageLevel::Warning)
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if ok != rfd::MessageDialogResult::Yes {
                return Err("not replaced".into());
            }
        }
        let text = self.asset_text(&f.roots, &f.name, &f.description, &f.author, &f.tags, &f.catalog)?;
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
        self.assets.sidecar_jobs.push(path.clone());
        self.assets.previews.remove(&path);
        self.assets.metas.remove(&path);
        self.assets.scanned_at = -100.0;
        Ok(path)
    }

    /// An asset file's text: the Tree, the roots and everything under them, and the materials and
    /// meshes they use (a mesh's reference material, a material's cutout mesh and set members
    /// too), renumbered.
    pub fn asset_text(&self, roots: &[u32], name: &str, description: &str, author: &str, tags: &str, catalog: &str) -> Result<String, String> {
        let tree = self.nodes.iter().find(|n| n.kind == Kind::Tree).cloned().ok_or("no Tree")?;
        let mut ids: Vec<u32> = vec![];
        for r in roots {
            let mut stack = vec![*r];
            while let Some(c) = stack.pop() {
                if !ids.contains(&c) {
                    ids.push(c);
                    stack.extend(self.nodes.iter().filter(|k| k.parent == Some(c)).map(|k| k.id));
                }
            }
        }
        let mut nodes: Vec<Node> = vec![tree.clone()];
        for n in &self.nodes {
            if ids.contains(&n.id) {
                let mut k = n.clone();
                if roots.contains(&n.id) {
                    k.parent = Some(tree.id);
                }
                nodes.push(k);
            }
        }
        let (nm, nx) = (self.materials.len(), self.meshes.len());
        let mut mu = vec![false; nm];
        let mut xu = vec![false; nx];
        for n in nodes.iter().skip(1) {
            for k in [n.p.material, n.p.leaf_material].into_iter().chain(n.p.mat_list.iter().chain(n.p.ext_list.iter()).map(|(k, _)| *k)) {
                if k < nm {
                    mu[k] = true;
                }
            }
            if n.kind == Kind::Leaf && n.p.leaf_mesh >= 1 && n.p.leaf_mesh - 1 < nx {
                xu[n.p.leaf_mesh - 1] = true;
            }
        }
        for _ in 0..3 {
            for (i, m) in self.materials.iter().enumerate() {
                if !mu[i] {
                    continue;
                }
                for k in std::iter::once(m.cutout_mesh).chain(m.mesh_rows.iter().copied()) {
                    if k >= 1 && k - 1 < nx {
                        xu[k - 1] = true;
                    }
                }
                for (k, _) in &m.set_members {
                    if *k < nm {
                        mu[*k] = true;
                    }
                }
            }
            for (i, x) in self.meshes.iter().enumerate() {
                if xu[i] && x.ref_material < nm {
                    mu[x.ref_material] = true;
                }
                if xu[i] && x.more >= 1 && x.more - 1 < nx {
                    xu[x.more - 1] = true;
                }
            }
        }
        let mut mmap = vec![NO_MATERIAL; nm];
        let mut xmap = vec![NO_MATERIAL; nx];
        let (mut mats, mut meshes) = (vec![], vec![]);
        for i in 0..nm {
            if mu[i] {
                mmap[i] = mats.len();
                mats.push(self.materials[i].clone());
            }
        }
        for i in 0..nx {
            if xu[i] {
                xmap[i] = meshes.len();
                meshes.push(self.meshes[i].clone());
            }
        }
        for m in &mut mats {
            remap_material(m, &mmap, &xmap);
        }
        for x in &mut meshes {
            remap_mesh(x, &mmap, &xmap);
        }
        for n in &mut nodes {
            remap_params(&mut n.p, &mmap, &xmap);
            if n.p.leaf_mesh == NO_MATERIAL.wrapping_add(1) {
                n.p.leaf_mesh = 0;
            }
        }
        let meta = [
            ("name", name.trim().to_string()),
            ("description", description.trim().to_string()),
            ("author", author.trim().to_string()),
            ("tags", tags.trim().to_string()),
            ("catalog", catalog.trim().to_string()),
            ("made_with", format!("TreeCraft {}", env!("CARGO_PKG_VERSION"))),
        ];
        Ok(crate::treefile::write_asset(&nodes, &mats, &meshes, &meta))
    }

    /// The Save as Asset window.
    pub fn draw_save_asset(&mut self, ui: &mut Ui) {
        let Some(mut f) = self.assets.save.take() else { return };
        ui.blocked = false;
        let (w, h) = (500.0f32.min(ui.sw - 20.0), 330.0);
        let r = Rect::new(((ui.sw - w) * 0.5).round(), ((ui.sh - h) * 0.5).round(), w, h);
        draw_rectangle(0.0, 0.0, ui.sw, ui.sh, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_rectangle(r.x + 4.0, r.y + 5.0, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_round_rect(r, 6.0, C_PANEL);
        draw_round_rect(Rect::new(r.x, r.y, r.w, 26.0), 6.0, C_PANEL2);
        ui.text_center("Save as Asset", Rect::new(r.x, r.y, r.w, 26.0), 13.0, C_TEXT);
        ui.record("saveasset.window", r);
        let count: usize = {
            let mut n = 0;
            let mut stack = f.roots.clone();
            while let Some(c) = stack.pop() {
                n += 1;
                stack.extend(self.nodes.iter().filter(|k| k.parent == Some(c)).map(|k| k.id));
            }
            n
        };
        let lx = r.x + 16.0;
        let fx = r.x + 120.0;
        let fw = r.w - 136.0;
        let mut y = r.y + 36.0;
        let roots_txt = f.roots.iter().filter_map(|id| self.node(*id).map(|n| n.name.clone())).collect::<Vec<_>>().join(", ");
        ui.text_fit(&format!("{} generator(s): {} and everything under them", count, roots_txt), lx, y, r.w - 32.0, 11.5, C_TEXT_DIM);
        y += 22.0;
        let fields: [(&str, usize); 5] = [("Name", 0), ("Catalog", 1), ("Description", 2), ("Tags", 3), ("Author", 4)];
        let mut lib = f.lib;
        for (label, k) in fields {
            if k == 1 {
                // the library first
                ui.text("Library", lx, y + 3.0, 12.0, C_TEXT_DIM);
                let names: Vec<String> = self.prefs.asset_libs.iter().map(|l| l.name.clone()).collect();
                ui.combo("saveasset.lib", Rect::new(fx, y, fw, 20.0), &names, &mut lib);
                y += 26.0;
            }
            ui.text(label, lx, y + 3.0, 12.0, C_TEXT_DIM);
            let fr = Rect::new(fx, y, fw, 20.0);
            let mut focus = f.focus[k];
            let s = match k {
                0 => &mut f.name,
                1 => &mut f.catalog,
                2 => &mut f.description,
                3 => &mut f.tags,
                _ => &mut f.author,
            };
            crate::matpanel::text_field(ui, &format!("saveasset.f{}", k), fr, s, &mut focus);
            f.focus[k] = focus;
            y += 26.0;
        }
        f.lib = lib.min(self.prefs.asset_libs.len().saturating_sub(1));
        ui.text_fit("Catalog: folders inside the library, like Leaves/Clusters (empty: the library's top). Tags: words with commas.", lx, y + 2.0, r.w - 32.0, 11.0, C_TEXT_FAINT);
        y += 18.0;
        let folder = self.prefs.asset_libs.get(f.lib).map(|l| l.path.clone()).unwrap_or_default();
        ui.text_fit(&format!("Saved in {}", folder), lx, y + 2.0, r.w - 32.0, 11.0, C_TEXT_FAINT);
        // Tab moves between the fields
        if ui.inp.key(KeyCode::Tab) {
            let cur = f.focus.iter().position(|x| *x).unwrap_or(4);
            f.focus = [false; 5];
            f.focus[(cur + 1) % 5] = true;
        }
        let by = r.y + r.h - 36.0;
        let mut close = ui.button("saveasset.cancel", Rect::new(r.x + r.w - 100.0, by, 88.0, 26.0), "Cancel") || (ui.inp.key(KeyCode::Escape) && !f.focus.iter().any(|x| *x));
        let ok = !f.name.trim().is_empty();
        let enter = ui.inp.key(KeyCode::Enter) && f.focus[0];
        if ui.button_ex("saveasset.save", Rect::new(r.x + r.w - 200.0, by, 92.0, 26.0), "Save", true, ok) || (enter && ok) {
            match self.save_asset(&f) {
                Ok(p) => {
                    self.set_status(&format!("Saved asset {}", p.display()));
                    self.assets.open = true;
                    self.assets.sel = Some(p);
                    close = true;
                }
                Err(e) => self.set_status(&format!("Couldn't save the asset: {}", e)),
            }
        }
        if !close {
            self.assets.save = Some(f);
        }
        ui.blocked = true;
        if ui.popup.is_none() {
            ui.inp.l_pressed = false;
        }
        ui.inp.r_pressed = false;
        ui.inp.keys.clear();
        ui.inp.chars.clear();
    }

    /// Window > Asset Browser (Shift+F1).
    pub fn draw_asset_browser(&mut self, ui: &mut Ui) {
        if !self.assets.open {
            self.assets.drag_item = None;
            return;
        }
        ui.blocked = false;
        let (sw, sh) = (ui.sw, ui.sh);
        // look at the libraries again every few seconds (and at once when they change)
        let sig = self.prefs.asset_libs.iter().map(|l| l.to_line()).collect::<Vec<_>>().join(";");
        if sig != self.assets.scan_sig || get_time() - self.assets.scanned_at > 3.0 {
            self.assets.scan_sig = sig;
            let libs = self.prefs.asset_libs.clone();
            self.assets.scan(&libs);
            // a linked asset's file changed: its generators follow it
            let changed = self.assets.link_mtimes.iter().any(|(lp, mt)| {
                let now = file_mtime(&self.resolve_link_path(lp));
                now != 0 && now != *mt
            });
            if changed {
                self.refresh_links(false);
            }
        }
        if self.assets.lib_filter > self.prefs.asset_libs.len() {
            self.assets.lib_filter = 0;
        }
        if self.assets.win.w < 10.0 {
            // first opened over the bottom of the viewport, clear of the Properties panel (where
            // a linked generator's note sits) and of the Generation editor it drops into
            let v = self.viewport;
            let (vx, vw) = if v.w > 500.0 { (v.x + 8.0, v.w - 16.0) } else { (10.0, sw - 20.0) };
            let w = vw.clamp(480.0, 900.0).min(sw - 20.0);
            let h = (sh * 0.46).clamp(300.0, 560.0).min(sh - 60.0);
            let bottom = if v.h > 200.0 { v.y + v.h - 26.0 } else { sh - 30.0 };
            self.assets.win = Rect::new(vx, (bottom - h).max(30.0), w, h);
        }
        let m = ui.mouse();
        let d = m - self.assets.last_m;
        self.assets.last_m = m;
        // moving and resizing (title bar; any edge or corner)
        let mut r = self.assets.win;
        let grip = 6.0;
        let near = |a: f32, b: f32| (a - b).abs() <= grip;
        let zone = {
            let ix = m.x >= r.x - grip && m.x <= r.x + r.w + grip;
            let iy = m.y >= r.y - grip && m.y <= r.y + r.h + grip;
            let (l, rt, t, b) = (near(m.x, r.x) && iy, near(m.x, r.x + r.w) && iy, near(m.y, r.y) && ix, near(m.y, r.y + r.h) && ix);
            (l as u8) | (rt as u8) << 1 | (t as u8) << 2 | (b as u8) << 3
        };
        let title = Rect::new(r.x, r.y, r.w, 24.0);
        if ui.inp.l_pressed && ui.popup.is_none() && self.assets.drag_item.is_none() {
            if zone != 0 {
                self.assets.win_drag = zone;
                ui.inp.l_pressed = false;
            } else if title.contains(m) && m.x < r.x + r.w - 30.0 {
                self.assets.win_drag = 16;
                ui.inp.l_pressed = false;
            }
        }
        if self.assets.win_drag != 0 {
            if ui.inp.l_down {
                let z = self.assets.win_drag;
                let (min_w, min_h) = (420.0, 240.0);
                if z == 16 {
                    r.x += d.x;
                    r.y += d.y;
                } else {
                    if z & 1 != 0 {
                        let nx = (r.x + d.x).min(r.x + r.w - min_w);
                        r.w += r.x - nx;
                        r.x = nx;
                    }
                    if z & 2 != 0 {
                        r.w = (r.w + d.x).max(min_w);
                    }
                    if z & 4 != 0 {
                        let ny = (r.y + d.y).min(r.y + r.h - min_h);
                        r.h += r.y - ny;
                        r.y = ny;
                    }
                    if z & 8 != 0 {
                        r.h = (r.h + d.y).max(min_h);
                    }
                }
                r.x = r.x.clamp(-r.w + 80.0, sw - 80.0);
                r.y = r.y.clamp(24.0, sh - 30.0);
                self.assets.win = r;
            } else {
                self.assets.win_drag = 0;
            }
        }
        // the frame
        draw_rectangle(r.x + 4.0, r.y + 5.0, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_round_rect(r, 6.0, C_PANEL);
        draw_round_rect_lines(r, 6.0, 1.0, C_LINE);
        draw_round_rect(title, 6.0, C_PANEL2);
        draw_rectangle(r.x, r.y + 22.0, r.w, 2.0, C_ACCENT);
        ui.text("Asset Browser", r.x + 10.0, r.y + 5.0, 12.5, WHITE);
        ui.record("assets.window", r);
        if zone == 0 && title.contains(m) && self.assets.win_drag == 0 {
            ui.tooltip = Some("Drag to move; drag an edge or corner to resize".into());
        }
        let xb = Rect::new(r.x + r.w - 26.0, r.y + 3.0, 22.0, 18.0);
        if ui.button("assets.close", xb, "x") {
            self.assets.open = false;
        }

        // the toolbar: library, import method, search, picture size, grid / list, refresh, save
        let ty = r.y + 30.0;
        let mut tx = r.x + 8.0;
        let mut libs: Vec<String> = vec!["All Libraries".into()];
        libs.extend(self.prefs.asset_libs.iter().map(|l| l.name.clone()));
        let mut lf = self.assets.lib_filter;
        let lr = Rect::new(tx, ty, 130.0, 22.0);
        ui.combo("assets.lib", lr, &libs, &mut lf);
        if ui.hover(lr) {
            ui.tooltip = Some("Which asset library to show (Preferences > Asset Libraries lists them)".into());
        }
        if lf != self.assets.lib_filter {
            self.assets.lib_filter = lf;
            self.assets.catalog = None;
            self.assets.scroll = 0.0;
        }
        tx += 136.0;
        let imp: Vec<String> = BROWSER_IMPORT.iter().map(|s| s.to_string()).collect();
        let ir = Rect::new(tx, ty, 150.0, 22.0);
        ui.combo("assets.import", ir, &imp, &mut self.assets.import_override);
        if ui.hover(ir) {
            ui.tooltip = Some("Import method. Append: a copy you can change (materials and meshes the tree already has are reused). Append (separate copies): its own copies of them too. Link: tied to the library file - its settings can't change here and follow the file; Make local frees it. Follow library: each library's own method (Preferences)".into());
        }
        tx += 156.0;
        let right_w = 26.0 * 3.0 + 96.0 + 92.0 + 16.0;
        let sr = Rect::new(tx, ty + 1.0, (r.x + r.w - 8.0 - right_w - tx).max(80.0), 20.0);
        let mut sf = self.assets.search_focus;
        crate::matpanel::text_field(ui, "assets.search", sr, &mut self.assets.search, &mut sf);
        self.assets.search_focus = sf;
        if self.assets.search.is_empty() && !sf {
            ui.text_fit("Search names, catalogs, tags...", sr.x + 6.0, sr.y + 3.0, sr.w - 10.0, 11.5, C_TEXT_FAINT);
        }
        let mut bx = sr.x + sr.w + 8.0;
        let zr = Rect::new(bx, ty + 1.0, 96.0, 20.0);
        let mut th = self.assets.thumb;
        ui.slider("assets.thumb", zr, &mut th, 56.0, 200.0, 0);
        self.assets.thumb = th.clamp(56.0, 200.0);
        if ui.hover(zr) {
            ui.tooltip = Some("Picture size".into());
        }
        bx += 100.0;
        if ui.button_ex("assets.grid", Rect::new(bx, ty, 24.0, 22.0), "#", !self.assets.list_view, true) {
            self.assets.list_view = false;
        }
        if ui.hover(Rect::new(bx, ty, 24.0, 22.0)) {
            ui.tooltip = Some("Show as pictures".into());
        }
        bx += 26.0;
        if ui.button_ex("assets.list", Rect::new(bx, ty, 24.0, 22.0), "=", self.assets.list_view, true) {
            self.assets.list_view = true;
        }
        if ui.hover(Rect::new(bx, ty, 24.0, 22.0)) {
            ui.tooltip = Some("Show as a list".into());
        }
        bx += 26.0;
        if ui.button("assets.refresh", Rect::new(bx, ty, 24.0, 22.0), "R") {
            self.assets.scanned_at = -100.0;
            self.assets.previews.clear();
            self.assets.metas.clear();
        }
        if ui.hover(Rect::new(bx, ty, 24.0, 22.0)) {
            ui.tooltip = Some("Refresh: look at the library folders and remake the pictures".into());
        }
        bx += 30.0;
        let save_r = Rect::new(bx, ty, 92.0, 22.0);
        if ui.button("assets.save", save_r, "+ Save asset") {
            self.open_save_asset();
        }
        if ui.hover(save_r) {
            ui.tooltip = Some("Save the picked generators (and everything under them; nothing picked: the whole tree) into a library as a new asset".into());
        }

        // the catalogs on the left, the assets on the right
        let body = Rect::new(r.x + 6.0, ty + 28.0, r.w - 12.0, r.y + r.h - (ty + 28.0) - 26.0);
        self.assets.side_w = self.assets.side_w.clamp(110.0, (body.w * 0.5).max(110.0));
        let side = Rect::new(body.x, body.y, self.assets.side_w, body.h);
        let grid = Rect::new(side.x + side.w + 6.0, body.y, body.w - side.w - 6.0, body.h);
        draw_round_rect(side, 4.0, C_BG);
        draw_round_rect(grid, 4.0, Color::new(0.13, 0.13, 0.14, 1.0));
        // the divider between them
        let div = Rect::new(side.x + side.w, body.y, 6.0, body.h);
        if ui.inp.l_pressed && div.contains(m) && self.assets.drag_item.is_none() {
            self.assets.side_drag = true;
            ui.inp.l_pressed = false;
        }
        if self.assets.side_drag {
            if ui.inp.l_down {
                self.assets.side_w = (m.x - side.x).clamp(110.0, (body.w * 0.5).max(110.0));
            } else {
                self.assets.side_drag = false;
            }
        }
        if div.contains(m) || self.assets.side_drag {
            draw_rectangle(div.x + 2.0, div.y + 4.0, 2.0, div.h - 8.0, C_ACCENT);
        }
        let lfil = self.assets.lib_filter;
        let cats = self.assets.catalogs(lfil);
        let total = self.assets.items.iter().filter(|it| lfil == 0 || it.lib + 1 == lfil).count();
        let top_level = self.assets.items.iter().filter(|it| (lfil == 0 || it.lib + 1 == lfil) && it.catalog.is_empty()).count();
        let mut rows: Vec<(Option<String>, String, usize, usize)> = vec![(None, "All".into(), total, 0)];
        for (c, n) in &cats {
            let depth = c.matches('/').count() + 1;
            rows.push((Some(c.clone()), c.rsplit('/').next().unwrap_or(c).to_string(), *n, depth));
        }
        rows.push((Some(String::new()), "Unassigned".into(), top_level, 1));
        ui.set_clip(Some(side));
        let mut cy = side.y + 4.0;
        for (key, label, n, depth) in rows {
            let rr = Rect::new(side.x + 3.0, cy, side.w - 6.0, 20.0);
            let on = self.assets.catalog == key;
            if on {
                draw_round_rect(rr, 3.0, Color::new(0.30, 0.47, 0.78, 1.0));
            } else if rr.contains(m) {
                draw_round_rect(rr, 3.0, Color::new(1.0, 1.0, 1.0, 0.07));
            }
            let ix = rr.x + 6.0 + depth as f32 * 10.0;
            // a small folder mark
            let fc = if on { WHITE } else { Color::new(0.85, 0.70, 0.40, 0.9) };
            draw_rectangle(ix, rr.y + 6.0, 10.0, 8.0, fc);
            draw_rectangle(ix, rr.y + 4.0, 5.0, 3.0, fc);
            ui.text_fit(&label, ix + 15.0, rr.y + 3.0, rr.w - (ix + 15.0 - rr.x) - 28.0, 12.0, if on { WHITE } else { C_TEXT });
            let ns = n.to_string();
            let nw = ui.text_w(&ns, 11.0);
            ui.text(&ns, rr.x + rr.w - 6.0 - nw, rr.y + 4.0, 11.0, if on { WHITE } else { C_TEXT_FAINT });
            ui.record(&format!("assets.cat.{}", label), rr);
            if ui.clicked(rr) && self.assets.drag_item.is_none() {
                self.assets.catalog = key;
                self.assets.scroll = 0.0;
            }
            cy += 21.0;
        }
        ui.set_clip(None);

        // the assets
        let shown = self.assets.shown();
        let list = self.assets.list_view;
        let tw = self.assets.thumb;
        let (cell_w, cell_h) = if list { (grid.w - 12.0, 30.0) } else { (tw + 14.0, tw + 30.0) };
        let cols = if list { 1 } else { (((grid.w - 8.0) / cell_w).floor() as usize).max(1) };
        let rows_n = (shown.len() + cols - 1) / cols;
        let content_h = rows_n as f32 * cell_h + 8.0;
        if grid.contains(m) && ui.inp.wheel != 0.0 && ui.popup.is_none() {
            self.assets.scroll -= ui.inp.wheel * 60.0;
        }
        self.assets.scroll = self.assets.scroll.clamp(0.0, (content_h - grid.h).max(0.0));
        let gap = if list { 0.0 } else { (((grid.w - 8.0) - cols as f32 * cell_w) / cols as f32).max(0.0) };
        let linked_files: HashSet<PathBuf> = self.links.values().map(|l| self.resolve_link_path(&l.path)).collect();
        ui.set_clip(Some(grid));
        let mut hovered: Option<usize> = None;
        let mut loads = 0;
        let mut metas_read = 0;
        for (k, &ii) in shown.iter().enumerate() {
            let (row, col) = (k / cols, k % cols);
            let cr = Rect::new(grid.x + 4.0 + col as f32 * (cell_w + gap) + gap * 0.5, grid.y + 4.0 + row as f32 * cell_h - self.assets.scroll, cell_w, cell_h - 4.0);
            if cr.y + cr.h < grid.y || cr.y > grid.y + grid.h {
                continue;
            }
            let it = self.assets.items[ii].clone();
            // its facts and picture: read once per version of the file
            if self.assets.metas.get(&it.path).map_or(true, |(mt, _)| *mt != it.mtime) && metas_read < 8 {
                metas_read += 1;
                if let Ok(t) = std::fs::read_to_string(&it.path) {
                    self.assets.metas.insert(it.path.clone(), (it.mtime, quick_meta(&t)));
                }
            }
            let have = matches!(self.assets.previews.get(&it.path), Some((mt, _)) if *mt == it.mtime);
            if !have && loads < 4 {
                loads += 1;
                let side_png = sidecar_path(&it.path);
                let fresh_side = std::fs::metadata(&side_png).map(|m| mtime_of(&m) >= it.mtime).unwrap_or(false);
                let tex = if fresh_side { load_png(&side_png) } else { None }.or_else(|| cache_path(&it.path, it.mtime).filter(|p| p.exists()).and_then(|p| load_png(&p)));
                match tex {
                    Some(t) => {
                        self.assets.previews.insert(it.path.clone(), (it.mtime, Preview::Ready(t)));
                    }
                    None => {
                        if !self.assets.want.contains(&it.path) {
                            self.assets.want.push(it.path.clone());
                        }
                    }
                }
            }
            let selected = self.assets.sel.as_ref() == Some(&it.path);
            let hot = cr.contains(m) && grid.contains(m) && ui.popup.is_none() && self.assets.drag_item.is_none();
            if hot {
                hovered = Some(ii);
            }
            if selected {
                draw_round_rect(cr, 5.0, Color::new(0.30, 0.47, 0.78, 0.55));
                draw_round_rect_lines(cr, 5.0, 1.5, C_ACCENT2);
            } else if hot {
                draw_round_rect(cr, 5.0, Color::new(1.0, 1.0, 1.0, 0.07));
            }
            let pic = if list { Rect::new(cr.x + 4.0, cr.y + 1.0, 24.0, 24.0) } else { Rect::new(cr.x + 7.0, cr.y + 4.0, tw, tw) };
            // a soft tile behind the picture
            draw_round_rect(pic, 4.0, Color::new(0.22, 0.25, 0.30, 1.0));
            draw_rectangle(pic.x, pic.y + pic.h * 0.62, pic.w, pic.h * 0.38, Color::new(0.17, 0.19, 0.17, 0.6));
            let fresh = matches!(self.assets.previews.get(&it.path), Some((mt, _)) if *mt == it.mtime);
            match self.assets.previews.get(&it.path) {
                Some((_, Preview::Ready(t))) => {
                    draw_texture_ex(t, pic.x, pic.y, WHITE, DrawTextureParams { dest_size: Some(vec2(pic.w, pic.h)), ..Default::default() });
                }
                Some((_, Preview::Failed)) if fresh => {
                    if !list {
                        ui.text_center("no picture", pic, 10.5, C_TEXT_FAINT);
                    }
                }
                _ => {
                    // being drawn: a turning dot
                    let a = get_time() as f32 * 5.0;
                    draw_circle(pic.x + pic.w * 0.5 + a.cos() * pic.w * 0.12, pic.y + pic.h * 0.5 + a.sin() * pic.w * 0.12, 2.5, C_TEXT_DIM);
                }
            }
            if linked_files.contains(&it.path) {
                link_icon(pic.x + pic.w - 9.0, pic.y + 9.0, 0.7, C_ACCENT2);
            }
            if list {
                ui.text_fit(&it.name, cr.x + 36.0, cr.y + 6.0, cr.w * 0.4, 12.5, WHITE);
                let info = self.assets.metas.get(&it.path).map(|m| if m.1.description.is_empty() { m.1.summary.clone() } else { m.1.description.clone() }).unwrap_or_default();
                let cat = if it.catalog.is_empty() { "-".to_string() } else { it.catalog.clone() };
                ui.text_fit(&cat, cr.x + 40.0 + cr.w * 0.4, cr.y + 7.0, cr.w * 0.2, 11.5, C_TEXT_DIM);
                ui.text_fit(&info, cr.x + 44.0 + cr.w * 0.6, cr.y + 7.0, cr.w * 0.4 - 50.0, 11.5, C_TEXT_FAINT);
            } else {
                let label = fit_text(ui, &it.name, cr.w - 6.0, 11.5);
                ui.text_center(&label, Rect::new(cr.x, pic.y + pic.h + 3.0, cr.w, 16.0), 11.5, if selected { WHITE } else { C_TEXT });
            }
            ui.record(&format!("assets.item.{}", it.name), cr);
        }
        ui.set_clip(None);
        if shown.is_empty() {
            let msg = if self.prefs.asset_libs.iter().all(|l| !l.enabled) {
                "No asset library is turned on. Preferences > Asset Libraries lists them.".to_string()
            } else if self.assets.items.is_empty() {
                "No assets yet. Pick generators and press + Save asset, or put .tcm files in a library folder.".to_string()
            } else {
                "Nothing here matches.".to_string()
            };
            ui.text_center(&msg, Rect::new(grid.x, grid.y + 20.0, grid.w, 20.0), 12.0, C_TEXT_DIM);
            if self.assets.items.is_empty() && ui.button("assets.prefs", Rect::new(grid.x + grid.w * 0.5 - 90.0, grid.y + 52.0, 180.0, 24.0), "Asset Libraries...") {
                self.prefs_open = true;
                self.prefs_page = 9;
            }
        }
        // scroll bar
        if content_h > grid.h {
            let bh = (grid.h / content_h * grid.h).max(24.0);
            let by = grid.y + self.assets.scroll / (content_h - grid.h) * (grid.h - bh);
            draw_round_rect(Rect::new(grid.x + grid.w - 6.0, by, 4.0, bh), 2.0, Color::new(1.0, 1.0, 1.0, 0.25));
        }

        // clicks: pick, double-click adds, press and drag carries it out, right-click menu
        let at = Rect::new(m.x, m.y, 10.0, 0.0);
        if let Some(ii) = hovered {
            let it = self.assets.items[ii].clone();
            let meta = self.assets.metas.get(&it.path).map(|m| m.1.clone()).unwrap_or_default();
            let lib_name = self.prefs.asset_libs.get(it.lib).map(|l| l.name.clone()).unwrap_or_default();
            let mut tip = format!("{}\n{}", it.name, meta.summary);
            if !meta.description.is_empty() {
                tip.push_str(&format!("\n{}", meta.description));
            }
            if !meta.tags.is_empty() {
                tip.push_str(&format!("\nTags: {}", meta.tags.join(", ")));
            }
            if !meta.author.is_empty() {
                tip.push_str(&format!("\nBy {}", meta.author));
            }
            let cat = if it.catalog.is_empty() { "-".to_string() } else { it.catalog.clone() };
            tip.push_str(&format!("\n{} / {}  ({} KB)\nDrag into the Generation editor (onto a generator to grow on it) or the viewport; double-click adds it ({}).", lib_name, cat, (it.size + 1023) / 1024, IMPORT_METHODS[self.import_method(it.lib)]));
            ui.tooltip = Some(tip);
            if ui.inp.l_pressed {
                self.assets.sel = Some(it.path.clone());
                let dbl = self.assets.last_click.as_ref().map_or(false, |(p, t)| *p == it.path && get_time() - t < 0.4);
                if dbl {
                    let root = self.root_id();
                    self.add_asset(&it.path, it.lib, Some(root), None, None);
                    self.assets.last_click = None;
                } else {
                    self.assets.last_click = Some((it.path.clone(), get_time()));
                    self.assets.drag_item = Some((it.path.clone(), m, false));
                }
                ui.inp.l_pressed = false;
            }
            if ui.inp.r_pressed {
                self.assets.sel = Some(it.path.clone());
                self.assets.ctx_item = Some(it.path.clone());
                ui.open_menu(
                    hid("assets.ctx"),
                    at,
                    vec![
                        MenuItem::leaf("Add to tree (Append)"),
                        MenuItem::leaf("Add to tree (Link)"),
                        MenuItem::sep(),
                        MenuItem::leaf("Open as tree"),
                        MenuItem::leaf("Show in folder"),
                        MenuItem::leaf("Make the picture again"),
                    ],
                );
                ui.inp.r_pressed = false;
            }
        }
        if let Some(path) = ui.take_menu_result("assets.ctx") {
            if let Some(p) = self.assets.ctx_item.clone() {
                let lib = self.assets.items.iter().find(|it| it.path == p).map_or(0, |it| it.lib);
                match path.first().copied() {
                    Some(0) => {
                        let root = self.root_id();
                        self.add_asset(&p, lib, Some(root), None, Some(0))
                    }
                    Some(1) => {
                        let root = self.root_id();
                        self.add_asset(&p, lib, Some(root), None, Some(LINK))
                    }
                    Some(3) => {
                        if self.confirm_discard() {
                            self.open_path(p.clone());
                        }
                    }
                    Some(4) => open_in_explorer(&p, true),
                    Some(5) => {
                        self.assets.previews.remove(&p);
                        if let Some(c) = cache_path(&p, file_mtime(&p)) {
                            let _ = std::fs::remove_file(c);
                        }
                        if sidecar_path(&p).exists() {
                            self.assets.sidecar_jobs.push(p.clone());
                        } else {
                            self.assets.want.push(p.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
        // dragging an asset out: a picture follows the mouse; let go over the Generation editor
        // (onto a generator, or empty space) or the viewport to add it there
        if let Some((p, start, mut moved)) = self.assets.drag_item.clone() {
            if ui.inp.l_down {
                if !moved && start.distance(m) > 6.0 {
                    moved = true;
                }
                self.assets.drag_item = Some((p.clone(), start, moved));
                if moved {
                    let it = self.assets.items.iter().find(|it| it.path == p).cloned();
                    let lib = it.as_ref().map_or(0, |it| it.lib);
                    let method = self.import_method(lib);
                    let over_gen = self.gen_body.contains(m) && !r.contains(m);
                    let over_node: Option<u32> = None;
                    let over_view = self.viewport.contains(m) && !r.contains(m);
                    if let Some(id) = over_node {
                        if let Some((_, hr)) = self.graph_hits.iter().find(|(i, _)| *i == id) {
                            draw_round_rect_lines(Rect::new(hr.x - 4.0, hr.y - 4.0, hr.w + 8.0, hr.h + 8.0), 6.0, 2.5, C_ORANGE);
                        }
                    } else if over_gen {
                        let b = self.gen_body;
                        draw_rectangle_lines(b.x + 2.0, b.y + 2.0, b.w - 4.0, b.h - 4.0, 2.0, C_ACCENT2);
                    } else if over_view {
                        let v = self.viewport;
                        draw_rectangle_lines(v.x + 2.0, v.y + 2.0, v.w - 4.0, v.h - 4.0, 2.0, C_ACCENT2);
                    }
                    let gs = 56.0;
                    let g = Rect::new(m.x + 12.0, m.y + 10.0, gs, gs);
                    draw_round_rect(g, 4.0, Color::new(0.22, 0.25, 0.30, 0.9));
                    if let Some((_, Preview::Ready(t))) = self.assets.previews.get(&p) {
                        draw_texture_ex(t, g.x, g.y, Color::new(1.0, 1.0, 1.0, 0.9), DrawTextureParams { dest_size: Some(vec2(gs, gs)), ..Default::default() });
                    }
                    let name = it.map(|it| it.name).unwrap_or_default();
                    let target = match over_node {
                        Some(id) => format!("onto {}", self.node(id).map(|n| n.name.clone()).unwrap_or_default()),
                        None if over_gen => "into the Generation editor as a container (not connected)".into(),
                        None if over_view => "into the tree as a container on the Tree".into(),
                        None => "(let go over the Generation editor or the viewport)".into(),
                    };
                    let label = format!("{} {} {}", if method == LINK { "Link" } else { "Append" }, name, target);
                    let lw = ui.text_w(&label, 11.5) + 12.0;
                    draw_round_rect(Rect::new(g.x, g.y + gs + 3.0, lw, 18.0), 3.0, Color::new(0.08, 0.09, 0.11, 0.92));
                    ui.text(&label, g.x + 6.0, g.y + gs + 5.0, 11.5, WHITE);
                }
            } else {
                self.assets.drag_item = None;
                if moved {
                    let lib = self.assets.items.iter().find(|it| it.path == p).map_or(0, |it| it.lib);
                    if self.gen_body.contains(m) && !r.contains(m) {
                        // picture 110: a container where it was dropped, connected to nothing yet
                        let gp = {
                            let b = self.gen_body;
                            let origin = vec2(b.x + b.w * 0.5, b.y + b.h - 70.0);
                            (m - origin) / self.graph_zoom - self.graph_off
                        };
                        self.add_asset(&p, lib, None, Some(gp), None);
                    } else if self.viewport.contains(m) && !r.contains(m) {
                        // into the viewport: a container on the Tree, so it shows at once
                        let root = self.root_id();
                        self.add_asset(&p, lib, Some(root), None, None);
                    }
                }
            }
        }

        // the foot: how many, and the picked one
        let fy = r.y + r.h - 22.0;
        let picked = self.assets.sel.as_ref().and_then(|p| self.assets.items.iter().find(|it| &it.path == p)).cloned();
        let foot = match &picked {
            Some(it) => {
                let meta = self.assets.metas.get(&it.path).map(|m| m.1.clone()).unwrap_or_default();
                format!("{} of {} assets   |   {}: {}{}", shown.len(), total, it.name, meta.summary, if meta.description.is_empty() { String::new() } else { format!("  -  {}", meta.description) })
            }
            None => format!("{} of {} assets   |   Double-click or drag an asset into the Generation editor or the viewport", shown.len(), total),
        };
        ui.text_fit(&foot, r.x + 10.0, fy + 3.0, r.w - 20.0, 11.5, C_TEXT_DIM);

        // input over the window stays with it
        let keep = (r.contains(m) || self.assets.win_drag != 0 || self.assets.side_drag || self.assets.drag_item.is_some()) && ui.popup.is_none();
        if keep {
            ui.blocked = true;
            ui.inp.l_pressed = false;
            ui.inp.r_pressed = false;
            ui.inp.wheel = 0.0;
        } else {
            ui.blocked = false;
        }
        if self.assets.search_focus {
            ui.inp.keys.clear();
            ui.inp.chars.clear();
        }
    }

    /// Preferences > Asset Libraries (picture 107): the libraries (on/off, + and -), and the
    /// picked one's name, folder, import method and Relative Path.
    pub(crate) fn prefs_asset_libraries(&mut self, ui: &mut Ui, page: Rect) {
        ui.text("Asset Libraries", page.x + 4.0, page.y + 2.0, 13.0, C_TEXT);
        let before = self.prefs.asset_libs.clone();
        let list = Rect::new(page.x + 4.0, page.y + 28.0, page.w - 44.0, 150.0);
        draw_round_rect(list, 4.0, C_BG);
        let m = ui.mouse();
        let n = self.prefs.asset_libs.len();
        self.prefs.asset_lib_sel = self.prefs.asset_lib_sel.min(n.saturating_sub(1));
        // the built-in row, like Blender's All Libraries
        let mut y = list.y + 4.0;
        ui.text("All Libraries", list.x + 10.0, y + 3.0, 12.0, C_TEXT_DIM);
        ui.text("Built-In", list.x + list.w - 70.0, y + 3.0, 11.5, C_TEXT_FAINT);
        y += 22.0;
        for i in 0..n {
            let rr = Rect::new(list.x + 3.0, y, list.w - 6.0, 22.0);
            let on = self.prefs.asset_lib_sel == i;
            if on {
                draw_round_rect(rr, 3.0, Color::new(0.30, 0.47, 0.78, 1.0));
            } else if rr.contains(m) {
                draw_round_rect(rr, 3.0, Color::new(1.0, 1.0, 1.0, 0.07));
            }
            draw_rectangle(rr.x + 8.0, rr.y + 7.0, 11.0, 9.0, Color::new(0.85, 0.70, 0.40, 0.9));
            let (name, path) = (self.prefs.asset_libs[i].name.clone(), self.prefs.asset_libs[i].path.clone());
            ui.text_fit(&name, rr.x + 26.0, rr.y + 4.0, rr.w * 0.35, 12.5, if on { WHITE } else { C_TEXT });
            ui.text_fit(&path, rr.x + 30.0 + rr.w * 0.35, rr.y + 5.0, rr.w * 0.65 - 70.0, 11.0, if on { Color::new(1.0, 1.0, 1.0, 0.7) } else { C_TEXT_FAINT });
            let cb = Rect::new(rr.x + rr.w - 24.0, rr.y + 3.0, 16.0, 16.0);
            ui.checkbox(&format!("pal.on{}", i), cb, &mut self.prefs.asset_libs[i].enabled);
            ui.record(&format!("prefs.assetlib.{}", i), rr);
            if ui.clicked(rr) && !cb.contains(m) {
                self.prefs.asset_lib_sel = i;
            }
            y += 23.0;
        }
        if n == 0 {
            ui.text("No libraries: + adds one.", list.x + 10.0, y + 4.0, 12.0, C_TEXT_FAINT);
        }
        // + and -
        let add = Rect::new(list.x + list.w + 6.0, list.y, 26.0, 24.0);
        let del = Rect::new(list.x + list.w + 6.0, list.y + 28.0, 26.0, 24.0);
        if ui.button("pal.add", add, "+") {
            let start = self.prefs.asset_libs.last().map(|l| l.path.clone());
            let mut fd = crate::prefs::file_dialog().set_title("Pick an asset library folder");
            if let Some(s) = start.filter(|s| Path::new(s).is_dir()) {
                fd = fd.set_directory(s);
            }
            if let Some(dir) = fd.pick_folder() {
                let name = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Library".into());
                self.prefs.asset_libs.push(AssetLib { name, path: dir.display().to_string(), enabled: true, import: 0, relative: true });
                self.prefs.asset_lib_sel = self.prefs.asset_libs.len() - 1;
            }
        }
        if ui.hover(add) {
            ui.tooltip = Some("Add a library: pick a folder of .tcm files".into());
        }
        if ui.button_ex("pal.del", del, "-", false, n > 0) && n > 0 {
            let i = self.prefs.asset_lib_sel.min(n - 1);
            self.prefs.asset_libs.remove(i);
            self.prefs.asset_lib_sel = i.saturating_sub(1);
        }
        if ui.hover(del) {
            ui.tooltip = Some("Remove the picked library from the list (its folder and files stay where they are)".into());
        }
        // the picked library's settings
        let mut y = list.y + list.h + 14.0;
        if self.prefs.asset_lib_sel < self.prefs.asset_libs.len() {
            let i = self.prefs.asset_lib_sel;
            let lx = page.x + 8.0;
            let fx = page.x + 130.0;
            let fw = page.w - 140.0;
            ui.text("Name", lx, y + 3.0, 12.5, C_TEXT_DIM);
            let mut focus = ASSET_NAME_FOCUS.with(|f| f.get());
            crate::matpanel::text_field(ui, "pal.name", Rect::new(fx, y, fw.min(320.0), 20.0), &mut self.prefs.asset_libs[i].name, &mut focus);
            ASSET_NAME_FOCUS.with(|f| f.set(focus));
            self.prefs_name_focus = focus;
            y += 26.0;
            ui.text("Path", lx, y + 3.0, 12.5, C_TEXT_DIM);
            let pr = Rect::new(fx, y, fw - 64.0, 20.0);
            draw_rectangle(pr.x, pr.y, pr.w, pr.h, C_FIELD);
            let path = self.prefs.asset_libs[i].path.clone();
            ui.text_fit(&path, pr.x + 4.0, pr.y + 3.0, pr.w - 8.0, 12.0, C_TEXT);
            if ui.hover(pr) {
                ui.tooltip = Some(format!("{}\nThe folder this library reads its assets (.tcm files) from; its sub-folders are the catalogs", path));
            }
            let br = Rect::new(pr.x + pr.w + 4.0, y, 28.0, 20.0);
            if ui.button("pal.browse", br, "...") {
                let mut fd = crate::prefs::file_dialog().set_title("Asset library folder");
                if Path::new(&path).is_dir() {
                    fd = fd.set_directory(&path);
                }
                if let Some(dir) = fd.pick_folder() {
                    self.prefs.asset_libs[i].path = dir.display().to_string();
                }
            }
            if ui.hover(br) {
                ui.tooltip = Some("Pick the library's folder".into());
            }
            let orr = Rect::new(br.x + br.w + 4.0, y, 28.0, 20.0);
            if ui.button("pal.openf", orr, ">") {
                let p = PathBuf::from(path.trim());
                let _ = std::fs::create_dir_all(&p);
                open_in_explorer(&p, false);
            }
            if ui.hover(orr) {
                ui.tooltip = Some("Open the folder (it's made if it isn't there yet)".into());
            }
            y += 26.0;
            ui.text("Import Method", lx, y + 3.0, 12.5, C_TEXT_DIM);
            let names: Vec<String> = IMPORT_METHODS.iter().map(|s| s.to_string()).collect();
            let ir = Rect::new(fx, y, fw.min(320.0), 20.0);
            ui.combo("pal.import", ir, &names, &mut self.prefs.asset_libs[i].import);
            if ui.hover(ir) {
                ui.tooltip = Some("How this library's assets join a tree. Append: a copy you can change (materials and meshes the tree already has are reused). Append (separate copies): its own copies of those too. Link: tied to the library file; its settings can't change in the tree and follow the file when it changes".into());
            }
            y += 26.0;
            let cr = Rect::new(fx, y + 2.0, 16.0, 16.0);
            ui.checkbox("pal.rel", cr, &mut self.prefs.asset_libs[i].relative);
            ui.text("Relative Path", fx + 22.0, y + 3.0, 12.5, C_TEXT);
            if ui.hover(Rect::new(fx, y, 200.0, 20.0)) {
                ui.tooltip = Some("Linked assets are remembered relative to the tree file (when the tree is saved), so a project folder can move with its library".into());
            }
            y += 30.0;
        }
        ui.text_fit("Every .tcm file in a library folder is an asset; its sub-folders are catalogs. Window > Asset Browser (Shift+F1) shows them.", page.x + 8.0, y, page.w - 16.0, 11.5, C_TEXT_FAINT);
        if ui.button("pal.browser", Rect::new(page.x + 8.0, y + 22.0, 160.0, 24.0), "Open Asset Browser") {
            self.assets.open = true;
            self.prefs_open = false;
        }
        if before != self.prefs.asset_libs {
            self.prefs.save();
        }
    }
}

thread_local! {
    static ASSET_NAME_FOCUS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// TM_DECOTEST=1 (with TM_OPEN): adds a Cap on the first branch generator, a Gash and a Cavity on
/// the trunk and Fronds on a branch, as the Add menu makes them, then frames the trunk (picture
/// 114, for checking by picture).
pub fn deco_test(app: &mut App, frame: usize) {
    let Ok(out) = std::env::var("TM_DECOTEST") else { return };
    if frame == 30 {
        let mut s = String::new();
        for n in app.nodes.iter().filter(|n| ["Cap", "Gash", "Cavity", "Fronds"].contains(&n.name.as_str())) {
            let hits: Vec<String> = app.geo.as_ref().map_or(vec![], |g| g.hits.iter().filter(|h| h.0 == n.id).map(|h| format!("{:.2?} r {:.2?}", h.2.first(), h.3.first())).collect());
            s.push_str(&format!("{} id {} parent {:?} count {:?} hits {:?}\n", n.name, n.id, n.parent, app.per_node.get(&n.id), hits));
        }
        // look straight at the gash and cavity, from outside the trunk
        let g = app.geo.as_ref();
        let mark = |name: &str| app.nodes.iter().find(|n| n.name == name).and_then(|n| g?.hits.iter().find(|h| h.0 == n.id)).and_then(|h| h.2.first().copied());
        let trunk = app.nodes.iter().find(|n| n.kind == Kind::Trunk).map(|n| n.id);
        if let (Some(a), Some(b), Some(tid)) = (mark("Gash"), mark("Cavity"), trunk) {
            let mid = (a + b) * 0.5;
            let near = g.and_then(|g| g.hits.iter().find(|h| h.0 == tid)).and_then(|h| h.2.iter().min_by(|p, q| p.distance(mid).partial_cmp(&q.distance(mid)).unwrap()).copied()).unwrap_or(mid);
            let d = (mid - near) * vec3(1.0, 0.0, 1.0);
            let d = d.normalize_or(Vec3::Z);
            app.cam.yaw = d.x.atan2(d.z);
            app.cam.pitch = 0.12;
            app.cam.target = mid;
            app.cam.dist = 0.55;
            app.select(Sel::None);
            app.light.azimuth = app.cam.yaw.to_degrees() + 25.0;
            app.light.elevation = 30.0;
            app.dirty = true;
            s.push_str(&format!("looking at {:.2?} from {:.2?}\n", mid, d));
        }
        let _ = std::fs::write(&out, s);
        return;
    }
    if frame != 8 {
        return;
    }
    let trunk = app.nodes.iter().find(|n| n.kind == Kind::Trunk).map(|n| n.id);
    let branch = app.nodes.iter().find(|n| n.kind == Kind::Branch).map(|n| n.id);
    for (folder, name, parent) in [("", "Cap", branch), ("Decorations", "Gash", trunk), ("Decorations", "Cavity", trunk)] {
        let trail: Vec<String> = if folder.is_empty() { vec![name.to_string()] } else { vec![folder.to_string(), name.to_string()] };
        let (Some(makes), Some(parent)) = (crate::templates::make(&trail), parent) else { continue };
        for mk in makes {
            if let crate::templates::Make::Gen(t) = mk {
                let id = app.add_node(t.kind, parent);
                if let Some(n) = app.nodes.iter_mut().find(|n| n.id == id) {
                    n.name = t.name.clone();
                    crate::templates::apply(&mut n.p, &t);
                    n.p.neutralize();
                    if let Some(code) = crate::nodeicons::template_icon(&t.name) {
                        n.p.extra.insert("Node:Icon".into(), code);
                    }
                    if name == "Gash" || name == "Cavity" {
                        n.p.leaf_size = 1.2;
                        n.p.first = 0.15;
                        n.p.last = 0.35;
                    }
                }
            }
        }
    }
    app.show_leaves = false;
    app.dirty = true;
    app.regenerate();
    app.frame_tree();
    app.cam.dist *= 0.35;
    app.cam.target.y *= 0.45;
}

/// How many times a linked generator's change was undone (for the check below).
static REVERTS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static TEST_CID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
thread_local! {
    static TEST_C0: std::cell::Cell<Vec3> = const { std::cell::Cell::new(Vec3::ZERO) };
}

/// TM_ASSETTEST=<folder> (with a tree open by TM_OPEN): that folder becomes the only library
/// (not saved in the preferences); the last branch generator is saved into it as an asset, then
/// appended and linked onto the trunk; log.txt says what happened (picture 107, for checking).
pub fn test_hook(app: &mut App, frame: usize) {
    let Ok(dir) = std::env::var("TM_ASSETTEST") else { return };
    let dir = PathBuf::from(dir);
    let log = |s: &str| {
        let p = dir.join("log.txt");
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        let _ = std::fs::write(&p, format!("{}{}\n", old, s));
    };
    match frame {
        10 => {
            app.prefs.asset_libs = vec![AssetLib { name: "Test Library".into(), path: dir.display().to_string(), enabled: true, import: 0, relative: false }];
            let Some(b) = app.nodes.iter().rev().find(|n| n.kind == Kind::Branch).map(|n| n.id) else {
                log("no branch generator");
                return;
            };
            let _ = std::fs::create_dir_all(dir.join("Clusters"));
            let _ = std::fs::create_dir_all(dir.join("Trees"));
            match app.asset_text(&[b], "Fruit twigs", "Test asset from the pine", "TreeCraft test", "pine, twigs", "Clusters") {
                Ok(t) => {
                    let p = dir.join("Clusters").join("Fruit twigs.tcm");
                    let _ = std::fs::write(&p, t);
                    app.assets.sidecar_jobs.push(p);
                    log("saved Clusters/Fruit twigs.tcm");
                }
                Err(e) => log(&format!("asset_text failed: {}", e)),
            }
            let root = app.root_id();
            let trunks: Vec<u32> = app.nodes.iter().filter(|n| n.parent == Some(root) && n.kind != Kind::Tree).map(|n| n.id).collect();
            if let Ok(t) = app.asset_text(&trunks, "Pine", "The whole pine", "", "tree", "Trees") {
                let p = dir.join("Trees").join("Pine.tcm");
                let _ = std::fs::write(&p, t);
                app.assets.sidecar_jobs.push(p);
            }
        }
        20 => {
            let p = dir.join("Clusters").join("Fruit twigs.tcm");
            let trunk = app.nodes.iter().find(|n| n.kind == Kind::Trunk).map(|n| n.id);
            let (n0, m0) = (app.nodes.len(), app.materials.len());
            match app.import_asset(&p, trunk, None, 0, false) {
                Ok(ids) => log(&format!("appended {} generator(s); nodes {} -> {}, materials {} -> {}", ids.len(), n0, app.nodes.len(), m0, app.materials.len())),
                Err(e) => log(&format!("append failed: {}", e)),
            }
            match app.import_asset(&p, trunk, None, LINK, false) {
                Ok(ids) => {
                    log(&format!("linked {} generator(s); links {}; materials now {}", ids.len(), app.links.len(), app.materials.len()));
                    app.select(Sel::Node(ids[0]));
                }
                Err(e) => log(&format!("link failed: {}", e)),
            }
            REVERTS.store(0, std::sync::atomic::Ordering::Relaxed);
        }
        60 => {
            log(&format!("frames 21-60 with a linked generator picked: {} change(s) undone (should be 0)", REVERTS.load(std::sync::atomic::Ordering::Relaxed)));
            // a change to a linked generator is undone
            if let Some(id) = app.links.keys().next().copied() {
                if let Some(n) = app.nodes.iter_mut().find(|n| n.id == id) {
                    n.p.frequency += 5.0;
                }
            }
        }
        70 => {
            let ok = app.links.iter().all(|(id, l)| app.node(*id).map_or(false, |n| n.p == l.base));
            log(&format!("after changing a linked generator: undone {} time(s), back to the library's settings: {}", REVERTS.load(std::sync::atomic::Ordering::Relaxed), ok));
            let s = crate::treefile::write(app);
            let links_saved = s.lines().filter(|l| l.starts_with("link=")).count();
            let back = crate::treefile::parse(&s).map(|d| d.links.len()).unwrap_or(0);
            log(&format!("saved tree has {} link line(s), reads back {}", links_saved, back));
            log(&format!("browser shows {} asset(s): {}", app.assets.items.len(), app.assets.items.iter().map(|i| format!("{}/{}", i.catalog, i.name)).collect::<Vec<_>>().join(", ")));
        }
        25 => {
            // picture 110: a container, dropped into the graph (connected to nothing)
            let p = dir.join("Clusters").join("Fruit twigs.tcm");
            let t0 = app.geo_stats.0;
            match app.import_container(&p, None, Some(vec2(300.0, -200.0)), 0, false) {
                Ok(id) => {
                    let n = app.node(id).cloned().unwrap();
                    log(&format!("container {} made: parent {:?}, holds {} node(s), tris before {}", n.name, n.parent, n.p.contents.len(), t0));
                    TEST_CID.store(id, std::sync::atomic::Ordering::Relaxed);
                }
                Err(e) => log(&format!("container failed: {}", e)),
            }
        }
        28 => {
            let cid = TEST_CID.load(std::sync::atomic::Ordering::Relaxed);
            log(&format!("unconnected container: tris {}", app.geo_stats.0));
            let trunk = app.nodes.iter().find(|n| n.kind == Kind::Trunk).map(|n| n.id);
            if let Some(c) = app.nodes.iter_mut().find(|n| n.id == cid) {
                c.parent = trunk;
            }
            app.select(Sel::Node(cid));
            app.dirty = true;
        }
        30 => {
            // picture 111: picked, it lights up; then each copy moves and turns
            let cid = TEST_CID.load(std::sync::atomic::Ordering::Relaxed);
            let lit = app.geo.as_ref().map_or(0, |g| g.mats.values().flat_map(|m| m.chunks.iter()).flat_map(|c| c.v.iter()).filter(|v| v.color[3] == 128).count());
            let centre = |app: &App| {
                let g = app.geo.as_ref().unwrap();
                let (mut s, mut n) = (Vec3::ZERO, 0.0f32);
                for v in g.mats.values().flat_map(|m| m.chunks.iter()).flat_map(|c| c.v.iter()).filter(|v| v.color[3] == 128) {
                    s += v.position;
                    n += 1.0;
                }
                s / n.max(1.0)
            };
            let c0 = centre(app);
            log(&format!("container on the trunk picked: {} lit vertices, their middle {:.2?}", lit, c0));
            if let Some(c) = app.nodes.iter_mut().find(|n| n.id == cid) {
                c.p.extra.insert("Container:Rotation Z".into(), 60.0);
                c.p.extra.insert("Container:Position X".into(), 1.5);
            }
            TEST_C0.with(|t| t.set(c0));
            app.dirty = true;
        }
        31 => {
            let lit: Vec<Vec3> = app.geo.as_ref().map_or(vec![], |g| g.mats.values().flat_map(|m| m.chunks.iter()).flat_map(|c| c.v.iter()).filter(|v| v.color[3] == 128).map(|v| v.position).collect());
            let c1 = lit.iter().fold(Vec3::ZERO, |a, b| a + *b) / (lit.len().max(1) as f32);
            let c0 = TEST_C0.with(|t| t.get());
            log(&format!("after Rotation Z 60, Position X 1.5: {} lit vertices, their middle {:.2?} (moved {:.2})", lit.len(), c1, c1.distance(c0)));
        }
        32 => {
            let cid = TEST_CID.load(std::sync::atomic::Ordering::Relaxed);
            log(&format!("container on the trunk: tris {}, its count {:?}", app.geo_stats.0, app.per_node.get(&cid)));
            let root = app.root_id();
            if let Some(c) = app.nodes.iter_mut().find(|n| n.id == cid) {
                c.parent = Some(root);
                c.p.extra.insert("Container:Position X".into(), 25.0);
                c.p.extra.insert("Container:Scale".into(), 2.0);
            }
            app.dirty = true;
        }
        36 => {
            let cid = TEST_CID.load(std::sync::atomic::Ordering::Relaxed);
            log(&format!("container on the Tree at x 25, scale 2: tris {}, bounds x {:.1}..{:.1}, its count {:?}", app.geo_stats.0, app.bounds.0.x, app.bounds.1.x, app.per_node.get(&cid)));
            app.open_container_tab(cid);
            let n = app.nodes.len();
            if let Some(k) = app.nodes.iter_mut().find(|n| n.kind != Kind::Tree) {
                k.p.frequency += 3.0;
            }
            log(&format!("container tab open: {} node(s) shown, editing {:?}, tabs {:?}", n, app.edit.as_ref().map(|e| e.id), app.container_tabs));
        }
        40 => {
            let cid = TEST_CID.load(std::sync::atomic::Ordering::Relaxed);
            app.leave_container_edit();
            let changed = app.node(cid).map_or(false, |c| c.p.contents.iter().any(|k| k.kind != Kind::Tree && k.p.frequency > 0.0));
            let s = crate::treefile::write(app);
            let back = crate::treefile::parse(&s).ok().and_then(|d| d.nodes.into_iter().find(|n| n.id == cid)).map(|n| (n.p.contents.len(), crate::containers::is_container(&n)));
            log(&format!("back to the whole tree: {} node(s); contents kept the change: {}; saved and read back (contents, container): {:?}", app.nodes.len(), changed, back));
        }
        80 => {
            // a whole scene appended (File > Append scene): its trunk grows on the Tree
            let p = dir.join("Trees").join("Pine.tcm");
            let n0 = app.nodes.len();
            match app.import_asset(&p, None, None, 0, true) {
                Ok(ids) => {
                    let root = app.root_id();
                    let tops: Vec<String> = ids.iter().filter_map(|id| app.node(*id)).filter(|n| n.parent == Some(root)).map(|n| format!("{} ({:?})", n.name, n.kind)).collect();
                    log(&format!("appended scene Pine: {} generator(s), nodes {} -> {}, on the Tree: {}", ids.len(), n0, app.nodes.len(), tops.join(", ")));
                }
                Err(e) => log(&format!("append scene failed: {}", e)),
            }
            app.select(Sel::None);
        }
        86 => {
            // picture 110: scene tabs
            let n0 = app.nodes.len();
            app.new_tab();
            log(&format!("new tab: {} tab(s), shown {} node(s) (was {})", app.tabs.slots.len(), app.nodes.len(), n0));
        }
        90 => {
            app.switch_tab(0);
            log(&format!("back to tab 1: {} node(s), file {:?}", app.nodes.len(), app.tree_path.as_ref().and_then(|p| p.file_name())));
        }
        94 => {
            app.duplicate_tab(0);
            log(&format!("duplicated: {} tab(s), shown tab {}, {} node(s), file {:?}", app.tabs.slots.len(), app.tabs.cur + 1, app.nodes.len(), app.tree_path));
        }
        100 => {
            app.switch_tab(0);
            let cid = TEST_CID.load(std::sync::atomic::Ordering::Relaxed);
            app.container_tabs = vec![cid];
            app.select(Sel::Node(cid));
        }
        110 => {
            let pics = app.assets.previews.values().filter(|(_, p)| matches!(p, Preview::Ready(_))).count();
            log(&format!("pictures made: {}; beside the assets: {}, {}", pics, sidecar_path(&dir.join("Clusters").join("Fruit twigs.tcm")).exists(), sidecar_path(&dir.join("Trees").join("Pine.tcm")).exists()));
        }
        _ => {}
    }
}

/// Text cut to fit `maxw`, with "..." when cut.
fn fit_text(ui: &Ui, s: &str, maxw: f32, size: f32) -> String {
    if ui.text_w(s, size) <= maxw {
        return s.to_string();
    }
    let mut t: String = s.to_string();
    while !t.is_empty() && ui.text_w(&format!("{}...", t), size) > maxw {
        t.pop();
    }
    format!("{}...", t)
}

/// A chain mark (two linked rings) centred at x, y.
fn link_icon(x: f32, y: f32, s: f32, c: Color) {
    let (r, o) = (3.6 * s, 2.6 * s);
    draw_circle_lines(x - o, y + o * 0.4, r, 1.6 * s, c);
    draw_circle_lines(x + o, y - o * 0.4, r, 1.6 * s, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An asset written from part of a tree reads back with only those generators, the Tree, and
    /// the materials and meshes they use, renumbered.
    #[test]
    fn asset_round_trip_keeps_its_parts() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/pine_hd_fruit.tcm"));
        let Ok(text) = text else { return };
        let doc = crate::treefile::parse(&text).expect("reads");
        // the last branch generator that has a material of its own
        let gen = doc.nodes.iter().rev().find(|n| n.kind == Kind::Branch && n.p.material < doc.materials.len()).expect("a branch generator with a material").clone();
        let tree = doc.nodes.iter().find(|n| n.kind == Kind::Tree).unwrap().clone();
        let mut k = gen.clone();
        k.parent = Some(tree.id);
        let used = gen.p.material;
        let mut mmap = vec![NO_MATERIAL; doc.materials.len()];
        mmap[used] = 0;
        let xmap = vec![NO_MATERIAL; doc.meshes.len()];
        k.p.mat_list.clear();
        k.p.ext_list.clear();
        remap_params(&mut k.p, &mmap, &xmap);
        let mats = vec![doc.materials[used].clone()];
        let out = crate::treefile::write_asset(&[tree.clone(), k.clone()], &mats, &[], &[("name", "Twigs".into()), ("tags", "leaf, test".into())]);
        let back = crate::treefile::parse(&out).expect("asset reads");
        assert_eq!(back.nodes.len(), 2);
        assert_eq!(back.materials.len(), 1);
        assert_eq!(back.materials[0].name, doc.materials[used].name);
        let bl = back.nodes.iter().find(|n| n.kind == Kind::Branch).unwrap();
        assert_eq!(bl.p.material, 0);
        assert_eq!(bl.parent, Some(tree.id));
        assert_eq!(back.asset.get("tags").map(|s| s.as_str()), Some("leaf, test"));
        let meta = quick_meta(&out);
        assert_eq!(meta.gens, 1);
        assert_eq!(meta.tags, vec!["leaf".to_string(), "test".to_string()]);
    }

    /// Relative link paths go up and down folders.
    #[test]
    fn relative_paths() {
        let from = Path::new("C:/Trees/Project");
        assert_eq!(relative_to(from, Path::new("C:/Trees/Library/oak.tcm")).as_deref(), Some("../Library/oak.tcm"));
        assert_eq!(relative_to(from, Path::new("C:/Trees/Project/a/b.tcm")).as_deref(), Some("a/b.tcm"));
        assert_eq!(relative_to(from, Path::new("D:/x.tcm")), None);
        assert_eq!(safe_name("Leaf: big?"), "Leaf_ big_");
    }
}
