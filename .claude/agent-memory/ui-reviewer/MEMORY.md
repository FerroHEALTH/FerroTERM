<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# ui-reviewer memory

One line per confirmed hazard of the console, each with the rule-file
citation (`.claude/rules/console-ui.md` or FerroUI's at the pinned tag).

- A dialog, sheet or menu is captured in the viewport (`fullPage: false`):
  a full-page capture draws its backdrop over the first viewport only and
  the page below it undimmed (`console-ui.md` §4).
- A page that reads two parts from one service draws one failure note when
  both fail the same way, never the same note twice (`console-ui.md` §2).
