# Native toolkit gallery

The example uses the pinned GPUI Fast 0.1.24 platform and renderer, with
real Lawn controls and the original color palette. On a Linux Wayland
desktop:

```sh
cargo run --locked --features gallery --example gallery
cargo run --locked --features gallery --example gallery -- --dark
cargo run --locked --features gallery --example gallery -- --blurred
```

The last command asks GPUI for its supported native blurred background
appearance. It is not proof that a specific desktop compositor implements
blur or Cutefish's material/shape protocol. No independent shader, fake
blur, or screenshot background is used.

On a machine with a working native GPUI WGPU renderer, capture both themes
without a desktop window via its test-support headless renderer:

```sh
cargo run --locked --features gallery-capture --example gallery -- --scale 1.5 --capture lawn-gallery-light.png
cargo run --locked --features gallery-capture --example gallery -- --scale 1.5 --dark --capture lawn-gallery-dark.png
```

The initial Linux captures were rendered through WGPU on Vulkan/lavapipe,
using the native GPUI Linux text system. They are 1140×960 (760×640 logical
at 1.5×). Both light and dark images were inspected. The environment could
not bind a live Wayland socket, so this verifies actual raster output,
not the live compositor's transparency or effects.

For native Wayland layer-shell panel blur, see [native Wayland blur](native-wayland-blur.md).
