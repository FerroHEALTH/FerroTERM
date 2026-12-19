---
name: ferroui
description: "Every console draws in FerroUI's @ferrohealth/ui, pinned exactly, on Laravel for Rust, Inertia and React; one design, shared components, consoles move in lockstep, screenshots read and reviewed; owner 2026-12-18"
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

Every FerroHEALTH console draws in FerroUI, the shared component library
(`@ferrohealth/ui` on npm, FerroHEALTH/FerroUI), pinned exactly in the
console's `package.json`, on a Laravel for Rust app with Inertia and React
(owner, 2026-12-18; FerroHEALTH/FerroFED#2438).

- **One uniform design.** Each console keeps only its own brand palette;
  the chrome, the components and the flow canvas (`@ferrohealth/ui/flow`)
  are FerroUI's.
- **Shared, never single use.** A generic part this console needs and
  FerroUI lacks is asked of FerroUI and built there, never as a local
  one-off (`.claude/rules/console-ui.md`).
- **Every console moves in lockstep.** Every FerroUI release is rolled out
  to every console at once, a pin bump in each repository.
- **Look at the screens, not only the code.** The `console` CI job captures
  every page on a desktop, in the dark theme and on a phone; each image is
  read against the design and every defect fixed and recaptured before the
  work counts as done.
