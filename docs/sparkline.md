# Sparkline

A passive inline chart for small telemetry summaries (CPU, temperature,
battery history). Use the caller's sampled data, a fixed numeric domain and
a localized accessible summary. It introduces no sampler, timer, hover
surface, state entity, animation, or background task.

```rust
use lawn_toolkit::ui::sparkline::Sparkline;

let chart = Sparkline::new(
    "cpu-summary",
    "CPU: 31 percent now, 45 percent peak; one missing sample",
    vec![Some(12.), Some(45.), None, Some(31.)],
    [0., 100.],
)?;
```

The default is the Lawn highlight color; `color` accepts a caller-provided
theme color. The chart fills the available width and has a 44 logical pixel
height. It exposes one named Image role, not individual tab stops.

* Use equally spaced samples in chronological order; the caller owns
  sampling, aggregation and notification. Missing observations (`None`)
  leave a gap; isolated samples appear as dots. No smoothing or extrapolation
  invents values between samples.
* Finite, increasing domain with finite difference; finite samples must be
  within the domain. Invalid samples, an empty accessible summary and more
  than 512 observations return errors. Aggregate longer histories deliberately
  at the caller, preserving extrema and gaps. Empty/all-missing data renders
  no stroke; the accessible summary should distinguish unavailable from zero.
* Base `ScaleLinear<f64>` maps the numeric bounds, and Base `Line` owns path
  tessellation. Lawn chooses color and splits contiguous runs because the
  Base shape otherwise skips absent points and bridges gaps.
* The summary should include units and relevant values; full data inspection
  or keyboard interaction belongs to an accompanying data table or details
  view, not this decorative inline chart.
