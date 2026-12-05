//! Mesh files into the Meshes tab (picture 124): besides Wavefront OBJ, TreeCraft reads
//! - Autodesk FBX (.fbx), binary (6.x/7.x, compressed arrays included) and text: every mesh in
//!   the file, placed by its model's Lcl Translation / Rotation / Scaling and its parents';
//! - glTF 2.0 (.gltf with its .bin or embedded data, and .glb): every mesh of the scene, placed
//!   by its nodes; triangles, strips and fans;
//! - Collada (.dae): every geometry's triangles, polylists and polygons;
//! - Stanford PLY (.ply), text and binary;
//! - STL (.stl), text and binary;
//! - SpeedTree XML (.xml), the "SpeedTreeRaw" layout TreeCraft's own export writes.
//! Everything in a file becomes one mesh (corners shared where position, normal and UV agree).
//! Normals the file lacks are worked out from the faces. UVs come out with V running down the
//! picture, as TreeCraft's OBJ reader gives them.
//! Formats that need their makers' own libraries (Alembic, USD, 3ds Max .max) aren't read.

use crate::model::MeshGeom;
use macroquad::prelude::*;
use std::collections::HashMap;

/// The file types the mesh pickers offer: (name, extensions).
pub const MESH_FILTERS: [(&str, &[&str]); 7] = [
    ("Wavefront OBJ", &["obj"]),
    ("Autodesk FBX", &["fbx"]),
    ("glTF 2.0", &["gltf", "glb"]),
    ("Collada", &["dae"]),
    ("Stanford PLY", &["ply"]),
    ("STL", &["stl"]),
    ("SpeedTree XML", &["xml"]),
];

/// Every extension read.
pub fn mesh_extensions() -> Vec<&'static str> {
    MESH_FILTERS.iter().flat_map(|f| f.1.iter().copied()).collect()
}

/// A file dialog offering every mesh type (all together first, then each on its own).
pub fn mesh_dialog() -> rfd::FileDialog {
    let mut d = crate::prefs::file_dialog().add_filter("All meshes", &mesh_extensions());
    for (name, ext) in MESH_FILTERS {
        d = d.add_filter(name, ext);
    }
    d
}

/// Read any supported mesh file, chosen by its extension.
pub fn load_mesh(path: &str) -> Result<MeshGeom, String> {
    let ext = std::path::Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut g = match ext.as_str() {
        "obj" => return crate::meshio::load_obj(path),
        "fbx" => load_fbx(&std::fs::read(path).map_err(|e| e.to_string())?)?,
        "gltf" | "glb" => load_gltf(path)?,
        "dae" => load_dae(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)?,
        "ply" => load_ply(&std::fs::read(path).map_err(|e| e.to_string())?)?,
        "stl" => load_stl(&std::fs::read(path).map_err(|e| e.to_string())?)?,
        "xml" => load_st_xml(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)?,
        _ => return Err(format!("TreeCraft doesn't read .{} meshes", ext)),
    };
    finish(&mut g)?;
    Ok(g)
}

fn finish(g: &mut MeshGeom) -> Result<(), String> {
    if g.idx.is_empty() {
        return Err("no faces found".into());
    }
    if g.pos.len() > crate::meshio::MAX_VERTS {
        return Err(format!("mesh has {} vertices; at most {} fit a leaf mesh", g.pos.len(), crate::meshio::MAX_VERTS));
    }
    if g.nrm.len() != g.pos.len() || g.nrm.iter().any(|n| n.length_squared() < 1e-12) {
        crate::meshio::compute_normals(g);
    }
    Ok(())
}

/// Builds one mesh from corners, sharing corners whose position, normal and UV agree.
#[derive(Default)]
struct Builder {
    g: MeshGeom,
    map: HashMap<[u32; 8], u32>,
    any_normal_missing: bool,
}

impl Builder {
    fn corner(&mut self, p: Vec3, n: Option<Vec3>, uv: Vec2) -> u32 {
        let nn = n.unwrap_or(Vec3::ZERO);
        if n.is_none() {
            self.any_normal_missing = true;
        }
        let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), nn.x.to_bits(), nn.y.to_bits(), nn.z.to_bits(), uv.x.to_bits(), uv.y.to_bits()];
        if let Some(i) = self.map.get(&key) {
            return *i;
        }
        let i = self.g.pos.len() as u32;
        self.g.pos.push(p);
        self.g.nrm.push(nn.normalize_or_zero());
        self.g.uv.push(uv);
        self.map.insert(key, i);
        i
    }
    /// A polygon's corners, fanned into triangles.
    fn poly(&mut self, c: &[u32]) {
        for k in 1..c.len().saturating_sub(1) {
            if c[0] != c[k] && c[k] != c[k + 1] && c[0] != c[k + 1] {
                self.g.idx.extend_from_slice(&[c[0], c[k], c[k + 1]]);
            }
        }
    }
    fn done(mut self) -> MeshGeom {
        if self.any_normal_missing {
            // every normal worked out from the faces instead of a mix
            self.g.nrm.clear();
        }
        self.g
    }
}

// ------------------------------------------------------------------ FBX

#[derive(Clone, Debug)]
enum FP {
    I(i64),
    F(f64),
    S(String),
    AI(Vec<i64>),
    AF(Vec<f64>),
}

#[derive(Debug, Default)]
struct FN {
    name: String,
    props: Vec<FP>,
    kids: Vec<FN>,
}

impl FN {
    fn kid(&self, name: &str) -> Option<&FN> {
        self.kids.iter().find(|k| k.name == name)
    }
    /// Every number among its properties, arrays flattened.
    fn nums(&self) -> Vec<f64> {
        let mut v = vec![];
        for p in &self.props {
            match p {
                FP::I(i) => v.push(*i as f64),
                FP::F(f) => v.push(*f),
                FP::AI(a) => v.extend(a.iter().map(|x| *x as f64)),
                FP::AF(a) => v.extend_from_slice(a),
                FP::S(_) => {}
            }
        }
        v
    }
    fn ints(&self) -> Vec<i64> {
        let mut v = vec![];
        for p in &self.props {
            match p {
                FP::I(i) => v.push(*i),
                FP::F(f) => v.push(*f as i64),
                FP::AI(a) => v.extend_from_slice(a),
                FP::AF(a) => v.extend(a.iter().map(|x| *x as i64)),
                FP::S(_) => {}
            }
        }
        v
    }
    fn str_at(&self, k: usize) -> String {
        match self.props.get(k) {
            Some(FP::S(s)) => s.clone(),
            _ => String::new(),
        }
    }
    fn id(&self) -> Option<i64> {
        match self.props.first() {
            Some(FP::I(i)) => Some(*i),
            _ => None,
        }
    }
}

fn rd(b: &[u8], at: usize, n: usize) -> Result<&[u8], String> {
    let end = at.checked_add(n).ok_or("the file is damaged")?;
    b.get(at..end).ok_or_else(|| "the file is cut short".to_string())
}
fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(rd(b, at, 4)?.try_into().unwrap()))
}
fn u64_at(b: &[u8], at: usize) -> Result<u64, String> {
    Ok(u64::from_le_bytes(rd(b, at, 8)?.try_into().unwrap()))
}

