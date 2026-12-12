<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Memory index

- [Family architecture](family-architecture.md), the FerroHEALTH family is five separate servers that reach each other only over published protocols, plus shared crates for cross-cutting work; nothing is hand-written that a shared crate or another product provides; owner 2026-10-25
- [Architecture decisions](architecture-decisions.md), locked design: SNOMED as OWL-EL ontology with an offline-classification / online-serving split; graph MODEL served from an index-materialized store (CSR adjacency + roaring transitive-closure bitmaps in redb); the generated FHIR R4/R4B/R5/R6 model consumed as fhir-types from FerroBRIDGE; pure-Rust, no graph DB, no Elasticsearch, no JVM
- [Owner work style](owner-work-style.md), research-first and evidence-based; from-first-principles, skeptical of the legacy way others build CT servers; confirm foundational decisions before scaffolding; the graph model is right, but implemented as a materialized index, not a graph database or live traversal
- [Official name FerroTERM](official-name-ferroterm.md), FerroTERM (ferroterm.eu) is the official name since 2026-09-02, Notio was the codename; FerroTERM in prose, `ferroterm` in identifiers
- [Local SNOMED release](local-snomed-release.md), the owner's licensed data under data/ (NL edition 20260630, International edition 20260901, LOINC 2.83) and the built artifacts under artifacts/; never committed, fixtures stay synthetic
- [Repo merge gates](repo-merge-gates.md), main needs signed commits and the `conclusion` check and merges through the merge queue since 2026-10-05; no rebase train; the Roadmap board is a FerroHEALTH org project; no commit-message line starts with "-" or a git header word (2026-11-09)
- [CI under 20 minutes](ci-under-20-minutes.md), every pull-request and merge-group run of `ci.yml` under 20 minutes, queue included; the performance gate and other long non-functional gates run on the pull request and on `main`, never in the merge queue; owner 2026-11-09
- [Release cut cadence](release-cut-cadence.md), cut the release PR the moment a milestone empties, bump the version EVERYWHERE (README, landing page, book, not only the manifests), run scripts/checks/versions.sh, create the next milestone for stragglers and close the emptied one by hand, and sign and push the tag yourself, every time (standing since 2026-11-03); verify as a consumer afterwards
- [Container image decisions](container-image-decisions.md), distroless static base pinned by digest, numeric user 65532, docker/Dockerfile with a root .dockerignore, reusable L3 image lane with syft SBOMs per platform and actions/attest, Linux-only release targets, GHCR quirks
- [Post-release verification pause](post-release-verification-pause.md), after the v0.0.3 cut, stop and verify binaries, image, L3 provenance, SBOMs, signatures as a consumer before new work; the owner wants the supply chain proven
- [Milestone autonomy](milestone-autonomy.md), owner directive: work milestones v0.0.4 through v0.0.7 end to end without pausing, cut each release when it empties, move stragglers forward, file new milestones for new issues; the session also merges the release PR, tags and approves crates.io (owner 2026-11-03)
- [Performance bar](performance-bar.md), point reads and operations under 1 ms, NL ingest under 60 s, measured with criterion; never call a millisecond figure fine (#77)
- [ICD-11 local deployment](icd11-local-deployment.md), the WHO ICD-API container flags, which language bundles exist per release, cache under data/icd11, artifacts under artifacts/icd11, clean up the containers afterwards
- [Perl edit pitfalls](perl-edit-pitfalls.md), heredoc-quoted literals only, re-read after rustfmt, cargo clean -p on a stale rmeta
- [Multi-version program](multi-version-program.md), v0.0.9 plan decided 2026-09-03: neutral-core refactor of the operations (#146) first, then R4, then R5 (the LOINC suite cases need R5 shapes), then R6 and XML
- [Auto-merge follow-ups](auto-merge-follow-ups.md), never push a follow-up to an auto-merge PR unless it is still BLOCKED; one PR per slice, branch from origin/main; check for UU after stash pop
- [Repo path FerroTERM](repo-path-ferroterm.md), the clone moved to RustroverProjects/FerroTERM on 2026-09-03; touch the CARGO_MANIFEST_DIR users after a rename or stale test binaries fail
- [Crate names and publishing](crate-names-and-publishing.md), plain crates.io names since 2026-09-03 (fhir-types, rf2, concept-graph, sct-ecl, fhir-terminology, ...), separate lockstep crate line with a bump guard, Trusted Publishing lanes; new crate names are rate-limited, publish in batches
- [Sonar MCP triage](sonar-mcp-triage.md), the owner wants every SonarQube finding triaged and fixed through the SonarQube MCP server (#209); advisory, never authority
- [Benchmark program](benchmark-program.md), trusted per-system benchmarks from container-run records (#212/#213/#214), never hand-typed; #217 audits every claim before v0.1.0
- [Licence: BUSL 1.1](license-busl.md), BUSL 1.1 on FerroEHR terms since 2026-09-04 (#221), after MIT, BUSL (#147), and an Apache interlude (#150); the open-format reader crates (`rf2`, `sct-ecl`, `loinc` and seven more) MIT OR Apache-2.0 since 2026-12-12 (#1853); non-commercial production free, commercial production needs a licence; `scripts/checks/licences.sh` holds the split; Licensor Cadasto B.V., which also takes commercial and business questions (info@cadasto.com)
- [Gates on the host](gates-in-container.md), every gate runs on the host CLI, tests included; the pinned-container run is retired because its target volume hit 104 GB and crashed Docker; owner-decided 2026-09-05
- [Lint bar parity](lint-bar-parity.md), FerroTERM holds FerroEHR's lint table (owner rule 2026-09-04, #249): all/pedantic deny, as_conversions, pub_use, dead_code, map_err_ignore ...; unwrap/expect stay test-only in both repos; fhir-types findings go through the emitter allow list
- [Clean up agent worktrees](clean-up-agent-worktrees.md), remove a subagent's worktree and its branches the moment its PR merges, unprompted; check `gh` for MERGED then `git branch -D` (squash merges defeat `-d`), never touch a live agent's worktree
- [Enum width sets every value](enum-width-sets-every-value.md), a Rust enum costs its largest variant for every value; box the wide rare variants (Cloudflare's 1.1.1.1 DNS cache post is the reference case); this took FerroTERM's `$lookup` from ~630 us to 232 us and is the first thing to check on any layout work
- [e2e is its own workspace](e2e-own-workspace.md), root `cargo fmt --all` and clippy never touch `e2e/tests/`; run both inside `e2e/` or CI's ui-e2e job fails on formatting a round trip later
- [Auto-merge every PR](auto-merge-every-pr.md), owner directive 2026-09-09: arm `gh pr merge <n> --auto` at open time (the merge queue refuses `--squash` and `--delete-branch`) and keep working; never stall waiting for the owner to merge
- [openEHR archetype canonical thread](openehr-archetype-canonical-thread.md), the owner's 2026-09-12 discourse thread on the canonical URL of an archetype-local value set; Seref's answer backs the opaque-canonical stance of #547, Ian mints under openehr.org
- [Forum replies short and plain](forum-replies-short-plain.md), anything the owner posts as themself stays near 100 to 150 words with none of the AI-tell words or hedges; a 408-word draft was rejected hard on 2026-09-12
- [NTS sync program](nts-sync-program.md), owner decisions 2026-09-22: separate ferroterm-sync service, addons/ named after the service (nts first), native scheduler no cron, one way, v0.1.4 reserved for it and the old items moved to v0.1.5
- [FerroEHR worktrees](ferroehr-no-worktrees.md), superseded: FerroEHR allows worktrees since 2026-10-19 at .claude/worktrees/<name>, each with its own target; a brief follows that repository's own rules
- [Git -C absolute paths](git-c-absolute-paths.md), a `cd` in a compound command does not reliably set cwd for git; `git -C /abs/path` everywhere, and a force push checks the branch name in the same command (2026-09-24, PRs #674/#676 collided)
- [NTS account facts](nts-account-facts.md), owner has an NTS account since 2026-09-25 (creds in ~/.ferroterm-nts.env); feed is SNOMED binary-only, FHIR content behind the API (#692), LOINC and NHG hidden until Nictiz grants those licences
- [FerroHEALTH org move](ferrohealth-org-move.md), repo is FerroHEALTH/FerroTERM since 2026-10-01; attestations and the old GHCR package stay under rubentalstra, image path lowercase ghcr.io/ferrohealth, crates.io Trusted Publishing must name FerroHEALTH
- [Native issue types and priority](native-issue-types-and-priority.md), type, priority and effort are the org's native issue type and Priority/Effort fields via scripts/gh/fields.sh since 2026-10-05 (#704); the owner runs migrate-fields.sh apply and labels.sh by hand
- [FerroUI](ferroui.md), every console draws in FerroUI; uniform design, shared components, all five consoles move in lockstep with each FerroUI release, every console server-rendered since FerroUI 0.6
- [Release closes milestone](release-closes-milestone.md), release.yml refuses a tag whose milestone is missing or not empty and closes it after every leg; check it after a manual or recovery release; owner 2026-10-19 (#758)
- [Console UI mode](reactive-console-ui.md): owner 2026-10-29 (FerroUI #510), server-rendered consoles with plain script modules and no WebAssembly; supersedes the reactive ruling of 2026-10-25

## Family rules (carried in every FerroHEALTH repository, 2026-11-09)

- [FerroHEALTH not in production](ferrohealth-not-in-production.md): no product runs in production, so a wrong design is refactored or rewritten outright with no compatibility layer; owner 2026-11-19
- [New design, no legacy](new-design-no-legacy.md): a breaking release builds the new design in full and keeps nothing of the old; never relay a worker's kept-for-compatibility choice as a question; owner 2026-11-14
- [Findings drive redesign](findings-drive-redesign.md): a scenario or test the design cannot handle is a design finding, never worked around in a fixture or probe; owner 2026-11-14
- [Verify old issues first](verify-before-implementing-old-issues.md): check an older issue against main and the current spec before building it; close what is done or obsolete with evidence; owner 2026-11-16
- [Orchestrator files cross-repo gaps](orchestrator-files-cross-repo-gaps.md): the orchestrator files every gap a worker finds in another family repo, without asking the owner; owner 2026-11-10
- [Backlog fix comments](backlog-fix-comments.md): when a fix for a Cadasto/FerroHEALTH-backlog issue merges, comment there and set it to In review; owner 2026-11-17
- [Efficiency first](efficiency-first-rust.md): stable, fast, low on storage, CPU and RAM; no needless clones, allocations or forwarding layers; owner 2026-11-16
- [Spec over test suites](spec-over-test-suites.md): external conformance suites are regression signals, never the oracle; owner 2026-11-16
- [Quick start from the release download](quickstart-from-release-download.md): one self-contained compose.yaml per product as a release asset, fetched with curl; no clone, no bundle; owner 2026-11-10
- [PostgreSQL 19](postgresql-19.md): every product with a database runs, tests against and documents PostgreSQL 19; 18 and older dropped; owner 2026-11-21
- [No compatibility shims](no-compat-shims.md): refactors break APIs freely and leave no deprecated item, alias, re-export or stub; a removal refusal lives ONE release, then is deleted fully; no legacy support ever; owner 2026-11-01, 2026-11-09
- [No half solutions](no-half-solutions.md): build what the issue asks the proper way and validate the need against its consumer first; a breaking change moves the minor version, never shape a design to dodge semver; owner 2026-11-08
- [EHDS above openEHR](ehds-above-openehr.md): where Regulation (EU) 2025/327 conflicts with a standard's text the Regulation wins; never revert EHDS behaviour to pass a conformance row; owner 2026-11-09
- [Terminology via the server](terminology-via-server.md): every production value map goes through a FHIR terminology server over ferrobridge-term; embedded or offline maps are test-only; owner 2026-11-09
- [Workers on Opus only](workers-on-opus-only.md): every subagent is model opus; never Fable, Sonnet or Haiku as a worker; owner 2026-10-30
- [Ten worker slots](worker-cap-ten.md): up to 10 implementation workers at once across the family since 2026-11-03, replacing the cap of 5
- [No workflows for workers](no-workflows-for-workers.md): start workers with the Agent tool only, since a workflow agent cannot be messaged; owner 2026-11-01
- [Worker scratch subfolders](worker-scratch-subfolders.md): scratch files under the worker's own scratchpad subfolder, never the root; check a file is yours before --body-file and re-read the PR body; 2026-10-20
- [Worker wait loops](worker-wait-loops.md): no self-matching pgrep waits, one wait per output, push a finished branch, stop a process by PID and never pkill; 2026-10-16
- [Workers never idle on the merge queue](workers-never-idle-on-merge-queue.md): start the next independent issue in a fresh worktree while a PR waits in the queue; owner 2026-11-03
- [Workers own every open PR](workers-own-every-open-pr.md): drive every PR you opened to merge; the orchestrator sweeps every open PR after each merge, red main first; owner 2026-11-01, 2026-11-03
- [PR backlog discipline](pr-backlog-discipline.md): several open PRs are fine if each merges cleanly; disjoint files, no stacked PRs, every PR tracked to its merge; owner 2026-10-17
- [Worktrees in the repo](worktrees-in-repo.md): every worktree at <repo>/.claude/worktrees/<name>, never a sibling folder or the scratchpad; owner 2026-10-21
- [Admin bypass stays](admin-bypass-stays.md): the org-admin bypass on main stays in every family repo; nobody merges through it; owner 2026-10-21
- [Decide, do not ask](decide-dont-ask.md): make tracker, design and release calls yourself and act; ask the owner only when a tool is refused; owner 2026-11-03
- [Autonomous loop](autonomous-loop.md): never stop and never wait idle; keep working the issues while PRs drain; owner 2026-10-17
- [Always a next milestone](next-milestone-always.md): every repo keeps a milestone with a due date after the active one; owner 2026-11-03
- [One milestone at a time](one-milestone-at-a-time.md): every worker on the current milestone until it is cut; en-route issues join it and are fixed first; owner 2026-10-19
- [Shared-crate blockers](shared-crate-blockers.md): every filed issue gets a milestone; a shared-crate defect goes in the owner repo's current milestone with a worker at once; no consumer workaround; owner 2026-11-07
- [Release cuts run from the session](release-tag-and-approve-autonomously.md): merge the release PR, sign and push the tag and approve the crates-io gate yourself; owner 2026-09-13 to 2026-11-03
- [Family toolchain](family-toolchain.md): newest stable Rust as toolchain, the toolchain minus one as MSRV; never lower an MSRV; owner 2026-10-21
- [Memory lives in the repo](memory-lives-in-repo.md): every learning is a tracked file here, never a per-user note; owner 2026-09-04
- [Subagent reports go to a file](subagent-reports-to-file.md): a long agent report is written to the agent's scratch subfolder and read from there; 2026-09-12
- [Sibling projects](sibling-projects.md): the other family repositories are read-only prior art from here; a change there is made in its own checkout and PR
- [Lean comments, no history](lean-comments-no-history.md): comments rare and short, describing only the current code; a changed comment is rewritten whole, never extended with the old way; owner hard rule 2026-11-23
- [Family memories in every repo](family-memories-every-repo.md): a family-wide owner rule goes into every FerroHEALTH repo's `.claude/memory` through a merged PR; owner 2026-11-23
- [Mermaid diagrams](mermaid-diagrams.md): every diagram is a mermaid block, never ASCII art; render each fence before a PR; owner 2026-11-24
- [Merge queue is light](merge-queue-light.md): the merge-group run is the guards, rustfmt, cargo-deny, clippy and a unit-test smoke set; the full suite runs on the pull request and on main; owner 2026-11-25; clippy back in the queue 2026-12-09
- [Act on the named scope](act-on-the-named-scope.md): a bulk action on
  issues, PRs or repos covers only the repository or set the owner named; it
  is never widened to the whole family on the orchestrator's own reading
  (owner 2026-11-23)
- [Active milestone only](active-milestone-only.md): every workable issue goes
  into the release being worked on now; the far milestones (v0.1.0, v1.0.0)
  only hold work blocked on another release or upstream (owner 2026-11-24,
  every family repo)
- [Benchmark before stable](benchmark-before-stable.md): Benchmarks never
  block a release candidate, but every product measures performance against
  its previous release before a stable release; FerroHEALTH ships
  enterprise-grade, not slow, software
- [Benchmark record instrument](benchmark-record-instrument.md): A benchmark
  record needs a quiet machine; a build beside a server ruins its figures, and
  macOS RSS is unreliable under memory pressure
- [Challenge every conformance gap](challenge-every-conformance-gap.md): Every
  conformance badge, self-assessment or pass list below 100% is challenged,
  including rows marked not-applicable, upstream or partly met; none is
  accepted without spec evidence
- [Every measure a badge](every-measure-a-badge.md): Every conformance
  measurement a FerroHEALTH product makes shows as a README badge generated
  from the committed data and held by CI, as FerroBRIDGE does
- [FerroSMART v1 not yet](ferrosmart-v1-not-yet.md): Do not start work on
  FerroSMART's ferrosmart-v1.0.0 milestone until the owner says so
- [FerroUI in scope for components](ferroui-in-scope-for-components.md):
  Workers may change FerroUI to add or improve components a product needs;
  FerroUI is no longer excluded for that
- [File upstream reports](file-upstream-reports.md): upstream reports are
  filed on the upstream's own tracker, after an independent check against the
  current spec text (owner 2026-12-08)
- [Never delete tags](never-delete-tags.md): A pushed release tag is never
  deleted or moved; a wrong tag is superseded by the next patch version
- [No openEHR SM citations](no-openehr-sm-citations.md): the openEHR SM
  (Service Model) is never cited as an authority in any family repo, because
  SM is being deprecated (owner 2026-12-01)
- [No parking behind cascades](no-parking-behind-cascades.md): Never park
  finished work because it forces a family version cascade (a fhir-types
  minor, ihe-* bumps); run the cascade at once across the repos
- [No stacked PRs on a squash queue](no-stacked-prs-squash-queue.md): The
  FerroHEALTH merge queues squash, so stacked PRs conflict once the lower one
  lands; land one PR at a time, or let the top PR carry the stack and close
  every issue it delivers
- [No unencrypted DB traffic](no-unencrypted-db-traffic.md): No shipped
  config, compose file, probe or hosted box in the family connects to
  PostgreSQL without verified TLS; unverified_transport is an operator escape
  hatch only
- [Official specs lead](official-specs-lead.md): the EU texts and the official
  HL7, IETF and OpenID specifications lead every design; a product's own
  architecture document only records what was built and never decides (owner
  2026-11-23, every family repo)
- [Podman load lock](podman-load-lock.md): workers that run containers or a
  kind cluster on the shared podman machine take turns through one lock file;
  how to take, hold and release it
- [Re-check blocked issues](recheck-blocked-issues.md): Blocked and
  upstream-report issues are re-checked against upstream on a cadence; the
  open list never only grows
- [Releases before v0.1.0](releases-before-v0-1-0.md): Products heading to
  v0.1.0 keep cutting v0.0.x releases for work that must ship before it;
  v0.1.0 holds the stable release with full docs
- [Badge icons](badge-icons.md): every README badge shows an icon and a label from the family vocabulary (githubactions, github, the scale and shield-check pictograms, rust, docsdotrs, docker, mdbook, sonarqubecloud, europeanunion, openid, the badge-logos pictograms for specifications), held by `badge_logo_readme` in CI; owner 2026-12-09
