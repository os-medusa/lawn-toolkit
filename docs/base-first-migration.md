# Base-first Lawn Toolkit API

Lawn Toolkit is the desktop's presentation and integration layer on the
single GPUI Fast backend. Generic behavior belongs to `gpui-base`; the
Toolkit supplies the Cutefish-derived theme, explicit styled helpers,
and native desktop adapters. Applications may import the upstream types
from `lawn_toolkit::components` (the exact pinned GPUI Base library).
Use Toolkit styling for desktop controls; the raw Base library is not a
second independent desktop theme.

This is a breaking migration. We do not retain obsolete GUI API aliases
merely for source compatibility. Consumers have to move to the new API;
headless models that provide real distinct compositor behavior and native
Wayland protocols remain until their callers have a replacement.

## Invariants

- GPUI Fast 0.1.24, gpui-base 1.1.0, engine feature `gpui-fast`;
  no gpui-component, no second GPUI engine.
- One initialization for each application, one authoritative Lawn theme,
  one state/interaction owner for each control.
- Native Wayland surface, popup serial, configure, acknowledgement, focus,
  seat revocation and parent destruction remain real native contracts.
  No overlay substitutes for compositor-admitted surfaces.
- Desktop-specific appearance, icon lookup, output transforms, app/task
  protocols, glass and platform integration are not generic Base components.
- Source dependencies must be pinned consistently across consumers. Package
  compilation and publication are separate from running test suites.

See [Standard controls](base-controls.md), [Collections and navigation](base-collections.md) and [Editors](base-inputs.md)
for concrete API changes. Standard controls are Base elements returned from
`ui::controls` styled factories. Existing special native models should not be
wrapped in competing GUI input handlers. Native menus and window-owned
placement use the platform adapters; Base select state and toast lifecycle
can be reused without replacing their transport.