fn fbx_binary(b: &[u8]) -> Result<Vec<FN>, String> {
    let ver = u32_at(b, 23)?;
    let wide = ver >= 7500;
    let mut top = vec![];
    let mut pos = 27;
    while pos < b.len() {
        match fbx_node(b, pos, wide, 0)? {
            Some((n, next)) => {
                top.push(n);
                pos = next;
            }
            None => break,
        }
    }
    Ok(top)
}

fn fbx_node(b: &[u8], pos: usize, wide: bool, depth: u32) -> Result<Option<(FN, usize)>, String> {
    if depth > 64 {
        return Err("FBX nodes nest too deep".into());
    }
    let (end, nprops, plen, hdr) = if wide { (u64_at(b, pos)? as usize, u64_at(b, pos + 8)? as usize, u64_at(b, pos + 16)? as usize, 24) } else { (u32_at(b, pos)? as usize, u32_at(b, pos + 4)? as usize, u32_at(b, pos + 8)? as usize, 12) };
    if end == 0 {
        return Ok(None);
    }
    if end > b.len() || end <= pos {
        return Err("the FBX file is damaged".into());
    }
    let nl = rd(b, pos + hdr, 1)?[0] as usize;
    let name = String::from_utf8_lossy(rd(b, pos + hdr + 1, nl)?).to_string();
    let mut p = pos + hdr + 1 + nl;
    let pstart = p;
    let mut props = Vec::with_capacity(nprops.min(64));
    for _ in 0..nprops {
        let t = rd(b, p, 1)?[0];
        p += 1;
        match t {
            b'Y' => {
                props.push(FP::I(i16::from_le_bytes(rd(b, p, 2)?.try_into().unwrap()) as i64));
                p += 2;
            }
            b'C' => {
                props.push(FP::I(rd(b, p, 1)?[0] as i64));
                p += 1;
            }
            b'I' => {
                props.push(FP::I(i32::from_le_bytes(rd(b, p, 4)?.try_into().unwrap()) as i64));
                p += 4;
            }
            b'F' => {
                props.push(FP::F(f32::from_le_bytes(rd(b, p, 4)?.try_into().unwrap()) as f64));
                p += 4;
            }
            b'D' => {
                props.push(FP::F(f64::from_le_bytes(rd(b, p, 8)?.try_into().unwrap())));
                p += 8;
            }
            b'L' => {
                props.push(FP::I(i64::from_le_bytes(rd(b, p, 8)?.try_into().unwrap())));
                p += 8;
            }
            b'f' | b'd' | b'l' | b'i' | b'b' => {
                let (len, enc, clen) = (u32_at(b, p)? as usize, u32_at(b, p + 4)?, u32_at(b, p + 8)? as usize);
                p += 12;
                let size = match t {
                    b'f' | b'i' => 4,
                    b'd' | b'l' => 8,
                    _ => 1,
                };
                let raw: Vec<u8> = if enc == 1 {
                    use std::io::Read;
                    let mut out = Vec::with_capacity(len.min(1 << 26) * size);
                    flate2::read::ZlibDecoder::new(rd(b, p, clen)?).take((len * size) as u64).read_to_end(&mut out).map_err(|e| format!("FBX array: {}", e))?;
                    out
                } else {
                    rd(b, p, len * size)?.to_vec()
                };
                p += clen;
                if raw.len() < len * size {
                    return Err("an FBX array is short".into());
                }
                let c = raw.chunks_exact(size).take(len);
                props.push(match t {
                    b'f' => FP::AF(c.map(|x| f32::from_le_bytes(x.try_into().unwrap()) as f64).collect()),
                    b'd' => FP::AF(c.map(|x| f64::from_le_bytes(x.try_into().unwrap())).collect()),
                    b'l' => FP::AI(c.map(|x| i64::from_le_bytes(x.try_into().unwrap())).collect()),
                    b'i' => FP::AI(c.map(|x| i32::from_le_bytes(x.try_into().unwrap()) as i64).collect()),
                    _ => FP::AI(c.map(|x| x[0] as i64).collect()),
                });
            }
            b'S' | b'R' => {
                let len = u32_at(b, p)? as usize;
                let s = rd(b, p + 4, len)?;
                p += 4 + len;
                if t == b'S' {
                    // "Name\0\x01Class" -> "Class::Name", as the text form writes it
                    let s = String::from_utf8_lossy(s).to_string();
                    let s = match s.split_once("\u{0}\u{1}") {
                        Some((a, c)) => format!("{}::{}", c, a),
                        None => s,
                    };
                    props.push(FP::S(s));
                } else {
                    props.push(FP::S(String::new()));
                }
            }
            _ => return Err(format!("unknown FBX property type {}", t as char)),
        }
    }
    p = p.max(pstart + plen);
    let mut kids = vec![];
    while p < end {
        match fbx_node(b, p, wide, depth + 1)? {
            Some((k, next)) => {
                kids.push(k);
                p = next;
            }
            None => break,
        }
    }
    Ok(Some((FN { name, props, kids }, end)))
}

#[derive(Debug, Clone, PartialEq)]
enum T {
    Key(String),
    Num(f64),
    Str(String),
    Word(String),
    Comma,
    Open,
    Close,
    Nl,
}

fn fbx_text_node(t: &[T], i: &mut usize, name: String, depth: u32) -> Result<FN, String> {
    if depth > 64 {
        return Err("FBX nodes nest too deep".into());
    }
    let mut n = FN { name, ..Default::default() };
    // properties until the end of the line (a trailing comma carries on)
    loop {
        match t.get(*i) {
            Some(T::Num(v)) => {
                n.props.push(if v.fract() == 0.0 && v.abs() < 9e15 { FP::I(*v as i64) } else { FP::F(*v) });
                *i += 1;
            }
            Some(T::Str(s)) => {
                n.props.push(FP::S(s.clone()));
                *i += 1;
            }
            Some(T::Word(w)) => {
                // `*24` before an array has nothing to keep
                if !w.starts_with('*') {
                    n.props.push(FP::S(w.clone()));
                }
                *i += 1;
            }
            Some(T::Comma) => {
                *i += 1;
                while t.get(*i) == Some(&T::Nl) {
                    *i += 1;
                }
            }
            _ => break,
        }
    }
    if t.get(*i) == Some(&T::Open) {
        *i += 1;
        loop {
            match t.get(*i) {
                Some(T::Close) => {
                    *i += 1;
                    break;
                }
                Some(T::Key(k)) => {
                    let k = k.clone();
                    *i += 1;
                    let kid = fbx_text_node(t, i, k, depth + 1)?;
                    n.kids.push(kid);
                }
                Some(_) => *i += 1,
                None => break,
            }
        }
        // an array `*N { a: ... }`: its numbers become the node's own
        if n.props.is_empty() {
            if let Some(pos) = n.kids.iter().position(|k| k.name == "a") {
                let a = n.kids.remove(pos);
                n.props = a.props;
            }
        }
    }
    Ok(n)
}

