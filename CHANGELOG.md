# Changelog

What changed in each version of Triceratops, newest first. The section of a version
becomes its release notes and is what the program shows when it offers an update:
before tagging a release, rename "Unreleased" to the version and date (see
[docs/RELEASING.md](docs/RELEASING.md)).

## 0.6.2 - 2026-12-02

### Fixed

* Join connects curves of different kinds: a line and an arc (or a circle's arc, a spline) now
  make one curve. It used to refuse anything whose degree differed, and it only joined ends
  that met to a millionth: ends within the document tolerance now join.
* A line that ran out and back along itself (it read as a closed curve, so it could not be
  joined, trimmed or filleted) is made a plain line again when a file is opened, and CloseCrv
  no longer does that to a straight line.

## 0.6.1 - 2026-12-02

### Changed

* Long work no longer freezes the window. MeshToNURB, and the rebuilding of solids as exact ones
  (after a command, and when a file is opened), run on a worker thread; the status bar shows a
  progress bar (filled as far as the stage knows, a sliding block otherwise), what it is doing,
  and a Cancel button (Esc too). Cancelling a command's rebuild undoes the command.

### Fixed

* A Box (or any shape drawn by clicking points) started while another view was active, and
  clicked in this one, came out flat: it was drawn in the plane of the view that was active at
  the start, so it showed as a line. The first click now decides: the command takes the
  construction plane of the view it is clicked in.
* With Ortho on, the opposite corner of a Box, Rectangle, Plane, window or grid was forced onto
  an axis from the first corner, so the shape came out flat, as a line. Ortho no longer applies
  to a question that asks for the other corner.
* The shape a click has drawn (a Cylinder's or Cone's base circle, and in general what the
  previous question showed) no longer disappears while the next question has nothing to show,
  for example the height before the cursor has moved away from the base plane.
* A line (or any command with a base point) that starts on a raised point, such as a snap on an
  object above the construction plane, now stays on the plane through that point in every view,
  with Ortho on or off, instead of drifting back to the plane through the origin.
* MeshToNURB gives an exact solid from a closed mesh in more cases: the mesh is welded, its
  T-junctions split, its triangles turned the same way and outwards, and small holes capped
  (by ear clipping, so concave holes are filled without overlaps) before it is converted. Vertices
  closer than a few hundred-thousandths of the mesh's size are merged too: the kernel could not tell
  the ends of such tiny edges apart and refused the solid. Large
  meshes are sewn without first trying every face as a prism axis.

## 0.6.0 - 2026-11-30

### Changed

* Dialogs and menus are less cramped: windows have a wider margin, rounder corners and a soft
  shadow, their rows and buttons are taller with more space between them, drop-down menus have
  roomier items, and the menu bar titles sit further apart.

### No solid that is not exact

* A command that would make or close a solid the solid kernel cannot represent is refused and
  undone, with the reason in the log; no solid without an exact body is made any more. Threads
  (a closed section swept along a helix: Sweep1, Locust's Extrude Along Curve) are the kernel's
  exact screw, capped, and Pipe along a line or a circular arc is an exact cylinder or turned
  circle. Lofts capped or joined into solids, capped revolves and sweeps, ExtrudeSrf and
  OffsetSrf of curved surfaces, and solids with free-form faces read from a file are exact
  solids too: their faces keep their surfaces and their trims become exact edges (the surface's
  own iso-curve where a trim runs along one, else a line or a fitted cubic), put together by the
  kernel. Solids read from a file that cannot be rebuilt are kept and listed.

### Security and data safety

* MCP assistants can no longer run programs or scripts (`Run`, `RunPythonScript`, `LoadScript`,
  `RunScript`, `ReadCommandFile`), save or export files (`Save*`, `Export*`, `IncrementalSave`) or
  change the working folder; the README said so for Save but it was not true.
* Saving writes a temporary file and renames it over the target, so a crash cannot leave a
  truncated model. `Save` keeps `.3dm` or `.tri` and turns any other extension into `.3dm`.
* Opening a file that cannot be imported leaves the open model alone; an autosave that cannot be
  read is not deleted; autosave file names carry a hash of the full path, so two models with one
  name no longer share an autosave.
  The first Save of a new model removes its autosave on every system (the name used to change
  once the file existed).
* The undo stack is also limited to about 1 GiB, not only to 200 steps.
* Damaged or hostile files: `.tri` geometry with inconsistent counts or indices is refused, layers
  are repaired, a block that contains itself stops at a fixed depth, zip entries are bounds
  checked and capped, mesh headers cannot pre-allocate gigabytes, the `.3dm` reader checks every
  pointer and length the C library hands it, and NaN no longer panics a sort.
* Licences: `THIRD_PARTY_NOTICES.md` and `licenses/` ship in the AppImage and the Windows zip;
  cadcraft is pinned to a revision.

### Fixed

* Curved faces cut obliquely (the mitres of a fillet, a long strip of cylinder) were shown with
  long flat triangles joining their two ends: ragged, segmented mitres, up to 7% of the area missing
  and faces that seemed to vanish as the view turned. The display mesh now keeps its samples
  evenly spread in both directions.
* ExtrudeSrf: a clicked distance point is measured along the extrusion direction, as the
  preview shows it; it used to read the point's z, which is 0 on a construction plane, so the
  command was cancelled after a correct preview. It also drags in Perspective.
* FilletEdge and ChamferEdge preview the solid the kernel will make, not an 8-segment arc.
* The definition curve of a hole (MakeHole, RoundHole) is no longer locked, so it can be selected
  again; MoveHole, CopyHole and the other hole commands pick it. A curve already locked by an
  older version can be unlocked with Unlock.
* Solids without an exact body are rebuilt on the solid kernel: when a `.3dm` file, a `.tri` file
  or an import is opened, when a command makes one, and as the operands of a Boolean. Works for
  polyhedra (a pyramid, a truncated pyramid), solids of revolution (cones, truncated cones, capped
  revolves) and every polysurface whose walls all run along one axis (prisms, prisms with holes, stacked and
  cut prisms, which is what ExtrudeCrv, MakeHole and the Booleans of those gave): each layer's
  section is read from the walls (lines, arcs and NURBS pieces, not the sampled trims) and
  extruded by the kernel; any other closed polysurface of trimmed faces is rebuilt from its
  faces' surfaces with exact edges. A solid the kernel cannot rebuild stays as it is and is listed; a command that would
  make one is refused.
* ExtrudeCrv of a closed planar curve makes an exact solid (it was a plain polysurface), so the
  Booleans and MakeHole on it run on the solid kernel: clean faces, a true cylinder in the hole and
  an exact STEP export, instead of the surface Boolean's sampled trims and spurious faces.
* Boolean of a prism with an extrusion that crosses it sideways (an ellipse extruded along another
  axis): intersection curves that stopped short of the face edge left the result open. Failures in
  a 40-case sweep went from 9 to 3.
* Trimmed curved faces (the wall of a prism with a notch cut into it) were tessellated with
  triangles over the cut-away part, so the Boolean result looked deformed and its volume was off.
  Triangles also no longer straddle a crease of the surface.
* A selection menu's hovered candidate is highlighted in the viewport (the scene was not redrawn
  when only the hover changed).
* Command previews show through shaded objects (they were hidden in the Perspective view).
* ExtrudeCrv: dragging the distance in the Perspective view follows the cursor along the extrusion
  axis; it used to read 0 unless the cursor snapped to something off the construction plane.
* Right click no longer repeats Undo or Redo.
* Blender theme: black (the default layer colour) is drawn lilac instead of black, and the
  regions touch each other like in the other themes.
* Help > About shows the real version.

## 0.5.2 - 2026-11-27

### Fixed

* 3MF, AMF and COLLADA files are read in the unit they declare (an inch part opened in a
  millimetre document is 25.4 times bigger, not the same number).

### Added

* **One direction list for every command that asks for an axis.** WireCut, ExtrudeCrv, ExtrudeSrf,
  Project, Fin, Mirror (`Normal`), ArrayPolar, Revolve, Helix (`Axis`) and Distribute now offer the
  same choices: `CPlaneNormal`, `View`, `WorldX`, `WorldY`, `WorldZ`, `CPlaneX`, `CPlaneY`,
  `TwoPoints`, `CurveTangent` (pick a curve: its tangent at the picked point) and `SurfaceNormal`
  (pick a surface or solid: its normal there). Before, each command had its own short list, and
  WireCut could only cycle between three.
* Project and ExtrudeSrf had a `Direction` option that did nothing (Project always projected along
  the construction plane normal, ExtrudeSrf said "not implemented"); now they follow it.

## 0.5.1 - 2026-11-27

### Fixed

* **STEP export no longer writes broken faces.** Every face without trims (each face of a box, an
  untrimmed cylinder wall) was written with a wrong boundary, so other programs, and Triceratops
  itself, read a box back as a handful of triangles with a volume of about a third. Flat faces are
  now written as planes. Solids made with the exact tools (Box, Cylinder, Sphere, Torus and the
  Booleans between them) are written by the kernel itself: spheres, cylinders and planes stay
  analytic, edges are real edges shared by two faces, and a different CAD kernel reads the file
  back with exactly the volume of the solid.
* **Mesh exports (STL, OBJ, 3MF, PLY, glTF, COLLADA, FBX and the other mesh formats) are no longer
  coarse and full of random triangles.** A fixed 16 × 16 grid was laid on every face (OBJ: 8 × 8),
  so a box came out as 3072 triangles and a sphere was off by 0.05 mm. Meshes are now adaptive:
  a flat face is two triangles, round shapes follow a chord tolerance of 1/20000 of the size, and
  solids with exact bodies are meshed by the kernel with no cracks between faces.
* **Units.** STEP and VDA-FS are written in millimetres whatever the document unit (an inch cube
  was 1 mm); IGES, 3MF, AMF and COLLADA declare the real unit; glTF is written in metres, as its
  specification says, and imported back into the document unit.
* VDA-FS keeps the trim boundaries of trimmed faces as curves (it wrote the whole surface); DXF
  carries surfaces, solids and meshes as 3D faces besides their edges.
* **STEP import:** flat faces with long straight edges kept their boundary instead of coming back
  whole and 2 % too large, a solid the file declares is closed, and loops are oriented.

## 0.5.0 - 2026-11-27

### New

* **Exact solids.** Box, Cylinder, Cone, Sphere and Torus (and the prisms behind WireCut, holes,
  Boss and Rib) now carry an exact B-rep from the solidcore kernel. A Boolean between two such
  solids runs on the kernel: sphere − two cylinders (+11 % off before) and torus − a bore along
  its tube (+5.9 % off before) are within 0.1 % of the true volume, and tangent or coincident
  surfaces no longer break it. Volume and area readouts of such solids come from the kernel.
  Move, Rotate, Mirror, Copy and arrays keep the exact body; a kernel refusal is reported with its
  message and leaves both objects as they were. Sphere and Torus now create a solid polysurface
  instead of a closed surface. Old files open as before. The program is about 40 MB larger.
* **Interactive previews, for almost every command.** WireCut shows the flattened wire, the cutter
  and the depth planes while you choose the cut depth. Any command that asks a distance, radius,
  angle or scale factor now accepts a click for it and shows what it would make while the cursor
  moves (PushPull, Pipe, Ribbon, Contour, Slab, ScaleNU, Twist, Maelstrom, mesh Inset/Offset and
  about forty more); a typed number still works. Questions that are not lengths in the model (page
  sizes, camera lenses, settings) stay typed.

### Fixed

* **WireCut leaves a smooth cut.** The cutter used to be the curve sampled into flat facets,
  so every cut on a solid ended in a wall of tiny planes (a mesh look). It is now the curve itself
  extruded, so the wall is one smooth face.
* A Boolean that is refused inside Boss, Rib, Shell, holes, BooleanSplit or WireCut now says why
  in the command's log instead of silently doing nothing.
* A curve with a repeated knot at the end of its domain no longer evaluates to garbage.

## 0.4.1 - 2026-11-27

### Fixed

* An AppImage kept in a folder Triceratops cannot write to is no longer left without an
  update: the new version is downloaded to Downloads for you to put in its place.
* Help › About shows the real version.
* A curve with a repeated knot at the end of its domain (what knot insertion leaves on a
  closed spline) no longer evaluates to garbage.

### Under the hood

* Groundwork for **exact solids** on a real B-rep kernel (solidcore): Booleans between solids
  made by Box, Cylinder, Cone, Sphere and Torus would give exact results where the mesh-based
  Boolean is off by up to 11 % in volume. It is switched off in this build and does not change
  anything you use today; the design and the numbers are in `docs/FEATURES.md`.

## 0.4.0 - 2026-11-26

### New

* **Updates:** Triceratops checks once a day for a newer version and shows what changed.
  The AppImage updates itself and restarts; on Windows the new zip is downloaded and
  checked for you. Help › Check for Updates… checks at any time; Options › General
  switches the automatic check off.
* **Save before closing:** closing the window, Exit, New and Open now ask whether to save
  unsaved changes.
* **Autosave:** every 5 minutes (Options › General) a modified model is saved to its own
  file in the settings folder, never over yours. After a crash, Triceratops offers to
  recover it at the next start.
* **MicroStation key-ins** at point prompts: `XY=x,y,z` (absolute), `DL=dx,dy,dz` (from the
  last point), `DX=dx,dy,dz` (along the construction plane) and `DI=distance,angle`.
* **Icon size:** a slider in Options › Appearance, from 16 to 40 pixels.
* The command area can be shrunk to a single line; hover the prompt to see the last
  messages.

### Changed

* macOS builds are no longer made (0.3.0 was the last one).
* Opening folders and web pages from Triceratops works on Windows.

## 0.3.0 - 2026-11-26

### New

* **Locust through AI assistants:** an assistant can build parametric Locust definitions
  for you, or model directly — you choose.
* **Script and Expression nodes** in Locust (Rhai code and formulas).
* **Examples:** an M10 screw and nut, an involute gear, a surface from an equation,
  Voronoi on areas and surfaces, a dovetail joint.
* **Long operations run in the background:** Booleans, solves and history updates show
  their progress in the status bar and stop with Esc.
* A new logo, and a Docs page on the website.

### Fixed

* Booleans of swept threads (screw with its core, nut minus screw) work.
* A Boolean of dense meshes no longer runs out of memory.
* Long lofts are no longer taken for closed solids; Volume and Area measure what is shown.
