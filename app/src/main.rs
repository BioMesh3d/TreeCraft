mod app;
mod assets;
mod containers;
mod paint;
mod scenetabs;
mod cutout;
mod gen;
mod meshdialog;
mod matpanel;
mod meshio;
mod meshimport;
mod model;
mod props;
mod render;
mod textures;
mod ui;
mod undo;
mod prefs;
mod templates;
mod stprops;
mod stpanel;
mod treefile;
mod appmenu;
mod icon_art;
mod winstate;
mod editmodes;
mod viewnav;
mod colorwheel;
mod stcurves;
mod splash;
mod wintitle;
mod winprops;
mod nodeicons;
mod export;
mod mapedit;
mod texel;
mod pivotpainter;
mod cameras;
mod matexport;

use app::{App, Sel};
use macroquad::prelude::*;
use model::Kind;
use std::collections::HashMap;
use ui::*;

/// Physical pixels per UI unit: the display's scaling, but never squeezing the layout
/// below ~880 units tall.
/// Preferences > General > Display scaling (picture 45), as f32 bits.
static DISPLAY_SCALING: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

fn ui_scale() -> f32 {
    let dpi = screen_dpi_scale().max(0.5);
    let phys_h = screen_height() * dpi;
    let k = f32::from_bits(DISPLAY_SCALING.load(std::sync::atomic::Ordering::Relaxed)).clamp(0.5, 2.5);
    (dpi.min(phys_h / 880.0).max(0.6) * k).max(0.3)
}

/// Macroquad units (physical / dpi) per UI unit.
fn ui_factor() -> f32 {
    ui_scale() / screen_dpi_scale().max(0.5)
}

/// A scripted run (--screenshot / --self-test) keeps the fixed 1600x900 window.
fn scripted_run() -> bool {
    std::env::args().any(|a| a == "--screenshot" || a == "--self-test")
}

fn window_icon() -> miniquad::conf::Icon {
    let fill = |dst: &mut [u8], size: u32| dst.copy_from_slice(&icon_art::render(size));
    let mut icon = miniquad::conf::Icon { small: [0; 16 * 16 * 4], medium: [0; 32 * 32 * 4], big: [0; 64 * 64 * 4] };
    fill(&mut icon.small, 16);
    fill(&mut icon.medium, 32);
    fill(&mut icon.big, 64);
    icon
}

fn window_conf() -> macroquad::conf::Conf {
    // the size the window had when it was last closed un-maximized (picture 23)
    let p = prefs::Prefs::load();
    let (w, h) = if !scripted_run() && !p.window_max && p.window_w >= 400 && p.window_h >= 300 { (p.window_w, p.window_h) } else { (1600, 900) };
    macroquad::conf::Conf {
        miniquad_conf: miniquad::conf::Conf {
            window_title: "TreeCraft".to_string(),
            window_width: w,
            window_height: h,
            high_dpi: true,
            window_resizable: true,
            // Preferences > Render > Multi-sampling (applies when TreeCraft starts; picture 45)
            sample_count: [1, 2, 4, 8][p.msaa.min(3)],
            icon: Some(window_icon()),
            ..Default::default()
        },
        draw_call_vertex_capacity: 32000,
        // room for a whole piece of the tree in one draw (gen.rs CHUNK_INDICES, picture 93)
        draw_call_index_capacity: 256_000,
        ..Default::default()
    }
}

use appmenu::menu_bar;

fn keyboard(app: &mut App, ui: &Ui) {
    // no shortcuts while a menu is open or a name/text is being typed
    if ui.popup.is_some() || app.mat_text_focus || app.mesh_editing || ui.editing() || app::renaming_node() || props::typing() || app.assets.typing() {
        return;
    }
    let i = &ui.inp;
    let sel_node = if let Sel::Node(id) = app.sel { Some(id) } else { None };
    if i.key(KeyCode::F) {
        app.frame_tree();
    }
    // F10: Export material (the original's hot key; picture 53)
    // Shift+F1: the Asset Browser (picture 107)
    if i.key(KeyCode::F1) && i.shift {
        app.assets.open = !app.assets.open;
    }
    if i.key(KeyCode::F10) {
        app.open_material_export();
    }
    if i.key(KeyCode::Key0) || i.key(KeyCode::Kp0) {
        app.cam.set_view(0);
    }
    // views on the number pad
    if i.key(KeyCode::Kp1) {
        app.cam.set_view(if i.ctrl { 2 } else { 1 });
    }
    if i.key(KeyCode::Kp3) {
        app.cam.set_view(if i.ctrl { 3 } else { 4 });
    }
    if i.key(KeyCode::Kp7) {
        app.cam.set_view(if i.ctrl { 6 } else { 5 });
    }
    if i.key(KeyCode::Kp5) {
        app.cam.ortho = !app.cam.ortho;
    }
    // the original's toolbar hot keys (fns 0x1405325b0, 0x140537430): Show > Leaves 1,
    // Fronds 2, Branches 3, Zones 4, Targets 5, Proxies 9; Visibility > Toggle selected H,
    // Toggle isolation I; Zoom Z; 6 / 7 / 8 toggle forces, collision objects and wind
    for (k, show_index) in [(KeyCode::Key1, 0), (KeyCode::Key2, 1), (KeyCode::Key3, 2), (KeyCode::Key4, 3), (KeyCode::Key5, 4), (KeyCode::Key9, 5)] {
        if i.key(k) && !i.ctrl && !i.alt {
            app.toolbar_command("vt.show", &[show_index]);
        }
    }
    for (k, key, item) in [(KeyCode::Key6, "vt.forces", 2), (KeyCode::Key7, "vt.coll", 2), (KeyCode::Key8, "vt.wind", 0)] {
        if i.key(k) && !i.ctrl && !i.alt {
            app.toolbar_command(key, &[item]);
        }
    }
    // O toggles ambient occlusion; Alt+S steps to the next season (the original's hot keys)
    if i.key(KeyCode::O) && !i.ctrl {
        app.ao_on = !app.ao_on;
    }
    if i.key(KeyCode::S) && i.alt {
        app.season = if app.season >= 1.0 { -1.0 } else if app.season < 0.0 { 0.0 } else { (app.season + 0.2).min(1.0) };
    }
    if i.key(KeyCode::H) && !i.ctrl {
        app.toolbar_command("vt.vis", &[0]);
    }
    if i.key(KeyCode::I) && !i.ctrl {
        app.toolbar_command("vt.vis", &[1]);
    }
    if i.key(KeyCode::Z) && !i.ctrl && !i.alt {
        app.toolbar_command("vt.zoom", &[0]);
    }
    // File (the original's hot keys, fn 0x140294d60): Ctrl+N new, Ctrl+O open, Ctrl+W close,
    // Ctrl+S save, Ctrl+Shift+S save as, Ctrl+Alt+Shift+S save with assets, Ctrl+E export mesh
    if i.ctrl && i.key(KeyCode::S) {
        if i.alt && i.shift {
            app.save_with_assets();
        } else {
            app.save_tree(i.shift);
        }
    }
    if i.ctrl && i.key(KeyCode::O) {
        app.open_tree();
    }
    if i.ctrl && i.key(KeyCode::N) {
        app.file_new();
    }
    // Ctrl+W closes the scene's tab (picture 110)
    if i.ctrl && i.key(KeyCode::W) {
        let k = app.tabs.cur;
        app.close_tab(k);
    }
    // Ctrl+E: the Export tab (picture 68: mesh export moved there from the File menu)
    if i.ctrl && i.key(KeyCode::E) {
        app.export_tab = true;
    }
    // Edit: Alt+Z / Alt+Y undo and redo the selection
    if i.alt && !i.ctrl && i.key(KeyCode::Z) {
        app.undo_selection();
    }
    if i.alt && !i.ctrl && i.key(KeyCode::Y) {
        app.redo_selection();
    }
    // Undo / Redo (no limit): Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z
    if i.ctrl && i.key(KeyCode::Z) {
        if i.shift {
            app.redo();
        } else {
            app.undo();
        }
    }
    if i.ctrl && i.key(KeyCode::Y) {
        app.redo();
    }
    // Delete and Ctrl+D act on every generator of a box selection (picture 67)
    let many: Vec<u32> = {
        let mut v = app.graph_multi.clone();
        if let Some(id) = sel_node {
            if !v.contains(&id) {
                v.push(id);
            }
        }
        v
    };
    if i.key(KeyCode::Delete) {
        for id in many.iter().rev() {
            if app.node(*id).is_some() {
                app.delete_node(*id);
            }
        }
        app.graph_multi.clear();
    }
    if i.key(KeyCode::D) && i.ctrl {
        for id in &many {
            app.duplicate_node(*id);
        }
    }
    // Ctrl+C remembers the selected generator, Ctrl+V adds a copy of it (picture 65)
    static CLIP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if i.key(KeyCode::C) && i.ctrl && !i.shift && !i.alt {
        if let Some(id) = sel_node {
            CLIP.store(id, std::sync::atomic::Ordering::Relaxed);
            app.set_status("Generator copied: Ctrl+V adds a copy");
        }
    }
    if i.key(KeyCode::V) && i.ctrl && !i.shift && !i.alt {
        let id = CLIP.load(std::sync::atomic::Ordering::Relaxed);
        if id != 0 && app.node(id).is_some() {
            app.duplicate_node(id);
        } else if let Some(id) = sel_node {
            app.duplicate_node(id);
        }
    }
    // Tab: Generator / Node edit mode (the original's hot key)
    // Tab steps through Generator, Node and Freehand (picture 68), leaving the Export tab
    if i.key(KeyCode::Tab) && !i.ctrl {
        app.export_tab = false;
        app.set_edit_mode((app.edit_mode + 1) % 3);
    }
    if i.key(KeyCode::Escape) {
        app.select(Sel::None);
    }
}

