---
name: ferroui-lookup
description: >
  Finds and reads the authoritative guidance for a console UI topic in
  FerroUI, which leads the UI: the API of `@ferrohealth/ui`, its component
  rules and the source of the part in question, at the tag matching the
  console's pin. Use before implementing or reviewing any console
  (app/ferroterm-console) behaviour the rule file does not fully settle, or
  when a "which FerroUI part draws X" question comes up.
allowed-tools: Read, Grep, Glob, Bash
argument-hint: "<component / block / page / hook>"
---

<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# /ferroui-lookup

Answer UI questions from the source text, never from memory. FerroUI is
pre-1.0 and moves, so training data drifts. The console's own rules live in
`.claude/rules/console-ui.md`.

## Procedure

1. **Read FerroUI at the pinned tag** (FerroHEALTH/FerroUI; a local
   checkout or GitHub). Take the tag from the console's pin
   (`@ferrohealth/ui` in `app/ferroterm-console/package.json`):

   ```bash
   UI=~/.cache/ferroterm/ferroui
   [ -d "$UI/.git" ] || git clone https://github.com/FerroHEALTH/FerroUI "$UI"
   git -C "$UI" fetch --tags -q origin
   TAG="v$(jq -r '.dependencies["@ferrohealth/ui"]' app/ferroterm-console/package.json)"
   git -C "$UI" show "$TAG:docs/api.md"
   ```

2. **Route by topic**: a component's props, a block or a common page:
   `docs/api.md`; a component rule (accessibility, tokens, themes, the
   words): FerroUI's `.claude/rules/`; how a console takes the library and
   moves to a release: FerroUI's console guide under `docs/`.

3. **Read the part itself** when the documents leave a prop or a behaviour
   open: its source under the package's `src/` and its stories or tests
   (`git -C "$UI" show "$TAG:<path>"`, `git -C "$UI" grep <name> "$TAG"`).

4. **Answer with citations** (the file at the tag, and its section). A
   document missing at `$TAG` is read on `origin/main`, and the answer says
   which version it came from. If FerroUI lacks the part or draws it
   wrongly, the answer is a FerroUI issue to file (what is missing and the
   console page that needs it), never a local copy; a console-only rule
   goes to this repository's `.claude/rules/console-ui.md`.
