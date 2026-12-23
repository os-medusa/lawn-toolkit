# Geometry, layouts and frame animation

**Drawing a popup.** Build a `ui::bubble_shape::BubbleShape` using the
upstream dimensions, radius and arrow values. `body_rect()` always reserves
the arrow's length even when the edge cannot fit the arrow. The same local
`path()` can be queried for bounds and containment, then drawn inside a GPUI
paint pass:

```rust,ignore
let outline = shape.path();
window.paint_path(outline.gpui_fill(origin)?, fill_color);
window.paint_path(outline.gpui_stroke(origin, options)?, edge_color);
```

`origin` is the paint origin in **logical** pixels. Native GPUI PathBuilder
receives the quadratics/cubics in their original order and implements the
selected winding/even-odd fill rule. Tests compare the outline against all
of the source's reference FishUI point grids, including the source's
tolerance for a point on the boundary. This **does not** send the outline as
a blur mask to the OS. A compositor blur protocol is separate.

**Application Path.** The original f64 path construction, cubic elliptical
arcs, common element-list semantics, transforms, gradients as data, cubic
flattening and rounded silhouettes are represented. The existing Rust geometry
library kurbo (also in the GPUI dependency tree) supplies analytic curve
bounds, winding hit tests, affine mapping and the stroke-to-outline operation.
Stroke outline subdivision uses a 0.1 logical-pixel tolerance. For drawing a
stroke use GPUI's native `gpui_stroke`; the result is GPUI geometry. Skia
PathOps union/intersection/subtraction are not implemented or simulated.
As with Skia, callers should avoid enormous or non-finite geometry.

**Rounded shapes.** Continuous corner geometry uses the original 8 cubics
per corner, with extent 1.5 × the nominal radius. A smooth rounded rectangle
uses GPUI’s native rounded quad, clipped border width and matching nominal
limits rather than porting the Skia vertex strips. RoundedShapeSpec accepts
device-pixel dimensions and straight RGBA (opacity already applied), emits
separate fill and border contours in logical coordinates, and lets GPUI
rasterize them. Stock curves approximate the skew of continuous, inset
contours, not the original shader’s sampled signed distance. Exact Skia
antialiasing, additive colour interpolation, cached bitmaps and runtime SkSL
are deliberately not reproduced. No new shader, rasterizer or blur engine.

**BoxLayout and Grid.** The source's Row/Column constructors are
`BoxLayout::row()` and `BoxLayout::column()`; `Grid::new(columns)` defaults
to two columns via `Default`. Both accept `Cell` children and upstream
`LayoutHints`; Row and Column distribute positive or negative leftovers by
stretch, while Grid shares leftovers equally across filling tracks. Unlike
CellLayout, these do not round coordinates. `add_stretch(1.)` adds an empty
filling child. GPUI hosts native child entities/elements at computed bounds.
Generic content provides its implicit size/height-for-width, as in CellLayout;
GPUI handles view invalidation, not Cutefish’s retained C++ View scheduler.

**Animation.** Start `Animation` and notify the host; in its GPUI Render
implementation call `animation.frame(window, cx)`. This samples the GPUI
clock and requests another native frame while needed. The seven original
easings, loop count, alternating mode and pause/resume are implemented;
an alternating even-length cycle finishes at 0. Stopped or paused animations
do not request frames. Model-only callers pass nanosecond timestamps to
`tick`. There is no independently running timer or callback retaining a window.

kurbo 0.13.2 is used under its MIT license (also offered under Apache-2.0);
see `licenses/kurbo-MIT.txt`. It is used for geometry, not painting.

`ui/path_private.h` is represented by `path_private.rs`. The upstream
closed-contour recognizer preserves corner order, winding, start index and
the original kappa/tolerances. A recognized rect with circular corner radii
takes the GPUI native quad path in Painter. Noncircular elliptical corners,
non-axis-aligned or noncanonical curves still use GPUI's path builder.
`Path::gpui_fill_scaled` does offset-then-scale in double precision;
`gpui_fill_transformed` maps in double before creating GPUI coordinates.
`to_bez_path` / `from_bez_path` preserve editable curves and closure (supply
the fill rule when importing). They do not claim to extract Skia or GPUI
render primitives: GPUI's paint-ready path privately stores decomposed curves,
not the original verbs or rational conics.