thread_local! {
    /// Height of the mode strip under the menu bar this frame (0 when the modes sit elsewhere).
    static MODE_STRIP: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

struct Layout {
    left: Rect,
    view: Rect,
    dock: Rect,
}

fn layout(w: f32, h: f32, left_w: Option<f32>, dock_w: Option<f32>) -> Layout {
    // the menu bar, and the mode strip under it when the mode buttons sit at the Top (picture 69)
    let top = 26.0 + MODE_STRIP.with(|m| m.get());
    // the panels' widths, dragged by their edges (the viewport keeps at least 200)
    let lw = left_w.unwrap_or((w * 0.22).clamp(300.0, 380.0)).clamp(220.0, (w * 0.45).max(220.0));
    let dw = dock_w.unwrap_or((w * 0.30).clamp(380.0, 560.0)).clamp(300.0, (w - lw - 212.0).max(300.0));
    Layout {
        left: Rect::new(2.0, top, lw, h - top - 2.0),
        view: Rect::new(lw + 6.0, top, w - lw - dw - 12.0, h - top - 2.0),
        dock: Rect::new(w - dw - 2.0, top, dw, h - top - 2.0),
    }
}

/// One frame of the whole app. Returns false to quit.
fn frame(app: &mut App, ui: &mut Ui, inp: Inp) -> bool {
    // the original's preference tabs that work every frame (picture 45)
    DISPLAY_SCALING.store(app.prefs.display_scaling.to_bits(), std::sync::atomic::Ordering::Relaxed);
    ui.plain_numbers = !app.prefs.use_sliders;
    textures::set_max_texture(512 << app.prefs.max_tex.min(4));
    let last_dir = app.tree_path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())).or_else(|| app.prefs.recent.first().and_then(|r| std::path::Path::new(r).parent().map(|d| d.to_path_buf())));
    prefs::set_dialog_state(app.prefs.native_dialogs, last_dir);
    if !scripted_run() {
        app.autosave_tick();
    }
    // the title bar: the scene's name and path (picture 49), checked twice a second
    if get_time() - app.title_t > 0.5 {
        app.title_t = get_time();
        let t = wintitle::title_for(app.tree_path.as_deref(), app.is_modified());
        if t != app.title_shown && wintitle::set(&t) {
            app.title_shown = t;
        }
    }
    let scale = ui_scale();
    let f = ui_factor();
    let dpi = screen_dpi_scale().max(0.5);
    ui.scale = scale;
    let w = screen_width() / f;
    let h = screen_height() / f;
    ui.sw = w;
    ui.sh = h;
    ui.begin(inp);
    // a modal dialog takes all input: panels behind it see an idle mouse and no keys
    let dialog_input = if app.mesh_dialog.is_some() || app.mat_dialog.is_some() || app.cutout.is_some() || app.prefs_open || app.curve_takes_input(ui.inp.mx, ui.inp.my) || app.var_takes_input(ui.inp.mx, ui.inp.my) || app.welcome_takes_input() || app.asset_takes_input(ui.inp.mx, ui.inp.my) || app.material_export_takes_input() || colorwheel::takes_input(ui.inp.mx, ui.inp.my) || app.map_edit_takes_input(ui.inp.mx, ui.inp.my) {
        let real = ui.inp.clone();
        ui.inp = Inp { mx: real.mx, my: real.my, ..Default::default() };
        ui.blocked = true;
        Some(real)
    } else {
        None
    };
    // splitters between the panels and the viewport: drag to widen or narrow a panel
    {
        // (picture 70: the Top mode row sits inside the Properties panel, so no strip under the menu bar)
    MODE_STRIP.with(|m| m.set(0.0));
    let lay0 = layout(w, h, app.left_w, app.dock_w);
        let (mx, my) = (ui.inp.mx, ui.inp.my);
        let in_y = my > lay0.view.y && my < lay0.view.y + lay0.view.h;
        let on_left = in_y && (mx - (lay0.left.x + lay0.left.w + 2.0)).abs() <= 4.0;
        let on_right = in_y && (mx - (lay0.dock.x - 2.0)).abs() <= 4.0;
        let (on_left, on_right) = (on_left && app.layout_mode != 2, on_right && app.layout_mode != 2);
        if app.split_drag == 0 && ui.active == 0 && ui.popup.is_none() && ui.inp.l_pressed && (on_left || on_right) {
            app.split_drag = if on_left { 1 } else { 2 };
            ui.inp.l_pressed = false;
        }
        if app.split_drag != 0 {
            if ui.inp.l_down {
                match app.split_drag {
                    1 => app.left_w = Some(mx - lay0.left.x - 2.0),
                    _ => app.dock_w = Some(w - 2.0 - mx - 2.0),
                }
                ui.inp.l_pressed = false;
            } else {
                app.split_drag = 0;
            }
        }
        if app.split_drag != 0 || on_left || on_right {
            let x = if app.split_drag == 1 || (app.split_drag == 0 && on_left) { lay0.left.x + lay0.left.w + 2.0 } else { lay0.dock.x - 2.0 };
            draw_rectangle(x - 1.5, lay0.view.y, 3.0, lay0.view.h, C_ACCENT);
        }
    }
    let mut lay = layout(w, h, app.left_w, app.dock_w);
    // Window > Layout > Full screen no bars: the viewport takes the whole window
    let bars = app.layout_mode != 2;
    if !bars {
        lay.view = Rect::new(2.0, 26.0, w - 4.0, h - 28.0);
    }
    // Window properties > Layout (picture 65): the main view and its extra fixed views
    let (main_view, mut panes) = winprops::layout_panes(app.wp("Viewport:Layout", 0.0) as usize, lay.view);
    // each extra view's own choice (picture 81: chosen from the list in its corner)
    for (k, p) in panes.iter_mut().enumerate() {
        if let Some(v) = app.winp.get(&format!("Viewport:Pane{}", k)) {
            p.1 = (*v as usize).min(6);
        }
    }
    lay.view = main_view;
    app.viewport = lay.view;

    if app.dirty {
        app.regenerate();
    }
    app.render_preview();
    // TM_PREVIEW_PNG=<file>: the material preview saved as a picture after a few frames (picture
    // 78, for checking; the Materials tab must be shown, TM_TAB=1)
    {
        static FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if let Ok(path) = std::env::var("TM_PREVIEW_PNG") {
            let n = FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if n == 30 {
                if let Some(rt) = &app.preview_rt {
                    let img = rt.texture.get_texture_data();
                    let (w, h) = (img.width as usize, img.height as usize);
                    let mut out = vec![0u8; w * h * 4];
                    for y in 0..h {
                        out[y * w * 4..(y + 1) * w * 4].copy_from_slice(&img.bytes[(h - 1 - y) * w * 4..(h - y) * w * 4]);
                    }
                    let _ = image::save_buffer(path, &out, w as u32, h as u32, image::ColorType::Rgba8);
                }
            }
        }
    }    app.render_mesh_preview();
    app.render_camera_preview();
    // the Asset Browser's pictures, one per frame (picture 107)
    app.render_asset_previews();
    // TM_EXPORT=1: the Export tab shown; TM_EXPORT_DIR=<folder>: tree.fbx, tree.obj and tree.xml
    // written there once the tree is built, with log.txt (picture 68, for checking)
    {
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !DONE.load(std::sync::atomic::Ordering::Relaxed) && app.geo.is_some() {
            DONE.store(true, std::sync::atomic::Ordering::Relaxed);
            if std::env::var("TM_EXPORT").as_deref() == Ok("1") {
                app.export_tab = true;
            }
            if let Ok(dir) = std::env::var("TM_EXPORT_DIR") {
                let mut o = app.export_opts.clone();
                let mut log = String::new();
                for (k, ext) in ["fbx", "obj", "xml"].iter().enumerate() {
                    o.file_type = k;
                    o.group_by = 0;
                    let r = app.write_export(&std::path::Path::new(&dir).join(format!("tree.{}", ext)), &o);
                    log.push_str(&format!("export {}: {:?}\n", ext, r));
                }
                let _ = std::fs::write(std::path::Path::new(&dir).join("log.txt"), log);
            }
        }
    }

    clear_background(C_BG);
    // 3D viewport first: background in UI units, scene in physical pixels
    let gl = unsafe { get_internal_gl() };
    gl.quad_gl.push_model_matrix(Mat4::from_scale(vec3(f, f, 1.0)));
    // a looked-through custom camera sets the view (picture 50)
    app.update_camera_view();
    // Export material: the next picture, rendered off screen
    app.run_material_export();
    app.draw_viewport_bg(lay.view);
    let gl = unsafe { get_internal_gl() };
    gl.quad_gl.pop_model_matrix();
    app.draw_viewport_3d(lay.view, scale, screen_height() * dpi);
    // Selection > Outline: the ring around the selected generator (picture 30)
    app.draw_selection_outline(lay.view, f);
    // Window properties > Layout's extra views, drawn like the main view (picture 83)
    app.draw_panes_3d(&panes, scale, screen_height() * dpi, f);

    let gl = unsafe { get_internal_gl() };
    gl.quad_gl.push_model_matrix(Mat4::from_scale(vec3(f, f, 1.0)));
    app.draw_panes_overlay(ui, &panes);

    let quit = menu_bar(app, ui, w);
    // the scene tabs in the menu bar row, from the viewport's left edge (picture 110)
    {
        let x0 = if bars { lay.view.x.max(330.0) } else { 330.0 };
        app.draw_scene_tabs(ui, x0, w - 8.0);
    }
    if bars {
        // a picked container shows only its transforms (picture 110)
        if app.selected_container().is_some() {
            app.draw_container_panel(ui, lay.left);
        } else {
            props::draw_panel(app, ui, lay.left);
        }
        // a linked generator's note and Make local (picture 107)
        app.draw_link_banner(ui, lay.left);
        // a double-click on a container opens its tab (picture 110)
        app.container_graph_input(ui);
        app.gen_body = Rect::new(0.0, 0.0, 0.0, 0.0);
        app.draw_dock(ui, lay.dock);
        app.draw_link_badges();
        app.draw_container_marks(ui);
    }
    // a Render photo hides the viewport's own controls for its picture
    if !app.shot_queue.first().map_or(false, |s| s.2) {
        app.draw_viewport_overlay(ui, lay.view);
    }
    // Node and Freehand modes take viewport clicks first (picture 24)
    if app.edit_mode_input(ui, lay.view) {
        ui.inp.l_pressed = false;
        ui.inp.l_down = false;
    }
    app.draw_edit_overlay();
    // (a click that started in an extra view is theirs to finish, picture 84)
    if !winprops::pane_active() {
        app.viewport_pick(ui, lay.view);
    }
    // the extra views take the mouse first when it's over them (picture 82)
    if !app.pane_input(ui, &panes) {
        app.viewport_input(ui, lay.view);
    }
    keyboard(app, ui);
    if let Some(real) = dialog_input {
        ui.inp = real;
    }
    app.draw_mesh_dialog(ui);
    app.draw_cutout_window(ui);
    app.draw_prefs_window(ui);
    app.draw_curve_window(ui);
    app.draw_variance_window(ui);
    // the Asset Browser and Save as Asset (picture 107)
    app.draw_asset_browser(ui);
    app.draw_save_asset(ui);
    // Edit Map (picture 74), then the colour wheel a swatch opened, over everything
    app.draw_map_edit(ui);
    colorwheel::draw_open(ui, &mut app.prefs.recent_colors);
    app.draw_welcome(ui);
    app.draw_about(ui);
    // File > Export material (F10; picture 53)
    app.draw_material_export(ui);
    // undo history: keep the state after each finished edit (outside the modal windows)
    let idle = !ui.inp.l_down && app.node_drag.is_none() && ui.active == 0 && app.cutout.is_none() && app.mesh_dialog.is_none() && app.mat_dialog.is_none() && !app.prefs_open && app.curve_drag.is_none() && !app.var_cohesion_drag && app.welcome.is_none();
    // linked generators keep their library settings (picture 107)
    app.enforce_links();
    app.undo_track(idle);
    // TM_ICONS=1: every node icon large, for checking pictures (picture 66)
    if std::env::var("TM_ICONS").as_deref() == Ok("1") {
        use nodeicons::NodeIcon as I;
        draw_rectangle(20.0, 120.0, 1160.0, 150.0, Color::new(0.4, 0.4, 0.42, 1.0));
        // picture 113: the generators' icons on their colours
        let icons = [I::Tree, I::Branch, I::Leaf, I::Frond, I::Cap, I::Decor, I::Spine, I::Gash, I::Cavity, I::Lump];
        let cols: Vec<Color> = icons.iter().map(|ic| nodeicons::icon_color(*ic).unwrap_or(match ic { I::Tree => app.prefs.color("node_tree"), I::Leaf => app.prefs.color("node_leaf"), _ => app.prefs.color("node_branch") })).collect();
        for (k, ic) in icons.iter().enumerate() {
            let (cx, cy) = (80.0 + k as f32 * 112.0, 195.0);
            draw_circle(cx, cy, 50.0, Color::new(0.04, 0.04, 0.05, 1.0));
            draw_circle(cx, cy, 40.0, cols[k]);
            nodeicons::draw(*ic, cx, cy, 40.0, cols[k], 1.0);
        }
    }
    ui.end();

    let gl = unsafe { get_internal_gl() };
    gl.quad_gl.pop_model_matrix();
    !quit
}

