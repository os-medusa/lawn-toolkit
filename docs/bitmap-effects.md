# CPU bitmap paint vs. live window effects

`BitmapPainter` draws **into a Bitmap**, not a GPUI window or user-selected
view. The shared tiny-skia engine already linked by resvg supplies paths,
clips, blend operators, transforms and image filters. A painter exclusively
borrows its target and commits the premultiplied pixels to its original
stride/format on drop. This portable representation can require an extra
RGBA surface. Rasterization/antialiasing are not promised bit-identical to
Skia at curved or fractional edges.

`FastBlurredCopy` and `BlurredCopy` currently expose the original
logical/device sizing, padding, normalized blur weights and level counts
only. The upstream implementations capture an entire child view to an
offscreen bitmap, convolve multiple levels and composite their result.
There is **no pixel-producing view blur** in these adapters.

GPUI Fast 0.1.24's `BoxShadow::blur_radius` blurs a shadow only. A
`WindowBackgroundAppearance::Blurred` request delegates the **whole
transparent window background** to the platform/compositor where supported.
Neither API samples an existing child view or implements Cutefish's
transparent-border/clamped-edge passes, and neither is silently substituted
for them. Likewise the embedded upstream SkSL programs are data, not GPUI
shaders. No custom window rendering or backdrop sampler is installed.