/// The text form of FBX: `Name: prop, prop, ... { children }`, arrays as `*N { a: ... }`.
fn fbx_text(s: &str) -> Result<Vec<FN>, String> {
    let mut toks = vec![];
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        match ch {
            ';' => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '\n' => {
                toks.push(T::Nl);
                i += 1;
            }
            ',' => {
                toks.push(T::Comma);
                i += 1;
            }
            '{' => {
                toks.push(T::Open);
                i += 1;
            }
            '}' => {
                toks.push(T::Close);
                i += 1;
            }
            '"' => {
                let mut j = i + 1;
                while j < c.len() && c[j] != '"' {
                    j += 1;
                }
                toks.push(T::Str(c[i + 1..j.min(c.len())].iter().collect()));
                i = j + 1;
            }
            _ if ch.is_whitespace() => i += 1,
            _ => {
                let mut j = i;
                while j < c.len() && !c[j].is_whitespace() && !matches!(c[j], ',' | '{' | '}' | '"' | ';') {
                    j += 1;
                }
                let w: String = c[i..j].iter().collect();
                i = j;
                if let Some(k) = w.strip_suffix(':') {
                    toks.push(T::Key(k.to_string()));
                } else if let Ok(n) = w.parse::<f64>() {
                    toks.push(T::Num(n));
                } else {
                    toks.push(T::Word(w));
                }
            }
        }
    }
    let mut out = vec![];
    let mut i = 0;
    while i < toks.len() {
        if let T::Key(k) = &toks[i] {
            let k = k.clone();
            i += 1;
            out.push(fbx_text_node(&toks, &mut i, k, 0)?);
        } else {
            i += 1;
        }
    }
    Ok(out)
}

fn euler_xyz(r: Vec3) -> Quat {
    // FBX's default rotation order eXYZ: X first, then Y, then Z
    Quat::from_rotation_z(r.z.to_radians()) * Quat::from_rotation_y(r.y.to_radians()) * Quat::from_rotation_x(r.x.to_radians())
}

/// One FBX layer (normals or UVs): its values, index list, whether it's per control point (or
/// one for all), and whether it's indexed.
struct Layer {
    data: Vec<f64>,
    ix: Vec<i64>,
    by_cp: bool,
    same: bool,
    indexed: bool,
}

impl Layer {
    fn read(g: &FN, el: &str, vals: &str, idx: &[&str]) -> Option<Layer> {
        let l = g.kid(el)?;
        let data = l.kid(vals)?.nums();
        let ix = idx.iter().find_map(|n| l.kid(n)).map(|n| n.ints()).unwrap_or_default();
        let map = l.kid("MappingInformationType").map(|n| n.str_at(0)).unwrap_or_default();
        let refi = l.kid("ReferenceInformationType").map(|n| n.str_at(0)).unwrap_or_default();
        Some(Layer { data, ix, by_cp: matches!(map.as_str(), "ByVertice" | "ByVertex" | "ByControlPoint"), same: map == "AllSame", indexed: refi == "IndexToDirect" || refi == "Index" })
    }
    fn pick(&self, k: usize, cp: usize, w: usize) -> Option<&[f64]> {
        let at = if self.same { 0 } else if self.by_cp { cp } else { k };
        let i = if self.indexed { usize::try_from(*self.ix.get(at)?).ok()? } else { at };
        self.data.get(i * w..i * w + w)
    }
}

fn load_fbx(b: &[u8]) -> Result<MeshGeom, String> {
    let top = if b.starts_with(b"Kaydara FBX Binary") { fbx_binary(b)? } else { fbx_text(&String::from_utf8_lossy(b))? };
    let objects = top.iter().find(|n| n.name == "Objects").ok_or("no Objects in the FBX file")?;
    // each model's own transform, and the connections child -> parent
    let mut model_tf: HashMap<i64, Mat4> = HashMap::new();
    for m in objects.kids.iter().filter(|k| k.name == "Model") {
        let (mut t, mut r, mut s) = (Vec3::ZERO, Vec3::ZERO, Vec3::ONE);
        let props = m.kid("Properties70").or_else(|| m.kid("Properties60"));
        for p in props.map(|p| p.kids.as_slice()).unwrap_or(&[]) {
            let v = p.nums();
            if v.len() < 3 {
                continue;
            }
            let v3 = vec3(v[v.len() - 3] as f32, v[v.len() - 2] as f32, v[v.len() - 1] as f32);
            match p.str_at(0).as_str() {
                "Lcl Translation" => t = v3,
                "Lcl Rotation" => r = v3,
                "Lcl Scaling" => s = v3,
                _ => {}
            }
        }
        if let Some(id) = m.id() {
            model_tf.insert(id, Mat4::from_scale_rotation_translation(s, euler_xyz(r), t));
        }
    }
    let mut parent: HashMap<i64, i64> = HashMap::new();
    if let Some(conns) = top.iter().find(|n| n.name == "Connections") {
        for c in conns.kids.iter().filter(|k| k.name == "C" || k.name == "Connect") {
            if c.str_at(0) == "OO" {
                let ids = c.ints();
                if ids.len() >= 2 {
                    parent.entry(ids[0]).or_insert(ids[1]);
                }
            }
        }
    }
    let world_of = |mut id: i64| -> Mat4 {
        let mut m = Mat4::IDENTITY;
        for _ in 0..64 {
            let Some(p) = parent.get(&id) else { break };
            if let Some(t) = model_tf.get(p) {
                m = *t * m;
            }
            id = *p;
        }
        m
    };
    // picture 127: the file's own unit (GlobalSettings UnitScaleFactor: centimetres per unit),
    // brought to metres, TreeCraft's unit - a Blender export (100) stays as it is, a centimetre
    // one (1) shrinks a hundredfold
    let unit = top
        .iter()
        .find(|n| n.name == "GlobalSettings")
        .and_then(|g| g.kid("Properties70"))
        .and_then(|p| p.kids.iter().find(|k| k.str_at(0) == "UnitScaleFactor"))
        .and_then(|k| k.nums().last().copied())
        .filter(|u| *u > 0.0 && u.is_finite())
        .map_or(1.0, |u| (u / 100.0) as f32);
    let unit_m = Mat4::from_scale(Vec3::splat(unit));
    let mut bld = Builder::default();
    let mut meshes = 0;
    for gnode in objects.kids.iter().filter(|k| (k.name == "Geometry" || k.name == "Model") && k.kid("Vertices").is_some() && k.kid("PolygonVertexIndex").is_some()) {
        let tf = unit_m
            * match gnode.id() {
                Some(id) if gnode.name == "Geometry" => world_of(id),
                Some(id) => world_of(id) * model_tf.get(&id).copied().unwrap_or(Mat4::IDENTITY),
                None => Mat4::IDENTITY,
            };
        let nm = Mat3::from_mat4(tf).inverse().transpose();
        let v = gnode.kid("Vertices").map(|n| n.nums()).unwrap_or_default();
        let cps: Vec<Vec3> = v.chunks_exact(3).map(|c| tf.transform_point3(vec3(c[0] as f32, c[1] as f32, c[2] as f32))).collect();
        let pvi = gnode.kid("PolygonVertexIndex").map(|n| n.ints()).unwrap_or_default();
        let nl = Layer::read(gnode, "LayerElementNormal", "Normals", &["NormalsIndex", "NormalIndex"]);
        let ul = Layer::read(gnode, "LayerElementUV", "UV", &["UVIndex"]);
        let mut poly: Vec<u32> = vec![];
        for (k, raw) in pvi.iter().enumerate() {
            let last = *raw < 0;
            let cp = if last { (-raw - 1) as usize } else { *raw as usize };
            let Some(p) = cps.get(cp) else { continue };
            let n = nl.as_ref().and_then(|l| l.pick(k, cp, 3)).map(|n| (nm * vec3(n[0] as f32, n[1] as f32, n[2] as f32)).normalize_or_zero());
            let uv = ul.as_ref().and_then(|l| l.pick(k, cp, 2)).map(|t| vec2(t[0] as f32, 1.0 - t[1] as f32)).unwrap_or(Vec2::ZERO);
            poly.push(bld.corner(*p, n, uv));
            if last {
                bld.poly(&poly);
                poly.clear();
            }
        }
        meshes += 1;
    }
    if meshes == 0 {
        return Err("no meshes in the FBX file".into());
    }
    Ok(bld.done())
}

