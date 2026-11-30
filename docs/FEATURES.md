# Triceratops: feature notes

Detailed, command-by-command notes on what is implemented and how. The overview is in
the [README](../README.md).

## Native .3dm files

`File > Open / Save / Import / Export` read and write Triceratops `.3dm` archives through
openNURBS 8 (vendored in `third_party/opennurbs`, its own McNeel licence, built by `crates/on3dm`
with CMake on the first `cargo build`): points, NURBS curves and surfaces,
polysurfaces with trims and shared topology (closed solids stay solids), meshes,
layers, object names/colours, units, tolerance, notes, block definitions and
instances. Extrusions are read as polysurfaces. Annotation and light objects are
skipped with a message.

## 2D drafting base

DXF and DWG import/export go through the [cadcraft](https://github.com/storytold/cadcraft)
crates (MIT OR Apache-2.0): lines, points, circles, arcs, ellipses, polylines with
bulges, splines and block inserts are converted to NURBS curves and back
(`File > Open`, `Import`, `Export`). Dimensions, hatches and text from cadcraft
are the next 2D features to wire in.

## What works

Window: menu bar, command history + prompt with clickable `( Option=Value )`
options and autocomplete, toolbar tabs (Standard, CPlanes, Set View, Display,
Select, Viewport Layout, Visibility, Transform, Curve/Surface/Solid/Mesh tools,
Drafting), Main sidebar (reference order, flyouts, left/right-click commands),
4View / 3View / maximized viewports with title menus and viewport tabs,
Osnap control (End Near Point Mid Cen Int Perp Tan Quad Knot Vertex Project
Disable, Shift+click = one shot, Alt suspends), status bar panes
(CPlane/World, x y z, units/Delta, Layer, Grid Snap, Ortho, Planar, Osnap, ...),
right container panels (Properties object/view pages, Layers table, Display,
Help, Notes), Options and Document Properties dialogs, Loft Options dialog,
Command History (F2), middle-mouse Popup toolbar.

Input: `x,y,z`, `r`/`@` relative, `w` world, `wr`, polar `d<a`, distance and
angle constraints, elevator mode (Ctrl+click), Tab direction lock, Ortho (F8,
Shift toggles), Grid Snap (F9), Planar, command-line calculator, and MicroStation
key-ins: `XY=x,y,z` (absolute, world), `DL=dx,dy,dz` (from the last point, world axes),
`DX=dx,dy,dz` (from the last point, construction-plane axes), `DI=distance,angle`.

Selection: click, Shift add, Ctrl remove, window (left→right) and crossing
(right→left, dashed) selection, selection menu for overlapping objects,
drag-move of selected objects, Esc deselect.

Navigation: right drag rotates (perspective) / pans (parallel), Shift+right
pans, Ctrl+right zooms, wheel zooms at cursor, arrows / PageUp / PageDown,
Home/End view undo/redo, Ctrl+Tab next viewport, Ctrl+M maximize.

Objects follow three levels: curves, surfaces and solids (closed
surfaces and closed polysurfaces). Closed planar curves extrude to solids,
cylinders/cones are capped, `Cap` closes planar openings and `PlanarSrf`
builds trimmed planar faces with holes. The Properties panel and `What`
report "open curve", "closed surface", "closed solid polysurface", ...

All 1070 reference command names are registered and every one of them does
something: modelling commands create or edit geometry, UI commands drive the
interface, and features that have no Linux/triceratops equivalent (Grasshopper,
licensing, digitizers, texture mapping, layouts, plug-ins, lights, materials)
print a one-line message that names the closest triceratops alternative.

Commands (Triceratops prompts and options): Point(s), Line, Lines, Polyline,
Rectangle, Circle, Arc, Arc3Pt, Ellipse, Polygon, Curve, InterpCrv, SrfPt,
Plane, PlanarSrf, Box, Sphere, Cylinder, Cone, Torus, ExtrudeCrv, ExtrudeSrf,
Revolve, Loft, Cap, OffsetSrf, BooleanUnion/Difference/Intersection (exact
solids on the solidcore kernel, the surface Boolean otherwise), Trim, Split, Extend, Fillet, Chamfer, Offset, Rebuild, Divide,
Intersect, Join, Explode, PointsOn/PointsOff (drag control points), Delete,
Undo, Redo, Move, Copy, Rotate, Scale, Scale1D, Scale2D, Mirror, Hide, Show,
Lock, Unlock, Flip/Dir, Sel*, Layer, ChangeLayer, Properties, What, Distance,
Length, Zoom*, 4View, 3View, MaxViewport, SetView, display modes, Grid, Snap,
Ortho, Planar, Osnap, New/Open/Save/SaveAs/Import/Export, Help,
CommandHistory, CommandList, Options (Light/Dark scheme), DocumentProperties,
Sel* (OpenCrv, ClosedCrv, Line, Polyline, OpenSrf, ClosedSrf, Open/ClosedPolysrf,
Dup, Prev, Name, Small, ID, Layer, Window, Crossing, Group), LayerOn/Off/Lock/Unlock,
OneLayerOn, NewLayer, SetLayerToObject, CopyToLayer, Group/Ungroup/AddToGroup/
RemoveFromGroup/SetGroupName, Cut/CopyToClipboard/Paste, HideSwap, ShowSelected,
Isolate/Unisolate, Purge, SetObjectName, BoundingBox, Area, AreaCentroid, Volume,
VolumeCentroid, Angle, Radius, EvaluatePt, ZoomWindow, ZoomTarget, NamedView,
PlanView, Next/PrevViewport, List, Array, ArrayPolar, ArrayLinear, ArrayCrv,
Orient, Orient3Pt, Rotate3D, Shear, SetPt, ProjectToCPlane, Align, Helix, Spiral,
BlendCrv, Connect, ChangeDegree, CloseCrv, Smooth, SimplifyCrv, FitCrv,
InsertKnot, CurveThroughPt, Project, DupEdge, DupBorder, Section, Contour,
EdgeSrf/NetworkSrf/RuledSrf, Sweep1, Sweep2, Pipe, ExtrudeCrvAlongCrv,
ExtrudeCrvTapered, ExtrudeCrvToPoint, ExtendSrf, Untrim, MeshToNURB, Ellipsoid,
Pyramid, TCone, Tube, Slab, BooleanSplit, ExtractSrf, Mesh, MeshBoolean*, Weld,
Unweld, SplitDisjointMesh, ExtractPt, MeshPlane/Box/Sphere/Cylinder/Cone/Torus,
Text, TextObject, Dim, DimAligned, Leader, Hatch, DimRadius, DimDiameter, DimAngle,
DimCurveLength, Centermark, CPlane (3Point/Object/View/World/Previous/Elevation),
Rectangle Rounded, Rebuild (surfaces too), Gumball (move/scale/rotate handles on the
selection, status bar toggle), Block/Insert/ExplodeBlock/BlockManager/
SelBlockInstance, FilletEdge/ChamferEdge/BlendEdge (edges between planar faces),
BlendSrf, Patch (approximate), RotateView, Pan, ZoomIn/Out/Factor, Maximize,
Line sub-options (Angled, FourPoint, Bisector, Perpendicular, Tangent, Normal),
SubCrv/ExtractSubCrv/DeleteSubCrv, ReducePolyline, ConvertToBeziers, MakeUniform,
MakePeriodic/NonPeriodic, Reparameterize, Domain, CrvStart/End, InsertKink,
RemoveKnot, ClosestPt, Curvature, TweenCurves, LineThroughPt, PlaneThroughPt,
ExtractControlPolygon, MatchCrvDir, PointGrid, SrfPtGrid, SrfControlPtGrid,
ExtractIsocurve, ExtractWireframe, UntrimAll/Border/Holes, OffsetMesh, ExtrudeMesh,
PlanarMesh, UnifyMeshNormals, 3DFace, ScaleNU, Twist, Taper, Ribbon, Calc,
UndoMultiple/RedoMultiple, ClearUndo, Commands, PolygonCount, SystemInfo, Audit/Check/
SelBadObjects, Make2D (no hidden-line removal), CutPlane, Parabola, UngroupAll,
UnlockSelected, LockSwap, IsolateLock/UnisolateLock, SolidPtOn, SelVolumeSphere,
SelClosedMesh/OpenMesh/PlanarCrv/PlanarSrf/TrimmedSrf/UntrimmedSrf/Box/ShortCrv/
Color/Text/Hatch/Dim/Leader/DupAll/Boundary, PlanarUnion/PlanarDifference/
PlanarIntersection/CurveBoolean (planar regions via prism CSG + section), RoundHole,
MakeHole, Shell (mesh based), Bend, Stretch, Flow, Dot, NamedCPlane, SelChain,
InsertControlPoint/RemoveControlPoint, Weight, Conic, Fair.

Also: Circle Tangent/AroundCurve/FitPoints/Circumference/Area, Arc StartPoint+Center,
Isometric view, UnrollSrf/Smash (developable unfolding), MeshSplit/MeshTrim (closed,
solid, planar or closed-curve cutters), DimOrdinate, DimRotated, CurvatureGraph(Off),
Symmetry, Pull, Fin/OffsetNormal, InterpCrvOnSrf, CrvDeviation, Diameter, Area/
VolumeMoments, MakeUniformUV, ExtractMeshPart, Maelstrom, Distribute,
ChangeToCurrentLayer, MatchLayer, DupLayer, OneLayerOff, MergeAllCoplanarFaces,
FilletSrf (planar surfaces, trims both), SaveACopy, IncrementalSave, Revert,
ToggleRightSidebar, ViewportTabs, CommandHelp. Block definitions and instances are
read from and written to .3dm files (ON_InstanceDefinition / ON_InstanceRef).

Batch 7: ClippingPlane / EnableClippingPlane / DisableClippingPlane / SelClippingPlane
(display clipping in the wgpu shaders, one plane per view), NamedPosition, Snapshots,
SetUserText / GetUserText / SetDocumentUserText / GetDocumentUserText / DocumentText,
ReadCommandFile (runs a text file through the command line; also
`triceratops --script file.txt` at startup, one command-line entry per line), DeleteFaces, MoveFace,
MoveEdge (planar polysurfaces), ExtrudeSrfToPoint, ExtrudeSrfTapered, OffsetMultiple.

Later batches: mesh editing (FillMeshHoles, DupMeshEdge, MeshIntersect,
MeshSelfIntersect, Silhouette, MeshOutline, MeshFromPoints (Delaunay), MeshPolyline,
ExtractMeshFaces*, ExtractDuplicateMeshFaces, ExtractNonManifoldMeshEdges,
Collapse*/SwapMeshEdge/SplitMeshEdge, ReduceMesh, AlignVertices, Stitch,
SubDivide (Loop subdivision), SubD primitives/ToSubD/ToNURBS as smoothed meshes,
ShrinkWrap, Crease/RemoveCrease), selection (SelCircular, SelRectangular, Lasso,
SelFence, SelVolumeObject/Pipe, SelKey/Value, SelDim*, SelSubD, SelectionFilter,
control point ops SelU/SelV/NextU/..., InvertPt, HidePt/ShowPt), system and
scripting (RunPythonScript feeds the script's output to the command line,
ReadCommandFile, OpenURL, Run, Autosave, OptionsExport/Import, ExportWithOrigin,
SaveAsTemplate, Audit3dmFile, ExportLinkedBlocks, Minimize, Fullscreen), display
(ViewCaptureToFile/Clipboard, ScreenCapture*, Render and Print as PNG captures,
BatchRenderNamedViews, Turntable with Record, Sun, GroundPlane, Zebra / EMap /
Curvature / DraftAngle analysis display modes, draw order commands), and tools
(BoxEdit, CalcRPN, DupFaceBorder, JoinCopy, PointCloud, SplitFace, ZoomEnds/
Naked/NonManifold, MatchProperties, Hyperlink, FindText, DimArea/DimVolume).

## Parametric mode (inspired by CADCraft)

`Parametric` turns on a CADCraft-style sketch mode (status bar pane "Parametric"):
geometric constraints (`GeomConstraint` or `GcCoincident`, `GcHorizontal`,
`GcVertical`, `GcParallel`, `GcPerpendicular`, `GcTangent`, `GcConcentric`,
`GcCollinear`, `GcEqual`, `GcSymmetric`, `GcFix`, `GcSmooth`), dimensional constraints
with expressions (`DimConstraint`, `DcAligned`, `DcHorizontal`, `DcVertical`,
`DcAngular`, `DcRadius`, `DcDiameter`), `AutoConstrain`, `Parameters` (user variables,
`d1*2+5` style expressions), `DelConstraint`, `ConstraintBar`, `ConstraintSettings`.
Constraints are solved by the `cadcraft-constraints` damped Gauss-Newton solver on
planar lines, polylines, arcs, circles and points in the sketch plane, and are
re-solved after every edit (commands, dragging, gumball). Glyphs with the constraint
names and dimension values are drawn at their anchors.

## History, cages, holes, materials, lights, linetypes

- `History` / Record History pane: commands that build objects from other objects
  (ExtrudeCrv, Loft, Offset, ...) are recorded and replayed when a parent changes
  (`HistoryUpdate`, `HistoryPurge`, `SelObjectsWithHistory`, `SelChildren`, `SelParents`).
- `Cage` / `CageEdit`: Bézier free-form deformation; moving cage points re-deforms the
  captives (`ReleaseFromCage`, `ExtractOriginalCaptives`, `SelCaptives`, `SelControls`).
- Holes keep their definition curves: `MakeHole`, `RoundHole`, `PlaceHole`, `CopyHole`,
  `MoveHole`, `RotateHole`, `MirrorHole`, `ArrayHole`, `ArrayHolePolar` re-cut the target.
- Materials (colour, gloss, transparency, image texture, mapping) with the Materials panel,
  `RenderAssignMaterialTo*`, `Apply*Mapping`, `Picture`, `BackgroundBitmap`; lights
  (`PointLight`, `Spotlight`, `DirectionalLight`, `LinearLight`, `RectangularLight`, Lights
  panel) and `Sun` light the Rendered display mode; `GradientView` and the Rendering panel
  set backgrounds and ground plane.
- Linetypes (`Linetypes`, `SetLinetype`, `SetLayerLinetype`, `SetLinetypeScale`,
  `SetCustomLinetype`, `SelLinetype`, `ExtractLineTypeSegments`) are drawn as dashes.
- Scripts can reference objects at object prompts with `#id`, `#id@x,y,z` or `last`.

Booleans between surfaces and polysurfaces (`BooleanUnion`, `BooleanDifference`,
`BooleanIntersection`, `BooleanSplit`, `Boolean2Objects`) and the solid tools built on them
(`MakeHole`, `RoundHole`, `PlaceHole`, `RevolvedHole`, `WireCut`, `Boss`, `Rib`, `PushPull`)
produce **NURBS polysurfaces**: the CSG runs on the face tessellations with face tags and
surface parameters, and every surviving piece becomes the original surface trimmed by the
(u, v) outline of that piece, so a box minus a cylinder keeps its planar faces and the
cylindrical wall as exact surfaces. Mesh inputs still give meshes (`MeshBoolean*`), and the
Boolean fails with a message rather than returning meshes. Intersection edges are exact to a fixed
tolerance of 0.001 model units (the document's absolute tolerance is not used by the Boolean): every edge vertex is projected onto both surfaces by
alternating Newton closest-point iterations, the two faces sharing an edge get the same
vertices, and edges are densified until the chords deviate less than the tolerance. `Shell`
offsets the planes of planar-faced solids and opens the picked faces with the NURBS Boolean;
`WireCut` closes open cutting curves far away so the cutter is a polysurface. Trimmed curved
faces draw their isocurves clipped to the trim loops.

All bars and panels are resizable; the Main sidebar reflows its icons to the
width you give it. Options (colour scheme, colours, osnaps, sidebar width) are
saved in `~/.config/triceratops/options.json`.

## Curves, surfaces, views, layouts, mesh tools (final batches)

- Curve batch: `ArcBlend`, `Blend`, `Catenary`, `Hyperbola`, `Parabola3Pt`, `Crv2View`,
  `CSec`, `ContinueCurve`, `Match`, `ModifyRadius`, `OffsetCrvOnSrf`, `OrientOnCrv/Srf`,
  `RevCloud`, `ShortPath`, `FilletCorners`, `MarkFoci`, `CreateUVCrv`/`ApplyCrv`,
  `FlattenSrf`, `Convert`, `CrvSeam`, `SoftMove`/`SoftEdit*`, `EndBulge`, `MoveUVN`,
  `HandleCurve`, `Sketch` (drag in a viewport to draw).
- Surface/solid batch: `ConvertToSingleSpans`, `DivideAlongCreases`, `CreateSolid`,
  `ChamferSrf`, `ConnectSrf`, `MergeSrf`, `MatchSrf`, `Bounce`, `InfinitePlane`,
  `TruncatedPyramid`, `Paraboloid`, `Drape`/`DrapePt`, `Heightfield`, `FlowAlongSrf`,
  `Splop`, `ScaleByPlane`, `ScalePositions`, `RemapCPlane`, `ArraySrf`, `ArrayCrvOnSrf`,
  `TweenSurfaces`, `RailRevolve`, `FoldFace`, `PushPull`, `WireCut`, `Boss`, `Rib`,
  `RibbonOffset`, `ExtrudeSrfAlongCrv`, `Hydrostatics`, `CutVolume`, `DimCreaseAngle`,
  `EdgeContinuity`, `PointCloudContour/Section`, `SphereTangentToThreeSurfaces`,
  `RevolvedHole`, `Boolean2Objects`, `Clash`, `ExtractPipedCurve`, `DraftAnglePoint`.
- Views and viewports: `NewViewport`, `CloseViewport`, `SplitViewport*`, `SwapView`,
  `ReadViewportsFromFile` (JSON), grid layout for any number of viewports, `TiltView`,
  `DollyZoom`, `RotateCamera`, `Camera`, `Target`, `WalkAbout` (WASD/QE/arrows),
  `SetZoomExtentsBorder`, `Zoom1To1Calibrate`, `AddGuide`/`RemoveGuide`, `ShowEdges`,
  `ShowEnds`, `ShowDir`, `ThicknessAnalysis`, `ShowZBuffer`, `SetObjectDisplayMode`,
  animations (`Turntable`, `SetPathAnimation`, `SetFlythroughAnimation`,
  `SetOneDaySunAnimation`, `SetSeasonalSunAnimation`, `PlayAnimation`, `RecordAnimation`,
  `ViewFrameNumber`, ...), gumball options (`GumballRelocate`, `GumballAlignment`, ...),
  `LayerStateManager`, `LayerBook`, `NamedSelections`, `UndoSelected`, `Worksession`
  (reference files), clipping sections and drawings (`ClippingSections`,
  `ClippingDrawings`, `SaveClippingSectionViews`, ...), `EarthAnchorPoint`,
  `ModelBasepoint`, block editing (`BlockEdit`, `AddObjectsToBlock`, `ReplaceBlock`,
  `CreateUniqueBlock`, `BlockResetScale`, `RescueBlockOrphans`), `Macros`, `LoadScript`,
  `RunScript`, `Pause`/`MultiPause` in command files.
- Page layouts: `Layout` creates a page viewport (paper drawn in page units) with nested
  `Detail` viewports that render the model with their own cameras; objects drawn on a page
  live in page space (`ChangeSpace`), `HideInDetail`/`ShowInDetail`,
  `HideLayersInDetail`, `CopyDetailToViewport`, `CopyViewportToDetail`, `CopyLayout`,
  `Layouts`, `LayoutProperties`; `Print` captures the active page.
- Mesh/SubD batch: `MeshRepair` (weld, degenerate removal, unified normals, hole filling),
  `Bridge`, `Inset`, `Bevel`, `Reflect`, `Radiate`, `MultiPipe`, `ApplyMesh`,
  `ApplyMeshUVN`, `MakeSubDFriendly`, `Slide`, `SubDExpandEdges`, `SubDSpinEdge`,
  `ExtrudeSubD`, `OffsetSubD`, `SubDDisplayToggle`, `QuadRemesh` (uniform triangles),
  brep edge tools (`UnjoinEdge`, `JoinEdge`, `SplitEdge`, `RebuildEdges`, `ReplaceEdge`,
  `RefitTrim`, `RemoveAllNakedMicroEdges`, `ExtractBadSrf`, `NonmanifoldMerge`,
  `CreateRegions`, `MergeFaces`).

## File formats

`File > Open / Import / Export` list every format through one registry
(`crates/doc/src/formats/mod.rs`). Besides the native `.tri`, `.3dm` (openNURBS) and
DXF/DWG (cadcraft):

| Kind | Import and export | Export only |
|------|-------------------|-------------|
| Meshes | STL (binary + ASCII), PLY (ASCII + binary), OFF, 3DS, glTF/GLB, COLLADA DAE, VRML WRL, X3D, DirectX X, AMF, 3MF (zip), GTS, RAW, FBX ASCII, SLC slices | POV-Ray, RenderMan RIB |
| NURBS | IGES (110/100/106/116/126/128/142/144/402, trimmed faces keep their loops), STEP AP214 (B-spline curves/surfaces, planes, cylinders, cones, spheres, tori, revolutions, extrusions, faces/loops/edges/shells/solids), VDA-FS (CURVE/SURF polynomial patches) | |
| 2D | SVG (paths, polylines, rects, circles, ellipses; curves are projected on the Top view) | PDF, EPS, AI |
| Points | PTS, XYZ, ASC, CSV, TXT | |

Export opens in the working file's folder with the working file's name (`export` while the
document is unsaved), remembers the last folder per working file and the last file type, and
always writes the extension of the file type chosen in the dialog (on Linux the XDG portal is
called directly through D-Bus because it is the only way to learn the selected filter; other
platforms fall back to `rfd`). Exporting over the open working file is refused.

Surfaces and polysurfaces are tessellated for the mesh formats; meshes go into IGES/STEP as
faceted polylines/planar faces. Proprietary formats Triceratops cannot read (SKP, SAT,
DGN, E57, LWO, binary FBX, ...) give a message naming the format to use instead.

## Window layout and settings

Every panel (Properties, Layers, Display, Materials, Lights, Rendering, Help, Notes) and
every toolbar group lives in a dockable container: drag a tab out to float it as a window,
drop it on another container to move it there, use the `▾` menu of a container to dock it
top/bottom/left/right, float it or hide it, and right-click a tab to float or close it.
Panels > Toolbars shows hidden toolbar groups again. Flyouts (the toolbars that open from a
button with a small triangle, such as Array, Scale, Circle or Arc) can be torn off: drag the
flyout's title or click its `⇱` button and it becomes a floating toolbar that can then be
docked like any other; Panels > Toolbars > Flyouts opens any of them floating directly. The layout, the modeling aids (osnaps,
Ortho, Grid Snap, Planar, Gumball, SmartTrack, history recording), the viewport arrangement
and display modes, the theme, the backend and the drag/gumball options are saved in
`~/.config/triceratops/options.json` whenever they change and restored at start.
`SaveWindowLayout` / `WindowLayout` (also Panels menu and Options > Appearance) save or load a
layout JSON file, `Reset` restores the stock layout, and Options > "Reset all options" puts
every setting back to the defaults.

## Themes (Triceratops and Blender looks)

On dark themes the toolbar icons are drawn inverted: near-black strokes become light, white and
pale fills become dark, accent colours keep their hue (`icons::draw_icon_themed`).

The whole interface is themed: `Theme` (also View menu > Theme and Options > Appearance)
switches between the built-in **Triceratops Light**, **Triceratops Dark** and **Blender** themes or any
user theme saved as JSON in `~/.config/triceratops/themes/`. A theme drives the egui widgets
(colours, rounding, region gaps, font size), the viewport colours (grid, axes, selection,
gumball) and the GPU-drawn viewport background gradient. The Blender theme reproduces the
Blender 4 dark editor look: dark gaps between rounded regions, grey widgets with the blue
accent, orange selection and Blender's red/green/blue axes. `Theme Save` stores the current
colours as a user theme, `Theme Export`/`Import` move theme files around, `Theme Backend`
(or `TRICERATOPS_BACKEND=gl|vulkan`) chooses the graphics backend: the renderer runs on OpenGL
ES (EGL) or Vulkan through wgpu, and on OpenGL view captures go through an offscreen target.

## Surface engine: projection, trimming, exact Booleans

`crates/geom/src/surface_ops.rs` holds the surface engine that Trim, Split, WireCut and the
Booleans share:

- `Projector` projects points and curves onto any NURBS surface along a direction: line/surface
  intersections are seeded by a tessellation and solved by a three-unknown Newton iteration, the
  curve is sampled only where it can reach the surface and refined until the chords follow the
  exact projection within the tolerance; branches are extended to the domain border, joined at
  tangential exits and split at the seams of closed surfaces.
- `split_region` partitions a trimmed (u, v) region by any number of paths (planar-graph face
  extraction with holes and islands), so a face can be cut by several crossing curves at once.

`crates/geom/src/brep_boolean_exact.rs` is the primary Boolean: face/face intersection curves
are traced on the tessellations, refined onto both surfaces by a least-norm Newton solve,
densified to the tolerance, their endpoints solved exactly on the trim edges they end on (triple
points) and split at seams; each face is partitioned by its curves and the pieces are classified
against the other solid (inside, outside, coincident with same or opposite normal). Faces keep
their original surfaces; only trim loops are added. The mesh-CSG rebuild of `brep_boolean.rs`
is used only when the exact result does not close. Every solid tool (BooleanUnion/Difference/
Intersection/Split, Boolean2Objects, MakeHole, RoundHole, RevolvedHole, PushPull, Boss, Rib,
Shell, WireCut on solids) goes through this path.

The Transform, Curve Tools and Main toolbars carry an Array button with a flyout (Rectangular,
Polar, Linear, Along Curve, Along Surface, Along Curve on Surface, Array Hole); `ArrayPolar`
has the reference options `Axis`, `StepAngle`, `Rotate=Yes|No`, `ZOffset` and the
"Press Enter to accept" stage, and accepts two reference points for the fill angle.

`WireCut` follows the reference prompts: cutting curve, objects, cut depth points (Enter for an
infinite cut) with `Direction=CPlaneNormal|View|Custom`, `KeepAll` and `DeleteInput`; closed
solids are cut with the exact Boolean, open surfaces and polysurfaces are trimmed face by face
with the projected curve and grouped by side.

## Not yet implemented

Boolean trim curves are polylines in (u, v) refined to the absolute tolerance (vertices lie on
both surfaces, triple points are solved on the edges; the curves are not analytic),
Shell handles planar-faced solids only,
FilletEdge on curved faces, true SubD surfaces (SubDs are smoothed triangle meshes,
quads are triangle pairs), SmartTrack, brep edge topology (one edge per face side, so
MergeEdge is a no-op). STEP import converts analytic surfaces to NURBS and drops trim loops
that cross a periodic seam (the face is then untrimmed). Grasshopper, licensing, digitizers
and plug-ins are not available; those commands say so and name the closest alternative.

## Locust: Script, Expression and generative components (0.3.0)

- **Expression** evaluates a formula of its inputs (default `x`, `y`, `z`; add or rename ports
  from the node's menu) once per matched item. Maths in radians; `PI`, `E`, `deg`, `rad`,
  `pow`, `atan2`, `hypot`, `min`, `max`, `clamp`; integer arguments work too.
- **Script** runs Rhai code. Ports are the node's own (`_inputs` / `_outputs`, each `item`,
  `list` or `tree` access); inputs are variables and outputs are whatever the output variables
  hold at the end. Helpers: `point`, `vec` (with vector maths), `rng(seed)`, `line`,
  `polyline`, `interpolate`, `nurbs_curve`, `circle`, `arc`, `helix`, `divide`, `offset`,
  `join`, `curve_point`, `curve_length`, `loft`, `extrude`, `revolve`, `sweep1`, `cap`,
  `surface_from_grid`, `surface_point`, `box`, `cylinder`, `sphere`, `union`, `difference`,
  `intersection`, `move`, `rotate`, `scale`, `mirror`, `array_polar`, `area`, `volume`, and
  `run` / `run_all` for any component. `print` shows on the node. Functions you define with
  `fn` see only their parameters (use `PI()` there). The engine is sandboxed (`no_module`, no
  I/O), stops after 50 million operations, and stops at once when the solve is cancelled.
- **Helix** (Start, End, Radius, Turns or Pitch, End Radius), **Populate 2D**, **Populate
  Geometry** (seeded, at most 100,000 points), **Voronoi** (convex boundary) and **Surface
  Voronoi** (cells as curves on the surface).
- Solves run on a worker thread with a cancel token; per-node diagnostics (error, warning,
  print) show as a dot on the node and in the MCP report.

## Background jobs

Booleans (solid, mesh, split, Boolean2Objects, PushPull, RevolvedHole, Boss, Rib, WireCut,
Shell, ShrinkWrap, MultiPipe, MeshSplit/Trim) compute on a worker thread through
`CmdCtx::work` and apply their result when done. The status bar shows the stage and a counter;
Esc cancels; script lines and MCP requests wait for the job. The mesh-CSG has a polygon budget
(`TRICERATOPS_BOOL_BUDGET` overrides it) so a runaway Boolean fails with a clear message
instead of exhausting memory. `TRICERATOPS_SLOW=1` logs synchronous command steps over a second.

## Saving, autosave and updates

Closing the window, `Exit`, `New` and `Open` ask to save unsaved changes (Save, Don't Save,
Cancel). Autosave (Options › General, every 5 minutes by default) writes a modified model
on a background thread to `<config>/triceratops/autosave/<name>.autosave.3dm` (a new model
is `Untitled-<process id>`), deleted after a Save or a clean exit and offered for recovery
at the next start otherwise. Triceratops checks GitHub once a day (or Help › Check for
Updates…, `CheckForUpdates`) for a newer release and shows the notes of every newer one,
taken from `CHANGELOG.md`: the AppImage downloads, verifies (size and SHA-256) and
replaces itself, then restarts; Windows downloads the zip to Downloads. Nothing about the
user is sent; `TRICERATOPS_NO_UPDATE_CHECK=1` or the option turns the check off.

## Exact solids (experimental, cargo feature `kernel-solidcore`, on by default)

The feature is on by default in the development tree (for 0.5.0); `cargo build --no-default-features`
builds without it. Releases up to 0.4.1 were built without.

Design: `docs/superpowers/specs/2026-11-27-solidcore-kernel-design.md`; plan:
`docs/superpowers/plans/2026-11-27-solidcore-kernel.md`.

Solids made by `Box`, `Cylinder`, `Cone`, `Sphere` and `Torus`, and the planar prisms the solid
tools build (WireCut, holes, Boss, Rib), carry the body the **solidcore** kernel (a Rust port of
NVIDIA's SMLib) made of the same solid, next to their ordinary faces (`Brep::exact`). The faces
stay what the legacy construction makes, so every other command behaves as before.

* `BooleanUnion`, `BooleanDifference`, `BooleanIntersection` and the commands built on them run
  on the kernel when **both** operands carry a valid exact body, and give exact results
  (the result carries its own exact body and its faces are the kernel's NURBS faces with trims
  sampled from the exact edges). Any other combination takes the existing pipeline.
* The exact body is trusted only while it matches the faces (a fingerprint is stored with it):
  a command that edits faces in place simply drops it. Move, Rotate, Mirror, Copy, arrays and
  uniform Scale keep it (it carries a placement); non-uniform scale and shear drop it.
* A kernel refusal (for instance two free-form faces within 0.001 mm of each other) is shown with
  the kernel's message and **never** falls back to the mesh Boolean: both objects stay as they
  were. Esc cancels a running kernel Boolean.
* Exact bodies made in the current session are imported by the kernel without re-checking (well
  under a millisecond); one read from a file is validated first (about a second for a body with
  dozens of faces) and a damaged one is refused.
* The exact body is saved in the document and survives undo and redo. The volume of such a solid
  (Volume command, MCP `object_info`) and its surface area are the kernel's, kept through moves
  and uniform scales.
* Refusals inside the commands that call a Boolean as a step (Boss, Rib, Shell lids, holes,
  BooleanSplit, WireCut) are listed in the command's log when it ends.
* The faces of a Boolean result are the kernel's NURBS faces with trims sampled at 0.001 mm
  (the legacy engine's own tolerance). A solid like that can still be combined with a legacy one
  (a modelled thread fused to a rod that came out of an exact Boolean): the legacy mesh Boolean
  copes with the coincident surfaces only when the trims are that fine.
* Exact bodies made in the current session are imported by the kernel without re-checking (well
  under a millisecond); one read from a file is validated first (about a second for a body with
  dozens of faces) and a damaged one is refused.
* The exact body is saved in the document and survives undo and redo. The volume of such a solid
  (Volume command, MCP `object_info`) and its surface area are the kernel's, kept through moves
  and uniform scales.
* Refusals inside the commands that call a Boolean as a step (Boss, Rib, Shell lids, holes,
  BooleanSplit, WireCut) are listed in the command's log when it ends.
* **Known limit:** a Boolean between an exact solid and a legacy one (no exact body) uses the
  legacy mesh Boolean on the kernel's faces. Coincident surfaces made by the two engines (a
  modelled thread fused to a rod that came out of an exact Boolean) can fail there with "Boolean
  too complex", which the legacy engine handles only when both sides were made by it. Make both
  with the exact tools, or keep that rod legacy.
* With the feature on, `Sphere` and `Torus` make a solid polysurface (one face) instead of a
  closed surface.
* Measured on the pinned kernel revision: 12 analytic, tangent and coincident cases and 3
  free-form identity cases within 1e-5 % (and a near-coincident free-form pair that is refused) (see `crates/kernel/tests/acceptance.rs`).
* Cost: compiling solidcore adds about 4.5 minutes of wall time (≈30 CPU minutes) to a clean
  release build on 16 cores.

## Interactive previews

The rule (taken from Serpentine3D): a command that asks for a length, radius, angle or factor in
model space accepts a point as the answer, shows what the click would make as a ghost that follows
the cursor, and never leaves the screen dead after its first pick. A typed number is always
accepted too. `commands/preview_rules.rs` keeps the rule: a question that asks a length typed-only
must be converted or listed in a table with the reason it is exempt (page sizes, camera lenses,
settings asked from an option before anything is picked, selections).

How the ghosts are made:

* **Sequential commands** (`SeqCmd`): every pending point or distance question runs the command's
  own `finish` on a scratch copy of the objects it names, with the cursor as the answer, and shows
  what it added or changed (curves, surfaces, solids and meshes). `Ask::Distance`, `Radius`,
  `Factor` and `Angle` turn a click into the number (measured from the objects, the centre or the
  point already given). `SeqCmd::with_preview` overrides it (PushPull shows the added volume).
* **Commands with their own state**: a trial copy of the command (`ghost_by_trial!`) is fed the
  cursor the same way; `point_as_number` says what a click means.
* A dry run is cached (60 ms), limited to 150 ms, and a command that is too slow, or panics, is
  simply not previewed.
* Also hand-made: ExtrudeCrv, Revolve, ExtrudeSrf, ExtrudeCrvToPoint, edge rounds, **WireCut**
  (flattened wire, cutter, depth planes) and **Pipe**.

## Export quality

* **STEP.** Solids that carry an exact body are written by the kernel (analytic surfaces, shared
  edges). Anything else goes through the Triceratops writer: flat faces as `PLANE`, other faces
  as B-spline surfaces bounded by their trim loops (as polylines). A model that mixes exact solids
  with curves or other objects uses the Triceratops writer for the whole file.
* **Mesh formats** share one tessellation (`formats::export_mesh_of`): adaptive, chord 1/20000 of
  the object's size, and the kernel's crack-free mesh for exact solids. Legacy solids are
  almost watertight (a few open edges where the faces were meshed apart).
* **Units:** STEP and VDA-FS in millimetres, IGES/3MF/AMF/COLLADA declare the document unit, glTF
  in metres. Not yet: STL, OBJ, PLY and the other unitless formats write the document's numbers;
  3MF, AMF, COLLADA and glTF are read back in the document unit.
* **Known limits:** 3DM and IGES write trim loops as polylines; STEP import of a file written by
  the kernel (periodic faces) is still weak, use another CAD kernel or the 3DM format to read it back.

## Choosing a direction

Every command with a `Direction` or `Axis` option (WireCut, ExtrudeCrv, ExtrudeSrf, Project, Fin,
Mirror's `Normal`, ArrayPolar, Revolve, Helix, Distribute) opens the same list: `CPlaneNormal`,
`View`, `WorldX/Y/Z`, `CPlaneX/Y`, `TwoPoints`, `CurveTangent`, `SurfaceNormal`. Commands whose
axis has a position (ArrayPolar, Revolve, Helix) then ask for a point on it; with `TwoPoints` the
first point is that position. The world and CPlane choices are remembered between runs in WireCut
and Distribute.