// ------------------------------------------------------------------ self-test

struct SelfTest {
    path: String,
    frame: usize,
    steps: Vec<(String, bool, String)>,
    snap: HashMap<String, f32>,
    phase: usize,
    wait: usize,
    hud: Option<(bool, String)>,
}

fn center(r: &Rect) -> (f32, f32) {
    (r.x + r.w * 0.5, r.y + r.h * 0.5)
}

impl SelfTest {
    /// Produce scripted input for this frame from the previous frame's widget rectangles.
    fn input(&mut self, app: &mut App, rects: &HashMap<String, Rect>, texts: &[String]) -> (Inp, bool) {
        self.frame += 1;
        let mut i = Inp::default();
        let vp = app.viewport;
        let (vx, vy) = (vp.x + vp.w * 0.5, vp.y + vp.h * 0.5);
        i.mx = vx;
        i.my = vy;
        if self.wait > 0 {
            self.wait -= 1;
            return (i, false);
        }
        let click = |i: &mut Inp, r: Option<&Rect>| -> bool {
            if let Some(r) = r {
                let (x, y) = center(r);
                i.mx = x;
                i.my = y;
                i.l_pressed = true;
                i.l_down = true;
                true
            } else {
                false
            }
        };
        match self.phase {
            0 => {
                self.snap.insert("yaw".into(), app.cam.yaw);
                self.snap.insert("dist".into(), app.cam.dist);
                i.l_pressed = true;
                i.l_down = true;
                self.phase = 1;
            }
            1..=20 => {
                i.mx = vx + self.phase as f32 * 6.0;
                i.my = vy + self.phase as f32 * 1.5;
                i.l_down = true;
                self.phase += 1;
            }
            21 => {
                i.mx = vx + 126.0;
                i.l_released = true;
                self.phase += 1;
            }
            22..=24 => {
                i.wheel = 1.0;
                self.phase += 1;
            }
            25 => {
                let dyaw = (app.cam.yaw - self.snap["yaw"]).to_degrees().abs();
                let dd = self.snap["dist"] - app.cam.dist;
                let ok = dyaw > 5.0 && dd > 0.5;
                self.steps.push(("move".into(), ok, format!("camera orbited {:.0} degrees and zoomed in {:.1} units with scripted mouse drag and wheel", dyaw, dd)));
                self.phase += 1;
            }
            // ----- act: select Branch node, drag its Frequency slider, add a Leaf, toggle ortho
            26 => {
                self.snap.insert("spines".into(), app.geo_stats.2 as f32);
                self.snap.insert("nodes".into(), app.nodes.len() as f32);
                if !click(&mut i, rects.get("node:Branch")) {
                    self.steps.push(("act".into(), false, "Branch node not found in the graph".into()));
                    self.phase = 40;
                } else {
                    self.phase += 1;
                    self.wait = 2;
                }
            }
            27 => {
                let ok = matches!(app.sel, Sel::Node(id) if app.node(id).map(|n| n.kind == Kind::Branch).unwrap_or(false));
                self.snap.insert("sel_ok".into(), if ok { 1.0 } else { 0.0 });
                let key = rects.keys().find(|k| k.starts_with("sl:n") && (k.ends_with(".frequency") || k.ends_with(".Generation_Frequency"))).cloned();
                // press on the spinner dial (picture 32), then drag it to the right
                if let Some(r) = key.and_then(|k| rects.get(&k).cloned()) {
                    i.mx = r.x + 20.0;
                    i.my = r.y + r.h * 0.5;
                    i.l_pressed = true;
                    i.l_down = true;
                    self.snap.insert("dial_x".into(), i.mx);
                    self.snap.insert("dial_y".into(), i.my);
                }
                self.phase += 1;
            }
            28 => {
                if !self.snap.contains_key("dragged") {
                    i.mx = self.snap.get("dial_x").copied().unwrap_or(0.0) + 90.0;
                    i.my = self.snap.get("dial_y").copied().unwrap_or(0.0);
                    i.l_down = true;
                    self.snap.insert("dragged".into(), 1.0);
                } else {
                    i.l_released = true;
                    self.phase += 1;
                    self.wait = 2;
                }
            }
            29 => {
                click(&mut i, rects.get("btn:gen.add"));
                self.phase += 1;
                self.wait = 1;
            }
            30 => {
                click(&mut i, rects.get("pop:Leaf Mesh"));
                self.phase += 1;
                self.wait = 2;
            }
            31 => {
                // Orthographic now sits in the view menu below the toolbar: open it, then pick it
                if let Some(r) = rects.get("pop:Orthographic") {
                    click(&mut i, Some(r));
                    self.phase += 1;
                    self.wait = 2;
                } else {
                    click(&mut i, rects.get("btn:vp.view"));
                    self.wait = 2;
                }
            }
            32 => {
                let sel_ok = self.snap["sel_ok"] > 0.5;
                let sp0 = self.snap["spines"] as usize;
                let sp1 = app.geo_stats.2;
                let n0 = self.snap["nodes"] as usize;
                let n1 = app.nodes.len();
                let ok = sel_ok && sp1 != sp0 && n1 == n0 + 1 && app.cam.ortho && app.geo_stats.3 > 0;
                self.steps.push((
                    "act".into(),
                    ok,
                    format!(
                        "clicked Branch node (selected: {}), dragged Frequency: branches {} -> {}; Add > Leaf: nodes {} -> {}; orthographic view: {}; {} leaves, {} triangles generated",
                        sel_ok, sp0, sp1, n0, n1, app.cam.ortho, app.geo_stats.3, app.geo_stats.0
                    ),
                ));
                click(&mut i, rects.get("tab:Materials"));
                self.phase += 1;
                self.wait = 3;
            }
            33 => {
                let mat_ok = ["cmb:mat.pick", "matpreview", "matslot:Color", "mattab:Settings", "mattab:Meshes", "btn:mat.addremove"].iter().all(|k| rects.contains_key(*k));
                self.snap.insert("mat_ok".into(), if mat_ok { 1.0 } else { 0.0 });
                click(&mut i, rects.get("matpreview"));
                self.phase += 1;
                self.wait = 2;
            }
            34 => {
                let leaf_props = texts.iter().any(|t| t == "Alpha cutoff");
                self.snap.insert("matprops".into(), if leaf_props { 1.0 } else { 0.0 });
                click(&mut i, rects.get("tab:Meshes"));
                self.phase += 1;
                self.wait = 3;
            }
            35 => {
                let mesh_ok = rects.contains_key("meshcanvas");
                let props_ok = rects.keys().any(|k| k.starts_with("hdr:"));
                let groups = texts.iter().any(|t| t == "Properties");
                let stats = texts.iter().any(|t| t.starts_with("Triangles:"));
                let tabs = ["tab:Generation", "tab:Materials", "tab:Meshes"].iter().all(|k| rects.contains_key(*k));
                let ok = mesh_ok && props_ok && groups && stats && tabs && self.snap["mat_ok"] > 0.5 && self.snap["matprops"] > 0.5;
                self.hud = Some((
                    ok,
                    format!(
                        "properties panel with header: {}, triangle/leaf statistics: {}, tabs Generation/Materials/Meshes: {}, material picker, preview, Settings/Meshes tabs and texture slots: {}, material properties shown on click: {}, mesh cutout editor: {}",
                        props_ok, stats, tabs, self.snap["mat_ok"] > 0.5, self.snap["matprops"] > 0.5, mesh_ok
                    ),
                ));
                self.snap.insert("meshes0".into(), app.meshes.len() as f32);
                // open the Meshes dialog with the +/- button
                click(&mut i, rects.get("btn:mesh.addremove"));
                self.phase = 36;
                self.wait = 2;
            }
            36 => {
                self.snap.insert("dlg_open".into(), if rects.contains_key("dlg:Meshes") { 1.0 } else { 0.0 });
                click(&mut i, rects.get("btn:dlg.addnew"));
                self.phase = 37;
                self.wait = 2;
            }
            37 => {
                click(&mut i, rects.get("btn:dlg.duplicate"));
                self.phase = 38;
                self.wait = 2;
            }
            38 => {
                // double-click the duplicate's name to rename it
                if click(&mut i, rects.get("dlg.row:Mesh Copy")) {
                    i.l_double = true;
                }
                self.phase = 39;
                self.wait = 2;
            }
            39 => {
                // the editor starts with the whole name selected (picture 48): typing replaces it
                self.phase = 41;
                self.wait = 0;
                self.snap.insert("backspaces".into(), 0.0);
            }
            41 => {
                let left = self.snap["backspaces"];
                if left > 0.0 {
                    i.keys.push(KeyCode::Backspace);
                    self.snap.insert("backspaces".into(), left - 1.0);
                } else {
                    i.chars = "Twig".chars().collect();
                    self.phase = 42;
                }
            }
            42 => {
                i.keys.push(KeyCode::Enter);
                self.phase = 43;
                self.wait = 2;
            }
            43 => {
                click(&mut i, rects.get("btn:dlg.up"));
                self.phase = 44;
                self.wait = 2;
            }
            44 => {
                click(&mut i, rects.get("btn:dlg.ok"));
                self.phase = 45;
                self.wait = 3;
            }
            45 => {
                let names: Vec<String> = app.meshes.iter().map(|m| m.name.clone()).collect();
                let n0 = self.snap["meshes0"] as usize;
                let dlg_ok = self.snap["dlg_open"] > 0.5
                    && app.mesh_dialog.is_none()
                    && names.len() == n0 + 2
                    && names.get(n0).map(|s| s == "Twig").unwrap_or(false)
                    && names.get(n0 + 1).map(|s| s == "Mesh").unwrap_or(false)
                    // a mesh made with Add new starts empty (no levels, blank preview)
                    && meshio::processed_geom(&app.meshes, n0 + 1, 0).is_none();
                let (ok, detail) = self.hud.take().unwrap_or((false, String::new()));
                self.steps.push((
                    "hud".into(),
                    ok && dlg_ok,
                    format!(
                        "{}, Meshes dialog from +/-: opened {}, Add new + Duplicate + rename by double-click + move up + OK gave {:?}, new mesh empty: {}",
                        detail,
                        self.snap["dlg_open"] > 0.5,
                        names,
                        meshio::processed_geom(&app.meshes, self.snap["meshes0"] as usize + 1, 0).is_none()
                    ),
                ));
                self.phase = 40;
            }
            _ => {
                return (i, true);
            }
        }
        (i, false)
    }