// ------------------------------------------------------------------ JSON (for glTF)

#[derive(Debug, Clone)]
enum J {
    Null,
    B(bool),
    N(f64),
    S(String),
    A(Vec<J>),
    O(Vec<(String, J)>),
}

const JNULL: J = J::Null;

impl J {
    fn get(&self, k: &str) -> &J {
        match self {
            J::O(v) => v.iter().find(|(a, _)| a == k).map(|(_, b)| b).unwrap_or(&JNULL),
            _ => &JNULL,
        }
    }
    fn at(&self, i: usize) -> &J {
        match self {
            J::A(v) => v.get(i).unwrap_or(&JNULL),
            _ => &JNULL,
        }
    }
    fn arr(&self) -> &[J] {
        match self {
            J::A(v) => v,
            _ => &[],
        }
    }
    fn num(&self) -> Option<f64> {
        match self {
            J::N(n) => Some(*n),
            _ => None,
        }
    }
    fn us(&self) -> Option<usize> {
        self.num().filter(|n| *n >= 0.0).map(|n| n as usize)
    }
    fn st(&self) -> Option<&str> {
        match self {
            J::S(s) => Some(s),
            _ => None,
        }
    }
}

fn json_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && b[*i].is_ascii_whitespace() {
        *i += 1;
    }
}

fn json_val(b: &[u8], i: &mut usize, depth: u32) -> Result<J, String> {
    if depth > 128 {
        return Err("JSON nests too deep".into());
    }
    json_ws(b, i);
    let c = *b.get(*i).ok_or("JSON ends early")?;
    match c {
        b'{' => {
            *i += 1;
            let mut o = vec![];
            loop {
                json_ws(b, i);
                if b.get(*i) == Some(&b'}') {
                    *i += 1;
                    break;
                }
                let k = match json_val(b, i, depth + 1)? {
                    J::S(s) => s,
                    _ => return Err("JSON key".into()),
                };
                json_ws(b, i);
                if b.get(*i) != Some(&b':') {
                    return Err("JSON ':' expected".into());
                }
                *i += 1;
                let v = json_val(b, i, depth + 1)?;
                o.push((k, v));
                json_ws(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b'}') => {
                        *i += 1;
                        break;
                    }
                    _ => return Err("JSON object".into()),
                }
            }
            Ok(J::O(o))
        }
        b'[' => {
            *i += 1;
            let mut a = vec![];
            loop {
                json_ws(b, i);
                if b.get(*i) == Some(&b']') {
                    *i += 1;
                    break;
                }
                a.push(json_val(b, i, depth + 1)?);
                json_ws(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b']') => {
                        *i += 1;
                        break;
                    }
                    _ => return Err("JSON array".into()),
                }
            }
            Ok(J::A(a))
        }
        b'"' => {
            *i += 1;
            let mut s = Vec::new();
            while *i < b.len() && b[*i] != b'"' {
                if b[*i] == b'\\' && *i + 1 < b.len() {
                    *i += 1;
                    match b[*i] {
                        b'n' => s.push(b'\n'),
                        b't' => s.push(b'\t'),
                        b'u' => {
                            let h = std::str::from_utf8(b.get(*i + 1..*i + 5).unwrap_or(b"003f")).unwrap_or("003f");
                            let ch = char::from_u32(u32::from_str_radix(h, 16).unwrap_or(63)).unwrap_or('?');
                            let mut buf = [0u8; 4];
                            s.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                            *i += 4;
                        }
                        x => s.push(x),
                    }
                } else {
                    s.push(b[*i]);
                }
                *i += 1;
            }
            *i += 1;
            Ok(J::S(String::from_utf8_lossy(&s).to_string()))
        }
        b't' => {
            *i += 4;
            Ok(J::B(true))
        }
        b'f' => {
            *i += 5;
            Ok(J::B(false))
        }
        b'n' => {
            *i += 4;
            Ok(J::Null)
        }
        _ => {
            let st = *i;
            while *i < b.len() && matches!(b[*i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
                *i += 1;
            }
            std::str::from_utf8(&b[st..*i]).ok().and_then(|s| s.parse().ok()).map(J::N).ok_or_else(|| "JSON number".to_string())
        }
    }
}

fn json(s: &str) -> Result<J, String> {
    let mut i = 0;
    json_val(s.as_bytes(), &mut i, 0)
}

fn base64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

// ------------------------------------------------------------------ glTF

/// One glTF accessor as floats, `n` per element.
fn gltf_accessor(doc: &J, buffers: &[Vec<u8>], ai: usize) -> Result<(Vec<f32>, usize), String> {
    let a = doc.get("accessors").at(ai);
    let count = a.get("count").us().unwrap_or(0);
    let n = match a.get("type").st().unwrap_or("SCALAR") {
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        _ => 1,
    };
    if count > 50_000_000 {
        return Err("glTF accessor too large".into());
    }
    let ct = a.get("componentType").us().unwrap_or(5126);
    let norm = matches!(a.get("normalized"), J::B(true));
    let cs = match ct {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        _ => 4,
    };
    let Some(vi) = a.get("bufferView").us() else { return Ok((vec![0.0; count * n], n)) };
    let v = doc.get("bufferViews").at(vi);
    let buf = buffers.get(v.get("buffer").us().unwrap_or(0)).ok_or("glTF buffer missing")?;
    let start = v.get("byteOffset").us().unwrap_or(0) + a.get("byteOffset").us().unwrap_or(0);
    let stride = v.get("byteStride").us().unwrap_or(cs * n);
    let mut out = Vec::with_capacity(count * n);
    for e in 0..count {
        for c in 0..n {
            let x = rd(buf, start + e * stride + c * cs, cs)?;
            let f = match ct {
                5126 => f32::from_le_bytes(x.try_into().unwrap()),
                5125 => u32::from_le_bytes(x.try_into().unwrap()) as f32,
                5123 => {
                    let u = u16::from_le_bytes(x.try_into().unwrap()) as f32;
                    if norm { u / 65535.0 } else { u }
                }
                5122 => {
                    let u = i16::from_le_bytes(x.try_into().unwrap()) as f32;
                    if norm { (u / 32767.0).max(-1.0) } else { u }
                }
                5121 => {
                    if norm { x[0] as f32 / 255.0 } else { x[0] as f32 }
                }
                _ => {
                    let u = x[0] as i8 as f32;
                    if norm { (u / 127.0).max(-1.0) } else { u }
                }
            };
            out.push(f);
        }
    }
    Ok((out, n))
}

fn gltf_local(n: &J) -> Mat4 {
    let m = n.get("matrix").arr();
    if m.len() == 16 {
        let v: Vec<f32> = m.iter().map(|x| x.num().unwrap_or(0.0) as f32).collect();
        return Mat4::from_cols_slice(&v);
    }
    let g = |k: &str, d: &[f32]| -> Vec<f32> {
        let a = n.get(k).arr();
        if a.len() == d.len() { a.iter().map(|x| x.num().unwrap_or(0.0) as f32).collect() } else { d.to_vec() }
    };
    let (t, r, s) = (g("translation", &[0.0; 3]), g("rotation", &[0.0, 0.0, 0.0, 1.0]), g("scale", &[1.0; 3]));
    Mat4::from_scale_rotation_translation(vec3(s[0], s[1], s[2]), Quat::from_xyzw(r[0], r[1], r[2], r[3]).normalize(), vec3(t[0], t[1], t[2]))
}

