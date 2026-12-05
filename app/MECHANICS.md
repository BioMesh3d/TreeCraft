# TreeCraft – how it works and where the numbers come from

This is a tool, not a game: the "mechanics" are the generator rules and default values.
Sources: the original's node templates (gzip XML in `templates\combined\*.stt`), the Blank
tree template (`tree_templates\Games\Blank.spm`), the original's style sheet
(`app_data\style.css`) and its code (function 0x1403175a0 lists the generation modes).
Anything marked *estimated* was looked for and not found, and was chosen by eye.

## Window layout (from a picture of the original running, checks/original/start.png)
- Menu bar: File, Edit, View, Window, Help.
- Properties panel on the left: header with the selection's name and the Generator / Node / Freehand
  mode buttons (only Generator works in this version), then collapsible groups of properties.
- Viewport in the middle (perspective by default; Front/Back/Left/Right/Top/Bottom views are orthographic).
- Dock on the right with tabs Generation (node graph), Materials, Meshes, and a toolbar
  (Add, Actions, Randomize). The original also has a Displacements tab: not in this version.
- Colours: #292929 background, #3b3b3b panels, #474747/#4f4f4f buttons, #5875b9 accent, #da9747 highlight (style.css).
- Font: Inter (the original's own font, app_data\fonts).

## Generators (nodes)
| Node | Default | Source |
|---|---|---|
| Tree | Shape radius 10 | Blank.spm `Shape:Radius` |
| Trunk | Mode Absolute, number 1 | Trunk.stt `Generation:Mode=3`, `Absolute:Number=1` |
| Trunk | Length 25, start angle 0.5 (straight up), radius 1 | Trunk.stt `Spine:Length:Absolute`, `Spine:Orientation:Start angle`, `Skin:Radius:Absolute` |
| Trunk | Noise amount 0.35, turbulence 0.5 | Trunk.stt `Spine:Noise:Late:*` |
| Trunk | Tip radius 0.18, base flare 0.5, 14 × 10 segments | estimated |
| Branch | First 0.215, last 0.925 | Branch.stt `Generation:First/Last` |
| Branch | Length 40 % of parent (variance 0.13 → 0.33 relative) | Branch.stt `Spine:Length:+ % of parent` |
| Branch | Start angle 0.35 (variance 0.038 → 0.11 relative) | Branch.stt `Spine:Orientation:Start angle` |
| Branch | Radius 66 % of parent (variance 0.05 → 0.08 relative) | Branch.stt `Skin:Radius:+ % of parent` |
| Branch | Noise 0.7, turbulence 0.5 | Branch.stt `Spine:Noise:Late:*` |
| Branch | Interval count 4, spread 0.5; Balanced on, Offset 0, Sweep 1, Roll 0 | Branch.stt `Generation:Interval:*`, `Generation:Orientation:*` |
| Branch | Frequency 14, gravity 0.12, shorter-toward-end 0.55, tip radius 0.12 | estimated |
| Leaf | Size 1 in the template; 1.4 here, first 0 → 0.1, last 1 | Leaf.stt `Leaves:Size`, `Generation:First/Last` (size/first adjusted, estimated) |
| Leaf | Frequency 26, face sky 0.45, droop 0.15, fold 0.15, curl 0.1 | estimated |

Generation modes in the original (0x1403175a0): Classic, Proportional, Proportional steps, Absolute,
Absolute steps, Phyllotaxy, Interval, Bifurcation, Flood, Parent. This version has Classic
(count per parent), Absolute (exact count), Interval (spacing along the parent) and Phyllotaxy
(nodes with N children each).

## Placement rules read from the original's code (Ghidra pseudo-code)
Constants were read directly: 1.0 at 0x141f409b4, 0.5 at 0x141f407a8, 0.025 at 0x141f4040c,
10.0 at 0x141f40d74, 0.1 at 0x141f404b4, 0.25 at 0x141f405e0. Roll is measured in turns (1.0 = 360°).
Random numbers come from a 10000-entry table indexed by seeds that wrap at 9999 (0x141eb5fa0);
this build uses its own random generator instead (same kind of result, different exact trees).

- **Classic** (fn 0x140477e40, properties wired in fn 0x1404766f0):
  - count = whole part of Frequency (Style Absolute), or parent length × Frequency × 0.025
    (Style Relative). Fractions are dropped, not rounded.
  - each child sits at a random spot between First and Last, drawn from the frequency curve
    (fn 0x1402cad40; a flat curve gives evenly random spots).
  - roll (turns) = (Balanced ? i / n : random 0..1) + random(−Offset, +Offset) × 0.5, all × Sweep,
    then + Roll. With "Centered align" the rolls are shifted by −(max+min)/2.
- **Absolute** (fn 0x1404723f0): count = Number; roll = (i / n + random(−Jumble, +Jumble) × 0.5) × Sweep,
  centred on zero, then + Roll; positions random between First and Last.
- **Interval** (fn 0x14047b6f0): start at Last and step down to First by (10 / Frequency) length
  units; each node gets Count children 1/Count turn apart (½ turn when Count < 3), every node adds
  Spiral × 0.1 turns, Spread jitters children along the parent, Limit caps the node count.
- Switching to Interval converts Frequency: new = max(0, (int)(old + 0.5) − 1) or old × 0.9 (fn 0x1404799a0).
- Phyllotaxy here reuses the Interval walk with "Internode length" in units (the original's
  phyllotaxy routine wasn't read; estimated).

## Old-file conversion of spine settings (fn 0x140192780)
When the original opens an older tree file it maps the old spine settings onto the new ones:
- "Spine:Jink amount" -> Spine:Noise:Early:Amount; "Spine:Jink frequency" -> Spine:Noise:Early:Threshold = 1.0 - frequency (constant 0x141543260 = 1.0). So Jink is the Early noise, and its frequency is 1 - Threshold.
- "Spine:Disturbance" -> Spine:Noise:Late:Amount, then multiplied by 1.5 (constant 0x141040de8). Without Perturbance both noise amounts are set to 0.
- Length (Absolute or % of parent by "Length style"), Start angle (made non-negative), Alignment, Roll and Break chance/spot copy across to their new names.
- Defaults in the install's own app_data/sketch trunk.stt and branch.stt: Early Threshold 0.5, Early Amount 0. The build's new "Jink frequency" (share of segments that jink) therefore defaults to 1 - 0.5 = 0.5 (it was a fixed 0.25 before); Jink amount stays 0.
- The spine-walk itself (how Gravity, Noise and Jink bend each step) is still not found: this function only renames settings.
- fn 0x140196510 is the matching converter for older Branch files (Texture Coordinates -> UV Mapping, Segments lengths, Branch:Flares -> Displacement:Flares, Branch:Intersection -> Skin:Subdivision spreads); it doesn't bend spines either. fn 0x1403154a0 (once thought to evaluate children) is an image-processing worker run in parallel by fn 0x1403157a0, so the spine builder is still to be found.
## Property limits read from the original's property tables
Spine table fn 0x14053b8c0, skin table fn 0x140540c10 (each entry: type, suggested slider top,
hard min, hard max). Property numbers: Length:Absolute = 3, Start angle = 4, Gravity = 130, Jink:Amount = 180.
| Property | Range in original | Suggested slider top |
|---|---|---|
| Spine:Length:Absolute | 0 … ∞ | 20 |
| Spine:Length:+ % of parent | 0 … ∞ | 0.5 |
| Spine:Orientation:Start angle | 0 … 1 | — |
| Spine:Orientation:Roll, Spine:Shape:Ancestor | −1 … 1 | — |
| Spine:Shape:Gravity, Spine:Shape:Twist | unbounded | — |
| Spine:Shape:Straightness, Spine:Jink:Amount, Jink:Uniformity | 0 … 1 | uniformity 0.1 |
| Spine:Jink:+ Relative | 0 … ∞ | 0.1 |
| Segments:Radial:Absolute | 0 … 100000 (whole) | 3 |
| Skin:Radius:+ % of parent | 0 … ∞ | 0.75 |
| Skin:Radius:Length compensation | 0 … ∞ | 1 |
| Skin:Radius:Length kill ratio | 0 … ∞ | 500 |
| Skin:Roll | −1 … 1 | — |
| Skin:Smooth, Skin:Squash:Amount | 0 … 1 | — |

## Rules this build adds itself (not found in the code yet; estimated)
- The spine walk (how gravity, noise and jink bend a branch) and the radius taper: the routine that
  applies them wasn't located (it reads properties through cached pointers, not by name). Gravity
  bends the spine down by gravity × 2.5 / segments per step; noise is a smooth wobble; both estimated.
- Start angle 0..1 maps to 0..180° from the parent's direction (0.5 = at right angles). For trunks it is
  measured up from the ground, so 0.5 is vertical.
- Length = absolute + % of parent length, times (1 − shorter-toward-end × position), times variance.
- Radius = absolute + % of parent radius at the spot, clamped to the parent; tapers to "tip radius"
  and swells by "base flare" near the base.
- Gravity bends the spine down (negative bends up); noise adds smooth wobble; jink adds sudden kinks.
- Leaves use the chosen mesh outline (Meshes tab) and material; fold bends the two halves along the
  midrib, curl bends along the length, face sky turns leaves toward the sky.

## Materials (channels from the original's .spm files)
Color, Opacity, Normal, Gloss, Specular, Metallic, Subsurface color/amount, AO, Variation (3 colours,
defaults 0.28/0.37/0.00, 0.59/0.72/0.32, 0.46/0.55/0.20 from Broadleaf.spm), Two sided, Cutout mesh.
Height, Custom and Custom2 channels are not in this version. Default alpha cutoff 0.33 (estimated).

### Materials panel (fn 0x140063f80, pictures of the original)
Top row: drag handle, picker ("No materials" when empty), +/- ("Manage the materials." opens the Materials window: Add new, Duplicate, Rename, up/down, Remove, OK/Cancel), + (browse for textures, one new material each), copy/paste menu. Settings sub-tab: Main (Two-sided "Face culling.", Season colour, Make New Set...), Variations (3 colours, Amount), Atlas (Scale, Atlas: Default/Force in/Force out), Other (Max resolution: Default/Original/4096/2048/1024/512/256, User data). Meshes sub-tab: Unwrap Share/Separate, Add, rows of mesh picker + Edit... + go-to arrow + remove. Ten texture slots: Color, Opacity, Normal, Gloss, Specular, Metallic, Subsurface, Subsurface%, AO, Custom; defaults seen in the original: Opacity 1, Normal 1, Gloss 0.25, AO 1, Subsurface white, Custom black.

### Material defaults and sets (read from the original's code)
- New material (fn 0x1400a7390, the material constructor): ten slots of 0x78 bytes from +0x160. Color, Opacity, Normal, Subsurface = 1,1,1 (constant 0x141796e08); Gloss 0.25; Specular 0.75,0.75,0.75; AO 1,1,1; Custom black; Metallic and Subsurface% 0. Colour slots (flag 2): Color, Specular, Subsurface, Custom. Variation colours 0.28/0.37/0.00, 0.59/0.72/0.32, 0.46/0.55/0.46.
- Make New Set... (fn 0x14006d8c0, undo label "add material set"): name = current name + " Set" (fn 0x140056690), made unique and appended with a fresh id (fn 0x1400af740); the new material gets the set flag (+0x6cc = 1) and one member: the current material's id with weight 1.0 (constant 0x1415432f4). The build draws a set with its first member's look and lists the members on the preview; the original's separate Material Sets panel (fn 0x1400757b0) for editing members and weights is not built yet.

### Materials panel refresh rules (fn 0x140068ed0)
- The material picker lists only materials that are not sets (+0x6cc == 0); with none it shows "No materials" and disables the panel. A new set therefore doesn't appear in the picker (the build keeps showing the current material and says the set was made).
- Meshes sub-tab: rows = supplemental meshes (+0x130 list) + 1. Row 0 is the material's cutout mesh (+0x128, slot "CutoutMeshChanged"); its delete button is disabled with no text, every other row's says "X" ("DeleteSupplementalMesh"). Each row: mesh combo ("None", then every mesh), "Edit..." ("GenerateMesh", called 'Generate mesh' in the help text), go-to arrow (goto.png, "GoToMesh"), delete. Add appends a supplemental row. What GenerateMesh does with an empty row is estimated (the build makes a new cutout mesh named after the material and opens the cutout editor).
- Variation Amount slider position = Amount² × 10000 (constant 0x141031c10), so the slider moves on a squared scale.
- Two-sided reads +0x2c; Atlas Scale +0x58 (default 1.0 from fn 0x1400a7390); User data +0x60.

### Preview widget (shared by the Materials and Meshes panels)
- Setting a material (fn 0x1402ec790) sets mode 0 and the view angles to -pi/2 and -1.728 rad; setting a mesh (fn 0x1402ec7e0) sets mode 1 and an identity orientation. Nothing in these or the input handlers turns the view over time: it moves only with the mouse (the build's preview no longer spins on its own).
- Reset view (fn 0x1402ecdd0, double-click in the build): orientation back to its start and zoom to 0.
- Mouse wheel (fn 0x1402ece70): zoom += wheel delta x -0.001 (constant 0x14107b4bc); one notch (120) = 0.12. Image modes 2-4 also scale by it, never below 1.0.
- Right-click on a mesh preview (fn 0x1402ecb70, mode 1 only) opens a menu of check items: Lit, Cull backfaces, Scribed (edges drawn over the shaded mesh), Show unique uvs. The build has Lit and Scribed in that menu, and keeps the person's Wireframe (default) / Material switch; Cull backfaces and Show unique uvs aren't built.
- The material preview's shapes (Sphere, Plane, Cylinder, Custom) are the person's request, not read from the original.
## Meshes (Meshes tab, matching the original's Meshes panel)

### Edit Cutout window (person's picture-9 plus code)
- Edit Mesh... (fn 0x1400828d0): if the mesh isn't embedded (+0x8e == 0) it asks "Editing this mesh will convert it to embedded. It will no longer reference files on disk. Do you wish to continue?" (Yes/No). No cancels; Yes marks it embedded ("embed mesh") and opens the editor. An embedded mesh opens straight away.
- Loading a file into an embedded mesh asks "Loading a file will delete this asset's embedded data. Do you wish to continue?" (fn 0x1400805d0); the build then clears the embedded levels. Every level of an embedded mesh is labelled "Embedded" (fn 0x14007e690).
- Window title "Edit Cutout - <mesh>" (fn 0x1402fc9c0). Parts and tooltips (fn 0x1402f32a0): Points (Add/Move points, Remove points, Reset points), Anchors (three buttons), Mask (Paint mask to remove triangles, Erase mask, Reset mask), Color (Paint mask to remove triangles, colour, Reset mask), Material (combo, Show color, Show opacity, Show all meshes), Options (Tessellation, Angle, Double-sided, Improve folding), High/Med/Low each with two arrow buttons and "v: f:".
- The build leaves out Mask and Color at the person's request; instead an outline can't be made to cross itself, so concave shapes triangulate without overlap. Confirm / Cancel (the person's request) are the only way to close the window.
- Controls (fns 0x1402f4120, 0x1402f83f0, class COptimalMeshDialog): Tessellation is a QSlider 0..10000, page step 100 (0..1 in the build); Angle is a CThumbWheel (fn 0x140409be0; the window sets its step to 2) sending AngleChanged; Double-sided and Improve folding are check boxes. Per level, the first arrow is LoadButton and the second SaveButton: load = edit that level in the window, save = put the window's shape into that level (as built). The canvas and the level column start at 600:100 in a splitter. The (unbuilt) mask colour defaults to red (QColor 7).
- At the person's request (picture-11): a new point is inserted next to the closest existing point (on the side that keeps the outline simple and adds the shorter edge). The first anchor is the Pivot (white, orange angle line: where the leaf attaches and grows). Other anchors are green, each with its own angle line (degrees clockwise from up in the picture). A Leaf generator placed under a Leaf generator spawns one leaf on each green anchor of each parent leaf, pointing along that anchor's line (its Start angle starts at 0; Roll turns it around the line; size, droop, twist etc. come from its own properties). The anchors go through the same Pivot angle, Orient, Flip, Scale, leaf size and fold as the mesh (curl is applied to position only). This follows the person's design, and the original confirms the shape of it: when a generator's parent is a mesh with anchors, the placement routine (fn 0x1402456e0) skips the generation modes and asks the parent mesh to place children on its anchors (filtered by the generator's First/Last and its "Generation:Anchors" choice); if none were placed it reports "Unable to find anchor for node (check mesh anchors (including LOD meshes), first/last, and anchor restrictions)". "Generation:Anchors" (fn 0x14024b880, next to Generation:Mode) offers All anchors, 1, 2, 3, 4, 5. The build has the Anchors choice on Leaf generators and shows that message in the status bar.
- The parent leaf mesh's placement (CLeafMeshNode vtable 0x141064e68, slot +0x4f8 = fn 0x14026f500) walks the mesh's anchors and keeps one when the restriction is 0 or equals the anchor's id, and when First <= v <= Last, where v is the anchor record's second number (read as its height along the leaf); the child's position is (v - First) / (Last - First) clamped to 0..1 (v itself when First = Last), and its Roll and other values are read there. The build filters anchors the same way using the anchor's height along the pivot's growth line in picture units (0 at the pivot, about 1 at the top of a full-height card). A Leaf generator added under a Leaf generator starts with First 0 and Last 1 so every anchor is used.
- At the person's request (pictures 12-13): each level (High/Med/Low) keeps its own green anchors (position, angle, number) and point colours, as the original keeps anchors per level ("check mesh anchors (including LOD meshes)"); the -> arrow (SaveButton) copies the canvas's outline, colours and anchors into a level, <- (LoadButton) loads them, and each level preview draws its anchors in green with an "A:" count. The tree uses High's anchors (or the first level below that has some). Right-clicking a green anchor picks its number 1-5 (shown under it); the Anchors choice of generators matches that number (the original matches its anchor id, fn 0x14026f500). A Transform group moves, rotates or scales the whole card (points, pivot and anchors; rotation turns the angles too). The Color group (the original's place for it; swatch red by default, fn 0x1402f83f0) paints vertex colours on points with a brush; new vertices take the average of their source points; the colours multiply the leaf's colour on the tree. In the original the Color group's tooltip is "Paint mask to remove triangles", so painting colours is the person's design. Its buttons follow the original: ModeColor (fn 0x1402f7f90) puts the canvas in colour mode (6) and un-checks the other tools; ColorClicked (fn 0x1402f3f90) opens a colour picker beside the swatch (the build's picker has R, G, B and quick colours); ResetColor (fn 0x1402f8040) asks "Are you sure you wish to reset the color? This cannot be undone" (title "Reset Color"), then sets every colour to the canvas's current paint colour (fn 0x1402fd070 copies +0x124, the value the brush paints with) and returns to colour mode.
- Canvas drawing (COptimalMeshWidget paint, fn 0x1402fe130, from the vtable 0x14107cbd8): a checkerboard of 7 px squares (constant 0x14107cab0) drawn as GL quads, then the material picture; the mesh triangles drawn as GL_TRIANGLES in line mode; the mask layer (a sqrt(n) x sqrt(n) texture, masked cells transparent) always; the painted-colour layer (its own RGBA texture) only while the canvas is in colour mode (mode 6); the pivot's angle line, the anchors with their numbers, and the cursor ring in the paint colour (bytes / 255, constant 0x1415433b4) in mode 6, red / yellow-ish / green in the mask and remove modes. The build uses the 7 px checkerboard and shows painted colours only in Color mode (on the triangles, blended between points, since the build stores colours per point). Show color / Show opacity (ColorTypeChanged, fn 0x1402f7620) switch the canvas picture between the material's colour and opacity maps; Show all meshes passes the other meshes' index (-1 when off).
- Render modes (read from the install's render_modes/*.fx files, each a RenderMode() function; the build's shader branches in render.rs follow them): Albedo Check: luminance in sRGB, range (0.05, 0.9) blended to (0.25, 1.0) by metallic, f = (saturate((lum - lo) / (hi - lo)) - 0.5) x 2, cubed; f < 0 blends toward blue by -f^3 of that, otherwise toward red by f x (1 - metallic); background black. Subsurface Check: the same on subsurface colour x amount with range (0.05, 0.9) and f scaled by the amount. AO: the AO value (background white). Scribed / Standard view: white, blended to (0.8, 0.7, 0.7) where see-through, x lerp(1, 0.8, 1 - (N.V)^2) (Scribed also draws the triangle edges). Lighting > Untextured: colour, specular and subsurface colours 0.5 in the full lighting; Diffuse, Specular and Subsurface parts x half AO = (1 + AO) / 2; Ambient x AO; Shadow = the shadow term (the build has no shadow maps: 1). Material > Color, Opacity (white at its opacity on black), Gloss, Normal (screen-space normal x 0.5 + 0.5), Specular colour, Metallic, Subsurface colour, Subsurface Amount, Custom. Vertex Colors > Color; Red (r, 0, 0), Green (0, g, 0), Blue (0, 0, b). Other > Phong: shininess s = (1 / (1 - gloss)^2 - 1) x 2, specular = saturate(R.V^s x (s + 1) / 3pi); Blinn-Phong: s = (1 / (1 - gloss)^2 - 1) x 8, specular = N.H^s x (s + 4) / 12pi; Oren-Nayar: rough = 1 - gloss, A = 1 - 0.5 r^2 / (r^2 + 0.33), B = 0.45 r^2 / (r^2 + 0.09) x s x t with s = V.L - N.L x (|N.V| + 0.1), t = lerp(N.L, min(1, N.L / (|N.V| + 0.1)), step(0, s)); Lambert: ambient (k 0.5) + colour x N.L; Flat: Blinn-Phong on a faceted normal from screen derivatives (the build uses the smooth normal); Billboard Subsurface Amount: black at opacity 1 - sqrt(amount) x AO over white; Depth: the screen depth; Overdraw: red at opacity 0.05 per layer, no depth test (background green); Texcoord: frac(uv); Texcoord Seams: saturate((sin(u, v, u + v) x 0.5 + 0.5)^2). Lightmap colours lightmap texel density (ideal 0.015, max 0.5) from lightmap UVs, which the build doesn't have: it shows lighting on white.
- Toolbar functions built at the person's request (picture 19; estimated behaviour, the original's own code for these wasn't read): Show: Bones (every spine, over the bark), Normals, Disable two sided rendering (back faces discarded); Fronds/Zones/Targets/Proxies toggle but TreeCraft grows none. Scene objects: Direction and Magnet forces bend every branch while it grows like Gravity does (strength 1 ~ Gravity 1; Magnet weakens as 1 / (1 + distance x 0.1)); Sphere and Capsule collision objects are drawn only (the original's help: primitives for collision at run time). Gizmo (Translate / Rotate / Scale): pressing a shown scene object in the viewport picks it; dragging moves it in the view plane, turns its direction, or scales its strength/size by exp(-dy x 0.01). Wind sways the tree by height and flutters leaves (Calm 0.25, Breeze 0.5, Strong 1, Gale 2). Season 0..1 tints leaf materials (cutout materials): fresh green before 0.25, unchanged to 0.5, toward orange to 0.85, then brown. AO (O) applies the per-vertex occlusion fully. Collision (leaf): a leaf whose centre comes within 0.35 / 0.6 / 0.85 of its size (Low / Medium / High) of a leaf already placed is left out. Export writes an OBJ (v, vt, vn, one group per material). Nodes (per-node offsets) isn't built. The toolbar buttons are rounded with drawn icons.
- Viewport toolbar (picture 18; fn 0x1405325b0 builds it, fn 0x140537430 the tree window's menus, fn 0x140531610 the button names): groups View (Render, Show, Zoom), Edit (Generators / Nodes, Add, Visibility, Season, Gizmo), Post (AO, Collision, Export) and Scene (Forces, Collision Objects, Wind, Light), plus a button that collapses the toolbar (preferences/m_bCompressedToolbar); the build orders the groups View, Scene, Edit, Post as in the person's picture and uses the original's help texts as tooltips. Show: Leaves 1, Fronds 2, Branches 3, Zones 4, Proxies 9, Targets 5 (fn 0x1405325b0), Bones, Normals, Disable two sided rendering (fn 0x140537430). Zoom: All, All (all views), Selected, Selected (all views), Copy camera, Paste camera, Reset camera. Visibility: Toggle selected (H), Toggle isolation (I), Show all. Manipulator: Translate, Scale, Rotate. Add collision object: Sphere, Capsule. Leaf Collision quality: High, Medium, Low, None. Render lists the install's render_modes folder by the template naming rule: Standard, Scribed, AO, Albedo Check, Subsurface Check, Lighting (Untextured, Diffuse, Specular, Ambient, Subsurface, Shadow), Lightmap, Material (Color, Opacity, Gloss, Normal, Specular, Metallic, Subsurface, Subsurface Amount, Custom), Vertex Colors (Color, Red, Green, Blue), Other (Phong, Blinn-Phong, Oren-Nayar, Lambert, Flat, Billboard Subsurface Amount, Depth, Overdraw, Texcoord, Texcoord Seams). The original's viewport menu "Viewport" holds Perspective, XY/XZ/YZ Plane and Demo camera. Working in the build: Render Standard / Other > Flat (unlit), Show Leaves / Branches / Grid, Zoom (Selected frames the whole tree), Light (Lit, Properties...), Add (the Add menu), Visibility; the rest say they aren't built yet. Frame, Grid and Lighting left the viewport bar; Orthographic is in the view menu below the toolbar (the person's request). Hot keys as the original labels them (menu texts "Leaves\t1", "Fronds\t2", "Branches\t3", "Zones\t4", "Targets\t5", "Proxies\t9" in fn 0x1405325b0; "Toggle selected\tH", "Toggle isolation\tI" in fn 0x140537430; tooltips "Hot key: Z" for Zoom, "6 (toggles forces in the viewport)", "7 (toggles collision objects in the viewport)", "8 (toggles wind)", "Tab" for Generators/Nodes, "Alt+S" for Season, "O" for AO): the build's number-row keys 1-5 and 9, 6, 7, 8 and H, I, Z do the same; its camera views moved to the number pad (0/1/3/7, 5 ortho).
- Template values (read from the install's templates/*.stt, gzip XML; kept in templates.rs). Generation:Mode numbers: 0 Classic, 1 Proportional, 2 Proportional steps, 3 Absolute, 4 Absolute steps, 5 Phyllotaxy, 6 Interval, 7 Bifurcation (fn 0x1403175a0 order). Trunk: Absolute 1, length 25, angle 0.5, noise 0.35, radius 1. Trunk Tube: length 25, noise 0, radius 0.5. Bifurcating Branches: mode 7, first 0.2, last 0.9, length 100 % of parent, angle 0.39343, noise 0.726, radius 97 %. Big Branches: Interval (frequency 2, count 4), first 0.214698, last 0.925, length 40 %, angle 0.35, noise 0.7, radius 66.17 %. Branch Tubes: Interval 2/3, 0.2-0.9, 75 %, angle 0.5, noise 0, radius 75 %. Little Branches: Interval 2/3, 0.214698-0.9, 35 %, angle 0.339982, noise 0.55, radius 50 %. Single Branch: Absolute 1, 0-1, length 1 + 50 %, angle 0.25, noise 0.5, radius 75 %. Twigs: Interval 2/3, 0.214698-0.9, 22.71 %, angle 0.339982, noise 0.5, radius 100 %. Leaf Mesh: Absolute 1, size 1. Roots: Roots (Interval, first 0.005, last 0.03, 28.71 %, angle 0.897, noise 1.13455, radius 45 %) + Root Twigs. Peeling Bark: Fin, Absolute 100. Shell: length 25, radius 0.5, noise 0.34. Templates holding several generators: Roots, Palm Frond (Frond + Leaflets), Click Placed Branches / Custom Mesh, Place a spine in a mesh, Place 3D Anchors (with Targets). Estimated stand-ins (TreeCraft has no such generator types): Cap = a short full-radius piece at the parent's tip tapering to 0; Fronds = classic leaves; Knot / Lump = short stubs (radius 45 % / 70 %); Cavity / Gash = a card on the bark; Peeling Bark = 100 small cards; Targets = Magnet forces; Stitch / extensions = a piece continuing the parent from its tip; Bifurcation = 2 children per parent; Zone = a marker sphere; Terrain = the ground grid. From file... reads any .stt with the same rules.
- Property tabs (read): each tab is a label and name patterns; a property shows when its name contains one of them. Branch generators (fn 0x140136e00): Gen "Generation:" (only when the program's level setting is below 4), Spine "Spine:|Forces:", Shape "Shape Control:", Skin "Skin:", UV "UV Mapping|Lightmap", Displacement "Displacement", Material "Materials:|Season:|Vertex Color:|Lightmap", Animation "Wind:|Growth:", Segments "Segments:", LOD "Dynamic LOD:", Hand Drawn "Hand Drawn:". Leaf mesh generators (fn 0x140184db0): Gen, Skin "Leaves:|Lighting:|Deformation:", Orientation "Orientation:|Sensitivity:|Adjustments:|Deformation:", Lighting "Lighting:|Material:|Lightmap", Material "Season|Leaves:Type|Vertex Color:", LOD "Dynamic LOD:", Animation "Wind|Growth", Collision "Collision:". Random Seeds, Physics and Decorator appear only under All. The build uses these exact tabs and patterns.
- Properties panel for generators (picture 21): the original's tabs and every property the original's branch and leaf mesh generators have, in its order, with its defaults: 256 branch properties (groups Generation, Forces, Hand Drawn, Random Seeds, Segments, Spine, Shape Control, Skin, UV Mapping, Materials, Displacement, Dynamic LOD, Wind, Season, Growth, Physics, Vertex Color, Lightmap, Decorator) and 175 leaf mesh properties (Generation, Forces, Random Seeds, Leaves, Local Orientation, Sensitivity, Final Adjustments, Deformation, Lighting, Wind, Growth, Season, Dynamic LOD, Vertex Color, Collision, Lightmap), read from templates/__Big_Branches.stt and _Leaf_Mesh.stt (stprops.rs; curve/list values left out). The Generation group shows only the chosen mode's sub-group, as the original does (Frequency, Style, Orientation, Steps for Classic). Properties TreeCraft's generator uses are tied to it (Frequency, Absolute Number/Jumble/Sweep/Roll, Interval Frequency/Count/Spread/Spiral/Limit/Balance, Phyllotaxy internode length/children/spread/spiral/limit, First, Last, Size scalar, Random Seeds:Generation, Segments:Radial:Absolute, Spine Length absolute/% of parent (+ variance), Start angle (+ variance), Gravity, Noise Early amount (jink) and threshold (= 1 - jink frequency), Late amount/turbulence, Skin Radius absolute/% of parent (+ variance)/clamp, UV U absolute, V scale, Leaves:Size (+ variance), Sky influence, Deformation Fold/Curl/Twist/Scale X/Y); the others are kept with the generator (and in saved files) with faint names until built.
- File > Open / Save / Save As (Ctrl+O, Ctrl+S, Ctrl+Shift+S): TreeCraft's own text format (.tctree) with every generator setting and kept original property, materials (settings and picture files), leaf meshes (levels, cutouts, anchors, colours, inner points, geometry) and scene objects.
- Preferences (picture 21): pages Themes, Viewport, Lighting, Wind, Global (the original's default panel items Wind, Lighting, Global properties and Window properties; the unused pages are gone). Themes adds a background brightness (multiplies both background colours, 0-3), a colour picker (hue bar and saturation/value square beside R, G, B, A) and named colour presets (save, load, delete; kept in prefs.txt). Viewport holds the original's window properties that apply (fn 0x14052e030 tooltips): Lighting, Wireframe (lines only), Texture mapping, polygon visibility (hide back faces), Alpha testing, Grid, Label viewports, Zoom distance scale (camera distance when framing), Manipulator size (how near a press picks a scene object), Translation / Rotation / Scale snapping with their unit, degrees and amount (applied while dragging scene objects), plus field of view. Lighting: sun direction and height, AO, lit. Wind: on, strength, direction (the sway follows it). Global: the Tree generator's shape radius and preview LOD with statistics.
- The original's Edit menu (fn 0x1402a93a0, run when menus refresh): the Undo action reads "Undo " + the name of the next undo step and is enabled, or "Nothing to undo" and disabled; Redo likewise ("Redo " + name / "Nothing to redo"); it also has Undo selection / Redo selection actions (actionUndo_selection, slots SlotUndo, SlotRedo, UndoSelection, RedoSelection, fn 0x1402a64c0), and refuses objects added to the undo buffer during a save or load (fn 0x14041f6b0). The build words its Edit menu the same way, naming each step from what changed (Add / Delete / Edit <generator>, Add <object>, Edit scene objects, Edit <mesh>); selection undo isn't built.
- Startup, Undo, Preferences (the person's requests, picture 20): the program starts with only the Tree generator (the self-test still uses a demo tree). Undo / Redo (Edit menu, Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z) has no limit: after each finished edit the generators, scene objects, leaf meshes and materials (without their picture buffers) are kept when they differ from the last kept state. Edit > Preferences: a Blender-style window; Themes > 3D Viewport sets the viewport colours (background top/bottom, grid, every-5th grid line, grid X/Z axes, labels, bones, normals, scribed edges, forces, collision objects, picked object, corner axes X/Y/Z); the original's own viewport options here are background colour, grid colour and viewport label colour (fn 0x14052e030). Saved to %APPDATA%/TreeCraft/prefs.txt.
- Generation Add menu (fn 0x140228270): built from the install's templates folder, read recursively; entries sorted by name, so leading underscores come first; a folder becomes a submenu named with its underscores removed; a .stt file becomes an entry with its leading underscores removed, the other underscores turned into spaces and ".stt" dropped; then "From file..." (Templates (*.stt)), a separator and "Default generator" (the generator types by name, with types 1, 2, 4, 5 and 6 under a "Legacy" submenu). The build lists the same entries (Trunk ... Leaf Mesh; Decorations, Hand Drawn with Legacy, Photogrammetry, Zones) and makes the closest generator it has, named after the entry (trunks, branches, leaf meshes); the others report that they aren't built yet, and the templates' own settings (e.g. Big Branches uses Generation:Mode 6) aren't read.
- At the person's request (picture 17): a click inside the drawn shape adds an inner vertex there instead of changing the outline; the mesh splits the triangle holding it and flips edges toward a Delaunay triangulation (never the outline's edges), which always joins it to its nearest vertex. Inner points can be dragged (inside the shape), removed, painted and transformed, and are kept per level. (The original stores all points in one list and appends new ones, fn 0x140301500.)
- At the person's request (picture 16): outside clicks still join the closest point, falling back to the edge that adds the least length. In Color mode the triangles show the painted vertex colours blended across them. The Edit Cutout window resizes from any corner or side, and the Properties and Generation/Materials/Meshes panels widen or narrow by dragging the gap between them and the viewport.
- Transform gizmo (picture 15, the person's design; the original's cutout window has no Transform group): each transform tool shows a gizmo on the card (Move: red X and green Y arrows with a free centre square; Rotate: a ring with the swept angle and its degrees; Scale: red/green square-ended handles for width/height and a centre square for even scaling), with the change shown as text as the original's manipulator can ("Enables text displaying transformation information on the manipulator", viewport options fn 0x14052e030; settings Manipulator:Mode, Coordinate system, Show text, Smooth lines, Size scale, fn 0x14053c190). Placement follows the original's manipulator (fn 0x140570530): it sits at the average of the selected objects' positions (summed, then x 1/count), with world axes when several objects are selected; the build puts it at the average of the card's points and rotates/scales around that point. Its size (70 px handles) is the build's choice; the original's default Size scale isn't stored in the program.
- Canvas mouse handling (COptimalMeshWidget vtable 0x14107cbd8, mouse-move fn 0x140300880): middle-drag pans (delta / canvas size), middle+left drag zooms by 0.01 per pixel; grab radii (constants 0x14107caac.. 0x14107cb18): points 7 px, point 0 (the pivot) 10 px, +20 px in Remove points mode, anchors 7 px and 27 px in Remove anchors mode; the colour brush (mode 6) paints along the stroke from the last mouse position with radius 20 px (fn 0x1402fd0f0); mask brushes use 10 px (paint) and 20 px (erase). Anchors are stored as pairs (position, line end) with parallel id and side lists ("AnchorIds", "AnchorSides" in the saved mesh); removing an anchor removes the pair and its id and side. The build has the pan/zoom (plus a Fit button), the radii and the stroke brush.
- Canvas mouse press (fn 0x140301500, the slot before mouse-move): right-click on an anchor in anchor mode opens a menu with "ID" (1, 2, 3, 4, 5, the current one ticked) and "Side" (Automatic, Left, Right); a new anchor gets ID 1 and Side Automatic and its line end at position + (position - pivot) normalised x 0.05 (constant 0x14102c9e8), i.e. pointing away from the pivot; pressing within 7 px (49 squared, constant 0x14107cb48) of an anchor while adding points switches to dragging that anchor, and of a point while adding anchors to dragging the point; in points mode a click with nothing under it appends the point at the end of the list (the build inserts it next to the closest point, the person's request); the colour brush's first dab on press has radius 10 px. The build has all of this; Side is stored with each anchor but doesn't change generation (what it does isn't read). At the person's request (picture 14) the numbers aren't limited to 1-5: the right-click list and the generators' Anchors choice offer at least 5 and as many numbers as there are green anchors (or the highest number used), and the Angle wheel and knob turn smoothly with no snapping (shown to one decimal).
- Slots (COptimalMeshDialog meta-object, dispatcher fn 0x1406038b0, in order): IntChanged, AngleChanged, SpinnerChange, Other, ModeAddPoints (fn 0x1402f7b30), ModeRemovePoints, ResetPoints (fn 0x1402f7c90), ModeAddMask, ModeRemoveMask, ResetMask, ModeColor, ColorClicked, ColorChanged, ResetColor, ModeAddAnchors (fn 0x1402f8110), ModeRemoveAnchors, ResetAnchors (fn 0x1402f8270), ColorTypeChanged, MaterialChanged, SaveButton, LoadButton, TimerFirstShow, UpdatePreviews.
- Reset Points (fn 0x1402f7c90) asks "Are you sure you wish to reset the points? This cannot be undone" (title "Reset Points", Yes/No); Yes resets the canvas (fn 0x140301210) and switches to Add points (mode 0). Reset Anchors (fn 0x1402f8270) asks "Are you sure you wish to reset the Anchors? This cannot be undone" and then switches to Add anchors (mode 4; canvas reset fn 0x1403013f0). Both clear the generated mesh. The canvas reset of points leaves one entry at (0.5, 0.25, 0) (constants 0x1415433a0, 0x141543440) whose role isn't settled; the build clears the outline (clean slate, the person's request) and resets anchors to (0.5, 1.0).
- Improve folding (read; checkbox m_pImproveFolding stored at +0x128 by fn 0x1402f4120): fn 0x1402f8980 calls fn 0x1401a4ef0(pivot, direction) after triangulating and again after tessellating. The fold line runs through the pivot along (0, 1) turned by the Angle, i.e. (-sin a, cos a). For each edge shared by two triangles whose ends lie on opposite sides of the line, it flips the edge to the other diagonal of the pair when |edge . dir| < limit, where limit = |other diagonal . dir| if that diagonal also crosses the line, else 3.4e38 (constant 0x14102c810); only when both triangles' areas add up the same both ways (within 1e-5, constant 0x14103ecd8); it repeats until nothing flips. It adds no points. (The "adds a center point" help belongs to the Simplify dialog's own option, fn 0x14033b570.) The build does the same flips; it applies several flips per pass, each on triangles not yet changed in that pass.
- At the person's request (picture-10): a mesh with no cutout opens with no points (Reset points clears), there is no automatic subdivision, the window moves by its title bar and resizes by its corner (it stays inside the TreeCraft window), and an Anchor group plus a knob on the growth line set the anchor's position and angle.
- Tessellation (read, fn 0x1402f8980): t = slider value x 0.0001 (constant 0x14102d4a4; slider 0..10000); when t > 0 it calls fn 0x1401a6550 with (int)(t x t x 5000) (constant 0x14107c9ac), which repeats fn 0x1401a4320 that many times: each repeat takes the triangle with the largest circle, adds a point at its circumcentre and re-fits the triangles whose circles hold it. The build adds the same number of points at the same place, and uses the middle of the longest edge instead when the circumcentre falls outside its triangle (so points never leave a concave outline). The window's "V:%1  F:%2" label counts vertices and faces.
- Angle (read, AngleChanged slot fn 0x1402f9190): angle (radians, canvas +0x238) -= wheel value x 0.005 (constant 0x141044064), with no rounding; fn 0x1402f8980 turns the growth direction (0, 1) by it to (-sin a, cos a), from the pivot, when the Angle box is checked. The build's wheel turns 0.005 radians (about 0.29 degrees) per pixel dragged, smoothly, as the person asked.
- Estimated meanings: Angle (double-click resets) turns the leaf's growth line from straight up in the picture, and the mesh is built along it; Double-sided adds back faces. Extra anchors are stored (the first is the attachment point).

Read from the 8.4.2 program: panel layout, labels, tooltips and choices in fn 0x140076fd0,
Orient choices and their stored values plus Copy/Paste/Duplicate in fn 0x140084750. Fields match the
original's <Mesh> data in .spm files (FixWinding, FlipNormals, CollisionScale, Weight, Wind, Flip,
Orient, SpineStyle, PivotStyle, Collection, MoreLodsMeshID, Scale, Lod_1/Lod_2).
- Top row: drag handle (drop on the viewport: the selected Leaf generator, or the first one, uses
  the mesh), mesh picker, +/- (add card / add cutout from the reference material / remove),
  + (load an OBJ file as a new mesh), Copy / Paste / Duplicate.
- Geometry: Edit Mesh... opens the cutout editor (points and anchor over the picture). High / Med /
  Low are three levels; each is a cutout or a loaded OBJ file, with Browse..., Reload and Export (OBJ).
  An empty level uses the level above. More: another mesh supplies levels 3 and lower.
- +/- opens the "Meshes" dialog (the original's CAssetAddRemoveDialog; texts and tooltips in
  fn 0x14004e3a0, 8.4.2). It has:
  - Add new ("Add new asset")
  - Duplicate ("Duplicate selected"; the copy goes right below)
  - Rename ("Rename selected"; double-clicking a name or F2 also renames, Enter keeps, Esc cancels)
  - Move up / Move down arrows to reorder
  - Remove ("Remove selected assets"; Ctrl/Shift-click selects several)
  - OK applies everything; Cancel / Esc / × discards it.
  On OK, leaf generators, "More" links and material cutouts keep pointing at the same meshes after
  reordering; removed meshes fall back to the plain card. The dialog is modal while open.
  Rules read from the original's code:
  - The +/- handler (fn 0x1400860d0) opens the dialog titled "Meshes" with default name "Mesh"; changes
    apply only on OK (undo text "meshes change"), copying settings into duplicates, and the panel stays
    on the mesh that was showing before.
  - The slots (dispatcher fn 0x1405ff5d0: MoveUp, MoveDown, Add, Rename, Duplicate, Remove,
    ItemChanged, SelectionChanged) work like this:
    - Move up / Move down move every selected item one place and keep them selected.
    - Add new appends "Mesh" (made unique) at the end. The new mesh is empty: nothing in High, Med or
      Low and a blank preview (V:0 F:0), as in the person's screenshot of the original. Edit Mesh… on an
      empty High level offers "Start with a card"; "..." loads a mesh file.
      The original's new-mesh routine (fn 0x1400b1000) sets these fields; TreeCraft's `LeafMesh::empty`
      uses the same values:
      | Offset | Field | Value |
      |---|---|---|
      | +0x00 | wind vector | (0, 1, 0), i.e. Growth +Y |
      | +0x0C | ripple uses the normal | on |
      | +0x10 | ripple direction | (0, 0, 1) |
      | +0x1C | Flip | 0 (X Y Z) |
      | +0x20 | Orient | 6 (Z-Up Right-handed) |
      | +0x58 | collision scale | 1.0 |
      | +0x5C | weight | 1.0 |
      | +0x68 | detail levels | three, empty |
      | +0x8C | Fix winding | off |
      | +0x8D | Flip normals | off |
      | +0xA4 | More | −1 (none) |
    - Rename edits the first selected item.
    - Duplicate appends "<name> Copy" (made unique) at the end and opens its name for editing at once.
    - Remove deletes every selected item.
  - Unique names (fn 0x1400509b0): while a name is taken, if its last word is a number it goes up by
    one, otherwise " 2" is appended ("Mesh" → "Mesh 2" → "Mesh 3").
- Panel handlers read from the original's dispatcher (fn 0x1406003e0, 8.4.2):
  - **Copy / Paste / Duplicate** (case 9):
    - Copy stores the current mesh's settings.
    - Paste overwrites the current mesh with them but keeps its name and id (undo text "paste mesh").
    - Duplicate makes "<name> Copy" (made unique), adds it at the end with the same settings, and
      shows it in the panel (undo text "duplicate mesh").
  - **Browse…** (case 3): if the mesh holds embedded data, it first asks "Loading a file will delete this
    asset's embedded data. Do you wish to continue?".
  - **Loading a High file** (case 8) asks "Attempt to find associated LOD meshes?". On Yes:
    - the file name's trailing digits, then a trailing "lod" (any case), are removed to get a base;
    - "<base>*" mesh files in the same folder are listed in name order;
    - the "…lod<digits>" files after the chosen one become the next levels.

    The original looks at .stm, .obj, .srt, .fbx and .xml files; this build reads OBJ only.
  - **Export** uses a "Save Mesh" dialog with a "Wavefront object (*.obj)" filter.
  - **Count label** reads "V:%1  F:%2", plus "  A:%1" for anchors (TreeCraft counts one anchor for a
    cutout).
  - **Edit Mesh… on a file-based mesh** asks "Editing this mesh will convert it to embedded…" in the
    original. TreeCraft's cutout editor edits cutouts only, so for a file level it offers "Replace with
    a cutout" instead (differs).
- Show: which level the preview and the cutout editor use. Alignment: draws the intended
  orientation (a leaf in X/Y growing up +Y from the origin, facing +Z). V:F = vertices and faces.
- Transform: Orient (Z-Up Right-handed = 6 default, Y-Up Right-handed 7, Z-Up Left-handed 8,
  Y-Up Left-handed 9, XYZ 0, XZY 1, YXZ 2, YZX 3, ZXY 4, ZYX 5), Flip (X Y Z … -X -Y -Z),
  Flip normals, Fix winding.
  - The Orient handler (fn 0x1400823a0, undo text "orient change") stores the choice's value; the Flip
    handler (fn 0x1400822a0, "flip change") stores the list index. Both then reprocess the mesh in
    fn 0x1400ab6c0.
  - Axis matrix per Orient value, read from the switch in fn 0x1400ab6c0 (base matrix = identity at
    0x141796e18). Result (x′, y′, z′) from source (x, y, z):
    | Value | Choice | Result | Mirror |
    |---|---|---|---|
    | 0, 6 | XYZ, Z-up RH | (x, y, z) | no |
    | 1, 9 | XZY, Y-up LH | (x, z, y) | yes |
    | 2 | YXZ | (y, x, z) | yes |
    | 3 | YZX | (y, −z, −x) | no |
    | 4 | ZXY | (−z, x, −y) | no |
    | 5 | ZYX | (z, y, x) | yes |
    | 7 | Y-up RH | (x, −z, y) | no |
    | 8 | Z-up LH | (x, y, −z) | yes |
  - Flip index 1/2/3 negates X/Y/Z, 4 = X+Y, 5 = X+Z, 6 = Y+Z, 7 = all three (−1.0 at 0x14102c874).
  - Each mirror, each flipped axis, and Flip normals add one to a count; the faces are reversed when the
    count is odd. Normals go through the same matrix, scaled by −1 when Flip normals is on (flag at +0x8d).
  - Then, per face (fn 0x1400ab6c0):
    - faces whose cross product has length² below 1e-12 (0x141040780) are dropped;
    - vertex normals shorter than length² 0.9 (0x14103f968) get each face's normal × 0.01
      (0x14103fbbc) added;
    - with Fix winding (flag at +0x8c), a face is swapped when the angle between its winding normal and
      the average of its vertex normals is over 90° (0x14102d4a0; radians → degrees × 57.2958 at 0x14102c808).
    - Afterwards tangents and binormals are rebuilt from the texture coordinates (not used by this build).
  - Wind direction handler (fn 0x14007e100): the wind vector is zeroed, then axis (choice mod 3) is set to
    +1.0 for choices 0–2 or −1.0 for 3–5 (constants 0x1415432f4 = 1.0, 0x14102c874 = −1.0), so the list
    order is +X, +Y, +Z, −X, −Y, −Z.
  - Collision scale and weight have their own handlers (fns 0x14007ddc0 / 0x14007de60).
- Collection: when on, the mesh is built when the tree computes from every Trunk/Branch generator
  marked "Contribute to collections" (Spines: Branches / Fronds / Both — this build has no fronds;
  Pivot: Origin keeps world positions, First makes them relative to the first collected spine).
- Wind direction: Growth (+X +Y +Z -X -Y -Z) is the mesh axis that points along the leaf when placed
  (default +Y, from the sample's WindY = 1); Ripple (Normal, X, Y, Z) is stored for the wind system
  (this build has no wind yet).
- Proxy collision: Scale and Weight are stored (used for world-building proxies in the original;
  not used by anything in this build yet).
- "Generate from material" makes an outline around the opaque pixels with the chosen number of
  points (own method: convex outline, then corners merged while keeping the leaf covered).

## Main menu bar (action texts read from fn 0x140294d60)
- File: New Ctrl+N, Open Ctrl+O, Recent files, Close Ctrl+W, Save Ctrl+S, Save incremental, Save as
  Ctrl+Shift+S, Save as with assets Ctrl+Alt+Shift+S, Export mesh Ctrl+E, Export selected as mesh,
  Export material, Export world building data, Export image, Export image sequence, Render photo,
  Import mesh asset, Import material asset, Import cameras from FBX, Exit.
- Edit: Undo Ctrl+Z, Redo Ctrl+Y, Undo selection Alt+Z, Redo selection Alt+Y, Preferences, Edit Tree
  Window properties. Tools: Render / Clear ambient occlusion, Generate collision primitives, Wind
  wizard, Growth wizard, Arbitrary scene scale, Scene unit conversion, Create collection from
  selection, Remove unused assets, Reset lightmap scalars, Switch to Substances. Window: Cascade /
  Tile tree windows, Properties, Generation editor, Materials, Meshes, Displacements, Masks, Output,
  Material sets, Timeline, Layout (Normal, Full screen, Full screen no bars), Reset layout. Help: the
  original's manual / web links, About.
- Save incremental (fn 0x14041c880): needs a current file, else "Cannot save incremental version with
  no current save file."; digits after the last '_' of the name count up, written "_%03d"; with no
  such digits "_001" is added; if that file exists: "Incremented file already exists. File not saved."
- Recent files (fns 0x1402a76e0, 0x1402a7f00): settings key recentFileList; back slashes become '/',
  the opened file moves to the top, at most 16 kept (while count > 0x10 drop the last); a file that
  fails to open is removed from the list.
- Save prompt (fn 0x1402b3f80): "This tree has been modified." or, when the tree has a file, "The tree
  [<file name after the last / or \>] has been modified.", then "\n\nDo you wish to save your
  changes?"; warning icon, buttons Yes | No | Cancel (0x414000), default Cancel (0x400000); Yes saves
  (fn 0x1402b0820), No closes without saving, Cancel keeps the tree open.
- Which menu each action sits in is inferred from their order in that function. This build's own
  choices: image sequence = 36 pictures in one turn; collision
  primitives = 3 capsules along the trunk; unit factors 0.3048 ft→m, 2.54 in→cm, 100 m→cm. Items with
  no TreeCraft feature (FBX cameras, Growth wizard, Substances, Displacements, Masks, Output,
  Timeline, web links) say so in a message.
- Closing, New, Open or Close with unsaved changes shows that prompt (the person's request, picture 22).

## New generators start neutral (the person's request, picture 22)
- A generator added from +Add has no noise, jink, gravity, length/angle/radius variation or profiles,
  no flare, droop, fold, curl or twist, taper 1, and no material (Material "None"): it draws plain grey.

## Property curves and the curve editor (picture 34)
- Each property definition sets a flags byte at its name + 0x5C (fns 0x14010ef60, 0x14010f240):
  0x02 = Parent curve; 0x01 = a second curve, a Profile when 0x04 is also set (Lightmap:Weight 0x07,
  shown yellow) and otherwise a Distribution (Season:Time scale 0x03, shown blue). Read for 206
  properties by scanning the program's code (src/stcurves.rs), combined over every generator type;
  others fall back to Parent only when the table marks them as splines.
- Curve editor (SplineEditorDialog, fn 0x1403a3870): title "Curve - generator:property:kind", Parent
  level, Draw, Presets (Max, Min, Half, Linear growth, Linear decay, Exp growth, Exp decay, Rise, Droop,
  Round, Bell, S-Curve, Conical, Fade in/out, Season - blossom/spring/summer/transition to
  autumn/autumn/dead, Resolution - standard/aggressive/draft knockout), X, Y, Pin. Right-click menu
  (fn 0x1400dba00): Insert point / step point / collapsed point here, Delete selected control points
  (DEL), From curve max/average/middle/min, Scale curve, Flip curve vertically / horizontally, Select
  all (Ctrl-A), Copy (Ctrl-C), Paste (Ctrl-V); "The last two control points cannot be deleted".
- This build's own choices: preset shapes; smooth points use cubic Hermite slopes from their
  neighbours, step points hold their value, collapsed points are corners; Scale curve = 1.25x about
  the max / average / 0.5 / min; values stay within 0..1. Branch ends are open unless Skin > Cap ends.

## Choices, working spine settings, number arrows (picture 36)
- Choice lists read from the texts each definition stores just before its property name (the
  compiler keeps a function's texts in reverse order of use): Skin:Type = Polygons / SubD surface
  (rectangular attachments) / SubD surface (arbitrary attachments) / Spine only; Shape Control:Style =
  Sphere / Enabled force meshes; Growth:Timing:Style = In place / Parent / Parent's start and end;
  Vertex Color:Red/Green/Blue:Style = Set / Offset from parent; Phyllotaxy Arrangement:Style =
  Opposite (distichous) / Opposite (decussate) / Opposite / Alternating (distichous) / Alternating /
  Whorled (order inferred).
- Now used by the tree (this build's formulas): + % of radius (length + amount x parent radius),
  Orientation:Roll (turns added), Shape:Ancestor (start turned toward the parent's direction),
  Straightness (bends x (1 - amount)), Twist (skin turned along the length), Prune General (random
  share), Up / Down (direction past 1 - 2 x amount), Interior (pointing back toward the trunk axis),
  Ground (any point below 0), Break Broken / Chance / Spot / Seed, Noise Late Smooth and Seed,
  Skin:Type Spine only (no bark).
- Curves: the second curve (flag 0x01) acts along the node's own length; on trunks the Parent curve
  reads the trunk's place among the trunks.
- Number arrows: whole numbers step 1; others a round step (1/2/5 x 10^n) near 1/50 of the range.

## Variance (picture 35)
- Flag 0x10 in the property definitions = the property has variance (cleared on choices like UV
  Mapping:Style); the +/- button shows on rows with 0x10 or any curve.
- Variance Settings (CVarianceSettingsDialog, fn 0x1404f57d0): Variance, Distribution (Gaussian (bell
  curve) / Uniform (random)), Cohesion group: Cohesive .. Random slider, Scale, Offset.
- This build: value + Variance x r per node; r uniform in -1..1 or the mean of three (x1.7, clamped)
  for Gaussian; Cohesion blends a shared part (two sines along the parent at Scale, phase Offset)
  with each node's own random. Defaults: Uniform, Random (1), Scale 1, Offset 0. Length + % of parent,
  Start angle, Radius + % of parent and Leaf size keep their amount in TreeCraft's own variance fields.
- Number boxes: a click selects the whole number so typing replaces it (Ctrl+A or double-click
  selects again; arrows deselect).

## UV Mapping (fn 0x14012ff90; picture 32)
- Choices read from the original: Style = Unrestricted / "U locked [0, 1], V unrestricted" /
  "U and V locked [0, 1]" (default 0); V Style = Absolute / Relative (keep aspect ratio) / Relative
  (default 1); V Anchor = Start / End (default 0). Defaults: U Absolute 1, + Relative 1, Offset 0,
  Twist 0, Random flip on, Fractional off (Value 1), V Scale 1, V Offset 0.
- This build's formulas (estimated, gen.rs UvMap): U repeats = Absolute x Relative (x Fractional
  Value when Fractional is on); u = around x repeats + Offset + Twist x (distance / length), the twist
  flipped on about half the branches when Random flip is on; V from the base (Start) or tip (End):
  Absolute = distance x Scale, Relative (keep aspect) = distance / (2 pi r0) x U repeats x Scale,
  Relative = distance / length x Scale; + V Offset. U locked: one repeat, no offset or twist; U and V
  locked: V = distance / length.
- Number fields everywhere: a horizontal spinner dial (300 units of drag ~ the usual range, Shift
  x0.1) and a box to type a value (ranges above 1 can go to 100 x their top).

## Materials on generators, roughness, viewport picking (picture 25)
- The original's generator Material tab has a Materials group with a Branch list and an Extension
  list (- / +), each entry a Material choice ("Inherited" first) and a Weight (picture 25 of the
  original; property names Materials:Branch:0:Material / Weight in its tables). Materials are not
  assigned automatically. This build picks one entry per branch by weight (steady per node);
  Inherited takes the parent branch's material; an empty list draws plain grey.
- Roughness = 1 - Gloss (the person's request): white = rough, black = glossy; a Roughness picture
  multiplies the value in the shader. Seasons tint leaves only when a season is chosen (default None);
  ambient and sun light are uncoloured so textures keep their colours.
- A click without dragging (under 4 units of movement) picks the generator whose node line is within
  12 units of the mouse; a double-click moves the camera target to the nearest bone point (16 units)
  and halves the camera distance (at least 1).

## Edit modes and property curves (picture 24)
- Original texts (fn 0x1405325b0): Generator mode — "All property edits apply to the selected
  generator(s) ... allows parent curve editing. Hot key: Tab"; Node mode — "Property edits in this
  mode are offsets to the value computed by the generator and should be used for fine tuning only.
  Hot key: Tab". Field hint "Ctrl = parent curve, Shift = variance" (fn 0x140543dd0).
- This build: Node offsets = length/size x, radius x, start-angle +, roll + (turns), hidden; nodes are
  numbered in the order the generator makes them. Freehand strokes are projected onto the plane
  facing the camera through the branch point they start on (14-unit grab) or the view target, and
  resampled to 16 even steps; a new Hand Drawn generator has Frequency 0 so only drawn branches exist.
- Curves map 0..1 to a multiplier 0..1 (piecewise linear). Parent: x = place on the parent;
  Distribution: x = order among the children on one parent; Profile: x = along the branch (gravity,
  late/early noise, radius) or, on Frequency / Absolute Number, child density along the parent
  (rejection sampling, 32 tries). The person named the three kinds; the colours are theirs.
- Render > WireShaded and Render > Wireframe are the person's (Blender-like), not the original's.

## Node graph and window (the person's design, picture 23 — not the original's look)
- Generators are boxes (128 x 46 units, 20-unit header coloured by kind, body with the instance count),
  a socket below (from the parent) and above (to children), blue S-curve wires (cubic, control points
  half the height apart, at least 30 units); sibling spacing 150 units. Forces and collision objects
  are boxes of their own beside the tree. Colours: Preferences > Themes > Node Editor.
- The window opens maximized; closed un-maximized, it reopens at that inside size (prefs.txt
  window_max / window_w / window_h).

## Controls
- Viewport: left-drag orbit, middle-drag or Shift+left-drag pan, right-drag or wheel zoom, F frame.
- Keys: 0 perspective, 1 front (Ctrl: back), 3 right (Ctrl: left), 7 top (Ctrl: bottom), 5 toggle orthographic,
  Delete removes the selected node, Ctrl+D duplicates, Esc deselects.
- Graph: click selects, drag moves, Shift+drag onto another node re-links, right-click for a menu,
  wheel zooms, drag empty space pans. All estimated (the original's exact bindings weren't readable).

## Skin and Spine tabs, wires, copy/paste (picture 38)
- Skin:Radius:Length kill ratio (fn 0x140141d60, read at +0x488): when the ratio is above 0, the skin type isn't Spine only (3) and (radius <= 0 or ratio < length / radius), the branch is removed ("1Branch removed (length/radius larger than kill ratio)"). Default 500. Used in gen.rs process.
- Skin:Radius:Length compensation (fn 0x140141d60, read at +0x480): c = compensation x radius x 2.0 (const 0x14102c9a0 = 2.0); amount = 1 - clamp((length - c) / (c x 5.0), 0, 1) (const 0x1415434c8 = 5.0). Where the original applies the amount wasn't found; TreeCraft thins the radius by up to half (estimated).
- Estimated (no formula found in the original yet): Visibility, Light seam reduction, Skin Roll, Skin Smooth, Welding (Offset, Spread, Blend), Subdivision for SubD skin types, Intersection Texture Blend, Squash, Splits, Spine Alignment, Unify, Early Turbulence, Allow forces, Match one v tile, Shape Control (on when its Size:Absolute is above 0) with Shape scale and Stop shape control.
- Generation Sweep, First and Last take any value; spots off the parent (below 0 or above 1) are skipped.
- WireShaded / Wireframe: lines 1.8 px by default (Preferences > Viewport > Wire thickness), colours editable there, selected generator's lines 35% toward white (Selected wire brightness).
- Every property group header has Copy and Paste buttons.

## Segments tab, Spine only, UV preview (picture 39)
- Property tables (fn 0x140140870): Segments:Radial:Absolute is a whole number (type 3, 0..100000, flags 0x02|0x01 = parent and second curve); Segments:Radial: + Relative is a number (type 4, 0..max float). The value table index for a definition at offset D is (D - 0x40) / 0xA8 x 8 (checked against Skin:Type 0x820 -> 0x60, Length compensation 0x5EC0 -> 0x480, Length kill ratio 0x5F68 -> 0x488 read in fn 0x140141d60).
- Estimated: Accuracy = spine growth steps (Accuracy / 4, 4..64; 50 -> 12); Length segments = "+ Relative" (TreeCraft's length segment count) + Absolute x length; Weld scalar crowds segments toward the base (u^weld); Optimization drops points turning less than Optimization x 20 degrees; Radial = Absolute + round(+ Relative x base radius x 4).
- Skin:Type "Spine only": no bark; each spine is drawn as a yellow line with a mark at every segment; its node has a black header and a black badge with a yellow chain (after the original's spine-only node icon).
- UV preview: the material shown follows an Inherited Materials entry up to the parent, as the bark does.

## Curves along the branch, wire balls, movable Preferences (picture 40)
- Second curves read along each branch's own length (0 base .. 1 tip), as SpeedTree's Profile curve: Segments:Length:Absolute (yellow) sets how densely the length segments sit (points placed by the curve's running total; high at the left = more at the base); Segments:Length:Optimization, Skin:Squash Amount / Rotate, Skin:Welding:Spread:Amount, Skin:Light seam reduction, Skin:Subdivision:Relax scale and Spine:Shape:Ancestor (keeps turning toward the parent's direction) scale their value along the branch. Already along the branch: Gravity, Noise Early / Late Amount, Skin:Radius. Parent (green) curves scale every setting by where the branch sits on its parent (extras now start from the original's default, so their curves work too).
- Viewport corner, right to left: shading balls, wire-mode balls (Scribed, WireShaded, Wireframe; click again = Standard; still in Render), Selection bar (Solid fill / Outline / Both at one click, colour chip opens colours and amounts).
- Preferences: drag the title bar to move, any corner to resize (at least 620 x 420); kept for the session.

## Default curves, radial curve, Node Editor preferences (picture 41)
- Every property definition writes two default curve presets at +0x48 (Parent) and +0x4C (second curve), numbered from 1 in the curve editor's preset order (seen in fn 0x140140870: Skin:Radius:Absolute +0xA60 = 1, +0xA64 = 5; Segments:Radial:Absolute +0x910 = 1, +0x914 = 1). Read for every property by %TEMP%\tc_scan\presets.ps1 into stcurves.rs DEFAULT_CURVES (e.g. Skin:Radius second curve 5 = Linear decay - the original's radius taper; Welding second curves 5; Growth:Transitions 12 = S-Curve; Spine:Break:Chance parent 9 = Droop; Wind:Scalar 6 = Exp growth).
- A new curve starts as its default; a property with a non-flat default uses it even before a curve is drawn. Skin:Radius is left out (TreeCraft's Tip radius does that taper). Spine:Noise:Late:Amount's second curve defaults to Linear growth (the person's request; the original writes none there).
- Segments:Radial:Absolute's second curve changes the count around the branch along it; rings of different counts are stitched with a zipper.
- Preferences > Node Editor: node style (Rectangle, Rounded, Circle, Ellipse, Hexagon, samples to click), background colour, grid (Dots, Lines, Crosses, None) and spacing, wire style (Curved, Straight, Angled) and thickness, node size, show counts.

## Lighting, sky, ground and shadows, light controller, height indicator (picture 42)
- The original's light (fn 0x140292fb0): Environment Preset, Directional Color (default white) and Intensity, Ambient Sky 0x5391d3, Horizon 0xb2e3ff, Ground 0x8a8570 and Intensity; Ambient Occlusion Brightness and Contrast (default 0), Min 0.25, Max 1, Computation Render / Clear; Shadows Quality (Disabled, Low, Medium, High, Very high quality - table 0x14178e050, default Medium) and Ground weight 0.3. Presets are read from app_data/light_presets.xml (fn 0x1402922b0): Daylight (2.0, 0.4, altitude 0.5), Bright sun (4.0, 0.3), Dusk (2.0, 0.3, altitude 0.8, sun #ffb291), Overcast (0.75, 1.0), Moonlight (0.5, 2.0, sun #acd9ff), with their sky / horizon / ground colours.
- TreeCraft: sun = colour x intensity x 0.5 (Daylight gives the old sun of 1); ambient = Sky above, Horizon level, Ground below (by the normal) x intensity x 1.4; AO = Min..Max, then Contrast and Brightness; Altitude a -> sun height 90 x (1 - a) degrees (estimated). Default sun 45 degrees up, 35 degrees round (a 10 am / 2 pm light).
- Fixed: branch triangles were wound clockwise, so the shader flipped their normals inward and lit the bark from below.
- Ground: a disc under the grid (Preferences > Viewport > Show ground, also Show > Ground) taking a planar shadow of the tree (vertices slid along the sun to the ground; depth test "less" keeps overlaps from darkening twice). Quality: 1, 3, 5 or 8 passes from slightly different suns; Ground weight x 1.5 = how dark.
- Background: Themes > Background "Sky and ground (SpeedTree)" (default) - sky above the horizon, ground colour below, the horizon placed by the camera's tilt - or TreeCraft's dark gradient.
- Light controller under the gizmo: click the bulb, then drag in the viewport to move the sun; wheel = intensity (shown under it); right-click = Lighting page. The fan is a placeholder for the wind system.
- Height indicator (Show > Height indicator): an orange and white staff beside the tree banded every round step, heights written beside it, the full height on a tag at the top.

## Light in Properties, one soft shadow, height line, tips card (picture 43)
- The light's settings (all of picture 42's) are now the Properties panel's "Light" page (Sel::Light), opened by Edit > Lighting, Light > Properties and right-clicking the light controller; Preferences has no Lighting page (pages: Themes, Viewport, Node Editor, Wind, Global).
- Shadow: one shadow (the sun isn't jittered any more); Quality softens its edge with copies shifted sideways by 0.4 / 0.6 / 0.8 % of the tree's height; the shadow sits 0.3 % of the camera distance above the grid and the ground 0.4 % below it.
- Height indicator: a thin soft line with ticks and heights, a small tag with the full height, and a hiker 1.8 units tall (TreeCraft's own figure) at its foot.
- Light controller and fan: upper left, under the view menu. Tips: the "?" at the viewport's bottom left (and Help > Controls) opens a card of controls by area.

## Solid hard shadow, shadow presets, person, Node Editor in Themes (picture 44)
- Shadow: one pass, hard, solid - drawn in the ground's own colour (or the background's past the ground's faded edge) darkened by Ground weight x 1.6, so overlapping parts can't double up and flicker; it sits 0.2 % of the camera distance below the grid (ground 0.4 % below), so the grid shows over it.
- Shadow side light ("wrap"): diffuse = max((N.L + wrap) / (1 + wrap), 0); default 0.3 so the shadow side isn't too dark.
- Shadow presets (Light > Shadows > Style), TreeCraft's own settings in the style of games: Uncharted style (soft), Red Dead style (realistic), Zelda style (bright, painterly), The Last of Us style (moody), Ghost of Tsushima style (warm, airy) - each sets wrap, ambient intensity, ground weight, AO min and contrast.
- Person for scale: an ordinary adult standing at ease (TreeCraft's own figure), 1.8 units tall.
- Preferences: the Node Editor settings are under Themes > Node Editor with its colours; pages are Themes, Viewport, Wind, Global.

## The original's preference tabs, shadow picture, reference figure (picture 45)
- The original's Preferences dialog (fn 0x140047920; its texts at 0x14102dca0..0x14102e470): General (Display scaling, Warn about node edit losses, Use multiple processors, Always use native file dialogs, Autosave: Enable / Notify in console / Interval (min)), Tree Window (Hide selection indicator on edit: Always / When wind is on / Never, Show fan, Size of height indicator, Navigation: Control scheme Default / Autodesk Maya / Autodesk 3ds Max, Reverse zooming / rotating / panning), Property Bar (Use sliders where possible, Use group stacking, Animate scrolling, Group click: Slams to top / Reveals), Render (Multi-sampling Disabled / 2x / 4x / 8x - applies to new windows, Shadow anti-aliasing samples 1 / 5 / 9 / 17 / 25, Max texture resolution 512..8192, Flip normals on backsides), Data (usage reporting).
- TreeCraft: all are working: display scaling multiplies the UI scale; node-edit warning when a change moves a generator's nodes; multiple processors decode a tree's pictures in parallel when it opens; non-native dialogs open in the folder used last; autosave keeps the last session every Interval minutes (status + console note); hide selection while a value is being changed; fan shown or not; height indicator marks scaled; Maya (Alt + left / middle / right) and 3ds Max (middle pans, Alt + middle orbits, Ctrl + Alt + middle zooms) controls and reversals; number fields without the dial; group stacking (opening one closes the others); glide scrolling; a group opened by a click scrolls to the top or into view; multi-sampling from the next start; the shadow drawn into a picture 1 / 1.5 / 2 / 2.5 / 3 x the viewport for 1..25 samples and laid over the ground once (smooth edges, no flicker); pictures scaled to the max resolution (reloaded when changed); back faces lit as their own side or like the front. Data: TreeCraft never sends anything, so there's nothing to switch. Defaults are TreeCraft's choices (the original's weren't read).
- Shadow presets: Default (TreeCraft's starting look) at the top, "(custom)" last.
- The person for scale is the person's own reference figure (assets/human.png, cut from picture 45).

## Freehand bend controller, world origin (picture 46)
- Freehand mode puts a controller on the selected trunk or branch generator (drawn on its first node): a green top handle, a blue band, a pink pivot bar. Dragging the top aims the band from the pivot at the mouse: the spine above the pivot turns round the axis between its straight and aimed directions, a little more at each step along the band (share (s - pivot) / (top - pivot), raised to Bend shape), keeping its length; past the top it keeps that direction. Dragging the band slides pivot and top together along the generator; dragging the pivot moves only it (the band stretches or shrinks). Kept as Freehand:Lower / Upper / Angle / AxisX-Z / Shape in the generator's settings; every node of the generator bends the same way in the world. Panel: the same values as sliders (direction as degrees round the vertical), Reset bend, Reset generator to default; Ctrl + drag still draws new branches.
- World origin: a disc at (0, 0, 0) in Themes "World origin" colour (radius a tenth of the tree's size, at least 2.5), lit with the picked colour while the Tree node is selected.

## Kept bends, new controller look (picture 47)
- Starting to move the band or the pivot while the controller holds a bend keeps that bend (copied to Freehand:Kept<i>:..., Freehand:KeptCount) and the controller starts a new straight one; the spine applies the kept bends in the order made, then the controller's. Panel: Kept bends count, Remove the last kept bend, Reset all bends.
- Controller look: a glowing band shading from cyan (pivot) to green (top) with beads, a pink pill-shaped hinge at the pivot, a ringed green knob with bend arrows at the top, all lighting up under the mouse or while dragged; a tag shows the bend and how many earlier bends are kept.

## Rename select-all, click-away, back arrow (picture 48)
- Renaming a material or mesh (double-click or Rename) starts with the whole name selected and highlighted: the first typed letter replaces it, Backspace clears it; arrows/Home/End drop the selection, Ctrl+A selects all again.
- A click on empty viewport space (Generator mode) returns the Properties panel to its default view from any panel (material, mesh, light, window), not only from a generator.
- Properties header: a back arrow left of the title goes to the panel shown before (the selection history, same as Alt+Z), or to the default view when there is none.

## Global and Window properties in the Properties panel, title bar (picture 49)
- Global properties = the Tree generator's panel, laid out like the original's "Properties - Tree" (names from the original's strings at 0x141096e30-0x141098a00): Generation (Shared: Size scalar; Geometry: Branches/Caps, Leaves/Fronds/Meshes, Subdivision = Triangles | Quads), Shape (Radius, Sink, Roll), Subdivision (Level 0, Relax 0.25), Dynamic LOD (Enabled, Number 3, Branches/Decorations/Leaves/Fronds, Leaf Settings: Grow scale 2, Jumble 0.1, Seed 15000), SpeedTree SDK (User data), Lightmap (Target resolution 128 of 32..2048, Display multiplier "x1 (Same as target)"), Compute Flags (Vertex colors), Vertex Color (0, 0, 1), Proxy Collision (Automatic, Scale 1, Cull, Restore culled). Working: Size scalar scales the whole tree, Sink lowers it, Roll turns it (degrees), Radius spreads trunks, Dynamic LOD Enabled/Number limit the preview LOD. Faint rows are kept and saved, not used yet.
- Window properties = the original's "Properties - <scene>" panel (strings at 0x1410b9480-0x1410ba350): Viewport (Layout One | Two (side by side) | Two (over under) | Four; Grid lines color = the theme's grid colour; Grid spacing 10 = 2.5 TreeCraft units; Lightmap view % 0.3; Background Style Ambient light | Solid color | Full frame image | Letterboxed image | Stretched image | Spherical panorama, Color, Image, Panorama Adjustments Brightness / Contrast / Rotation), General Rendering (Transparency Best available (A2C if possible) | Alpha test only | Blending only | Alpha test and blending; Anisotropic filtering x16; 3D icon scale 2.8), Manipulator (Mode Translate | Rotate | Scale, default Rotate; Coordinate system Global | Local; Size scale), Screenshot Safe Frame (Show, Width 1024, Height 1024: drawn as a frame with the outside dimmed), User Shader Constant 1 (1, 0, 0, 0), Capture Camera (Style Disabled | Interactive | Sequence render, Left X/Y, Middle X/Y, Light azimuth / pitch). Saved with the scene ([window] section); New resets them.
- The home panel's Actions section is left out for now; Preferences no longer lists the Global page (its Viewport page is TreeCraft's own display settings).
- Title bar: "<name> [<full path>] - TreeCraft <version> Beta" like Blender, "* " in front while unsaved changes exist, "(Unsaved)" before the first save.

## Custom cameras (picture 50)
- View menu > Add camera: a camera where the view is (same position, direction and zoom). From the perspective view it is a perspective camera; from Front/Back/Left/Right/Top/Bottom it is an orthographic camera locked to that view (no heading/tilt, only roll). The menu then lists "Camera: <name>" to look through each one.
- Lens: perspective focal length (mm) with sensor width (36 mm default), field of view = 2 atan(sensor / 2 focal) across the width, vertical from the frame aspect; editing the field of view sets the focal length. Orthographic scale = the view's height. Shift X/Y kept (not applied yet). Automatic clipping, or Clip start/end.
- Transform: Position X/Y/Z, Heading, Tilt, Roll (degrees), Target distance (its orbit point when looking through it).
- Frame: presets (HD 1080p, 720p, 4K, Square, Portrait, Cinema 2.39:1, Photo 3:2), Resolution X/Y, Resolution %, picture size, Show frame, Passepartout. Looking through it puts its frame at 90% of the viewport's limiting side, with the outside dimmed by Passepartout and a label (name, size, lens).
- Depth of field: Enabled, Focus distance, F-stop (2.8), Blades (6), Show focus plane; the sharp range uses circle of confusion = sensor / 1500 and scene units as metres: H = f^2/(N c) + f, near = s(H-f)/(H+s-2f), far = s(H-f)/(H-s) (infinite at s >= H). The viewport doesn't blur yet; the focus plane is drawn.
- Display: Icon size (yellow icon, resizable), Show name, Show limits, Lock camera to view (moving the view while looking through it carries the camera; otherwise moving the view leaves it).
- In the perspective view the selected camera shows X/Y/Z move arrows (red/green/blue), a yellow turn ring (left/right turns, up/down tilts) and a centre dot (free move across the view); arrow length follows Window properties > Manipulator > Size scale. Click an icon to select it; Name is renamed in the panel (all selected, typing replaces it). Saved with the scene ([camera] sections).

## Cameras: lens kept off the viewport, guides, undo, select while looking (picture 51)
- Looking through a camera saves the viewport's own view first. Leaving from the menu or "Stop looking through" puts that view back exactly. Leaving by moving the view keeps the new place but restores the viewport's field of view and projection, scaling the distance so the middle stays the same size. The camera's lens never stays on the viewport.
- Guides on the selected camera (Display > Show guides, on by default): a dashed view line with focal length and horizontal x vertical field of view, plus width and height dimension lines with arrows (pixels, and the sensor's size in mm: width = sensor, height = sensor / aspect). When the icon is small on screen, the numbers move to a card beside it.
- Undo / Redo keep the cameras (add, delete, move, every setting); edit names read "Add Camera 1", "Move Camera 1", "Edit Camera 1".
- While looking through a camera, its frame label is a button that selects it, and the view menu has "Select active camera".

## Camera picture icon, guides at full size (picture 52)
- The camera icon is the camera picture the person supplied (attachments/picture-52.png, white background cut away, assets/camera_icon.png), drawn at the camera's place as wide as Icon size on screen (28-170 px) and flipped so its lens points the way the camera looks. A thin yellow view cone with its up mark stays at the lens to show direction; the selected camera gets a soft yellow ring. Clicking the picture selects it.
- Guides no longer depend on the icon's size on screen: the view volume is drawn out to the target distance (dashed edges, the picture frame there, a cross at the target). There is a dashed view line with "focal mm | FOV h x v", an arc showing the horizontal field of view near the lens, and width/height dimension lines beside the far frame (pixels, plus the sensor's mm; orthographic cameras show scene units).

## 3D camera, Export material window (picture 53)
- The camera is now a 3D model drawn with the scene (depth-tested, lit from over the viewer's shoulder). It follows the supplied picture's design in its blue: two film reels with five holes and a hub on each face, a body with a side panel and two buttons, a back knob, a lens collar and an open hood that is darker inside. It is about 1.4 x Icon size long, turned with the camera (lens along its view). The old yellow box in front of it is gone; the selection ring, name, move/turn handles and guides stay.
- File > Export material (F10) opens the original's Render Images window (CRenderModeImageDialog; strings at 0x141089438-0x141089b40).
  - Options: Keep aspect ratio (follows the viewport's shape), Width / Height (4096), Override bkgd (on), Shadows (kept, not used), Streak colors (on), Ground, Clip below ground (kept, not used).
  - Sequence: Use timeline (kept, not used), Include wind (on), Length (s) 10, Frame rate 30, Frames 300 (= length x rate).
  - Images, defaults as the original: "" Material / Color (background 0.16, 0.25, 0.12); Opacity; Normal (0.5, 0.5, 1); Gloss (0.8); AO (white); Subsurface (0.8, 0.88, 0.38); SubsurfaceAmount (white). Every alpha is None with background alpha 0.
  - Sources are the install's render_modes names (Standard, Scribed, AO, Albedo Check, Subsurface Check, Lightmap, Lighting / ..., Material / ..., Vertex Colors / ..., Other / ...).
- OK asks for a folder, then renders each image from the current view off screen, one per frame, and saves <tree>[_suffix].png (sequences add _0001...). Alpha None = opaque where drawn; another source = its brightness. Where nothing is drawn: Override bkgd sets the background colour and alpha. Streak colors fills the colour outward from the drawn pixels (push-pull over halving sizes) so filtering doesn't pick up the background.
- Assets > Export material asset... still writes one material as a .tcmat file.

## Export material window: moves, resizes, works, presets (picture 54)
- The window is moved by its title bar and resized from any of its four corners (min 560 x 470); it stays where it was left.
- Its buttons and drop-downs work: the app blocks the screen behind modal windows, and this window now takes the input itself, as the Preferences window does, while nothing behind it reacts.
- Add Image opens a menu of the render modes, as the original offers them, grouped like the install's render_modes folder: Standard, Scribed, AO, Albedo Check, Subsurface Check, Lightmap, then Lighting / Material / Vertex Colors / Other submenus. The picked one becomes a new image named after it (suffix without spaces), with a background suited to it (flat normal for Normal, white for AO and Subsurface Amount, black otherwise).
- Presets: a Preset drop-down lists the saved ones (%APPDATA%\TreeCraft\export_presets\*.tcexport; picking one loads it), Save preset... writes the current settings and images, and Load preset... reads any preset file. Format: "# TreeCraft export material preset 1", key=value lines, and image=suffix|RGB source|Alpha source|r,g,b|alpha.

## Export material: render from a camera, progress and result (picture 55)
- "Render from" (under Sequence): Current view, or any of the scene's cameras by name (saved in presets as camera=<name>). A camera renders through its own lens with its field of view filling the picture's height; with Keep aspect ratio, picking a camera sets the height from its frame shape. The summary line says which view it renders from.
- After OK, a progress window shows "Picture k of N: <file>", a bar with the percentage, the folder, and Cancel (stops after the picture in hand; saved files stay).
- When it ends, a message says "Export finished" with a green tick (all saved) or "Export finished with problems" / "Export cancelled" with an orange mark. It lists how many pictures were saved, the folder, and any that failed, with Open folder (opens it in Explorer) and OK.
- Camera guides and icons are clipped to the viewport (they no longer run over the panels).

## Gen tab all active, welding off, handles, V + drag light, origin (picture 56)
- Generation tab rows that were kept but unused now act (estimated behaviour; the original's code for them wasn't traced):
  - Shared > Position: shifts every child along the parent by that share.
  - Shared > Rotation: turns them all around the parent (turns).
  - Extend parent: spots stretched past the tip, t x (1 + extend); a child past the tip starts along the tip's direction.
  - Boundaries > Clip (0.025): drops children within that share of the parent's tip.
  - Favor splits (Absolute / Proportional): pulls each child toward the nearest spot where another generator's child grows on the same parent.
  - Align (on) with Align style 1 (default): children's roll counts from the world's up, seen across the parent; style 0 uses the parent's own frame; Align off adds a random turn to each child.
  - Sink: the base pushed back into the parent by Sink x the parent's radius there.
  - Knockout: removes children; chance = (1 - Weight) x Knockout, plus Weight x sqrt(Knockout) for children within Proximity Range of a kept sibling.
  - Anchors: picks the anchor on a mesh parent when the Leaves tab's choice is All.
  - With the defaults (Clip 0.025, Align style 1), the demo tree changed slightly: 1350 -> 1323 leaves.
- Skin > Welding > Enabled is off by default (the original's template has it on); gen.rs reads it with default 0.
- Curve editor handles: grabbed within 18 px (was 12), also from just outside the graph for the end points on its edge; the grabbed point follows the mouse exactly instead of moving by the mouse's movement, so it can't lag. Wider grabs for the camera arrows and ring (11 / 10 px) and the Freehand controller (18 / 17 / 11 px).
- Hold V and left-drag in the viewport: the directional light turns around the tree horizontally only (azimuth, the same rate as the light controller: 0.4 deg per pixel); its height stays. Listed in the viewport's tips card.
- World origin: default colour 0.9, 0.9, 0.6 with alpha 0.2 (pale and faint; an old saved orange default is replaced), no ring around it. Selected (Tree node), it's a little brighter and stronger.

## Trunk sink, zoom through, welding redone, right-aligned labels (picture 57)
- Generation > Sink on a trunk (no parent branch): the base goes down into the ground by Sink x the trunk's own radius.
- Mouse-wheel zoom no longer stops near what it looks at: under 0.5 units away the view's centre itself moves ahead (0.12 of the distance per wheel step), so the camera passes through and can clip into the tree; the near clip plane stays at 1% of the distance.
- Welding (estimated; the original's code wasn't traced), with the original's rows Enabled, Keep failed, Force ray casts, Offset, Spread (Amount, Upper scale, Lower scale) and Blend (Texture, Contrast, Noise). The Blend > Lighting curve isn't there yet.
  - Base: inside the weld zone (parent radius x (1 + Offset)) it widens by Spread Amount x 1.6, more toward the parent's tip (Upper scale) or base (Lower scale).
  - Hugging: it eases onto the parent's surface (the parent taken as a cylinder along its direction at the joint, 1.2% outside it), fully at the surface and none at the zone's end (smoothstep), so the joint never stands out of the parent.
  - Shading: Blend turns the joint's normals to the parent's surface direction (Texture, sharpened by Contrast, ragged by Noise) and its shading to the parent's, with a faint crease.
  - A branch leaving almost along its parent (|cos| > 0.985) can't be welded unless Force ray casts; a failed weld drops its bark unless Keep failed.
- Property names in the Properties panel and on the Preferences pages are right-aligned against their controls, as in the original; group and section headings keep their alignment.

## Welding: dissolving texture blend and denser joint (picture 58)
- Texture blend (TreeCraft's own method):
  - A welded base dissolves into its parent's bark: every vertex of the weld zone carries a fade, strongest where it lies on the parent, sharpened by Contrast, ragged by Noise, scaled by Texture.
  - The fade rides in the colour's alpha below the selection mark (unselected 255..235, selected 128..108).
  - The shader compares it with three octaves of 3D value noise (world position x 2.3, 6.2 and 18.2) and leaves out the pixels where the fade wins. The parent's own bark shows through in an irregular, bark-like pattern, with no blending or sorting.
  - A thin rim along the edge is shaded down to 84%, like a crease in the bark.
- Joint segmentation:
  - With welding on, the weld zone (parent radius x (1 + Offset)) gets 8 + 6 x Offset extra rings (6..32), packed toward the parent (spacing ^1.35), and the rings there go round in twice as many steps (up to 64), joined to the rest by the existing ring zipper.
  - A bigger Offset gives a longer, smoother weld with more rings.

## TreeCraft's weld solver: boolean cut, fillet, segment controls (picture 59)
- The parent is taken as a cylinder along its direction at the joint.
- Weld zone: from the parent's middle to where the branch's lowest side leaves it, (pr + r0 |cos|) / max(sin, 0.25), plus Offset x pr of fillet. A shallow-angled branch gets a longer zone.
- Boolean cut: each column of the base (one angle round the branch) is cut where it enters the parent. The crossing is found by marching 40 steps along the column, then halving the step 10 times, and is cached per column.
  - Every vertex before the cut sits at the cut point on the parent's surface (0.3% outside it), so no mesh is left inside the parent.
  - A final check pushes any vertex that would still be inside back out to the surface.
- Fillet: after the cut the base widens (Spread x 1.6, shaped by Upper / Lower scale) and settles 90% of the way down onto the surface. It eases out over Offset-based length pr x (0.35 + 0.6 Offset), with the falloff (1-u)^2 (1+2u).
- Blend (normals, shading, the dissolving fade) follows the fillet's hold on the surface.
- Welding > Segments (TreeCraft's own rows):
  - Rings: extra rings in the weld zone; 0 = automatic, 8 + 6 x Offset.
  - Ring bias (1.35): how tightly they pack toward the parent.
  - Radial detail (2): how many times more steps the rings in the zone go round.
- Tested: cargo test weld welds a branch onto an upright trunk at 90, 60, 45 and 30 degrees, and no vertex comes within the trunk's radius.

## Weld texture fade off for now (picture 60)
- The dissolving texture fade (picture 58) left out pixels on the welded base, so a gap showed between branch and trunk. It's switched off (gen.rs TEXTURE_FADE = false) until texture blending is taken up again; the rule is kept in the code. The weld mesh, fillet, normals and shading are unchanged; the base now shows its bark all the way to the trunk.

## Specular one value, weld Push, Skin sub-tabs, main tab look (picture 61)
- Material Specular is one value (0..1) on the material card and in the Properties panel; the three colour channels are kept equal under it.
- Welding > Push (TreeCraft's own, -0.5..0.5, default 0): the surface the weld meets moves into (-) or out of (+) the parent by that share of its radius. It is used for the cut, the fillet and the never-inside check, so a weld can close a gap on a parent whose surface isn't round at the joint (a coarse, faceted trunk sits inside its round radius).
- Skin tab sub-tabs: All, General (the rows above the sections), then one per section (Radius, Welding, Subdivision, Intersection, Squash, Splits). Only the picked one's rows show; TreeCraft's extra Skin rows go with All and General. Other main tabs have none yet (to follow if the person likes them).
- Main tabs look distinct: solid rounded buttons on a dark strip, the picked one in the accent colour with a light line along its top. Sub-tabs are plain smaller words with an accent underline under the picked one, above a thin divider.

## Even Push, sub-tabs everywhere, Blender-like deselect (picture 62)
- Welding > Push now moves the finished weld edge along the parent's surface direction by Push x the parent radius, weighted by the fillet's hold (1 at the cut, easing to 0). The cut is found on the parent's own surface, so the upper and lower sides move alike. Tested: gen::weld_tests::push_moves_the_whole_edge (Push -0.2 brings both sides inside 0.9 of the radius).
- Sub-tabs on every generator tab but All, whenever a tab has more than one part (General plus its sections). Each tab keeps its own pick (branch:<tab> / leaf:<tab>). On the Skin tab the Intersection rows (Texture Blend) show under Welding, and Intersection no longer has its own sub-tab.
- The same tab looks across the app: the Generation / Materials / Meshes tabs use the main-tab style (accent fill, light top line); the material card's Settings / Meshes use the sub-tab style (accent underline).
- Selection like Blender:
  - A generator picked: highlighted, its settings shown.
  - One click on empty viewport space: the highlight and outline go, but its settings stay in the panel, still editable. The panel's subtitle says "not highlighted (click empty space again to deselect)".
  - A second click on empty space: fully deselected (the default panel).
  - Picking anything brings the highlight back. Materials, meshes and other panels still go straight back to the default view on one click.

## Scribed as a plain wireframe, double-click keeps the camera (picture 63)
- Render > Scribed: the model is plain white with no texture (0.97, darkening to 82% toward grazing angles so the shape reads), with every triangle edge drawn over it as thicker lines: 1.6 x Preferences > Viewport > Wire thickness, at least 1.6 px, strips facing the camera like WireShaded's, in the theme's Scribed colour.
- Double-click on a generator: the camera stays exactly where it is (same place, same distance to what it sees). It only turns to look at the clicked spot, which becomes the point the view orbits around, at that distance. Before, it halved the distance and never went under 1, which snapped a close-up view back out. An orthographic view keeps its direction and zoom and slides the spot to the middle.

## Picture 65: duplicate, leaves on a trunk, fronds, cameras, Window properties, Node mode
- Duplicate (Ctrl+D, Ctrl+C then Ctrl+V): the copy brings every generator under it along (each with a new id, 80 px to the right in the node graph), is shown even if the original was hidden, and grows from seed + 97. Ctrl+C remembers the selected generator; Ctrl+V adds a copy of it (or of the selected one when nothing was copied).
- Leaves whose chosen mesh has no shape yet (no cutout outline, no loaded file) use the plain card instead of drawing nothing.
- Frond (Leaves > Frond, on for Add > Fronds): one flat card per parent, from First to Last along the parent's spine, in the plane of the spine and its side direction, so it bends with the parent. Width = Leaves > Size x Size scalar x Deformation Scale X, widest in the middle and 35% at both ends (estimated). U runs across, V along. Steps = parent points x span, 6 to 64.
- Cameras: Hide in viewport (camera panel, or the toolbar's Scene objects menu with Hide all / Unhide all / each camera ticked while shown). Hidden cameras can't be clicked and aren't drawn, but still render. A double-click on a camera centres the view on it like on a generator (the camera stays put; the clicked spot becomes the orbit point).
- Camera preview: while a camera is selected in a perspective view (and not looked through), the top of its panel shows what it sees, live, 480 px wide at its frame's shape (max 320 px tall in the panel), with its own lens, the ground and the tree.
- Window properties: Layout splits the viewport (Two side by side / over under: the main view plus Front; Four: main top left, Front, Right, Top). The extra views are orthographic, framed on the whole tree (1.15 x its height or footprint), with the grid when shown; the mouse works in the main view. Manipulator > Mode is the same as the toolbar's Gizmo menu. 3D icon scale scales every camera's drawing (2.8 = its own Icon size). Still not used: Lightmap view % (no lightmap view), Anisotropic filtering (macroquad sets no anisotropy), Coordinate system, User Shader Constant, Capture Camera.
- Node mode: a click (no drag) picks a node; dragging anywhere else orbits, pans and zooms as in Generator mode. The picked node shows a gizmo at its pivot (where it sits on its parent): a yellow Move arrow along the parent there (one control; the node slides along the parent, staying on its surface: slide share of the parent's length, -1..1), a blue Rotate ring (turns it around the parent: roll in turns) and a red Scale square (length and radius x the change in distance from the pivot, 0.05..10). Gizmo size follows Manipulator Size scale (70 px x scale).
- Node mode panel: the same tabs and properties as Generator mode, applied to the picked node only. Values changed there are kept as that node's own values (saved as editp.<node>.<field>) and listed under "Own values"; Reset this node clears them. The old Length x / Radius x / Angle / Roll rows are gone (the gizmo does those).

## Node icons (picture 66)
- Generator nodes show TreeCraft's own icons in their discs (Circle style) and in the Rounded style's cap, drawn from shapes at draw time in white on the kind's header colour, with details in the header colour at 62% brightness: Tree (layered crown of five clumps over a straight trunk on a ground line), Trunk (tapering trunk with three root flares, a stub branch, a cut top with a ring and two bark grooves), Branch (a forked twig with side shoots ending in bud blades), Leaf (a pointed blade on a stalk with midrib and four pairs of veins), Frond (Leaves > Frond on: an arching stem with paired leaflets shrinking toward its tip), Force (a curved push arrow), Collision object (a sphere with its equator). The icon spans 0.9 x the disc's inner radius. Nodes with no icon keep their first letter. Preferences > Node Editor's style previews show the Trunk icon.

## Node mode look, rotate rings, box selection (picture 67)
- Node mode: no yellow balls at the picked node's base and tip; the selected generator's outline turns orange (1.0, 0.55, 0.12) instead of the Selection colour while in Node mode.
- Rotate gizmo: three rings at the pivot, hs x 0.6 across on the screen, around the node's own axes: Y along the node (green: spins it on its own axis, the node's own Skin > Roll in turns), X across the plane it shares with its parent (red: tilts it, angle offset, 1 = 180 degrees, -1..1), Z the third (blue: swings it around the parent, roll in turns). Near halves are solid, far halves at 30%. An outer white ring (hs x 0.74) facing the viewer turns it around the parent as before. Turning follows the screen angle swept around the pivot, flipped when the axis points away from the viewer. Move and Scale are unchanged.
- Generation tab: a left drag on empty space draws a selection box; every generator whose node touches it is selected (Shift or Ctrl keeps the earlier selection). Ctrl+click adds or removes one. Dragging one selected node moves them all; Delete deletes them all; Ctrl+D duplicates them all. The middle button pans (left drag on empty space no longer pans). Properties show the first selected generator.

## File extension, mode buttons, Export tab (picture 68)
- Trees save as .tcm ("TreeCraft model", like the original's .spm); Open also accepts older .tctree files. Save incremental keeps whatever extension the file has (new trees: .tcm).
- Modes: one full-width row under the panel title with four large rounded buttons (30 px tall): Generator (blue 0.26, 0.52, 0.93), Node (orange 0.96, 0.56, 0.14, matching Node mode's orange outline), Freehand (green 0.33, 0.72, 0.42) and Export (purple 0.62, 0.42, 0.92). The active one is filled with its colour; the others are dark with a coloured strip. Tab steps Generator > Node > Freehand > Generator and leaves the Export tab.
- Export tab (Ctrl+E, or the viewport toolbar's Export): Export Mesh (File type: Autodesk FBX, Wavefront OBJ, SpeedTree XML; "Only <selected> and below"), Grouping (Hierarchy, Material, Geometry type, Generator), Include (Geometry; Branch spines as polylines for OBJ and XML), Transform (scene unit Meter; convert to Meter/Centimeter/Millimeter/Inch/Foot; +Scale; Swap YZ; Flip X/Y/Z; Flip V texcoord; an odd number of mirrors reverses the triangle winding), Textures (copy each material's texture beside the file), Format-specific (FBX axis Y-up or Z-up), triangle and vertex counts, Export....
- FBX: binary 7.4, one model per group (normals and UVs per corner, one material each with its diffuse colour and texture file); Hierarchy parents each generator's model under its parent generator's. Checked by opening it in Blender 4.4: three meshes Trunk > Branch > Leaf with UVs and materials. OBJ: one object per group, usemtl, a .mtl beside it (Kd, map_Kd). SpeedTree XML: the original's element names (SpeedTreeRaw, Objects, Object with ID/ParentID/Name, Points X/Y/Z, Vertices NormalX/Y/Z TexcoordU/V, Triangles PointIndices/VertexIndices) in a nesting TreeCraft chose (an estimate), plus a Materials list.
- File menu: Export mesh and Export selected as mesh removed (the Export tab does both).

## Where the mode buttons sit (picture 69)
- Preferences > Property Bar > Mode buttons: Top (default), Left, Right or Bottom; saved with the preferences and reset by "Reset Property Bar Preferences". Colours unchanged.
- Top: a 40 px strip right under the menu bar across the window, four 128 x 30 buttons from the left; the panels and viewport start below it.
- Left / Right: tabs down that side of the Properties panel only (96 px column, buttons 90 x 34, 40 px apart); the panel's content gets the rest of its width.
- Bottom: a row along the foot of the Properties panel only (42 px), the content above it.
- Picture 70 changes: the setting moved to Preferences > Themes > Mode buttons (above Presets) and left the Property Bar page. Top is now a row inside the Properties panel under its "Properties" title (four equal buttons across the panel, 30 px tall), not a strip across the window. Left and Right are narrow vertical tabs (34 px column, each tab as tall as its label + 30 px, at least 64 px, 4 px apart) with the label turned on its side reading bottom to top and the colour strip on the outer edge.

## Closed tips, no see-through bark (picture 71)
- Every branch tip is now closed by a low dome: a point half the tip radius past the last ring, joined to that ring (welded or not). Skin > Cap ends now only adds the base cap (the base sits in the parent, so it stays open by default). A test checks that no edge near the tip is open, with and without welding and Cap ends.
- The shader no longer reads the vertex alpha as Welding's texture fade. That fade was already off in the geometry (TEXTURE_FADE false), but any alpha just under 1.0 (0.92 to 1.0, or 0.42 to 0.5 when selected) was still read as a partial fade and dropped pixels where a noise pattern fell below it, leaving small see-through specks in the bark.

## Solid bark, tight weld (picture 72)
- The remaining bark holes came from the material: new materials start with "Use texture alpha" on (cutoff 0.33, as the original's), and the person's bark texture keeps other data in its alpha. Now, at each rebuild, a material used only by trunk and branch generators (their material and branch/extension material lists) and by no leaf generator or mesh cutout is drawn solid: no alpha cutoff in the view, its shadow or the selection outline, and it isn't treated as a leaf (no leaf flutter or see-through light). Leaf materials keep their cutout. Not saved; the checkbox stays as set.
- Weld: the parent is drawn with flat facets, which sit inside its round radius by r x (1 - cos(pi / sides)) (about 5% with 10 sides), so a base fitted to the round radius floated over the facets and left a crease. The weld now fits to r x cos(pi / sides) x 0.97 (sides = the parent's Segments: Radial).

## Weld fillet (picture 73)
- The old shape widened the base by Spread (widest right at the parent, so it bulged out where the branch leans away from the parent) and then squeezed it back toward the parent with a falloff that wasn't tangent to either surface (so it folded in at the tight crotch). Both are gone.
- Now each column around the branch (one angle) is a fillet: C is where the branch's own surface (not widened) meets the parent; T1 lies fsize further along the branch; T2 lies fsize along the parent's surface, away from the branch (the column's outward direction laid flat on the parent's surface at C, put back onto the surface). The column runs from T2 to T1 along a cubic curve whose handles reach 55% of the way to C, close to a circular arc, so it is tangent to the parent at T2 and to the branch at T1 and always curves inward. The weld zone's rings are spread along it (Ring bias still packs them toward the parent). Normals turn from the parent's surface direction to the branch's along the curve (smoothstep). Push, Blend, ambient darkening and "never inside the parent" work as before.
- fsize = branch base radius x (0.2 + Spread Amount x 6 x side scale) x (0.5 + 0.5 x Offset), at least 0.05 x the radius. Side scale blends from the middle of Upper and Lower scale to Upper scale for columns facing the parent's tip and Lower scale for columns facing its base, by how far the column leans that way. With the person's values (Amount 0.13, Upper 0.46, Lower 1.45, Offset 1.2) that is about 0.6 x the radius on the upper side and 1.4 x on the lower side.
- The weld zone reaches as far as the furthest column leaves the parent, plus 1.1 x the largest fillet.
- A test checks, at 90, 60 and 45 degrees, that along every column the distance from the branch's axis only shrinks from the parent to the branch's radius (no bulge) and never drops under it (no fold).

## Picture 74: roll, First/Last, colours, gradient, two-sided, Edit Map
- Spine > Orientation > Roll on a trunk standing on the ground turns the whole trunk (bends included) around the upright through its base by Roll turns (plus its Node mode roll). Branches already rolled around their parent.
- First below 0 or Last above 1: a child that would land off the parent now sits at its base (below 0) or at 1 - Boundaries > Clip from the tip (above 1; at the tip with Extend parent), instead of disappearing. Interval/Phyllotaxy walks keep to 0..1.
- Colour fields everywhere (Properties rows and the material slots) are swatches only, no numbers; clicking one opens the colour wheel beside it (closing on a click outside; its colour joins the recent colours). The panel under the wheel gets no clicks while the mouse is over it.
- Material Color gradient: the wheel opened from a material's Color offers "Gradient along the branch" (2 colours, linear): Base (the Color) and Tip buttons pick which end the wheel edits, Flip reverses it, and a preview bar shows it. On, each branch skin runs from the base colour at its start to the tip colour at its end (written into the vertex colours; the material's tint is white meanwhile). A picture in the Color slot turns the gradient off and the Color tints the picture as before. Saved (grad_on, grad_color, grad_flip).
- Two-sided: a material with Two-sided off now shows only front faces (the shader drops back faces), as the checkbox says; before only the global "Disable two sided rendering" did.
- Bark holes: a leaf mesh's reference material (the picture its cutout is traced from) no longer counts as a leaf material, so a bark used that way still draws solid.
- Edit Map (a click on a slot that has a picture; an empty slot still asks for one; right-click clears): the file with Browse..., Reload and Clear; adjustments by map type, each slider with a button putting it back, and Reset all; a preview of the map as the material uses it, with its size. Colour maps (Color, Subsurface, Custom): sRGB to linear (off: values brightened by power 1/2.2), Invert, Invert R/G/B, Brightness (adds), Contrast (scales around 0.5 by 1 + value), Saturation (x 1 + value), Red/Green/Blue (add to the channel), Minimum/Maximum (output range). Normal maps: Invert, Invert R/G/B (green flips up/down), Normalize. Value maps (Opacity, Roughness, Specular, Metallic, Subsurface%, AO): Channel (luminance, red, green, blue, alpha), Invert, Brightness, Contrast, Minimum/Maximum. Applied before the material's own adjustments; saved per slot (slotadj lines). The window moves by its title bar and closes with x, Escape or a click outside.

## Picture 75: live gradient, movable wheel, copy/paste, Edit Map corners, texel density
- The gradient shows in the viewport while it's edited: any change to a material's Color (or its gradient) rebuilds the branches at once. The tip and base caps take the gradient's colours too (the tip cap was plain white before). A test checks a red-to-blue gradient: red at the trunk's base, blue at its tip.
- The gradient has its own base colour (grad_base, saved): Base and Tip edit the gradient's two ends, and the plain Color stays as it was, so turning "Gradient along the branch" off gives back the colour set before. Turning it on starts the base from the plain colour; the tip keeps its last colour.
- The colour wheel has a title strip ("Colour - drag to move"): drag it to move the wheel anywhere. Under the wheel, Copy colour / Copy gradient and Paste: a copied gradient pastes onto another material's Color (turning its gradient on); a copied colour pastes into the colour (or the gradient end) being edited.
- Edit Map resizes from all four corners (14 px grips, drawn as three short lines), at least 600 x 380; the preview fills the space.
- Texel density view (the viewport's shading drop-down, under Lighting): on/off; size 256, 512, 1024, 2048 or 4096 (one checker cell per 64 texels: 4 to 64 cells across UV 0..1; the picture is made at most 2048 pixels across with that many cells); pattern B&W, B&W labels, Colour, Colour labels (hue across the columns, brightness alternating) or Custom (a picture of the person's own, Choose...). Labels are a column letter and a row number in a 3 x 5 pixel font, drawn mirrored so they read the right way round on the trees' UVs. While on, every generator draws with the checker (tint white, no alpha cutout, no normal map), with the viewport's lighting.

## Picture 76: checker look, menu tiles, gradient off
- Checker view shows colour only: no normal map and no bump made from the picture's brightness (Bump 0), so the labels no longer look embossed.
- Patterns: Grey checks (dark 0.24 / light 0.62 grey, like Blender's default checker); Grey with labels (a column letter and row number per cell, its colour turning in 8 hue steps along the diagonals: hue = ((column + 3 x row) mod 8) / 8, saturation 0.85, bright on dark cells, darker on light ones); Coloured checks (a soft rainbow sweeping diagonally, hue = (column + row) / (2 x cells) x 0.85, saturation 0.55, value 0.66 / 0.9 alternating, each cell outlined at 80% brightness and every fourth line at 55%); Coloured with labels (white on dark cells, near-black on light).
- The drop-down's Texel density part: the sizes as one rounded segmented control (tooltip: texels and cells across), the patterns as 44 px picture tiles (a preview of each checker at 512, and a Custom tile showing the chosen picture, or a picture-with-plus sign before one is chosen), with names in tooltips and the chosen one written under the tiles.
- Gradient: turning "Gradient along the branch" off now gives back the plain colour the swatch had (white by default), not the gradient's Base colour.

## Picture 77: texel menu, gradient wheel, material preview
- Texel density: no line or Choose... under the pattern tiles; the Custom tile picks the picture (right-click on it picks another; its tooltip names the file).
- A colour wheel with a gradient (a material's Color) no longer closes on a click outside it; every wheel has an X at the right of its title strip (plain colours' wheels still close on an outside click too).
- Blend point slider under the gradient bar (0.05..0.95, default 0.5, saved as grad_mid; a white marker under the bar shows it): where along the branch base and tip meet half way. The colour at a spot t along the branch (0 base .. 1 tip) is base -> tip at f = 0.5 x t / mid before the blend point and 0.5 + 0.5 x (t - mid) / (1 - mid) after it. Flip measures it from the other end.
- Material preview: one preview, the sample in a ring stand (TreeCraft's own design): a white upright ring (radius 1.38, tube 0.14) on a short neck and a round base, the sample inside it: a ball for bark and other materials, two crossed two-sided cards for leaf materials (texture alpha on), so cutouts and both sides show. The Sphere/Plane/Cylinder/Custom choice is gone. The camera sits 6.2 back (wheel zooms, drag turns, double-click resets). The light stays at the viewer's upper right whichever way the sample turns: its direction = 0.6 right + 0.75 up + 0.45 toward the viewer, from the preview camera, not the scene's sun.

## Picture 78: checker labels, preview faces, snug ball
- Checker labels at 2048 and 4096: each label's letters now shrink until it fits its cell (scale = the smaller of cell / 14 and (cell - 4) / (4 x letters), at least 1), so long labels like "AF32" show instead of being left out; every cell has its label at every size.
- Material preview: the ball and the stand were built inside out (their triangles faced inward), so a one-sided material looked lit from inside and a two-sided one lit from the wrong side. Their triangles now face outward, so one- and two-sided show the same lighting from the fixed upper-right light.
- The ball fills the ring (radius 1.2 against the ring's inner edge at 1.24). The view starts a little turned (0.3 radians; double-click goes back to it).
- Picture 79: the preview object is only the ring and the ball (neck and base gone). The ring is thicker (tube 0.26, centre radius 1.46, so its inner edge sits at 1.2, tight on the ball). The ball is slightly flattened toward the viewer (radius 1.2, depth x 0.8, normals adjusted). Leaf materials use the same ball (no cards): their alpha cutout makes it see-through, so one-sided and two-sided look different. The camera sits 5.4 back aimed at the ring's centre, so ring and ball fill the preview's height.
- Picture 80: the ring is a little thinner (from 1.2 to 1.56: centre radius 1.38, tube 0.18) and the camera starts 4.4 back, so the ring fills the preview's height. "TreeCraft" is written on the front of the ring's lower arc in light grey bold letters (Inter at 44 px, drawn six times a pixel apart for bold, colour 0.6 grey on the white ring), from a 2048 x 256 picture wrapped round the ring (letters centred 3/4 of the way round, on the tube's front); it turns with the ring.
- Picture 81 (Window properties > Layout): each extra view has a drop-down in its top left corner choosing what it shows: Perspective, Front, Back, Left, Right, Top or Bottom, in any layout. The choice is kept with the window properties (Viewport:Pane0..2) and saved with the tree; without one a view starts as before (Front, Right, Top). A Perspective view uses the viewport's default angle with the whole tree framed (field of view 40); the side views fit the tree's height and Top/Bottom its footprint, with a 15% margin.
- Picture 82: every extra view has its own camera and turns, pans and zooms with the mouse exactly like the main view (same buttons, navigation scheme and reversed directions). A drag belongs to the view it started in until the buttons are let go; the wheel zooms the view under the mouse. A view's camera is framed on the tree when it first appears or when another type is picked from its list, and kept after that (not saved with the tree). Turning an orthographic side view makes it a perspective view, as in the main view.
- Picture 83: the extra views are drawn exactly like the main view, straight to the screen (no off-screen picture): the same background (sky, gradient, colour or picture), ground with the tree's shadow, grid, origin disc, selection outline and custom cameras as 3D models with their names. Nothing is looked through in them, so a camera the main view looks through shows there as a model; its icon and handles work there too (click to pick, drag the arrows or ring to move or turn it). A camera drag stays with the view it started in. A view's first framing covers the tree and the visible custom cameras; a Perspective view that is taller than wide steps back so the sides fit.
- (Picture 78, replaced by 79:) Crossed cards are used only for a real leaf material (used by a leaf generator's leaf material, a procedural leaf, or one with a cutout mesh); a leaf generator's unused branch material (the bark by default) no longer counts, so bark shows on the ball.

## PivotPainter2 (TreeCraft's own tool; not in SpeedTree)
- Opened from the default panel, under Window properties. It turns the tree into Pivot Painter 2 data for Unreal Engine's wind materials: each branch (trunk, branch, hand-drawn branch) and each leaf or frond is one element, recorded during generation with its pivot (where it starts), X axis (along it, base to tip), Y axis (the spine's side direction, or the parent's direction for a leaf, made square to X), length, width (branch base diameter, or leaf size) and parent element (the spine it grows on; a root is its own parent). Elements are keyed by (generator, node number), so every generation of the same tree numbers them the same.
- Layout: one pixel per element, row by row from the top left of a W x H texture, W = ceil(sqrt(n)), H = ceil(n / W) (the demo tree: 374 elements, 20 x 19). Every vertex of an element gets its pixel centre in UV channel 2 (FBX layer "PivotPainter").
- Textures (TreeCraft's own writers): Pivot Position (16-bit) in an uncompressed half-float OpenEXR, RGB = pivot in centimetres in Unreal's space, alpha Parent Index (Int as Float: the half whose bits are index + 1024), Parent Index (Float: index + 0.5), Random 0-1 or Hierarchy position 0-1 (depth / deepest). X, Y or Z Vector (8-bit) in a Targa, RGB = (axis + 1) / 2, alpha X/Y/Z extent (ceil(cm / 8), 1..256, / 256), Random or Hierarchy. Defaults: Texture 1 = Pivot Position + Parent Index (Int), Texture 2 = X Vector + X Extent (what Unreal's foliage wind shader reads). Files: T_<name>_PivotPos16bit_<alpha>_UV2.exr and T_<name>_<axis>Vector8bit_<alpha>_UV2.tga.
- Space: the export's own transform, then the FBX axis setting (Y-up: X, Z, Y; Z-up: X, -Y, Z), metres x 100 = centimetres. Estimated from how Unreal converts FBX axes; not yet checked inside Unreal.
- FBX export: with "Bake with every FBX export" on (default), the FBX gets the second UV set and the textures are written beside it, named after it. "Bake textures only..." writes them to a chosen folder. Checked in Blender 4.4: every mesh has UVMap and PivotPainter; each element's vertices share one pixel centre (trunk 1, branches 14, leaves 359); the EXR (20 x 19, float) and TGA load.
- Written from the Pivot Painter 2 data layout (the Blender add-on in the person's library was read for the format only; none of its code is used).

## Picking and camera handles in every view (picture 84)
- The extra views of Window properties > Layout now take clicks like the main view: a click picks a generator, a click on empty space lets go of it (first its highlight, then the selection, as in the main view), a double-click centres that view on the spot. The frame the button is let go in belongs to the view the click started in, so the main view no longer swallows it.
- A selected custom camera's move arrows, turn ring and free-move centre now show and work in orthographic views too (main or extra); the axis pointing straight at the viewer drops out. Free move in an orthographic view moves by the view's height / its height in pixels per pixel.

## Tube tips open by default (picture 85)
- Trunk and branch tubes are no longer capped at the tip unless asked. Gen tab > General (right under Mode): **Cap tip** (off by default; saved as cap_tip) closes the tip with the picture-71 dome (a point half the tip radius past the last ring). Skin > Cap ends still closes both the base and the tip. Tests: tip_edges (capped tips have no open edges) and tip_open_by_default (Cap tip adds the dome).


## Every generation mode works; Extend parent is a list (picture 86)
Estimated from the property names; the original's placement code for these modes wasn't read. The Extend parent list was read from the original (fn 0x140247820).
- Phyllotaxy: the nodes now spread evenly from Last down to First. There are (span length / Internode length) + 1 of them, capped by Limit, so the first and last nodes sit exactly on First and Last with no gap. Styles:
  - Opposite (distichous): 2 a node, all in one plane.
  - Opposite (decussate): 2 a node, turning 1/4 turn each node.
  - Opposite: 2 a node, turning the golden angle (0.382 turn).
  - Alternating (distichous): 1 a node, turning 1/2 turn.
  - Alternating: 1 a node, turning the golden angle.
  - Whorled: Children per node a node, every other whorl turned half a gap.
  - Spiral adds 0.1 turn per node. Spread scatters children by that share of the gap.
- Classic > Steps (Enabled):
  - Number steps, evenly from First to Last.
  - Per step frequency on: Frequency children at every step. Off: Frequency shared out (child i at step i mod steps).
  - Spread: share of the step gap to scatter. Roll: added turns per step.
- Proportional: Number children on the generator's longest parent, round(Number x length / longest) on the others. Roll = (i/n + Jumble jitter) x Sweep + Roll.
- Proportional Steps: Steps on the longest parent, fewer on shorter ones (at least 1). Per Step Number children each. Per Step Offset scatters along the parent; Per Step Roll turns each step; Jumble, Sweep and Roll as Proportional.
- Absolute Steps: Steps on every parent, Per Step Number children each. Per Step Spread scatters along the parent; Per Step Roll turns each step.
- Bifurcation:
  - Spots from Last down to First every Spacing (share of the parent). Each forks with chance Threshold; the one at Last always forks when Threshold > 0.
  - Forks alternate sides.
  - Balance 0..1 shrinks the forks to 100..40% length and radius.
  - Align 1 turns them to the world's sides; 0 keeps the parent's frame.
  - Bifurcation children count as their parent's extensions and are made before sibling generators.
- Flood: one child on every spine point of the parent between First and Last, each turned the golden angle.
- Parent: one child per parent at First, pointing along the parent.
- Extend parent (list: None, Any, Split 1, Split 2, Skinny, Fat, Breaks only, Bottom).
  - A parent's extensions are its Skin > Splits forks (now real spines; Split 1 / Split 2) and its Bifurcation children.
  - Any: children also grow on every extension. Split 1 / Split 2: on that fork only. Skinny / Fat: on the thinnest / thickest extension.
  - Breaks only: on a broken parent, children carry on past the break over the part that snapped off.
  - Bottom: children on an extension move to the spine it extends.
  - None: as before. Old files with a number there read as None.
- Test: every_mode_places_children.

## Height indicator button, renaming, names that stay readable (picture 87)
- Viewport: a button with a small person under the light controls shows or hides the height indicator (its scale line, ticks and person). It's lit blue while shown. Tree files keep the choice ([view] show_height); files without it show it.
- Node graph: F2 on the picked generator, or a double-click on one, opens a box over its name. Enter or a click elsewhere keeps the typed name, Escape keeps the old one. Keyboard shortcuts wait while typing.
- Circle nodes: names are drawn after every node, on a dark tag. The tag goes right of the disc, or else left, below or above, whichever side no other node or name covers.
- New, added-from-menu, template and duplicated generators get a name no other generator has: base, then base_2, base_3 ... A trailing _number is replaced. A name typed by hand is kept as typed, even if another generator has it.

## Links on wires, soft shadows, faint grid (picture 88)
- Every wire in the node graph has a small circle halfway along it, with the child generator's count beside it (Preferences > Node Editor > Show counts). The count is no longer written under node names.
- Disconnecting: click a circle to pick the link (ringed in the selection colour), then press Delete or Backspace, or right-click it > Disconnect. The child generator loses its parent; it and the generators under it stop growing until linked again (drag from a socket onto a node).
- Nodes have a very soft drop shadow: 7 widening layers, 3 px down, each 7% x strength. Preferences > Node Editor > Node shadow sets the strength, 0..1, default 0.6.
- The node graph's grid defaults to Lines with a faint colour (white at 5%, Themes > Node Editor > Grid). The setting is now saved as node_grid2, so a Dots grid saved before isn't kept.

## Graph: marquee picks links, parents carry children, drop to link (picture 89)
- A selection box in the node graph also picks every wire circle (link) inside it. Shift or Ctrl adds to the links already picked. Delete, or right-click > Disconnect, takes all the picked links' children off their parents.
- Dragging a node moves it and every generator under it (with a multi-selection: all of them and theirs). Dragging a child moves only the child.
- Dropping a dragged node onto another node links it there, if that node can be its parent. It then sits 100 units above its new parent, shifted sideways like a new sibling (150 apart, alternating sides), with its own children coming along.

## Render > Material views and variation swatches (picture 90)
- Backgrounds are solid:
  - Color, Opacity and Metallic: pure black.
  - Normal: (128, 128, 255).
  - Specular: grey (191, 191, 191).
  - Subsurface: white.
- Material > Color now shows the material's gradient (it rides in the vertex colours).
- Material > Opacity is pure white wherever a generator draws (cut-out parts stay away). Ground, origin, grid, shadow and height indicator are hidden, so everything else is black.
- Vertex Colors views show the tree's own vertex colours. A material's gradient no longer shows there: it's white for gradient materials, because generators write white vertex colours.
- Material > Settings > Variations colours and the Season colour are swatches with no numbers; a click opens the colour wheel, like every other colour.

## Hide and isolate, curve windows, curves on placement (picture 91)
- Render > Material > Roughness stands on light grey (191). In every Render > Material view the world-origin disc is hidden.
- A hidden generator (H) still grows, out of sight. Every generator on it or beside it stays exactly where it was, and only its own bark, leaves and picking are left out. Hidden leaf generators make their leaves out of sight, so leaf generators under them keep their anchors.
- Isolate (I) shows only the picked generator. The generators it grows on are kept hidden, so it doesn't move.
- Curve windows:
  - They close only with the X at the top right; a click outside no longer closes them.
  - The graph pans up and down (middle-drag or the wheel; Ctrl+wheel zooms).
  - Points, including the two end points, can go from -10 to 10. The 0 and 1 lines are drawn brighter, with value labels at the side.
  - Curve values outside 0..1 now pass through: the spline keeps within 0..1 or its two points, whichever reaches further.
- Parent curves now change where children go:
  - Frequency, Number and Proportional Number: more children where the curve is high.
  - Phyllotaxy Internode length, Children per node, Spread and Spiral: read at each node as the walk goes down the parent. The nodes are then stretched so the last sits on First.
  - Interval Frequency, Count, Spread and Spiral: read at each node.
  - Bifurcation Threshold and Spacing: read at each spot.
  - First, Last, Limit and the Steps counts: read where the parent sits on its own parent.
  - The Parent level picks how many parents up the curve reads.
- Test: internode_curve_takes_effect.

## Hiding really changes nothing else (picture 92)
- The leaves' shading (darker deeper in the crown) is measured over the whole tree, hidden generators included (TreeGeo full_min/full_max). Before, hiding or isolating a generator made the tree smaller, so the other generators' leaves turned lighter or darker.
- Hidden generators build their bark, leaves and fronds out of sight:
  - the size they reach still counts for the shading;
  - their leaves still count for leaf collision.
  Nothing of them is drawn.
- Test: hiding_changes_nothing_else (leaf positions and shading identical with leaf collision on).

## The real cause of "hiding changes another generator" (picture 93)
- The tree is drawn in pieces of up to 30000 vertices per material. One draw took only 120000 triangle corners.
- Thin needle tubes use about 4.8 corners a vertex. In the person's pine, the needle material has 41600 vertices and 198900 corners, so its first piece held about 143000 corners.
- The drawing silently cut off everything past 120000: about 16% of the needles, always the branches at the end of the piece. Hiding or showing any generator moved where the piece ended, so different branches lost their tops.
- Fixes:
  - A piece now also starts fresh before it could hold more than 240000 corners (CHUNK_INDICES; 8 a vertex reserved).
  - One draw takes 256000 corners.
  - render::upload splits any piece that would still be larger over several draws.
- Tests:
  - hiding_in_the_pine_changes_nothing_else loads the person's tree (testdata/pine_hd_fruit.tcm). It checks every piece fits a draw and that hiding each generator in turn leaves every other generator's branches in place.
  - Screenshots of the pine with and without Cone_01 show the rest unchanged.
- Test hook: TM_OPEN=<tree file> and TM_HIDE=<generator name>.

## Rounded toolbar, groups, re-directors (picture 94)
- The editors' toolbar buttons (Add, Actions, Randomize) are rounded pills with small icons: a green plus, an amber three-dot disc and a die. Each button is sized to its word.
- Groups (like Unreal Engine's comment boxes):
  - Pick generators and press C to put a group box around them. It's named "Group", white at 50% opacity, with 24 units of margin.
  - The heading band shows the name and the comment shows under it.
  - Drag the heading to move the box and every node and re-director inside it. Drag the bottom-right corner to resize it.
  - Double-click the heading (or right-click > Rename) to type a new name. The text starts picked, so the first key replaces it; Enter or a click elsewhere keeps it.
  - With a group picked, the left panel shows Heading, Comment, Color, Transparency (0 = solid) and Delete group.
  - Delete removes a picked group; its nodes stay.
- Re-directors: right-click a wire > Re-Director puts a small square on it where you clicked, and the wire then runs parent -> square -> child. Drag the square to reshape the wire. Right-click it > Remove re-director (or pick it and press Delete) to remove it. The count circle sits between the square and the child.
- Tree files keep [group] sections (name, comment, color, rect) and a [graph] section of reroute=child,x,y lines. New tree clears both.

## Edit Cutout: new look, mesh list, export (picture 95)
- Title bar: a dark band with a leaf mark, "Edit Cutout" in white and the mesh's name in blue, over an accent line.
- The control sets are rounded cards with small upper-case names and an accent mark.
- Tools are rounded icon buttons, lit in the accent colour while on: + add, x remove, four arrows move, a turning arc rotate, a box scale, a brush paint, and a turning-back arrow for each reset. Radio dots are in the accent colour.
- The left column, Meshes: every mesh with its point count; the one being edited is lit. Clicking another keeps the changes to this one (as Confirm does) and opens that one. "New mesh" adds an empty embedded mesh named Mesh / Mesh 2 ..., using the current reference material, and opens it.
- The left column, Export: pick FBX, OBJ or XML, then "Export mesh..." writes the level being edited.
  - Its origin is the pivot set in the editor, growth along +Y, face toward +Z; 1 unit = the picture's width.
  - Its reference material comes along, with the texture copied beside the file.
  - The format is remembered for the session.

## Edit Cutout fixes (picture 96)
- A click on an outline edge, or within 9 screen pixels of one, inside or outside the shape, adds a point on that edge where the click lands. The point takes the colour between the edge's two points. Before, a click just inside became an inner vertex.
- The mouse wheel zooms the canvas (x1.15 per notch, 0.2..12) about the mouse: the spot under it stays put. Middle-drag still pans.
- The divider between Meshes and Export drags up and down: Export is 110 px to (column height - 120), 128 by default, remembered for the session.
- The mesh list shows the canvas's point count for the open mesh, the fullest level's for the others, or "mesh" for loaded geometry.
- Test: click_on_an_edge_finds_it.

## Scribed fix, mesh preview looks, cutout window, auto cutout (picture 97)
- Scribed view: the edge strips stopped after 60000 triangles, so leaves past that showed plain white. The cap is now 1.5 million triangles.
- Meshes tab preview:
  - Scribed / WireShaded / Wireframe ball buttons like the viewport's. A second click goes back to the plain texture, which is the default.
  - The texture is drawn unlit, with no bumps or normal map, and rendered at the preview's own pixel size, so it's sharp.
  - Wires are camera-facing strips about 2 px wide: dark for Scribed, light for WireShaded and Wireframe.
  - Alignment draws a dark grey leaf outline in X/Y growing up +Y, with its midrib and an arrow along +Z for the way the face points.
- Edit Cutout window:
  - A 30 px dark title bar under an accent line, a blue-grey tool area, a deep shadow and a 2 px accent frame, so it stands apart from the app behind it.
  - Pivot card 176 px wide, Options 360.
  - The pivot's orange angle knob sits 110 px from the pivot (was 60); anchors' knobs 60 (was 40).
- Auto cutout (TreeCraft's own), in the editor's left column between Meshes and Export:
  - Alpha 0.3, Join gap 0.02, Min size 0.01, Points 12, Margin 0.01 (remembered for the session).
  - The material's alpha is sampled on a 160-step grid. Parts closer than Join gap become one piece; pieces under Min size (share of the area) are skipped.
  - Each piece's outline is its convex hull, grown by Margin and cut to Points; Medium keeps 65% of the points, Low 40%. Its pivot is the outline's lowest point.
  - One new embedded mesh per piece, largest first, named <material>_cut_01, _02 ... It joins the list and the Meshes tab, and the editor opens the first.
- Test: auto_cutout_finds_each_piece.

## Mesh preview backdrop and wires (picture 98)
- The Meshes tab preview stands on a sky-blue backdrop (the viewport's sky colours, top to horizon), with no checkerboard and no ground.
- The wires are thinner, measured in pixels of the preview's own picture: Scribed 1.6 px, dark; WireShaded and Wireframe 1.3 px in a soft light grey (0.80, 0.82, 0.86) rather than pure white.
- Test hook: TM_MESHVIEW=<0..3>.

## Edit Cutout: delete, resizable column, re-generate (picture 99)
- Each mesh row in the editor's list has a small delete button, on the row under the mouse and on the open one. It asks first ("This cannot be undone").
  - Leaf generators using that mesh lose it; later meshes move up one, as in the Meshes tab.
  - Deleting the open mesh opens its neighbour, or closes the window when none is left.
- The left column's right edge drags: 170 px to 40% of the window, 220 by default.
- Two dividers drag up and down: Meshes | Auto cutout, and Auto cutout | Export. Auto cutout is at least 214 px tall and Export at least 110.
- Re-generate (in Auto cutout, beside the Auto cutout button) makes the open mesh's cutout again as the next variant number; no new mesh is made.
  - Variant shows the number and can be typed to go back to any earlier one: each number always gives the same cutout of the same piece.
  - Variant 0 is the first result. Other numbers weight each hull point's usefulness by a random 0.35..1.65 and the margin by 0.6..1.4, all from the number.
  - The piece is the alpha piece holding the outline's middle (or the nearest). With no picture, it's the outline's own hull. The pivot moves to the new lowest point.
- Test: regenerate_variants_repeat.

## Edit Cutout: size, rename, skip straight parts, card widths (picture 100)
- The window opens centred at about 70% of the app's room (at least 820 x 560). Double-clicking the title switches between that and the whole app.
- Double-click a mesh name in the editor's list to rename it. The text starts picked, so the first key replaces it; Enter or a click elsewhere keeps it, Escape cancels. A taken name gets " 2".
- Auto cutout > Skip straight parts (on by default) leaves out parts that aren't organic before finding pieces:
  - solid straight strips: runs of 3+ columns or rows that are opaque over 92% of their length, like bark packed beside the leaves;
  - afterwards, any piece filling more than 90% of its bounding box and covering more than 2% of the picture (a solid rectangle).
  A branch that touched a bark strip comes out as its own piece. Re-generate uses the same setting.
- The borders Material | Pivot and Pivot | Options drag left and right: Pivot 150 px and up (176 by default), Options 220 and up (360). Material takes what's left, at least 160.
- Second monitor: the editor is drawn inside the TreeCraft window (one window), so it can't leave it. Stretching or moving the TreeCraft window across both monitors gives it the room.
- Test: auto_cutout_skips_a_bark_strip.

## Auto cutout keeps separate parts apart (picture 101)
- Join gap now defaults to 0. Parts the opacity map keeps apart, with black between them, become separate cutouts: a loose branch no longer joins the foliage's cutout. A gap above 0 still joins parts on purpose.
- With Skip straight parts on, a point that the margin pushes into a skipped strip (like the bark) goes back out to the strip's nearer side, and the pivot follows as the new lowest point. This applies to Auto cutout and Re-generate.
- Test: auto_cutout_skips_a_bark_strip (also checks the strip area and the push-back).

## Fine edges, concave cutouts, rename fix (picture 102)
- Auto cutout reads every pixel: a grid cell (160 x 160 over the picture) counts when any pixel in it is more opaque than Alpha. Needle tips thinner than a cell are kept; before, only each cell's middle was sampled. On a picture smaller than the grid, each pixel marks every cell it covers.
- Concavity (0..1, default 0.6) in Auto cutout: 0 gives the convex outline as before. Above 0:
  - the piece is closed by a disc of (1 - Concavity) x 12 cells, so gaps narrower than that are bridged and wider ones stay open; holes are filled;
  - its outer edge is traced, then cut down to Points (default now 16), dropping the corner whose triangle is smallest (weighted by chance for a Variant above 0);
  - it's pushed outward along each corner's bisector (mitred, at most 3x) by how far the cut went inside plus Margin, so every tip stays inside.
  - If it would cross itself, half the concavity is tried, up to three times, then the convex outline.
  - Re-generate uses the same, for the piece holding the outline's middle.
- Mesh list rename: double-clicking a name now opens its text box. In the frame it started, the box wasn't placed yet and the "scrolled out of sight" check cancelled it at once.
- Test: fine_edges_and_concave_outlines (a 1-pixel line is found; a V's outline is under 80% of its hull's area and holds over 99% of its cells).

## Edit Cutout: black behind the colour, tighter concave outlines, pivot in the middle (picture 103)
- With Show color, the canvas stands on black instead of the checkerboard, so the texture reads clearly. Show opacity keeps the checkerboard.
- Concave outlines follow the alpha more closely:
  - the closing disc is (1 - Concavity) x 7 cells (was 12);
  - each corner is pushed out by how far the outline points beside its two edges went inside (plus Margin), instead of the whole outline by the single worst one.
- A new cutout's pivot starts in the middle of the cutout (the centre of its outline's bounding box) rather than at its lowest point. This applies to Auto cutout, Re-generate and the skip-straight push-back; New mesh starts at (0.5, 0.5), the middle of the view.
- (picture 104) Every cutout's triangles are now flipped toward Delaunay right after the outline is triangulated, outline edges kept: an inside edge that ran right past a vertex is swapped for the other diagonal. No thin slivers distort the surface (before, only meshes with inner points were flipped). Test: cutout_triangles_have_no_slivers (an 18-point oval's thinnest corner stays above 6 degrees).
- (picture 105) Every Show menu item works (hot keys 1-5 and 9 too):
  - Leaves hides the leaf generators that aren't fronds; Fronds hides the frond ones (Leaves > Frond). Hidden ones still grow, out of sight.
  - Zones draws each Shape Control envelope as a teal wire sphere, on every branch it limits the children of. It's for a generator whose Shape Control > Size > Absolute is above 0, sized as gen.rs uses it.
  - Targets draws every Magnet force's target as rings and a cross.
  - Proxies draws every leaf's collision proxy as three thin rings, as big as the leaf x its mesh's Proxy collision > Scale. Off by default.
  - Branches, Bones, Normals, Disable two sided rendering, Grid, Ground and Height indicator worked already.
  - Zones and Targets have no direct counterpart in TreeCraft (the original's zone and target generators aren't built); these are TreeCraft's nearest things.
- The vertex beside the bark strip in the person's picture is an outline point that Skip straight parts pushed back to the strip's edge; it was never the pivot.

## Help menu (picture 106)
- Help has only User manual..., Controls and About TreeCraft...
  - User manual opens https://mangoesart.github.io/TreeCraft/ in the default browser.
  - Controls opens the controls card.
- About TreeCraft opens its own splash window: the animated welcome picture, then the version (Cargo version + " Beta"), the build date (UTC, set by build.rs when compiling) and the code revision (git short commit, or "local build"). It also lists what TreeCraft is made with, the OS and window size, the .tcm file format, the open tree's name, generator and triangle counts, the credit, and a User manual button.
  - It has no new/open/recent items (those stay in the welcome window).
  - Esc, a click outside or Close puts it away.

## Asset library (picture 108, modelled on Blender's)
- Preferences > Asset Libraries lists the libraries.
  - Each has a name, a folder (Path, with "..." to pick it and ">" to open it), an on/off box, an Import Method (Append / Append (separate copies) / Link) and Relative Path.
  - + adds a folder and - removes it from the list; the files stay.
  - The default library is "User Library" at Documents/TreeCraft/Assets.
  - Saved in prefs.txt as asset_lib_count and asset_lib=name|path|on|method|relative.
- An asset is any .tcm file in a library folder or its sub-folders (at most 8 deep and 5000 files). Its sub-folders are its catalog (for example "Leaves/Clusters").
- Window > Asset Browser (Shift+F1; also on the Assets menu) is a floating window you can move and resize. It first opens over the bottom of the viewport.
  - Toolbar: library (All Libraries or one), import method (Follow library / Append / Append (separate copies) / Link), search (name, catalog, description, tags, author), picture size 56-200 (default 96), grid or list view, Refresh, + Save asset.
  - Left: the catalogs (All, each folder with how many assets it holds, Unassigned), with a divider you can drag.
  - Grid: a picture and the name of each asset. Hovering shows its generators, materials and meshes, description, tags, author, library, catalog and file size.
  - The foot says how many assets are shown and describes the picked one.
  - The libraries are read again every 3 seconds.
- Ways to add an asset:
  - Double-click it.
  - Drag it onto a generator in the Generation editor (it grows on that generator).
  - Drag it onto empty space in the Generation editor (it goes where it was dropped and grows on the nearest generator below that spot).
  - Drag it into the viewport.
  - Right-click it for Add to tree (Append) / (Link), Open as tree, Show in folder, or Make the picture again.
- Where an asset grows when nothing is given: the picked generator, else the first trunk, else the Tree.
  - Trunks always go on the Tree.
  - Branches never go on a leaf generator; they walk up to the nearest generator that can carry them.
- Append copies the generators.
  - Append reuses materials and meshes the tree already has (same name, picture, colour and slot pictures; for meshes, same outline and scale).
  - Append (separate copies) always brings its own.
- Link ties the generators to the library file.
  - Their settings are put back every frame if anything changes them.
  - They show a chain mark in the Generation editor.
  - The Properties panel shows a "Linked from asset" note with Make local, Reload and Show file.
  - They follow the file when it changes (every time the tree opens, and when the Browser sees the file's date change).
  - Assets > Reload linked assets reloads them. Make local (on the note, the node's right-click menu, or Assets > Make selected local) frees the generator and the linked generators under it.
  - Duplicating a linked generator makes an ordinary copy.
  - Saved in the tree file as link=<file>|<id in that file> on the node. With Relative Path, the file is stored relative to the tree's folder once the tree has been saved.
  - Only generator settings follow the file. Materials and meshes are copied; one that changed in the library comes in as a new material.
- Save as asset (the browser's + Save asset button, Assets > Save selection as asset..., or a node's right-click menu) saves into a library.
  - What it saves: the picked generators and everything under them (with nothing picked, the whole tree), the Tree generator, and the materials and meshes they use, renumbered.
  - The form asks for Name, Library, Catalog, Description, Tags and Author. The file is <library>/<catalog>/<name>.tcm and has an [asset] section; it still opens as a tree.
  - Its picture is written beside it as <name>.preview.png.
- Pictures are 192x192 pixels, drawn off screen from the asset's own generators, materials and meshes (yaw 0.6, pitch 0.14), one per frame.
  - A branch or leaf asset grows on a hidden 6-unit stand-in trunk for its picture.
  - Assets TreeCraft didn't save get their pictures cached in %APPDATA%/TreeCraft/asset_previews.

## Append and link scenes (picture 109)
- The Properties panel's default page (nothing selected) has an "Asset Browser" button in the slot below Global properties. It opens and closes the browser.
- File menu, after Import cameras from FBX...:
  - "Append scene..." picks a .tcm file and adds all its generators (with their materials and meshes) as nodes in the Generation editor. Its trunks grow on the Tree; other top generators go on the picked generator, else the first trunk.
  - "Link scene..." does the same as linked generators: they keep the file's settings, follow it when it changes, show the chain mark and the Make local note. A tree can't be linked into itself.
  - Both work like dropping an asset (assets.rs add_scene_file -> import_asset). Linked paths are stored relative to the tree's folder when the tree is saved.
  - Since picture 110 both make one container on the Tree (see below).

## Scene tabs (picture 110)
- Every scene is a tab in the menu bar row, starting at the viewport's left edge (at least x 330).
  - Tabs are 70-210 wide, showing the file name or "Untitled", with " *" for unsaved changes (checked twice a second).
  - An x on each tab closes it and turns red under the mouse.
  - + opens a new empty scene.
- Using the tabs:
  - Click to show a tab; drag a tab along the row to move it.
  - Middle-click closes a tab.
  - Right-click: New tab, Duplicate (a copy in a new Untitled tab beside it), Close, Close other tabs.
  - Closing a tab with unsaved changes asks to save. Closing the last tab leaves an empty scene.
- File > Open, Recent files and the welcome window's recent list open the file in a new tab.
  - If the shown scene is an untouched Untitled one, the file opens in its place instead.
  - A file that's already open just shows its tab.
- File > New (Ctrl+N) also opens a new tab; File > Close (Ctrl+W) closes the shown tab. Quitting asks about every tab with unsaved changes.
- Each tab keeps its own generators, materials (with their pictures), meshes, scene objects, cameras, groups, links, file, selection, camera view, graph view, Undo history and container tabs (scenetabs.rs SceneSlot, swapped whole).

## Containers (picture 110)
- Dragging an asset into the Generation editor makes one container node where it was dropped, connected to nothing.
  - A container is a Branch-kind node with extra Container=1. Params::contents holds the asset's generators and its own Tree; Params::source is the file.
  - Double-click, the browser's right-click Add, a viewport drop, and File > Append scene / Link scene put the container on the Tree.
  - Its materials and meshes join the tree as for Append or Link.
- An unconnected container doesn't grow.
- On the Tree, its generators grow as a tree of their own.
  - Assets without a trunk get a hidden stand-in trunk, 6 units long.
  - The result is moved, turned and sized by Position X/Y/Z (-100..100), Rotation X/Y/Z (degrees, -180..180, YXZ order) and Scale (0.05..10).
  - This happens after the main tree grows, so the generators are never changed.
- On a trunk or branch, its top generators grow along it like its own children, with size_scalar multiplied by Scale. A trunk among them grows as a branch there.
- Nothing can be linked under a container, and a container won't go on a leaf generator.
- A picked container's Properties panel shows only:
  - the source, where it grows, the Transform sliders and Reset transform;
  - Open contents;
  - Unpack, which turns its generators into ordinary ones on its parent and removes the container (a linked container must be made local first).
- In the Generation editor:
  - A container shows a box mark over its icon, and "not connected" under it when it has no parent.
  - A click on its geometry in the viewport picks the container.
- Double-click (or Open contents) opens it in a tab of its own after Generation / Materials / Meshes. The tab has a box mark, an orange highlight when shown, and an x that turns red.
  - The graph and Properties then show its generators to change; the viewport shows them alone.
  - It has its own Undo history.
  - Its generators are locked if the container is linked.
  - Clicking the Generation tab, saving, closing or switching scene tabs puts the changes back into the container. Main Undo then counts it as one edit.
- Saved in the .tcm file as source= and contents= (the generators' own [node] sections, escaped) on the container's node; nested containers are allowed.
- A linked container locks only its generators: its transforms can change. It follows the file when it changes, and Make local frees it.

## Containers and dock, picture 111
- On a trunk or branch, Position and Rotation now work too.
  - Each copy of the container's generators moves and turns in its own frame, about the point where it starts on its parent: X along the copy, Y across it, Z the third way.
  - Rotation is in degrees, X then Y then Z. Everything grown on a copy moves with it.
  - Scale still sizes them (size_scalar x Scale).
  - Done after growing by moving each copy's vertices (from the PivotPainter element records) and its click areas, so the generators aren't changed (containers.rs place_flat).
- A picked container lights up in the viewport like a picked generator: its vertices get alpha 128, the generator code's selected mark, for copies on a trunk or branch and for a container on the Tree.
- In the Generation editor it gets a ring in the Node Editor's selection colour, with a faint outer ring.
- The Generation editor's tabs:
  - Generation and the containers' tabs run along the top.
  - Materials and Meshes moved to a strip along the bottom of the dock.
  - Container tabs look like the Generation tab: accent fill when shown, a box mark, and an x that turns red.
  - The orange "Inside container" strip over the graph is gone.

## Containers keep their asset's shape (picture 112; replaces picture 111's copies along a parent)
- A container always grows once, as its asset does: its own generators with their own Tree, the same seeds and settings (plus a hidden stand-in trunk for assets without one).
  - That result is then placed like an imported mesh, so moving, turning or sizing it never changes its shape.
  - A container is no longer spread as copies along its parent.
- On the Tree: Position X/Y/Z, Rotation X/Y/Z (degrees, YXZ) and Scale, as before.
- On a trunk, branch or leaf generator, its pivot sits on that generator's spine, read from the grown tree's click data, so it stays on it however it bends:
  - Along: 0 base .. 1 tip, by length along the spine, default 0.5.
  - Around: degrees round the spine.
  - Out: units from the spine's middle, default 0.
  - On copy: which copy of the generator, 0 = the first.
  - Up along the generator: off, it stands upright as its asset does; on, its up follows the spine there.
  - Then Rotation X/Y/Z and Scale about the pivot.
  - Saved as extra Container:Along / Around / Out / Copy / Align.
- A picked container still lights up (vertex alpha 128) and has its ring in the Generation editor.

## Node icons (picture 113)
- Each generator's disc in the Generation editor shows a white symbol for what it makes, on a colour. These are TreeCraft's own drawings in the style the person showed (nodeicons.rs).
  - Branch and trunk: a bold three-pronged fork on dark red (Header: Trunk / Branches default 0.55, 0.14, 0.10).
  - Leaf: a tilted leaf with its midrib on sage green (default 0.58, 0.72, 0.50).
  - Frond: a fern on teal (0.02, 0.45, 0.42).
  - Cap: growth rings on orange (0.84, 0.55, 0.16).
  - Decoration (Knot, Lump, Gash, Cavity, Peeling Bark, Shell): a knot on ochre (0.80, 0.63, 0.14).
  - Spine-only generator: a dotted wave on black.
  - Tree: the tree on blue (default 0.24, 0.44, 0.72).
- Caps and decorations get extra Node:Icon (1 cap, 2 decoration) when the Add menu makes them. Older ones are recognised by their name (Cap, Knot, Lump... with _2 / copy endings).
- The colour now fills 88% of the disc inside a thin dark rim.
- Saved Node Editor header colours that were still the old defaults change to the new ones; colours the person changed stay.
- TM_ICONS=1 draws all seven large for checking.

## Picture 114
- Viewport:
  - Sky and ground: the horizon has no hard line. Over a soft band (22% of the viewport height, at least 40 px, from a quarter of that above the horizon) the horizon colour fades into the ground with a smoothstep. The sky is drawn in 180 strips.
  - The world origin disc has a thin white ring (alpha 0.85, width camera distance x 0.0016, clamped to 0.01 .. 5% of the radius).
- Dock:
  - Generation, Materials and Meshes are all in a strip along the bottom; the Add / Actions / Randomize bar is at the top.
  - When containers are open, a strip of tabs sits under that bar: "Tree" (the whole tree) then each container.
- Icons:
  - Knot: an oval knot.
  - Lump: a rounded swelling with its shadow.
  - Gash: a slanted cut with a dark slit and torn edges.
  - Cavity: a hole with a thick rim, dark inside and darker deep in.
  - All four on ochre; Peeling Bark and Shell keep the knot.
  - Node:Icon codes: 1 cap, 2 knot, 3 lump, 4 gash, 5 cavity, 6 other decoration. The name is read first.
- Fronds: an even width all along (straight edges) instead of 35% at the ends widening to 100% in the middle.
- Cap (gen.rs make_cap) seals the tip of every branch it's on with a low dome (height 0.45 x the radius there) as wide as the branch, in its own material or else the branch's bark. Its texture runs in rings round the middle.
- Gash and Cavity (gen.rs make_bark_mark) are cut into the bark instead of being cards:
  - An oval wrapped round the branch at the placement, on the side its roll faces.
  - A raised lip (8-10% of the radius); a gash's lip is torn (width wavers by up to 22%).
  - A hollow lying just over the bark that darkens to 5% at its middle, since the branch's own bark isn't cut.
  - Size comes from Leaves > Size x Size scalar, kept in proportion to the branch:
    - Cavity: half-length min(size x 0.32, radius x 2); half-width min(size x 0.22, radius x 0.85).
    - Gash: half-length min(size x 0.5, radius x 3.5); half-width min(size x 0.11, radius x 0.4).
  - Material: its own, else the branch's bark.
  - They stay shown when Show > Leaves is off.
- Node mode on a leaf:
  - The green Y ring now twists the leaf on its own axis (extra Node:Twist, x 180 degrees).
  - The blue Z ring swings it sideways out of the plane it shares with its parent (Node:Swing, x 180 degrees). Before this, Z moved the leaf round its parent and Y did nothing.
  - New controllers:
    - Bend: a green ring at the tip on a magenta line. Dragging toward the leaf's face changes its own Curl (-3..3); dragging sideways changes Node:Bend side (-3..3), which pulls the tip across with yn^2.
    - Fold: two yellow squares at the sides, mid-leaf, set the node's own Fold (-1..1) on both sides at once.
    - Twist: a blue ring round the leaf's axis near its base; dragging round it twists the leaf from its pivot.

## Picture 115
- Each leaf's frame is recorded as it's made (TreeGeo.leaf_frames): pivot, the way it points, its side, its face, how far its mesh reaches along it and how wide it is.
  - Node mode's Bend line and tip handle now run along the leaf to its real tip.
  - The Fold handles sit at its sides, half its width out, halfway along.
  - The Twist ring (radius 60% of the half-width, at least 8% of the length) is round its own axis at 20% of its length.
  - The Bend side and the drag use the leaf's own side direction.
  - The Node mode node for a leaf starts at its pivot and ends at its real tip (it used to end at its first anchor, or straight up).
- Picking: a leaf's click area runs its whole length (7 points with radius half its width, at least 0.03), not a sphere at its base. A click or double-click anywhere on a leaf picks it, and a double-click centres the view there.
  - Test with TM_PICKTEST: 89 of 93 leaves picked their own generator when clicked 60% along; the other 4 had a branch in front.
- One click on empty space deselects everything at once: the generator, the box selection and the scene object. The earlier first-click-only-unhighlights step (picture 62) is gone.

## Picture 116
- Leaf picking: a leaf's click area is a thin line along its middle (as bent; radius size x 0.03, at least 0.01) plus a small ball (radius size x 0.06, at least 0.015) on each of up to about 40 of its own vertices.
  - Before, it was a tube as wide as the whole mesh, so with wide twig meshes clicks in empty space picked the leaf and double-clicks centred on the wrong place.
  - Grid test: 513 clicks across the viewport, none picked anything with no geometry within 25 px.
- Leaf bend, like Freehand's bend controller:
  - Node:Bend start (0..0.95, default 0) and Node:Bend end (start+0.05..1.5, default 1), both shares of the leaf's size along it.
  - A point yn along the leaf moves by Curl (up) and Bend side (across) x size x 0.6 x profile(yn). The profile is 0 before the start, (yn-start)^2/(end-start) over the bend, then straight on: (end-start) + 2(yn-end).
  - With start 0 and end 1 this is the old Curl (yn^2).
  - Handles:
    - The red square (Bend pivot) moves where the bend starts.
    - The green ring (Bend handle, at the bend's end) bends it: toward the face is Curl, across is Bend side.
    - Dragging the magenta rubber band between them slides the whole bend along the leaf.
  - The band and the rest of the leaf's middle line (dashed) are drawn as the leaf is bent.
- Fold: a yellow diamond pivot in the middle (halfway along the leaf) and a handle on each folded edge. The handles move with the fold, and dragging one folds both sides.
- Twist: turns the leaf round its own axis by Node:Twist x 180 degrees at the tip, fading in from nothing at the pivot with a smoothstep (soft-selection falloff) instead of turning the whole leaf rigidly.
  - The blue ring sits a fifth of the way along (radius 30% of the half-width, between 6% and 20% of the length) and turns with the twist there.

## Picture 117
- A leaf bends like a bow and never stretches (gen.rs leaf_arc, leaf_bend):
  - Its middle line is straight from the pivot to Bend start, then a circular arc turning it by the whole bend angle as far as Bend end (at most 1), then straight on. Lengths along it are kept.
  - Every point of the leaf is carried along that line and turned with it.
  - The bend is a turn vector: generator Curl x 1.2 rad toward the leaf's face, plus Node mode's older Bend side x 1.2 across, plus Node:Bend angle (degrees) toward Node:Bend dir (degrees round from the side toward the face).
  - Unit test: the bent middle line keeps length 1 within 0.001, and the tip turns by the whole angle.
- Node mode's leaf bend controller is now Freehand's: a glowing cyan-to-green band along the bent middle line from a pink hinge (the pivot, Bend start) to a green knob with arrows (Bend end), with a tag showing the bend in degrees.
  - Dragging the knob aims the band at the mouse: the bend is set so the arc's chord points there (the angle is twice the chord's angle off the leaf, at most 0.95 x 180 degrees). The generator's Curl is kept, and Node:Bend angle/dir make up the rest.
  - Dragging the hinge moves where the bend starts. Dragging the band slides the whole bend along the leaf.
  - Reach as in Freehand: knob 18 px, hinge 17 px, band 11 px.
- Leaf picking also tests the click's ray against every triangle of every leaf as drawn (found from the element vertex ranges), so any part of a leaf card picks it.
  - Test: clicks on the middle of 372 leaf triangles picked a leaf every time unless a branch was in front (0 picked nothing); the 513-click grid had 0 picks on empty space.

## Picture 118: Paint mode (first version, to iterate)
- The mode row is now Generator, Node, Freehand, Paint (purple). Export moved to the File section of the default page ("Export..."); its settings show in the Properties panel with a "< Back" button. Ctrl+E still opens them.
- Paint mode's panel (paint.rs):
  - Brushes: three big buttons, Material, Mesh and Eraser.
  - Material brush shapes:
    - Round.
    - Splatter: Coverage 0.05-1 is the share of triangles under it that get painted.
    - Streak along the branch: an ellipse 2.5 x the radius along it and 0.6 x across.
  - Size is in screen pixels (4-300, default 40).
  - Mesh brush:
    - Shape: Scatter (Meshes per dab 1-30, default 4, scattered over the brush disc) or Single.
    - Spacing 0.1-3 (default 0.6, a share of the brush size, between dabs while dragging).
    - Mesh size 0.02-20 (default 0.6), size variation 0-1 (default 0.3).
    - Random turn (on); Upright in the world (off: upright on the surface).
  - Materials palette: swatches from the Materials tab (texture tinted with its colour), a click picks one. Meshes list: "Card (plain)" then the Meshes tab's meshes.
  - Paint on this tree: counts of material dabs and painted meshes, and Clear all paint.
- In the viewport:
  - A ring shows the brush on the tree under the mouse, in the material's colour (green for meshes, red for the eraser), with the brush's world radius.
  - Left-drag paints; material dabs go every 0.35 x the size.
  - Shift+drag (or the Eraser) removes dabs whose place is within the brush.
  - Alt+drag and the middle and right buttons move the view. [ and ] change the size by 1.2x.
- Storage: the Tree generator's Params::paint list of PaintDab. Each dab is fixed to the node under the brush by how far along it is (0-1) and its direction out, so it follows the branch when the tree changes.
  - Saved as paint= lines; undone with Ctrl+Z (part of the generators); kept by Remove unused assets.
- Drawing (gen.rs apply_paint, after the tree grows):
  - A material dab copies that node's triangles whose middle is under it, lifted along their normals by max(radius x 0.01, 0.003), growing 5% per later dab so later paint lies on top, in the dab's material.
  - A mesh dab places its mesh (by its Growth axis) on the surface point, upright on the surface (or the world), turned by its spin, sized by its scale, in the picked material.
- Test TM_PAINTTEST:
  - 1 trunk dab added 122 triangles of paint, and 6 mesh dabs on branches placed 16 cards (64 triangles).
  - 17 dabs were saved and read back.
  - Erasing the trunk spot removed its paint.

## Picture 119: Paint mode, round 2
- Tabs: Material, Mesh, Vertex Colors. The Eraser tab is gone; each tab has a Paint | Erase switch.
  - Erase (or Shift+drag) removes only that tab's kind of paint, and only on the active layer, within the brush.
- Viewport, as in ZBrush:
  - A left drag that starts on the tree paints and holds the view still.
  - One that starts off the tree turns the view (before, every press started a stroke, so turning needed Alt).
- Vertex Colors tab:
  - Settings: Colour, Size, Hardness (0-0.99, default 0.5: the share of the brush at full strength, then a smooth fade to its edge) and Flow (0.02-1, default 0.6).
  - Strokes go every 0.25 x the size.
  - A dab (PaintDab kind 2, hardness in `strength`) colours the vertices of its node within reach.
  - Each layer's dabs pile up on the layer first (paint over paint), then the layer goes onto the surface by its blend mode at its opacity.
  - The vertex colour multiplies the material, as all vertex colours do.
- White paint fixed:
  - Painted copies used to keep the bark's white vertex colours, and a material with a colour gradient takes its colour from the vertex colours, so it came out white.
  - Painted triangles and meshes now carry the material's gradient colour (at the dab's place along the branch, or the middle for meshes), or white when it has none.
- Mesh tab:
  - "Use the mesh's material" (default on) paints with the mesh's own Meshes-tab material, so it keeps its texture. The palette is used when it's off or the mesh has none.
  - Meshes on a one-sided material get back faces, so they show from both sides.
- Layers palette, like Photoshop:
  - The top layer is listed first. Each row has an eye (shown/hidden), its name with the number of dabs, and its blend mode with opacity. A click picks the layer painted on.
  - Buttons: New, Delete (its paint goes with it; the last layer stays), Up, Down.
  - Then the active layer's Name, Opacity, Blend mode (Normal, Multiply, Screen, Add, Subtract) and Shown.
  - Saved as paintlayer= lines on the Tree. Dabs carry their layer (older files sit on layer 1).
- Drawing:
  - Material and mesh paint on a Normal layer at 100% joins the tree's own geometry.
  - Any other layer goes into TreeGeo::paint_parts, drawn after the tree with a blended copy of the tree shader:
    - Normal: alpha.
    - Multiply: dst x mix(1, c, opacity).
    - Screen: one, 1 - src colour.
    - Add: one, one.
    - Subtract: reverse-subtract.
  - Depth is tested but not written.
- Test TM_PAINTTEST:
  - 22 dabs: 1 gradient-red trunk dab (390 red corners), 19 cards (152 triangles with backs), and on a Multiply 50% "Shade" layer 1 vertex dab (48 vertices tinted) plus 1 blended material part.
  - Saved and read back with 2 layers.
  - Erasing with the Material tab removed only layer 1's material dab.
  - Hiding Shade took its tint away.

## Picture 120: material paint as brush paint, vertex colours only when asked
- Material brush: paint on the surface, cut to the brush like pixels, not a block of copied triangles.
  - Its own Hardness (0-0.99, default 0.6) and Flow (0.02-1, default 0.8), saved in PaintDab::hardness and opacity.
- How it's made (gen.rs decal_tris):
  - Every triangle of the painted node that the brush touches (closest point within the brush, so a brush smaller than the tree's triangles still paints) is cut into quarters until its sides are at most half the brush radius. Pieces wholly outside are dropped.
  - It's lifted max(min(r x 0.004, 0.01), 0.0008) along the normal (before: r x 0.01 or more, which floated).
  - Each corner's colour holds where it lies in the brush, -2..2 per axis, with the edge at 1. A Streak is an ellipsoid 2.5 r along the branch and 0.6 r across.
- How it's drawn (always in paint_parts, with the paint shader):
  - Per pixel, alpha = (1 - smoothstep(hardness, 1, distance)) x flow, times layer opacity.
  - Splatter keeps pixels where noise(d x 5 + world x 2) < Coverage.
  - The material's texture, normal map and lighting come from the bark's UVs. Its colour is the material's gradient at the dab (PaintTint) or white.
  - Depth is tested, not written, so overlapping dabs build up like strokes.
- Vertex colours show only while the Vertex Colors tab is open (the view switches to Render > Vertex Colors > Color) or in a Render > Vertex Colors mode.
  - TreeGeo::vc_orig keeps the colours vertex paint replaced.
  - The viewport uploads the tree without them otherwise (render::upload_vc) and re-uploads when that changes.
  - Export keeps the painted colours.
- Test:
  - A brush dab of radius ~60 px made about 600 small triangles. 85% of the corners are inside the brush and the farthest is 1.31 radii out.
  - The gradient material gave the tint (0.90, 0.10, 0.10).
  - In the default view 0 vertices showed the blue vertex paint.

## Picture 121: brush alphas, AO mask, Paintable, pivot, export
- Brush alpha:
  - The Material tab shows ten alphas as thumbnails. All are TreeCraft's own noise patterns, 128 px, made at start-up:
    - Round: plain.
    - Clouds: fbm 4x, 5 octaves, 0.38-0.66.
    - Speckle: Worley dots at 11x.
    - Spatter: fbm blots plus small dots.
    - Cells: Worley f2-f1 > 0.04-0.12.
    - Cracks: Worley edges.
    - Stripes: wavy sine.
    - Grain: fibres 26:2.5.
    - Scales: rows of rounded scales.
    - Lichen: ringed crusts.
  - The shader reads the alpha across the brush's face. Each corner's colour now holds x and y along the surface and z out of it.
  - Each dab's face is turned by a random angle from its seed, so patterns don't repeat along a stroke. A Streak isn't turned.
  - Strength = soft edge from Hardness x alpha x Flow x layer opacity.
  - Saved as PaintDab::alpha.
- AO mask (-1..1, PaintDab::ao_mask):
  - It reads the painted surface's AO slot picture, or else its Color picture's brightness x 1.8.
  - Above 0, paint goes to the dark, deep parts; below 0, to the raised parts. alpha x= mix(1, smoothstep(0.3, 0.7, depth), |mask|).
  - The surface's material comes with each piece (PaintPart::base_material).
  - A surface with no picture skips the mask.
- Materials tab > Settings > Main > Paintable (default on, saved as `paintable`): unticked, the material leaves Paint mode's Material palette.
- Paint mode turns the view around the last spot the brush touched (Cam::orbit_about turns the whole camera about it, so it stays put on screen; perspective only).
- Export:
  - File > Export... > Paint offers: With the tree (default), Leave out, or Only the painted parts. The Paint panel also has an "Export painted parts..." button.
  - Painted material exports as its own mesh, `<piece>_Paint<n>_<material>`, in that material. The brush strength is in the vertex colours: FBX LayerElementColor "PaintStrength" with alpha; OBJ `v x y z r g b` as grey.
  - Splatter holes and the AO mask aren't baked.
  - Meshes painted on a Normal 100% layer stay with the tree's own parts.
- Test:
  - Only-painted OBJ: 1 part, 3201 coloured points.
  - Without paint: 2 parts.
  - Lichen part with AO 0.70.
  - The pivot stayed at the same screen spot (763.25, 575.95) after turning.
  - Unticking Paintable left 2 of 3 materials in the palette.

## Picture 122: paint only on the facing side, brush tip preview, AO source, Paintable off
- Brush paint takes only the triangles of its node whose summed corner normals point the way the dab faces out (dot > 0.05), not the far side of a trunk the brush's sphere reached.
  - Before, that far-side paint could show through. Now the dab's triangles halve (test: 599 -> 293), with 0 corners deep behind the brush.
- Brush tip: the Material brush's circle shows the chosen alpha inside it, in the brush colour at 45%.
  - The palette lights the chosen alpha's tile, and its heading reads "Brush alpha: <name>".
  - Thumbnails are now white with alpha at 64 px.
- AO from (shown when AO mask isn't 0; PaintDab::ao_source, model::AO_SOURCES):
  - "Generated from the bark picture" (0, default) reads the surface's Color picture's brightness x 1.8.
  - "The material's AO map" (1) reads the surface material's AO slot only. With no picture there, there's no AO effect.
- Paintable is now off by default for every material (Material::new); older files without the line read as off.

## Picture 123: paint showing through the trunk (the real cause)
- miniquad 0.4.11 (graphics/gl.rs apply_pipeline) turns GL_DEPTH_TEST off for any pipeline with depth_write false, whatever its depth_test says.
  - The paint pipelines had depth_write false, so paint was drawn over everything: through the trunk and the branches in front of it.
- Fix: the paint pipelines write depth (the test stays on, LessOrEqual).
  - Their vertex shader nudges each point 0.00001 x w toward the camera in clip space. That's about 0.0005 x the view distance in tree units at the view's centre, so paint still wins over the bark it lies on and later dabs over earlier ones.
- Test (TM_PAINTBACK=0/1 with TM_PAINTTEST):
  - One 25 px dab in the middle of the trunk's front (out (0.56, 0.01, 0.83), the camera's way).
  - Front view: 4210 red pixels. Same view turned to the back: 2 (the X axis marker).
  - In earlier runs a dab placed past the trunk's edge legitimately paints its side, which shows from both views.

## Picture 124: more mesh formats in the Meshes tab
- Every mesh picker (+ new mesh, High/Med/Low "...", Reload, LOD search, custom preview) now reads, through meshimport.rs load_mesh (chosen by extension):
  - OBJ: as before.
  - FBX: binary 6.x/7.x, with zlib-compressed arrays and 64-bit records from 7500, and text FBX.
    - Each Geometry (or 6.x Model) with Vertices + PolygonVertexIndex is read. Polygons end at a negative index and are fanned.
    - Normals and UVs from LayerElementNormal/UV: ByPolygonVertex, ByVertice/ByControlPoint or AllSame, Direct or IndexToDirect.
    - Placed by the connected Model's Lcl Translation / Rotation (eXYZ) / Scaling, and its parent models'.
  - glTF 2.0: .gltf with a .bin or a base64 data URI, and .glb.
    - The default scene's nodes, with matrix or TRS, walked down the hierarchy.
    - Triangles, strips and fans; POSITION, NORMAL and TEXCOORD_0; every component type, normalized included.
  - Collada .dae: every <mesh>; triangles, polylist, polygons, trifans, tristrips; VERTEX expanded through <vertices>.
  - PLY: ascii and binary, little and big endian; x y z, nx ny nz, u v / s t / texture_u texture_v; face lists.
  - STL: binary (84 + 50 x n bytes) or text.
  - SpeedTree XML in TreeCraft's own SpeedTreeRaw layout.
- How the mesh is put together:
  - All meshes in a file become one, with corners shared where position, normal and UV are identical.
  - Missing normals are worked out from the faces (all of them, if any is missing).
  - V is flipped (1 - v) for FBX, Collada, PLY and XML, as OBJ is; glTF already runs down.
  - The 20000-vertex cap for leaf meshes still applies.
- The file dialog offers "All meshes" first, then each type.
- Not read: Alembic, USD, 3ds Max .max, Blender's .blend. They need their makers' libraries; export them from Blender as FBX, glTF or OBJ.
- Tests:
  - 44 unit tests pass. New: the same quad in STL, PLY, DAE, XML, text FBX (Lcl Translation applied) and glTF (node translation applied); TreeCraft's own binary FBX and XML; binary STL.
  - The person's Blender export F:\...\BM3D_Exported_FBX\Cube.fbx gives 148 corners, 224 triangles, all with UVs, height 0.18 to 27.72.

## Picture 125: Add > Photogrammetry > Mesh places a mesh in the world
- Before, the entry made an ordinary leaf generator: it took the first mesh in the Meshes tab (leaf_mesh default 1) and laid it like a leaf on the Tree, so it came out on its side.
- Now the template is `placed` (templates::Gen::placed): a Leaf generator with extra Mesh:Placed = 1 and leaf_mesh 0, attached to the Tree whatever is selected.
- gen.rs process: a placed generator skips leaf growth and calls make_placed_mesh once (node 0).
  - Leaf mesh 0 is a cube 1 unit across standing on the ground (cube_geom: x and z -0.5..0.5, y 0..1, 12 triangles).
  - Otherwise it's the chosen mesh, after the Meshes tab's Orient/Flip/Scale. Its Growth axis (default +Y) points up the world's Y, so a Y-up file (Blender, glTF) stands as made; a Z-up one needs Growth +Z.
  - Size (leaf_size x size_scalar) scales it; Position X/Y/Z (extras Mesh:X/Y/Z, -100..100) move it.
  - Material: Leaves > Material, else the mesh's own reference material.
  - No crown shading.
  - It's picked by its triangles (pp ranges) and has one node for Node mode.
- Leaves panel for a placed generator: the Mesh list's first entry reads "Cube (until a mesh is chosen)", then the Position X/Y/Z rows.
- Test TM_MESHGEN (+ TM_MESHGEN_FILE):
  - Added on the Tree, leaf mesh 0: bounds (-0.5, 0, -0.5)..(0.5, 1, 0.5), 12 triangles.
  - With the person's Mushroom.fbx chosen: 224 triangles, bounds (-3.17, 0.04, -3.34)..(3.17, 6.30, 3.34), upright.

## Picture 126: Mesh generator panel, stump icon, empty-graph hint, mesh preview
- Properties panel for a Photogrammetry Mesh generator: the original's Mesh generator layout, read from SpeedTree 8.4.2 (stprops::MESH_PROPS, stpanel::MESH_TABS).
  - Tabs (sub_1400f1ab0): All, Gen, Mesh (Mesh/Lightmap/Deformation/Orientation), Weld, Material (Material/Vertex Color), LOD (Dynamic LOD).
  - Generation: as every generator, defaulting to Classic and Last 0.
  - Random Seeds: Generation, Geometry, LOD, Vertex colors.
  - Mesh:
    - Material list at the top (Material, Mesh with "Cube (until a mesh is chosen)", Weight 1, through the new "<group>^" start-of-group hook), then TreeCraft's Position X/Y/Z.
    - Use actual size (true), Scale 1, + % of parent 0, Adjust size for group (true), Group size scale 1, Resolution: Mesh LOD 1, Mesh LOD offset 0.
  - Orientation: Rotate X/Y/Z 0.
  - Deformation: Lock to parent (true), Start Absolute / + % of parent 0, Radial scale 1.
  - Weld: Enabled off, Keep on, Start 0.5, Distance 0.5, Clearance 0.1, Geometry Segments 1, Spread / Spacing / Stretch / Shift 0.1.
  - Vertex Color: Red/Green/Hidden Green/Blue.
  - Dynamic LOD: Treat as Branches / Leaves / Fronds / Decorators, Weight 1, Mesh index 1.
  - Lightmap: Weight 1.
- What drives the placed mesh (gen.rs make_placed_mesh):
  - Mesh:Scale x Size scalar.
  - Use actual size: off fits the mesh to 1 unit tall.
  - Orientation:Rotate X/Y/Z: degrees, XYZ order, about the origin.
  - Generation:Sink: a share of its height down.
  - The rest are kept and shown faint.
- The header reads "Mesh generator".
- Graph icon: a tree stump (nodeicons Stump: wide body, flared roots, a sawn top with three growth rings, bark grooves) on wood brown (0.55, 0.36, 0.2).
- Empty graph (only the Tree):
  - A see-through light panel (0.78, 0.84, 0.94, alpha 0.32) right of the Tree's name, with a white arrow pointing back at the Tree and "Add to this generator / to begin modeling", like the original's.
  - The old centred "Use + Add..." line is gone.
- Meshes tab preview:
  - Lit now (Lighting unlit false, as the viewport).
  - With no reference material, or the new "Texture" box unticked (on by default), it's plain grey (0.62), two-sided.
  - Wire shaded and Wireframe draw black wires (0.02, 0.02, 0.03).
- Test TM_MESHGEN + TM_MESHGEN_VIEW (props / meshes / wire), with pictures checked:
  - The Mesh panel has the six tabs.
  - The icon is Stump.
  - The mushroom preview is lit grey; the wireframe is black.
  - The empty graph shows the hint at the Tree.

## Picture 127: light grey inputs, Material / Vertex Color tabs, custom mesh not showing
- Inputs everywhere are light grey with white text, as in the original (ui.rs C_INPUT (0.40, 0.40, 0.41), hot C_INPUT_HOT (0.46, 0.46, 0.47)):
  - number boxes;
  - slider dials (dark ribs on light grey now);
  - drop-down lists (white arrow);
  - tick boxes;
  - the panel's text boxes (dark while typing);
  - panels and buttons keep their dark greys.
- Mesh generator tabs: All, Gen, Mesh, Weld, Material, Vertex Color, LOD.
  - Material shows the Mesh group's Material list (Material, Mesh, Weight). The table's "Mesh:Material" entry exists only to put the group on that tab and isn't drawn as a row.
  - Vertex Color has its own tab.
  - The start-of-group hook is now "<group>^<tab name>", so Position (TreeCraft) stays off the Material tab.
- The custom mesh "not showing" (the person's Mesh_Paint_Test_01.tcm, Trunk_Scan from Coco_Bake_Custom_Low.fbx): it was drawn but at its file's own coordinates, y 3,456..16,620 and z up to 8,433 units, far out of view. Fixes:
  - make_placed_mesh sets the footprint's middle over the origin and the lowest point on the ground.
  - Choosing a different mesh in the list frames the view on it after it's drawn (extra Mesh:Frame, taken by regenerate).
  - FBX import applies the file's GlobalSettings UnitScaleFactor (cm per unit) / 100, so files come in metres: a Blender export (100) is unchanged; this scan's file (1, cm) reads 131.6 tall instead of 13,165.
  - A tree saved before keeps its stored mesh until the level's Reload.
- Test TM_OPEN + TM_MESHDIAG (+ TM_MESHDIAG_TAB):
  - Trunk_Scan drew at (-2436, 0, -5003)..(2436, 13164, 5003), centred, and is visible in the pictures.
  - Mushroom: (-3.17, 0, -3.34)..(3.17, 6.26, 3.34).