    fn write(&self) {
        let mut s = String::from("{\"version\": 1, \"steps\": [");
        for (k, (name, ok, detail)) in self.steps.iter().enumerate() {
            if k > 0 {
                s.push_str(", ");
            }
            s.push_str(&format!("{{\"step\": \"{}\", \"passed\": {}, \"detail\": \"{}\"}}", name, ok, detail.replace('"', "'")));
        }
        s.push_str("]}\n");
        let _ = std::fs::write(&self.path, s);
    }
}

fn save_screenshot(path: &str) {
    save_region(path, None);
}

/// Save the screen (or `region`: a rectangle in UI units and the window's width in UI units)
/// as a PNG.
fn save_region(path: &str, region: Option<(Rect, f32)>) -> bool {
    let img = get_screen_data();
    let w = img.width as usize;
    let h = img.height as usize;
    let r = match region {
        Some((r, ui_w)) => {
            let k = w as f32 / ui_w.max(1.0);
            Rect::new(r.x * k, r.y * k, r.w * k, r.h * k)
        }
        None => Rect::new(0.0, 0.0, w as f32, h as f32),
    };
    let x0 = (r.x.max(0.0) as usize).min(w.saturating_sub(1));
    let y0 = (r.y.max(0.0) as usize).min(h.saturating_sub(1));
    let rw = (r.w as usize).clamp(1, w - x0);
    let rh = (r.h as usize).clamp(1, h - y0);
    let mut out = vec![0u8; rw * rh * 4];
    for y in 0..rh {
        // the screen data runs bottom-up
        let sy = h - 1 - (y0 + y);
        let src = &img.bytes[(sy * w + x0) * 4..(sy * w + x0 + rw) * 4];
        out[y * rw * 4..(y + 1) * rw * 4].copy_from_slice(src);
    }
    for p in out.chunks_mut(4) {
        p[3] = 255;
    }
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    image::save_buffer(path, &out, rw as u32, rh as u32, image::ColorType::Rgba8).is_ok()
}