fn load_gltf(path: &str) -> Result<MeshGeom, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let dir = std::path::Path::new(path).parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let (doc, glb_bin) = if bytes.starts_with(b"glTF") {
        let mut at = 12;
        let (mut js, mut bin) = (None, None);
        while at + 8 <= bytes.len() {
            let len = u32_at(&bytes, at)? as usize;
            let ty = u32_at(&bytes, at + 4)?;
            let data = rd(&bytes, at + 8, len)?;
            if ty == 0x4E4F534A {
                js = Some(String::from_utf8_lossy(data).to_string());
            } else if ty == 0x004E4942 {
                bin = Some(data.to_vec());
            }
            at += 8 + len;
        }
        (json(&js.ok_or("no JSON in the .glb file")?)?, bin)
    } else {
        (json(&String::from_utf8_lossy(&bytes))?, None)
    };
    let mut buffers: Vec<Vec<u8>> = vec![];
    for (k, b) in doc.get("buffers").arr().iter().enumerate() {
        let data = match b.get("uri").st() {
            Some(u) if u.starts_with("data:") => base64(u.split_once(',').map(|x| x.1).unwrap_or("")),
            Some(u) => std::fs::read(dir.join(u.replace("%20", " "))).map_err(|e| format!("{}: {}", u, e))?,
            None if k == 0 => glb_bin.clone().unwrap_or_default(),
            None => vec![],
        };
        buffers.push(data);
    }
    // the scene's nodes, each with its world placement
    let nodes = doc.get("nodes");
    let mut placed: Vec<(usize, Mat4)> = vec![];
    let scene = doc.get("scenes").at(doc.get("scene").us().unwrap_or(0));
    let roots: Vec<usize> = scene.get("nodes").arr().iter().filter_map(|x| x.us()).collect();
    let mut stack: Vec<(usize, Mat4, u32)> = roots.iter().map(|r| (*r, Mat4::IDENTITY, 0)).collect();
    while let Some((ni, parent, depth)) = stack.pop() {
        if depth > 64 {
            continue;
        }
        let m = parent * gltf_local(nodes.at(ni));
        if let Some(mi) = nodes.at(ni).get("mesh").us() {
            placed.push((mi, m));
        }
        for c in nodes.at(ni).get("children").arr() {
            if let Some(c) = c.us() {
                stack.push((c, m, depth + 1));
            }
        }
    }
    if placed.is_empty() {
        placed = (0..doc.get("meshes").arr().len()).map(|i| (i, Mat4::IDENTITY)).collect();
    }
    let mut bld = Builder::default();
    for (mi, m) in placed {
        let nm = Mat3::from_mat4(m).inverse().transpose();
        for prim in doc.get("meshes").at(mi).get("primitives").arr() {
            let mode = prim.get("mode").us().unwrap_or(4);
            if !(4..=6).contains(&mode) {
                continue;
            }
            let at = prim.get("attributes");
            let Some(pa) = at.get("POSITION").us() else { continue };
            let (pos, _) = gltf_accessor(&doc, &buffers, pa)?;
            let normals = match at.get("NORMAL").us() {
                Some(a) => Some(gltf_accessor(&doc, &buffers, a)?.0),
                None => None,
            };
            let uvs = match at.get("TEXCOORD_0").us() {
                Some(a) => Some(gltf_accessor(&doc, &buffers, a)?.0),
                None => None,
            };
            let count = pos.len() / 3;
            let ids: Vec<u32> = (0..count)
                .map(|k| {
                    let p = m.transform_point3(vec3(pos[k * 3], pos[k * 3 + 1], pos[k * 3 + 2]));
                    let n = normals.as_ref().and_then(|v| v.get(k * 3..k * 3 + 3)).map(|n| (nm * vec3(n[0], n[1], n[2])).normalize_or_zero());
                    let uv = uvs.as_ref().and_then(|v| v.get(k * 2..k * 2 + 2)).map(|t| vec2(t[0], t[1])).unwrap_or(Vec2::ZERO);
                    bld.corner(p, n, uv)
                })
                .collect();
            let order: Vec<usize> = match prim.get("indices").us() {
                Some(ii) => gltf_accessor(&doc, &buffers, ii)?.0.iter().map(|x| *x as usize).collect(),
                None => (0..count).collect(),
            };
            let order: Vec<u32> = order.iter().filter_map(|i| ids.get(*i).copied()).collect();
            match mode {
                5 => {
                    for k in 0..order.len().saturating_sub(2) {
                        let t = if k % 2 == 0 { [order[k], order[k + 1], order[k + 2]] } else { [order[k + 1], order[k], order[k + 2]] };
                        bld.poly(&t);
                    }
                }
                6 => bld.poly(&order),
                _ => {
                    for t in order.chunks_exact(3) {
                        bld.poly(t);
                    }
                }
            }
        }
    }
    Ok(bld.done())
}

// ------------------------------------------------------------------ XML (Collada, SpeedTree XML)

#[derive(Debug, Default)]
struct X {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    kids: Vec<X>,
}

impl X {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(a, _)| a == k).map(|(_, b)| b.as_str())
    }
    fn kid(&self, n: &str) -> Option<&X> {
        self.kids.iter().find(|k| k.name == n)
    }
    fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a X> + 'a {
        self.kids.iter().filter(move |k| k.name == n)
    }
    /// Every element below with this name, at any depth.
    fn find_all<'a>(&'a self, n: &str, out: &mut Vec<&'a X>) {
        for k in &self.kids {
            if k.name == n {
                out.push(k);
            }
            k.find_all(n, out);
        }
    }
    fn floats(&self) -> Vec<f32> {
        self.text.split_whitespace().filter_map(|s| s.parse().ok()).collect()
    }
    fn uints(&self) -> Vec<usize> {
        self.text.split_whitespace().filter_map(|s| s.parse().ok()).collect()
    }
}