/// TM_MESHGEN=<log> (picture 125, for checking): Add > Photogrammetry > Mesh in an empty scene
/// (a cube at the origin), then with TM_MESHGEN_FILE=<mesh file> that mesh chosen in its place;
/// the log has each one's bounds.
fn placed_mesh_test(app: &mut app::App, frame: usize) {
    // TM_MESHDIAG=<log> (picture 127, for checking an opened tree): each placed mesh generator's
    // mesh, its processed geometry and what the tree drew
    if let Ok(out) = std::env::var("TM_MESHDIAG") {
        if frame == 20 {
            let mut s = String::new();
            for n in app.nodes.iter().filter(|n| stpanel::is_mesh_gen(&n.p)) {
                let k = n.p.leaf_mesh;
                let m = if k >= 1 { app.meshes.get(k - 1) } else { None };
                let g = if k >= 1 { meshio::processed_geom(&app.meshes, k - 1, 0) } else { None };
                let gb = g.as_ref().map(|g| g.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p))));
                s.push_str(&format!(
                    "{}: leaf mesh {} ({:?}), material {} ; lods {:?}; processed {:?} verts / {:?} tris, bounds {:?}; scale {:?} actual {:?}\n",
                    n.name,
                    k,
                    m.map(|m| m.name.clone()),
                    n.p.leaf_material,
                    m.map(|m| m.lods.iter().map(|l| (l.file.clone(), l.geom.as_ref().map(|g| g.pos.len()), l.outline.len())).collect::<Vec<_>>()),
                    g.as_ref().map(|g| g.pos.len()),
                    g.as_ref().map(|g| g.tris()),
                    gb,
                    n.p.extra.get("Mesh:Scale"),
                    n.p.extra.get("Mesh:Use actual size")
                ));
            }
            s.push_str(&format!("tree: {:?}\n", app.geo.as_ref().map(|g| (g.bmin, g.bmax, g.tris))));
            // choose each mesh in turn, as the panel's Mesh list does
            for k in 1..=app.meshes.len() {
                let m = &app.meshes[k - 1];
                let raw: Vec<_> = m.lods.iter().map(|l| (l.file.clone(), l.geom.as_ref().map(|g| g.pos.len()), l.outline.len())).collect();
                let name = m.name.clone();
                let g = meshio::processed_geom(&app.meshes, k - 1, 0).map(|g| (g.pos.len(), g.tris(), g.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p)))));
                if let Some(n) = app.nodes.iter_mut().find(|n| stpanel::is_mesh_gen(&n.p)) {
                    n.p.leaf_mesh = k;
                }
                app.dirty = true;
                app.regenerate();
                s.push_str(&format!("mesh {} {:?}: lods {:?}; processed {:?}; tree drew {:?}\n", k, name, raw, g, app.geo.as_ref().map(|g| (g.bmin, g.bmax, g.tris))));
            }
            // for the picture: the last mesh shown, framed, with the generator's Material tab
            app.frame_tree();
            if let Some(id) = app.nodes.iter().find(|n| stpanel::is_mesh_gen(&n.p)).map(|n| n.id) {
                app.select(app::Sel::Node(id));
                app.prop_tab_leaf = std::env::var("TM_MESHDIAG_TAB").ok().and_then(|t| t.parse().ok()).unwrap_or(4);
            }
            let _ = std::fs::write(&out, s);
        }
    }
    let Ok(out) = std::env::var("TM_MESHGEN") else { return };
    let log = |s: &str| {
        let old = std::fs::read_to_string(&out).unwrap_or_default();
        let _ = std::fs::write(&out, format!("{}{}\n", old, s));
    };
    let bounds = |app: &app::App| app.geo.as_ref().map(|g| (g.bmin, g.bmax, g.tris));
    match frame {
        8 => {
            if let Some(list) = templates::make(&["Photogrammetry".to_string(), "Mesh".to_string()]) {
                app.build_template(list);
            }
            app.regenerate();
            let n = app.nodes.iter().find(|n| n.name.starts_with("Mesh")).map(|n| (n.parent == Some(app.root_id()), n.p.leaf_mesh, n.p.extra.get("Mesh:Placed").copied()));
            log(&format!("added: on the Tree / leaf mesh / placed {:?}; bounds {:?}", n, bounds(app)));
            app.frame_tree();
        }
        20 => {
            let Ok(file) = std::env::var("TM_MESHGEN_FILE") else { return };
            match meshimport::load_mesh(&file) {
                Ok(g) => {
                    let mut m = model::LeafMesh::card("Scan");
                    m.lods[0] = model::MeshLod { file: file.clone(), outline: vec![], geom: Some(g), ..Default::default() };
                    m.embedded = false;
                    app.meshes.push(m);
                    let k = app.meshes.len();
                    if let Some(n) = app.nodes.iter_mut().find(|n| n.name.starts_with("Mesh")) {
                        n.p.leaf_mesh = k;
                    }
                    app.dirty = true;
                    app.regenerate();
                    log(&format!("mesh chosen ({}): bounds {:?}", file, bounds(app)));
                    app.frame_tree();
                }
                Err(e) => log(&format!("couldn't read {}: {}", file, e)),
            }
        }
        // TM_MESHGEN_VIEW: "props" selects the Mesh generator (its panel and graph icon),
        // "meshes" / "wire" open the Meshes tab's preview (wire: Wireframe), for the picture
        30 => {
            let view = std::env::var("TM_MESHGEN_VIEW").unwrap_or_default();
            if view == "props" {
                if let Some(id) = app.nodes.iter().find(|n| n.name.starts_with("Mesh")).map(|n| n.id) {
                    app.select(app::Sel::Node(id));
                    app.prop_tab_leaf = 2;
                }
            } else if (view == "meshes" || view == "wire") && !app.meshes.is_empty() {
                app.tab = 2;
                app.select(app::Sel::Mesh(app.meshes.len() - 1));
                app.mesh_view = if view == "wire" { 3 } else { 0 };
            }
            let gen = app.nodes.iter().find(|n| n.name.starts_with("Mesh")).map(|n| (format!("{:?}", nodeicons::icon_for(n)), stpanel::is_mesh_gen(&n.p)));
            log(&format!("view {}: icon / mesh generator {:?}", view, gen));
        }
        _ => {}
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut shot: Option<String> = None;
    let mut test: Option<String> = None;
    let mut k = 1;
    while k < args.len() {
        if args[k] == "--screenshot" && k + 1 < args.len() {
            shot = Some(args[k + 1].clone());
            k += 1;
        } else if args[k] == "--self-test" && k + 1 < args.len() {
            test = Some(args[k + 1].clone());
            k += 1;
        }
        k += 1;
    }
    let font = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/InterVariable.ttf")).ok();
    let mut ui = Ui::new(font);
    let mut app = App::new();
    // the program starts empty; the self-test (and TM_DEMO=1 / TM_EXTRAS=1 screenshots) start
    // from a small demo tree
    if test.is_some() || std::env::var("TM_DEMO").as_deref() == Ok("1") || std::env::var("TM_EXTRAS").as_deref() == Ok("1") {
        app.load_demo();
    }
    // TM_OPEN=<tree file>, TM_HIDE=<generator name>: open a tree and hide one generator (picture 93)
    if let Ok(path) = std::env::var("TM_OPEN") {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let _ = treefile::read(&mut app, &text);
            app.dirty = true;
        }
    }
    // TM_GRAPHDEMO=1: a group around the first two generators and a re-director on the last one's
    // wire (picture 94 pictures)
    if std::env::var("TM_GRAPHDEMO").as_deref() == Ok("1") {
        let ids: Vec<(u32, Vec2)> = app.nodes.iter().filter(|n| n.kind != model::Kind::Tree).map(|n| (n.id, n.pos)).collect();
        if ids.len() >= 2 {
            let (a, b) = (ids[0].1, ids[1].1);
            app.groups.push(app::NodeGroup { name: "Trunk and branches".into(), comment: "the main frame".into(), color: [1.0, 1.0, 1.0, 0.5], min: a.min(b) - vec2(60.0, 80.0), max: a.max(b) + vec2(170.0, 40.0) });
        }
        if let (Some(last), Some(p)) = (ids.last(), ids.last().and_then(|l| app.node(l.0)).and_then(|n| n.parent).and_then(|pid| app.node(pid))) {
            app.reroutes.insert(last.0, (last.1 + p.pos) * 0.5 + vec2(90.0, 0.0));
        }
    }
    // TM_MESHVIEW=<0..3>: the mesh preview's look (picture 98 pictures)
    if let Some(v) = std::env::var("TM_MESHVIEW").ok().and_then(|s| s.parse::<u8>().ok()) {
        app.mesh_view = v.min(3);
    }
    if let Ok(name) = std::env::var("TM_HIDE") {
        if let Some(n) = app.nodes.iter_mut().find(|n| n.name == name) {
            n.hidden = true;
            app.dirty = true;
        }
    }
    // optional start state for checking pictures: TM_TAB=0..2, TM_SEL=node name | mat:N | mesh:N
    // TM_TEXEL=<size 0..4>,<pattern 0..3>: the texel density view on (picture 75)
    if let Ok(v) = std::env::var("TM_TEXEL") {
        let n: Vec<usize> = v.split(',').filter_map(|s| s.parse().ok()).collect();
        texel::set_choice(n.first().copied().unwrap_or(2), n.get(1).copied().unwrap_or(1));
        texel::set_on(true);
    }
    // TM_MAPEDIT=<slot>: Edit Map open on material 0's slot (picture 74)
    if let Some(s) = std::env::var("TM_MAPEDIT").ok().and_then(|s| s.parse::<usize>().ok()) {
        app.open_map_edit(0, s.min(9));
    }
    // TM_PP2=1: the PivotPainter2 panel open (for pictures)
    if std::env::var("TM_PP2").as_deref() == Ok("1") {
        app.pp2_open = true;
    }
    // TM_MODEBAR=0..3: where the mode buttons sit (picture 69)
    if let Some(k) = std::env::var("TM_MODEBAR").ok().and_then(|s| s.parse::<usize>().ok()) {
        app.prefs.mode_bar = k.min(3);
    }
    if let Ok(t) = std::env::var("TM_TAB") {
        app.tab = t.parse().unwrap_or(0).min(2);
    }
    if let Ok(s) = std::env::var("TM_SEL") {
        // TM_SEL=light: the light's settings in Properties; TM_HELP=1 opens the tips card (picture 43)
        if s == "light" {
            app.select(Sel::Light);
        }
        // TM_SEL=matexport: the Export material window open (picture 53); with
        // TM_MATEXPORT_DIR=<folder> its pictures (512 px) are rendered there at once
        if s == "matexport" {
            app.open_material_export();
            // TM_MATEXPORT_CAM=1: render from a camera added where the view is (picture 55)
            if std::env::var("TM_MATEXPORT_CAM").as_deref() == Ok("1") {
                app.add_camera();
                let name = app.cameras.last().map(|c| c.name.clone()).unwrap_or_default();
                if let Some(d) = app.mat_export.as_mut() {
                    d.camera = name;
                }
                app.cam.yaw += 1.0;
            }
            if let Ok(dir) = std::env::var("TM_MATEXPORT_DIR") {
                app.test_material_export(std::path::PathBuf::from(dir), 512);
            }
        }
        // TM_SEL=camera: a custom camera added where the view is and selected (picture 50);
        // TM_SEL=camlook: also looked through
        if s == "camera" || s == "camlook" {
            app.add_camera();
            if let Some(c) = app.cameras.last_mut() {
                // moved aside so its icon shows in the view
                c.dof = true;
            }
            // the view steps back and turns so the new camera's icon shows
            if s == "camera" {
                if let Some(c) = app.cameras.last_mut() {
                    c.focus_dist = c.dist * 0.8;
                    app.cam.target = (c.pos + app.cam.target) * 0.5;
                }
                app.cam.yaw += 1.3;
                app.cam.dist *= 1.3;
            }
            if s == "camlook" {
                app.look_through(Some(app.cameras.len() - 1));
            }
        }
        // TM_SEL=window: Window properties (picture 49); TM_SAFEFRAME=1 shows the safe frame
        if s == "window" {
            app.select(Sel::Window);
            // TM_LAYOUT=0..3: Window properties > Layout (picture 65)
            if let Some(l) = std::env::var("TM_LAYOUT").ok().and_then(|s| s.parse::<f64>().ok()) {
                app.winp.insert("Viewport:Layout".into(), l);
            }
            // TM_PANE0=<view>: the first extra view's type (picture 81)
            if let Some(v) = std::env::var("TM_PANE0").ok().and_then(|s| s.parse::<f64>().ok()) {
                app.winp.insert("Viewport:Pane0".into(), v);
            }
            // TM_CAMLOOK=1: a custom camera added in front of the tree and looked through by the
            // main view, so the extra views show it as a model (picture 83)
            // (3: not looked through, and selected, so its handles show; picture 84)
            if matches!(std::env::var("TM_CAMLOOK").as_deref(), Ok("1") | Ok("2") | Ok("3")) {
                app.cam.yaw += 0.9;
                app.add_camera();
                app.cam.yaw -= 0.9;
                let n = app.cameras.len() - 1;
                app.cameras[n].icon_size = 2.5;
                // beside the tree, in sight of every view
                app.cameras[n].pos = vec3(12.0, 6.0, 10.0);
                let mode = std::env::var("TM_CAMLOOK").unwrap_or_default();
                if mode == "1" {
                    app.look_through(Some(n));
                }
                app.select(if mode == "3" { Sel::Camera(n) } else { Sel::Window });
            }
            if std::env::var("TM_SAFEFRAME").as_deref() == Ok("1") {
                app.winp.insert("Screenshot Safe Frame:Show".into(), 1.0);
                app.winp.insert("Screenshot Safe Frame:Width".into(), 1920.0);
                app.winp.insert("Screenshot Safe Frame:Height".into(), 1080.0);
            }
        }
        if std::env::var("TM_HELP").as_deref() == Ok("1") {
            app.help_open = true;
        }
        if let Some(n) = s.strip_prefix("mat:") {
            app.select(Sel::Material(n.parse().unwrap_or(0)));
        } else if let Some(n) = s.strip_prefix("mesh:") {
            app.select(Sel::Mesh(n.parse().unwrap_or(0)));
        } else if let Some(id) = app.nodes.iter().find(|n| n.name == s).map(|n| n.id) {
            app.select(Sel::Node(id));
        }
        // TM_NODEPICK=<n>: Node mode with node n of the selected generator picked (picture 65)
        if let Some(k) = std::env::var("TM_NODEPICK").ok().and_then(|s| s.parse::<usize>().ok()) {
            if let Sel::Node(id) = app.sel {
                app.set_edit_mode(1);
                app.node_pick = Some((id, k));
            }
        }
    }
    // TM_WELD=<node name>: Welding on for that generator, with the spread of picture 57, and the
    // view close on the trunk (pictures)
    if let Ok(s) = std::env::var("TM_WELD") {
        if let Some(n) = app.nodes.iter_mut().find(|n| n.name == s) {
            for (k, v) in [("Skin:Welding:Enabled", 1.0), ("Skin:Welding:Spread:Amount", 0.27), ("Skin:Welding:Spread:Upper scale", 0.58), ("Skin:Welding:Spread:Lower scale", 0.4)] {
                n.p.extra.insert(k.into(), v);
            }
        }
        // TM_WELDNEAR=1: closer, on one joint (picture 58)
        let near = std::env::var("TM_WELDNEAR").as_deref() == Ok("1");
        app.cam.target = if near { vec3(0.0, 6.5, 0.0) } else { vec3(0.0, 9.0, 0.0) };
        app.cam.dist = if near { 9.0 } else { 22.0 };
        app.cam.pitch = 0.1;
        app.dirty = true;
    }
    // TM_SPINEONLY=<node name>: that generator's Skin:Type set to Spine only (pictures)
    if let Ok(s) = std::env::var("TM_SPINEONLY") {
        if let Some(n) = app.nodes.iter_mut().find(|n| n.name == s) {
            n.p.extra.insert("Skin:Type".into(), 3.0);
            // TM_SEGPROFILE=1: a falling Profile curve on Segments:Length:Absolute (more
            // segments at the base, picture 40)
            if std::env::var("TM_SEGPROFILE").as_deref() == Ok("1") {
                n.p.curves.insert("Segments:Length:Absolute|2".into(), model::Curve { pts: vec![vec2(0.0, 1.0), vec2(1.0, 0.0)], kinds: vec![] });
            }
            app.dirty = true;
        }
    }
    // TM_RADIALPROFILE=<node>: a Linear decay second curve on its Segments:Radial:Absolute;
    // TM_NODESTYLE=<n>: the Generation editor's node style; TM_PREFSPAGE=<n>: the Preferences page
    if let Ok(s) = std::env::var("TM_RADIALPROFILE") {
        if let Some(n) = app.nodes.iter_mut().find(|n| n.name == s) {
            n.p.curves.insert("Segments:Radial:Absolute|2".into(), editmodes::preset_curve(4));
            app.dirty = true;
        }
    }
    if let Some(k) = std::env::var("TM_NODESTYLE").ok().and_then(|s| s.parse::<usize>().ok()) {
        app.prefs.node_style = k.min(app::NODE_STYLES.len() - 1);
    }
    if let Some(k) = std::env::var("TM_PREFSPAGE").ok().and_then(|s| s.parse::<usize>().ok()) {
        app.prefs_page = k;
    }
    // TM_FHBEND=<node>: Freehand mode on that generator, bent 35 degrees (picture 46)
    if let Ok(s) = std::env::var("TM_FHBEND") {
        if let Some(n) = app.nodes.iter_mut().find(|n| n.name == s) {
            for (k, v) in [("Angle", 35.0), ("AxisX", 1.0), ("AxisY", 0.0), ("AxisZ", 0.0), ("Lower", 0.35), ("Upper", 0.8)] {
                n.p.extra.insert(format!("Freehand:{}", k), v);
            }
            // TM_FHKEPT=1: an earlier bend near the top, kept (picture 47)
            if std::env::var("TM_FHKEPT").as_deref() == Ok("1") {
                for (k, v) in [("Angle", 50.0), ("AxisX", 0.0), ("AxisY", 0.0), ("AxisZ", 1.0), ("Lower", 0.7), ("Upper", 0.95), ("Shape", 1.0)] {
                    n.p.extra.insert(format!("Freehand:Kept0:{}", k), v);
                }
                n.p.extra.insert("Freehand:KeptCount".into(), 1.0);
                n.p.extra.insert("Freehand:Lower".into(), 0.2);
                n.p.extra.insert("Freehand:Upper".into(), 0.45);
            }
            let id = n.id;
            app.select(Sel::Node(id));
            app.edit_mode = 2;
            app.dirty = true;
        }
    }
    // TM_THEMETAB=1: Themes > Node Editor (picture 44)
    if let Some(k) = std::env::var("TM_THEMETAB").ok().and_then(|s| s.parse::<usize>().ok()) {
        app.prefs_theme_tab = k.min(1);
    }
    if std::env::var("TM_PREFS").as_deref() == Ok("1") {
        app.prefs_open = true;
        app.prefs_pick = Some(0);
    }
    if std::env::var("TM_NEW").is_ok() {
        app.new_tree();
    }
    // TM_SHADING=0|1|2 (Studio, MatCap, Flat), TM_GIZMO=<style>, TM_SHADEMENU=1: for pictures
    if let Some(s) = std::env::var("TM_SHADING").ok().and_then(|s| s.parse::<u8>().ok()) {
        app.shading = s.min(2);
    }
    if let Some(g) = std::env::var("TM_GIZMO").ok().and_then(|s| s.parse::<usize>().ok()) {
        app.prefs.gizmo_style = g.min(prefs::GIZMO_STYLES.len() - 1);
    }
    if std::env::var("TM_SHADEMENU").as_deref() == Ok("1") {
        app.shading_open = true;
    }
    // TM_SELMODE=0|1|2 (Solid fill, Outline, Both), TM_SELMENU=1: for pictures
    if let Some(s) = std::env::var("TM_SELMODE").ok().and_then(|s| s.parse::<usize>().ok()) {
        app.prefs.sel_mode = s.min(2);
    }
    if std::env::var("TM_SELMENU").as_deref() == Ok("1") {
        app.sel_open = true;
        // TM_WHEEL=1: with the colour wheel open on the fill colour
        if std::env::var("TM_WHEEL").as_deref() == Ok("1") {
            let c = app.prefs.sel_fill;
            app.wheel = Some(colorwheel::Wheel::new("sel.fill", vec2(560.0, 210.0), [c[0], c[1], c[2]]));
        }
    }
    // TM_CURVE=1: the curve editor open on the selected generator's Spine:Length:Absolute parent
    // curve, set to the Bell preset (for pictures)
    if std::env::var("TM_CURVE").as_deref() == Ok("1") {
        if let Sel::Node(id) = app.sel {
            let prop = "Spine:Length:Absolute".to_string();
            if let Some(n) = app.nodes.iter_mut().find(|n| n.id == id) {
                n.p.curves.insert(format!("{}|0", prop), editmodes::preset_curve(10));
            }
            app.curve_edit = Some((id, prop, 0));
            app.curve_pin = true;
            app.dirty = true;
        }
    }
    // TM_VAR=1: Variance Settings open for the selected generator's Spine:Shape:Gravity
    if std::env::var("TM_VAR").as_deref() == Ok("1") {
        if let Sel::Node(id) = app.sel {
            app.var_edit = Some((id, "Spine:Shape:Gravity".into(), Rect::new(300.0, 640.0, 26.0, 16.0)));
            app.var_just_opened = true;
        }
    }
    // TM_PTAB=<n>: the branch Properties tab to start on (5 = UV), for pictures
    if let Ok(t) = std::env::var("TM_PTAB") {
        app.prop_tab = t.parse().unwrap_or(0);
    }
    // TM_SUBTAB=<n>: the sub-tab inside the Skin tab (picture 61), for pictures
    if let Ok(t) = std::env::var("TM_SUBTAB") {
        app.prop_sub_tabs.insert("branch:Skin".into(), t.parse().unwrap_or(0));
    }
    if let Ok(t) = std::env::var("TM_MATTAB") {
        app.mat_subtab = t.parse().unwrap_or(0).min(1);
    }
    // TM_RENDER=<n>: start in render mode n (screenshots); TM_EXTRAS=1: bones, wind, a force
    if let Some(n) = std::env::var("TM_RENDER").ok().and_then(|s| s.parse::<f32>().ok()) {
        app.light.mode = n;
    }
    if std::env::var("TM_EXTRAS").as_deref() == Ok("1") {
        app.show_bones = true;
        app.season = 0.8;
        app.scene.push(model::SceneObj { kind: model::SceneKind::Sphere, name: "Sphere 1".into(), pos: vec3(0.0, 8.0, 0.0), dir: Vec3::Y, size: 3.0, length: 0.0 });
        app.scene.push(model::SceneObj { kind: model::SceneKind::Direction, name: "Direction 1".into(), pos: vec3(10.0, 12.0, 0.0), dir: vec3(-1.0, 0.0, 0.0), size: 0.6, length: 0.0 });
        app.dirty = true;
    }
    if std::env::var("TM_DIALOG").as_deref() == Ok("cut") {
        app.open_cutout_editor(0);
        // TM_CUTTOOL=move|rotate|scale: start with a card and a transform tool (screenshots)
        if let Ok(t) = std::env::var("TM_CUTTOOL") {
            if let Some(ed) = app.cutout.as_mut() {
                ed.test_transform_tool(&t);
            }
        }
    } else if std::env::var("TM_DIALOG").as_deref() == Ok("about") {
        app.about = Some(get_time());
    } else if std::env::var("TM_DIALOG").as_deref() == Ok("mat") {
        app.open_material_dialog(screen_width() / ui_factor(), screen_height() / ui_factor());
    } else if std::env::var("TM_DIALOG").is_ok() {
        app.open_mesh_dialog(screen_width() / ui_factor(), screen_height() / ui_factor());
    }
    let mut real = RealInput::new();
    let mut st = test.map(|p| SelfTest { path: p, frame: 0, steps: vec![], snap: HashMap::new(), phase: 0, wait: 20, hud: None });
    let mut frames = 0usize;
    // closing the window with unsaved changes asks to save first (not in scripted runs)
    let interactive = st.is_none() && shot.is_none();
    if interactive {
        prevent_quit();
    }
    // opens maximized unless it was last closed at a smaller size (picture 23)
    let mut maximized = !interactive || !app.prefs.window_max;
    // the welcome window over the loaded app (picture 37), and TreeCraft's Start-menu shortcut
    // with its icon. TM_SPLASH=1 with --screenshot: a picture of the welcome window.
    // (TM_NOWELCOME=1: no welcome window, for pictures of the viewport)
    if interactive && std::env::var("TM_NOWELCOME").is_err() {
        splash::ensure_start_menu_shortcut();
        app.welcome = Some(get_time());
    } else if shot.is_some() && std::env::var("TM_SPLASH").as_deref() == Ok("1") {
        app.welcome = Some(get_time() - 2.0);
    }
    loop {
        if !maximized {
            maximized = winstate::maximize();
        }
        if interactive && is_quit_requested() && app.confirm_discard_all() {
            winstate::remember(&mut app.prefs);
            app.keep_session();
            break;
        }
        // File > Export image sequence turns the camera for each picture
        if let Some((_, Some(yaw), _)) = app.shot_queue.first() {
            app.cam.yaw = *yaw;
        }
        let scale = ui_factor();
        let rects = ui.rects.clone();
        let texts = ui.texts.clone();
        let inp = match st.as_mut() {
            Some(t) => {
                let (i, done) = t.input(&mut app, &rects, &texts);
                if done || t.frame > 2000 {
                    t.write();
                    break;
                }
                i
            }
            None => real.read(scale),
        };
        if !frame(&mut app, &mut ui, inp) && (!interactive || app.confirm_discard_all()) {
            if interactive {
                winstate::remember(&mut app.prefs);
            app.keep_session();
            }
            break;
        }
        frames += 1;
        assets::test_hook(&mut app, frames);
        assets::deco_test(&mut app, frames);
        app.pick_test(frames);
        paint::paint_test(&mut app, frames);
        placed_mesh_test(&mut app, frames);
        if !app.shot_queue.is_empty() {
            let (path, _, _) = app.shot_queue.remove(0);
            if !path.as_os_str().is_empty() {
                let v = app.viewport;
                let ok = save_region(&path.display().to_string(), Some((v, screen_width() / scale)));
                app.set_status(&if ok { format!("Saved {}", path.display()) } else { format!("Couldn't save {}", path.display()) });
            }
        }
        if frames == 5 && std::env::var("TM_DEBUG").is_ok() {
            eprintln!("screen {}x{} dpi {} scale {}", screen_width(), screen_height(), screen_dpi_scale(), ui_scale());
        }
        if let Some(p) = &shot {
            if frames == 120 {
                save_screenshot(p);
                break;
            }
        }
        next_frame().await;
    }
}