fn unent(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn xml(s: &str) -> Result<X, String> {
    let mut root = X { name: "#root".into(), ..Default::default() };
    let mut stack: Vec<X> = vec![];
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'<' {
            let rest = &s[i..];
            if rest.starts_with("<!--") {
                i = rest.find("-->").map(|k| i + k + 3).unwrap_or(b.len());
                continue;
            }
            if rest.starts_with("<![CDATA[") {
                let end = rest.find("]]>").map(|k| i + k).unwrap_or(b.len());
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&s[(i + 9).min(end)..end]);
                }
                i = end + 3;
                continue;
            }
            if rest.starts_with("<?") || rest.starts_with("<!") {
                i = rest.find('>').map(|k| i + k + 1).unwrap_or(b.len());
                continue;
            }
            let end = rest.find('>').map(|k| i + k).ok_or("XML tag not closed")?;
            let tag = &s[i + 1..end];
            i = end + 1;
            if let Some(name) = tag.strip_prefix('/') {
                let name = name.trim();
                let Some(done) = stack.pop() else { continue };
                if done.name != name {
                    return Err(format!("XML: </{}> closes <{}>", name, done.name));
                }
                match stack.last_mut() {
                    Some(p) => p.kids.push(done),
                    None => root.kids.push(done),
                }
                continue;
            }
            let self_close = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let mut parts = tag.splitn(2, |c: char| c.is_whitespace());
            let name = parts.next().unwrap_or("").to_string();
            let mut el = X { name, ..Default::default() };
            let mut rest = parts.next().unwrap_or("");
            while let Some(eq) = rest.find('=') {
                let key = rest[..eq].trim().to_string();
                let after = rest[eq + 1..].trim_start();
                let Some(q) = after.chars().next() else { break };
                let body = &after[q.len_utf8()..];
                let close = body.find(q).unwrap_or(body.len());
                el.attrs.push((key, unent(&body[..close])));
                rest = &body[(close + 1).min(body.len())..];
            }
            if self_close {
                match stack.last_mut() {
                    Some(p) => p.kids.push(el),
                    None => root.kids.push(el),
                }
            } else {
                stack.push(el);
            }
            if stack.len() > 256 {
                return Err("XML nests too deep".into());
            }
        } else {
            let next = s[i..].find('<').map(|k| i + k).unwrap_or(b.len());
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&unent(&s[i..next]));
            }
            i = next;
        }
    }
    while let Some(done) = stack.pop() {
        match stack.last_mut() {
            Some(p) => p.kids.push(done),
            None => root.kids.push(done),
        }
    }
    Ok(root)
}

fn load_dae(s: &str) -> Result<MeshGeom, String> {
    let doc = xml(s)?;
    let mut meshes = vec![];
    doc.find_all("mesh", &mut meshes);
    if meshes.is_empty() {
        return Err("no meshes in the Collada file".into());
    }
    let mut bld = Builder::default();
    for mesh in meshes {
        // sources: id -> (values, stride)
        let mut src: HashMap<String, (Vec<f32>, usize)> = HashMap::new();
        for so in mesh.all("source") {
            let vals = so.kid("float_array").map(|f| f.floats()).unwrap_or_default();
            let stride = so.kid("technique_common").and_then(|t| t.kid("accessor")).and_then(|a| a.attr("stride")).and_then(|v| v.parse().ok()).unwrap_or(3);
            src.insert(so.attr("id").unwrap_or("").to_string(), (vals, stride));
        }
        // <vertices id> points at the positions (and sometimes normals / UVs)
        let mut vert_inputs: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for v in mesh.all("vertices") {
            let ins = v.all("input").map(|i| (i.attr("semantic").unwrap_or("").to_string(), i.attr("source").unwrap_or("").trim_start_matches('#').to_string())).collect();
            vert_inputs.insert(v.attr("id").unwrap_or("").to_string(), ins);
        }
        for prim in mesh.kids.iter().filter(|k| matches!(k.name.as_str(), "triangles" | "polylist" | "polygons" | "trifans" | "tristrips")) {
            // (semantic, source, offset); VERTEX expands into its <vertices> inputs
            let mut ins: Vec<(String, String, usize)> = vec![];
            let mut stride = 0;
            for i in prim.all("input") {
                let off: usize = i.attr("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
                stride = stride.max(off + 1);
                let sem = i.attr("semantic").unwrap_or("");
                if sem == "TEXCOORD" && ins.iter().any(|x| x.0 == "TEXCOORD") {
                    continue;
                }
                let source = i.attr("source").unwrap_or("").trim_start_matches('#').to_string();
                if sem == "VERTEX" {
                    for (s2, src2) in vert_inputs.get(&source).cloned().unwrap_or_default() {
                        ins.push((s2, src2, off));
                    }
                } else {
                    ins.push((sem.to_string(), source, off));
                }
            }
            let stride = stride.max(1);
            let get = |sem: &str| ins.iter().find(|x| x.0 == sem).and_then(|x| src.get(&x.1).map(|s| (s, x.2)));
            let (Some(pos), nrm, tex) = (get("POSITION"), get("NORMAL"), get("TEXCOORD")) else { continue };
            let corner = |bld: &mut Builder, idx: &[usize], c: usize| -> Option<u32> {
                let at = |off: usize| idx.get(c * stride + off).copied();
                let pi = at(pos.1)?;
                let p = pos.0 .0.get(pi * pos.0 .1..pi * pos.0 .1 + 3)?;
                let n = nrm.and_then(|(s, o)| at(o).and_then(|i| s.0.get(i * s.1..i * s.1 + 3))).map(|n| vec3(n[0], n[1], n[2]));
                let uv = tex.and_then(|(s, o)| at(o).and_then(|i| s.0.get(i * s.1..i * s.1 + 2))).map(|t| vec2(t[0], 1.0 - t[1])).unwrap_or(Vec2::ZERO);
                Some(bld.corner(vec3(p[0], p[1], p[2]), n, uv))
            };
            let ps: Vec<Vec<usize>> = prim.all("p").map(|p| p.uints()).collect();
            match prim.name.as_str() {
                "polylist" => {
                    let counts = prim.kid("vcount").map(|v| v.uints()).unwrap_or_default();
                    let idx = ps.first().cloned().unwrap_or_default();
                    let mut c0 = 0;
                    for n in counts {
                        let poly: Vec<u32> = (c0..c0 + n).filter_map(|c| corner(&mut bld, &idx, c)).collect();
                        bld.poly(&poly);
                        c0 += n;
                    }
                }
                "polygons" | "trifans" => {
                    for idx in &ps {
                        let poly: Vec<u32> = (0..idx.len() / stride).filter_map(|c| corner(&mut bld, idx, c)).collect();
                        bld.poly(&poly);
                    }
                }
                "tristrips" => {
                    for idx in &ps {
                        let c: Vec<u32> = (0..idx.len() / stride).filter_map(|k| corner(&mut bld, idx, k)).collect();
                        for k in 0..c.len().saturating_sub(2) {
                            let t = if k % 2 == 0 { [c[k], c[k + 1], c[k + 2]] } else { [c[k + 1], c[k], c[k + 2]] };
                            bld.poly(&t);
                        }
                    }
                }
                _ => {
                    for idx in &ps {
                        let c: Vec<u32> = (0..idx.len() / stride).filter_map(|k| corner(&mut bld, idx, k)).collect();
                        for t in c.chunks_exact(3) {
                            bld.poly(t);
                        }
                    }
                }
            }
        }
    }
    Ok(bld.done())
}

/// SpeedTree XML as TreeCraft's own export writes it ("SpeedTreeRaw" > Objects > Object with
/// Points X/Y/Z, Vertices NormalX..Z and TexcoordU/V, Triangles PointIndices/VertexIndices).
fn load_st_xml(s: &str) -> Result<MeshGeom, String> {
    let doc = xml(s)?;
    let mut objs = vec![];
    doc.find_all("Object", &mut objs);
    let mut bld = Builder::default();
    for o in objs {
        let (Some(pts), Some(tris)) = (o.kid("Points"), o.kid("Triangles")) else { continue };
        let f = |n: &X, k: &str| n.kid(k).map(|x| x.floats()).unwrap_or_default();
        let (px, py, pz) = (f(pts, "X"), f(pts, "Y"), f(pts, "Z"));
        let (nx, ny, nz, tu, tv) = match o.kid("Vertices") {
            Some(v) => (f(v, "NormalX"), f(v, "NormalY"), f(v, "NormalZ"), f(v, "TexcoordU"), f(v, "TexcoordV")),
            None => Default::default(),
        };
        let pi = tris.kid("PointIndices").map(|x| x.uints()).unwrap_or_default();
        let vi = tris.kid("VertexIndices").map(|x| x.uints()).unwrap_or_else(|| pi.clone());
        let mut c = vec![];
        for (k, p) in pi.iter().enumerate() {
            let (Some(x), Some(y), Some(z)) = (px.get(*p), py.get(*p), pz.get(*p)) else { continue };
            let v = vi.get(k).copied().unwrap_or(*p);
            let n = match (nx.get(v), ny.get(v), nz.get(v)) {
                (Some(a), Some(b), Some(c)) => Some(vec3(*a, *b, *c)),
                _ => None,
            };
            let uv = match (tu.get(v), tv.get(v)) {
                (Some(u), Some(w)) => vec2(*u, 1.0 - *w),
                _ => Vec2::ZERO,
            };
            c.push(bld.corner(vec3(*x, *y, *z), n, uv));
            if c.len() == 3 {
                bld.poly(&c);
                c.clear();
            }
        }
    }
    let g = bld.done();
    if g.idx.is_empty() {
        return Err("no SpeedTree objects with triangles in that XML file".into());
    }
    Ok(g)
}

// ------------------------------------------------------------------ PLY

fn ply_size(t: &str) -> usize {
    match t {
        "char" | "uchar" | "int8" | "uint8" => 1,
        "short" | "ushort" | "int16" | "uint16" => 2,
        "double" | "float64" => 8,
        _ => 4,
    }
}

fn load_ply(b: &[u8]) -> Result<MeshGeom, String> {
    let end = b.windows(10).position(|w| w == b"end_header").ok_or("not a PLY file")?;
    let head = String::from_utf8_lossy(&b[..end]).to_string();
    let mut at = end + 10;
    // the data starts after the header's line end
    while at < b.len() && b[at] != b'\n' {
        at += 1;
    }
    at += 1;
    let mut format = "ascii".to_string();
    // elements: name, count, properties (name, type, list count type)
    let mut els: Vec<(String, usize, Vec<(String, String, Option<String>)>)> = vec![];
    for line in head.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.first().copied() {
            Some("format") => format = w.get(1).unwrap_or(&"ascii").to_string(),
            Some("element") => els.push((w.get(1).unwrap_or(&"").to_string(), w.get(2).and_then(|n| n.parse().ok()).unwrap_or(0), vec![])),
            Some("property") => {
                if let Some(e) = els.last_mut() {
                    if w.get(1) == Some(&"list") {
                        e.2.push((w.get(4).unwrap_or(&"").to_string(), w.get(3).unwrap_or(&"int").to_string(), Some(w.get(2).unwrap_or(&"uchar").to_string())));
                    } else {
                        e.2.push((w.get(2).unwrap_or(&"").to_string(), w.get(1).unwrap_or(&"float").to_string(), None));
                    }
                }
            }
            _ => {}
        }
    }
    let le = format == "binary_little_endian";
    let ascii = format == "ascii";
    let mut words: Vec<String> = if ascii { String::from_utf8_lossy(b.get(at..).unwrap_or(&[])).split_whitespace().map(|s| s.to_string()).collect() } else { vec![] };
    words.reverse();
    let mut read = |t: &str, at: &mut usize| -> Result<f64, String> {
        if ascii {
            return words.pop().and_then(|w| w.parse().ok()).ok_or_else(|| "the PLY file ends early".to_string());
        }
        let n = ply_size(t);
        let x = rd(b, *at, n)?;
        *at += n;
        let mut a = [0u8; 8];
        a[..n].copy_from_slice(x);
        if !le {
            a[..n].reverse();
        }
        Ok(match t {
            "char" | "int8" => a[0] as i8 as f64,
            "uchar" | "uint8" => a[0] as f64,
            "short" | "int16" => i16::from_le_bytes([a[0], a[1]]) as f64,
            "ushort" | "uint16" => u16::from_le_bytes([a[0], a[1]]) as f64,
            "int" | "int32" => i32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
            "uint" | "uint32" => u32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
            "double" | "float64" => f64::from_le_bytes(a),
            _ => f32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
        })
    };
    let (mut pos, mut nrm, mut uv): (Vec<Vec3>, Vec<Option<Vec3>>, Vec<Vec2>) = (vec![], vec![], vec![]);
    let mut faces: Vec<Vec<usize>> = vec![];
    for (name, count, props) in &els {
        for _ in 0..*count {
            let mut vals: HashMap<&str, f64> = HashMap::new();
            let mut list: Vec<usize> = vec![];
            for (pn, t, lt) in props {
                if let Some(lt) = lt {
                    let n = read(lt, &mut at)? as usize;
                    if n > 1_000_000 {
                        return Err("a PLY face is too large".into());
                    }
                    for _ in 0..n {
                        list.push(read(t, &mut at)? as usize);
                    }
                } else {
                    vals.insert(pn.as_str(), read(t, &mut at)?);
                }
            }
            if name == "vertex" {
                let g = |k: &[&str]| k.iter().find_map(|k| vals.get(k)).copied();
                pos.push(vec3(g(&["x"]).unwrap_or(0.0) as f32, g(&["y"]).unwrap_or(0.0) as f32, g(&["z"]).unwrap_or(0.0) as f32));
                nrm.push(match (g(&["nx"]), g(&["ny"]), g(&["nz"])) {
                    (Some(a), Some(b), Some(c)) => Some(vec3(a as f32, b as f32, c as f32)),
                    _ => None,
                });
                let u = g(&["u", "s", "texture_u", "texture_s"]).unwrap_or(0.0) as f32;
                let v = g(&["v", "t", "texture_v", "texture_t"]).unwrap_or(0.0) as f32;
                uv.push(vec2(u, 1.0 - v));
            } else if name == "face" {
                faces.push(list);
            }
        }
    }
    let mut bld = Builder::default();
    for f in faces {
        let c: Vec<u32> = f.iter().filter(|i| **i < pos.len()).map(|i| bld.corner(pos[*i], nrm[*i], uv[*i])).collect();
        bld.poly(&c);
    }
    Ok(bld.done())
}

// ------------------------------------------------------------------ STL

fn stl_v3(b: &[u8], at: usize) -> Result<Vec3, String> {
    let r = |k: usize| -> Result<f32, String> { Ok(f32::from_le_bytes(rd(b, at + k * 4, 4)?.try_into().unwrap())) };
    Ok(vec3(r(0)?, r(1)?, r(2)?))
}

fn load_stl(b: &[u8]) -> Result<MeshGeom, String> {
    let mut bld = Builder::default();
    let binary = b.len() >= 84 && 84 + u32_at(b, 80)? as usize * 50 == b.len();
    if binary {
        let n = u32_at(b, 80)? as usize;
        for t in 0..n {
            let at = 84 + t * 50;
            let nn = stl_v3(b, at)?;
            let n = if nn.length_squared() > 1e-12 { Some(nn) } else { None };
            let c = [bld.corner(stl_v3(b, at + 12)?, n, Vec2::ZERO), bld.corner(stl_v3(b, at + 24)?, n, Vec2::ZERO), bld.corner(stl_v3(b, at + 36)?, n, Vec2::ZERO)];
            bld.poly(&c);
        }
    } else {
        let s = String::from_utf8_lossy(b);
        let mut n = None;
        let mut c = vec![];
        for line in s.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            let v3 = |k: usize| -> Option<Vec3> { Some(vec3(w.get(k)?.parse().ok()?, w.get(k + 1)?.parse().ok()?, w.get(k + 2)?.parse().ok()?)) };
            match w.first().copied() {
                Some("facet") => {
                    n = v3(2).filter(|v| v.length_squared() > 1e-12);
                    c.clear();
                }
                Some("vertex") => {
                    if let Some(p) = v3(1) {
                        c.push(bld.corner(p, n, Vec2::ZERO));
                    }
                }
                Some("endfacet") => {
                    bld.poly(&c);
                    c.clear();
                }
                _ => {}
            }
        }
    }
    Ok(bld.done())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str, data: &[u8]) -> String {
        let dir = std::env::temp_dir().join("treecraft_meshimport_test");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join(name);
        std::fs::write(&p, data).unwrap();
        p.to_string_lossy().to_string()
    }

    fn b64(buf: &[u8]) -> String {
        const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut enc = String::new();
        for ch in buf.chunks(3) {
            let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
            for k in 0..4 {
                if k <= ch.len() {
                    enc.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
                } else {
                    enc.push('=');
                }
            }
        }
        enc
    }

    /// Picture 124: the same quad in every format reads back as 2 triangles over 4 corners.
    #[test]
    fn every_format_reads_a_quad() {
        let stl = "solid q\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 1 1 0\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 1 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid q\n";
        let ply = "ply\nformat ascii 1.0\nelement vertex 4\nproperty float x\nproperty float y\nproperty float z\nproperty float u\nproperty float v\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0 0 0\n1 0 0 1 0\n1 1 0 1 1\n0 1 0 0 1\n4 0 1 2 3\n";
        let dae = r##"<?xml version="1.0"?><COLLADA><library_geometries><geometry id="g"><mesh>
<source id="p"><float_array id="pa" count="12">0 0 0 1 0 0 1 1 0 0 1 0</float_array><technique_common><accessor source="#pa" count="4" stride="3"/></technique_common></source>
<vertices id="v"><input semantic="POSITION" source="#p"/></vertices>
<polylist count="1"><input semantic="VERTEX" source="#v" offset="0"/><vcount>4</vcount><p>0 1 2 3</p></polylist>
</mesh></geometry></library_geometries></COLLADA>"##;
        let xmlf = "<SpeedTreeRaw><Objects Count=\"1\"><Object ID=\"1\"><Points Count=\"4\"><X>0 1 1 0</X><Y>0 0 1 1</Y><Z>0 0 0 0</Z></Points><Vertices Count=\"4\"><NormalX>0 0 0 0</NormalX><NormalY>0 0 0 0</NormalY><NormalZ>1 1 1 1</NormalZ><TexcoordU>0 1 1 0</TexcoordU><TexcoordV>0 0 1 1</TexcoordV></Vertices><Triangles Count=\"2\"><PointIndices>0 1 2 0 2 3</PointIndices><VertexIndices>0 1 2 0 2 3</VertexIndices></Triangles></Object></Objects></SpeedTreeRaw>";
        let fbx_text_file = "; FBX 7.4.0 project file\nObjects:  {\n\tGeometry: 1, \"Geometry::q\", \"Mesh\" {\n\t\tVertices: *12 {\n\t\t\ta: 0,0,0,1,0,0,1,1,0,0,1,0\n\t\t}\n\t\tPolygonVertexIndex: *4 {\n\t\t\ta: 0,1,2,-4\n\t\t}\n\t}\n\tModel: 2, \"Model::q\", \"Mesh\" {\n\t\tProperties70:  {\n\t\t\tP: \"Lcl Translation\", \"Lcl Translation\", \"\", \"A\",5,0,0\n\t\t}\n\t}\n}\nConnections:  {\n\tC: \"OO\",1,2\n}\n";
        // a glTF with its buffer inline: 4 positions then 6 u16 indices, placed 2 up
        let mut buf: Vec<u8> = vec![];
        for p in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]] {
            for c in p {
                buf.extend_from_slice(&c.to_le_bytes());
            }
        }
        for i in [0u16, 1, 2, 0, 2, 3] {
            buf.extend_from_slice(&i.to_le_bytes());
        }
        let gltf = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0,"translation":[0,2,0]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"buffers":[{{"byteLength":{},"uri":"data:application/octet-stream;base64,{}"}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":12}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"}},{{"bufferView":1,"componentType":5123,"count":6,"type":"SCALAR"}}]}}"#,
            buf.len(),
            b64(&buf)
        );
        for (name, data) in [("q.stl", stl.as_bytes()), ("q.ply", ply.as_bytes()), ("q.dae", dae.as_bytes()), ("q.xml", xmlf.as_bytes()), ("q.fbx", fbx_text_file.as_bytes()), ("q.gltf", gltf.as_bytes())] {
            let g = load_mesh(&tmp(name, data)).unwrap_or_else(|e| panic!("{}: {}", name, e));
            assert_eq!(g.tris(), 2, "{}", name);
            assert_eq!(g.pos.len(), 4, "{}", name);
            assert_eq!(g.nrm.len(), 4, "{}", name);
            if name == "q.fbx" {
                assert!(g.pos.iter().all(|p| p.x >= 5.0), "the model's translation applies");
            }
            if name == "q.gltf" {
                assert!(g.pos.iter().all(|p| p.y >= 2.0), "the node's translation applies");
            }
        }
    }

    /// A binary FBX as TreeCraft's own exporter writes it reads back with its triangle.
    #[test]
    fn treecraft_binary_fbx_reads_back() {
        let bytes = crate::export::test_triangle_fbx();
        let m = load_mesh(&tmp("own.fbx", &bytes)).unwrap();
        assert_eq!(m.tris(), 1);
        assert_eq!(m.pos.len(), 3);
    }

    /// TreeCraft's own SpeedTree XML export reads back.
    #[test]
    fn treecraft_xml_reads_back() {
        let s = crate::export::test_triangle_xml();
        let m = load_mesh(&tmp("own.xml", s.as_bytes())).unwrap();
        assert_eq!(m.tris(), 1);
    }

    /// TM_MESHFILES=<file>;<file>... (for checking real files): each one's corners and triangles.
    #[test]
    fn reads_given_files() {
        let Ok(list) = std::env::var("TM_MESHFILES") else { return };
        for f in list.split(';').filter(|s| !s.is_empty()) {
            match load_mesh(f) {
                Ok(g) => {
                    let (lo, hi) = g.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
                    let uvs = g.uv.iter().filter(|u| **u != Vec2::ZERO).count();
                    println!("MESHFILE {}: {} corners, {} triangles, bounds {:.2?}..{:.2?}, {} corners with UVs", f, g.pos.len(), g.tris(), lo, hi, uvs);
                }
                Err(e) => println!("MESHFILE {}: ERROR {}", f, e),
            }
        }
    }

    /// A binary STL.
    #[test]
    fn binary_stl() {
        let mut b = vec![0u8; 80];
        b.extend_from_slice(&1u32.to_le_bytes());
        for v in [[0.0f32, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for c in v {
                b.extend_from_slice(&c.to_le_bytes());
            }
        }
        b.extend_from_slice(&[0, 0]);
        let g = load_mesh(&tmp("b.stl", &b)).unwrap();
        assert_eq!(g.tris(), 1);
    }
}
