<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Changelog
<!-- ANCHOR: book -->

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Maintenance rule: every pull request that changes user-visible behaviour (the
REST/terminology surface, ECL, validation, configuration, CLI, or
container/deployment artifacts) adds a fragment under `changelog.d/` in the
same PR (`changelog.d/README.md`) and leaves this file alone. Cutting a release
runs `scripts/release/changelog.sh --assemble <version> <date>`, which moves the
fragments here under the version and its date.

## [Unreleased]

## [0.8.6] - 2026-12-26

### Added

- The server image translates the state of an openEHR order into FHIR: openEHR's code system of the ten instruction states, and a map from it to `request-status` and one to `medicationrequest-status`. The pairs are FerroTERM's own reading, each with its reason; an expired order has no FHIR status. They stand in `/usr/share/ferroterm/hl7v2`, so the `compose.yaml` of a release serves them with no setting (#2062).

### Fixed

- The names `ICD10` and `I10` answer an entry that is active, with the address `http://hl7.org/fhir/sid/icd-10`. HL7 retired its entry for ICD-10, so a client that follows FHIR passed it over and found no address. **Affected:** `I10` in v0.8.2 to v0.8.5 and `ICD10` in v0.8.4 and v0.8.5, for a client that looks at the status (#2063).

## [0.8.5] - 2026-12-25

### Added

- An HL7 version 2 result that is not verified, partial, pending, confirmed or supplemented (table 0085: `R`, `S`, `I`, `V`, `B`) has a FHIR status. HL7's own map gives these codes none, so the image carries a corrected map beside it, `https://ferroterm.eu/fhir/v2mappings/ConceptMap/table-hl70085-result-to-observation-status`. A result nobody verified is `preliminary` and never `final`. The five are FerroTERM's reading and say so; HL7's map stays as HL7 published it (#2059)

## [0.8.4] - 2026-12-25

**If you load the OMOP vocabularies:** state the FHIR address of each OMOP
vocabulary in a file, give it to the build with `--omop-systems`, and build the
index again. Until you do, concepts are still served, but their source codes come
without a system and translations name the vocabulary that lacks one.

### Added

- The image finds a code system by the name openEHR gives it (`SNOMED-CT`, `LOINC`, `ICD10`) and serves five more code systems of HL7: `condition-clinical`, `v3-ParticipationType`, `admit-source`, `discharge-disposition` and `immunization-origin`. If you already load HL7 Terminology beside the image's own directory, leave out one of the two: the server refuses two resources with one id (#2050).

### Changed

- **If you load the OMOP vocabularies, state the FHIR code system of each one and build the index again.** `ferroterm-build --omop` takes them from a file you give with `--omop-systems`. FerroTERM no longer holds a list of its own for eleven vocabularies, since nobody publishes one. Until you do, `$lookup` gives the source code of a concept without a system, and `$translate` from OMOP answers that no system was stated, naming the vocabulary. The build and the start of the server name every vocabulary without one. [The book](https://ferroterm.eu/docs/operate/loading-snomed.html#loading-the-omop-vocabularies) says where to find each address (#2053).

## [0.8.3] - 2026-12-24

### Added

- One command loads a laboratory's own test names over LOINC: `ferroterm-build --lab-tests` takes a LIVD workbook, its table as a delimited file, a LIVD Bundle or a `ConceptMap`. It refuses a wrong file whole, names every test with more than one LOINC code, and replaces the list loaded before. The server says over the API which file a list came from and when (#2041).

### Fixed

- **FerroTERM 0.8.2 and earlier answered a mapping that holds under a condition (`dependsOn`) as if it always held,** so a code could be given that the map ties to another unit or specimen. If you serve such a map, upgrade before you use it. Such a mapping is a match only when the request gives the element it depends on, with the value the map asks for, in the `dependency` input, which is now answered. Otherwise its code is left out and the answer names the map, the code and the condition (#2045).
- For code that builds on the `fhir-terminology` crate: 0.23.0 replaces `TranslateInput::dependency` with `dependencies`, and `Match` and `DependsOn` carry the conditions (#2045).

## [0.8.2] - 2026-12-24

### Added

- The server image carries what HL7 publishes for version 2 at `/usr/share/ferroterm/hl7v2`: the tables, their maps to FHIR and the registry entries that say what `LN` or `UCUM` stands for. Name the path in `FERROTERM__TERMINOLOGY__CODE_SYSTEMS` and an HL7 v2 interface finds every code it asks for (#2040).
- A path in `terminology.code_systems` may name a directory of FHIR packages: each child directory with a `package.json` is loaded (#2040).

### Changed

- The release's `compose.yaml` serves HL7's version 2 tables and maps without a setting. A deployment that sets `FERROTERM__TERMINOLOGY__CODE_SYSTEMS` keeps its own value (#2040).

## [0.8.1] - 2026-12-24

### Changed

- A search for a name shows the exact name first. A text search (`filter` in
  `$expand`, and the console's concept search) used to answer in code order, so
  the concept that was asked for could stand many pages down. It now answers with
  the name that is the searched text, then the shortest names, a display before
  any other designation, over every code system searched. A name a supplement adds
  ranks as a designation does. An include that names its concepts keeps the order
  it states. The same concepts are found, on other pages: a client that keeps a
  page or an `offset` of an earlier search starts that search again (#2034).
- For code that builds on the `fhir-terminology` crate: 0.22.0 replaces
  `CodeSystemProvider::search` with `text_match`, which answers with the concepts
  and with what ranks them. A code system of your own implements `text_match`; one
  with nothing to rank by returns `TextMatch::unranked` (#2034).

## [0.8.0] - 2026-12-24

### Added

- A client or a proxy may now keep an operation's answer for five minutes
  (#2023). So after a reload or a write it can still show the old answer for
  that long. Set `terminology.answer_max_age = "0s"` to have every answer
  checked before each use, or another time that suits your terminology. This
  holds for a `GET` of `$translate`, `$lookup`, `$validate-code`, `$subsumes`
  and `$expand`: each states its time in `Cache-Control` and carries an `ETag`,
  and `If-None-Match` answers `304` without running the operation. Until now no
  answer stated a time, so a proxy could choose one of its own. Every other read
  says `no-cache`, and a refusal `no-store`.

### Changed

- The console's pages load only the components they draw (#2021). The first
  visit to the sign-in page loads 318 kB instead of 478 kB (zstd).

### Fixed

- The console no longer shows a translation as plainly equivalent when it holds
  only under a condition (#2025). Such a match, a target that holds for a child
  alone, say, now reads "Equivalent, under a condition". Every match says what
  it depends on, what it also gives, the map's properties, its comments and its
  note. This holds on the Translate page, for a concept's mappings, and in a
  concept map's table and graph; the graph draws one line between two codes and
  names every relationship on it, where two lines lay on top of each other. A
  map's page names what its groups do with any other code, and the errors the
  server answers stand beside the matches.
- Translate says that a code has no translation when the server answers so
  (#2026), and shows the matches it names as what the concept maps say instead.
  It counted them as matches.
- The console says what it leaves out (#2027): the operation runner how many of
  an expansion's concepts it lists, the runner and the value set editor's
  preview that the server leaves codes out, every expansion which concepts are
  inactive or cannot be selected, and the code systems, the concept search and
  Translate that names or concept maps could not be read. On a phone the form
  of Translate stays within its card.
- The console writes a date as what it states (#2021): a day alone is that day
  in every time zone, and a month or a year alone is written as such. The day of
  a release could read one day early, or a month as its first day.
- A long dialog or side sheet of the console keeps its title and its buttons in
  sight on a small screen (#2021).

## [0.7.10] - 2026-12-23

### Changed

- Caddy runs as an ordinary user without a capability in the HTTPS overlay
  (#2018). Its certificates live in a new volume, `caddy-state`, because the
  old one belongs to root. At the first start Caddy obtains them again; on
  localhost its CA is a new one, so export and trust its certificate again.
  Nothing reads the old volume any more. It holds the private keys of the old
  certificates, so remove it once the new start works: `docker volume ls`
  names it, `<project>_caddy-data`, and `docker volume rm` removes it.

### Fixed

- The console's error line in the log carries the `request_id` of the request
  that failed (#2012).
- The overlay and the book name the address a sign-out from the console comes
  back to, `https://<host>/signed-out`, beside the one of a sign-in (#2016).

## [0.7.9] - 2026-12-23

### Changed

- The console says more of what it knows (#2003). "What's new" in Help lists
  the changes of the release, where it said the changelog has none. The Audit
  trail says that each service keeps its last 1,000 events since it started.
  The code systems list leaves out Content for a FHIR version whose
  TerminologyCapabilities does not state it, R4 and R4B. The top bar names
  the Overview, Preferences and Help. A page that takes longer than half a
  second to load is drawn as loading.
- The console is built on `@ferrohealth/ui` 0.34.9 (#2003). The buttons of a
  page stay together beside its title or under it, a phone gives the line
  under the title the whole width, a link under a row's first cell is large
  enough to tap, and the title of a sheet stops before its close button. A
  sidebar group opens when a link leads into it. The title of a card is a
  heading, so a screen reader's list of headings names every card.
- **Breaking:** the Caddy overlay `compose.caddy.yaml`, with its
  `Caddyfile`, takes the place of the `proxied` profile in `compose.yaml`
  (#2005). It serves the console and the FHIR roots over HTTPS on one host
  name, and Caddy is the only service with a published port. Start it with
  `docker compose -f compose.yaml -f compose.caddy.yaml up`, and set
  `FERROTERM_HOST` and `FERROTERM_BIND_HOST` where you set
  `FERROTERM_DOMAIN`.
- **Breaking:** the console logs through the same log as the server. A line
  names the template of a route and no longer the path, and the log goes to
  standard output, as JSON in the image. `LOG_CHANNEL` and the framework's
  other channels are no longer read. `LOG_LEVEL`, `RUST_LOG` and
  `LOG_FORMAT` keep their meaning (#2006).
- The console runs on laravel-rust 0.5.0 (#2006).
- The book no longer promises a `[telemetry]` section in the console's file,
  which the console refuses (#2006).

### Fixed

- Behind a proxy that ends TLS, a refused form in the console goes back to
  its own page over `https` (#2005). Name the proxy in the console's new
  `[server] trusted_proxies`. It is empty by default, and a forwarded header
  from any other address is ignored.
- The comparison pages describe the release a user runs. The console and the
  synchronisation service are images of their own, FerroTERM can take releases
  from a syndication feed, and the measured sizes name the release and the day
  they were measured with, 0.1.4 on 2026-09-22. The claim that FerroTERM checks
  its answers against Snowstorm is gone, since that check has not run.

## [0.7.8] - 2026-12-23

### Added

- The code system editor shows every concept of a nested code system with its parent, where it showed the top level alone. A concept can be put under another one; a parent that is not there or makes a circle is refused. `hierarchyMeaning` and the description of a property can be set (#1999).

### Changed

- The release's vulnerability scan says which database it read. It downloads the database from `ghcr.io/aquasecurity/trivy-db:2` first, prints when it was made and refuses one of more than 24 hours old, and the vulnerability record carries the date in `vulnerability_database`. The scan that gates the image tags and the weekly scan of the published images do the same; the gate runs Trivy itself now, since `trivy-action` could restore a database an earlier run had cached (#1996).

### Fixed

- **Check the status of concepts edited in the console.** From v0.1.5 up to and including v0.7.7, a save of the code system editor wrote `status = active` over every concept without a status and over every status it has no word for, such as `open`, also on concepts nobody touched. It replaced the code system's own declarations of `status`, `inactive`, `deprecationDate` and `retirementDate` with the standard ones, and stated `caseSensitive = true` where the resource said nothing. v0.7.7 fixed the other losses of the three editors and still had this one. It was reproduced with v0.7.7; for v0.1.5 it was read in the code. A save now writes the resource as it was but for what you changed. Compare a code system you edited with its earlier versions under History; resources written through the FHIR API and loaded releases are not affected (#2000).
- The hierarchy page gives the true number of children of a concept and pages through them, 100 at a time. It gave the length of the first page as their number. What the tree leaves out is named beside it: a level with more children, children or a path that could not be read, and a path longer than the page walks. Children that could not be read are shown as that, and no longer as none (#1990).
- A search by code names the code systems that gave no answer, and counts only `not-found` and `code-invalid` as a code that is not there. A refusal or a failure of the server read as "no concept has this code". The page of a release says when the runs could not be read (#1991).
- An operator makes a new code system in the console again, with its first concepts, from **New code system** on the code systems page. It was gone since the console was rebuilt in v0.7.0, and an import or a request to the FHIR API was all that was left. The form refuses a canonical URL the server holds already, and the editor refuses a code two concepts name (#1992).
- The code system pickers of the concept map editor stay inside their card on a phone (#1995).
- The editors of concept maps, value sets and code systems are tested over whole resources HL7 publishes for R4, R4B, R5 and R6: one saved untouched is written member for member as it was, and one change changes that element alone. A concept map that a save would refuse says so when it opens, and a code system whose codes the form cannot name is not opened for editing (#2000).
- A URL and business version another value set, concept map or code system has is named on its field, in all three editors, and the draft stays. The console said that somebody had saved a newer version while you were editing, and offered to reload it (#2002).

## [0.7.7] - 2026-12-23

### Fixed

- **Check what was edited in the console.** From v0.1.5, the first release with the editors, up to and including v0.7.6, saving a concept map, a value set or a code system in the console could change parts of it that nobody touched, without a message. The loss was reproduced with v0.7.6; for v0.1.5 it was read in the code, and the versions between them were not each tried. What could be lost or altered: the rules (`dependsOn`, `product`) of a concept map's target when a second target of the same code stood beside it, an R4 `unmatched` with its comment, the designations and extensions of a value set's clauses after another clause was removed, the displays in an exclude, and in a code system the display of a coding, extensions, and the type of a value whose property is not declared. Resources written over the FHIR API or loaded as a release are not affected. To check one, open it under History in the console: it lists the versions the server keeps, compares any of them with the current one, and can restore it (#1988).
- A concept map edited in the console keeps what the form does not show. Saving one untouched could give a target the rules (`dependsOn`, `product`) of another target with the same code, and an R4 `unmatched` lost its statement and its comment. Each row now starts from the stored row it was opened from, a save changes only what the editor changed, and the editor shows the rules a target carries (#1988).
- A value set edited in the console keeps the designations and extensions of each clause when another clause is removed or moved, and the displays in an exclude (#1989).
- A code system edited in the console keeps the designations and property values the operator did not change as they were stored, with the display of a coding, their extensions and the type of a value whose property is not declared (#1993).

## [0.7.6] - 2026-12-23

### Fixed

- A form the console refuses goes back to its own page, also with a second tab open. The console answers `Referrer-Policy: no-referrer`, so its script names the page a visit leaves in the `Console-Page` header (`withConsolePage` of `@ferrohealth/ui` 0.34.6), and `ferrohealth-server` 0.17.2 reads it. The console went back to the last page its session saw in any tab (#1980).
- The operator console is built on `@ferrohealth/ui` 0.34.6, so its tables hold real data: a long name wraps, a date, a count or a badge stays on one line, and the header row stays in view while the page scrolls. A table wider than its place scrolls with its first column in view (#1982).

## [0.7.5] - 2026-12-22

### Added

- `GET ValueSet` searches by `title`, a FHIR string with `:contains` and
  `:exact`, over the loaded and the persisted value sets, and `_count` returns
  the matches in pages with a `next` link. A search of value sets now lists
  them in the order of their ids (#1978).

### Changed

- FerroTERM builds on rustls 0.23.49 (#1970). A rustls server from that
  release picks the key exchange group by its own rank, whatever order the
  client lists: a post-quantum group first, then P-384, then X25519 and
  P-256. FerroTERM's listeners agree on X25519MLKEM768 with every client
  that offers it. Its clients still offer X25519MLKEM768 first, then X25519,
  P-256 and P-384, and agree on X25519MLKEM768 with every peer that supports
  it. With a classical peer the group is the peer's choice, P-384 from a
  rustls peer that supports it. `docs/post-quantum.md` states both.
- The operator console is built on `@ferrohealth/ui` 0.33.0. A concept map's graph opens with nothing picked, so the whole map is in view. A picked code opens its details as a dialog over the graph, and Close, Escape or the pane gives the whole map back (#1973).

## [0.7.4] - 2026-12-21

### Added

- `$lookup` for a UCUM unit atom, with or without a prefix, answers its UCUM
  print symbol as the `printSymbol` property (`mm[Hg]` answers `mm Hg`, `Cel`
  answers `°C`), read from the `ucum-essence.xml` the binary carries; the
  display stays the code. A composed unit, a power, an annotated unit and a
  unit the essence gives no print symbol answer none. The crates move to
  0.21.0 because the UCUM essence records gain a public `print_symbol` field (#1966).

## [0.7.3] - 2026-12-21

### Added

- `ferroterm-build --rf2 ... --report FILE` writes an account of the build as JSON Lines: each stage as it starts, each release file it took with its rows and sha256, and the share of the build done (#1955).
- An import's run record carries the files the offline build read, each with its rows and sha256, and the stage and share of the build, read from the build's account while it runs and kept once it ends (#1956).
- The release page lists the files the build of its import read, each with its rows and sha256 (on a phone on one line under the file), and the releases list shows the stage and share of the build it is running (#1957).

### Fixed

- `ferroterm-build` refuses an option of one source given beside another source (`--loinc ... --rf2-refset ...`, `--rf2 ... --loinc-version ...`), naming the option and the source it needs, where it accepted the option and then ignored it (#1959).

## [0.7.2] - 2026-12-21

### Changed

- The console is drawn with FerroUI's `@ferrohealth/ui` 0.27.0. On a phone
  every list fits the screen: a row writes its key facts under its first
  cell, such as a concept's code and status or a release's state, and leaves
  the rest to a wider screen. A chart's axis labels read in the theme's
  muted ink (#1950).

### Fixed

- On a phone a page's one primary action sits in a bar at the foot of
  the screen that ends after the last card, so no card lies under it once
  the page ends, and a release titled by its canonical URL wraps inside the screen (#1945, #1947).

## [0.7.1] - 2026-12-21

### Changed

- The console is drawn with FerroUI's `@ferrohealth/ui` 0.25.0. English dates
  read day, month, year on a 24-hour clock, a size under a kilobyte reads
  "512 bytes", and each list starts with the optional columns its design
  shows (the canonical, content and last update of a code system, a sync
  run's skipped entries, a client's scopes, a concept's inactive flag and the
  matched term of a search), the rest still behind the View menu (#1943).

### Fixed

- On a phone the concept map, the value set composer, a concept, a client's
  usage and an audit event no longer scroll sideways: a wide table scrolls
  inside its own frame (#1946).

## [0.7.0] - 2026-12-20

This release ships the new FerroTERM Console, its own image beside the
server and the sync service: a Laravel for Rust app drawn with FerroUI's
`@ferrohealth/ui` 0.21.0, with the Overview, code systems, concepts, value
sets, concept maps, history, operations, releases, sync runs, server, API
usage, audit trail and settings pages, and the console's server-drawn pages
removed. The sync service imports a release from a file and answers its
runtime settings, the server and the sync service keep an audit trail, and
`$validate-code` and `$expand` answer more of the HL7 terminology ecosystem
suite. A `[site] products` entry of the console configuration names its
product by `id` alone.

### Added

- `ValueSet/$validate-code` answers the membership cases the ecosystem suite
  added at `c624672`. A filter on a code the system lacks selects nothing, and
  the value set is reported invalid. An exclude that names one of several
  included versions leaves the code in the others. An include of a version
  the server does not hold decides nothing while another include can, and
  where none holds the code the answer is caused by that version. A
  versionless code is judged in the version an imported value set names (#1867).
- A supplement a value set asks for, with `valueset-supplement` or a
  `useSupplement` expansion parameter on its compose, applies to that value
  set and the value sets it imports, and not to a value set that imports it.
  `$expand` reports it as `used-supplement` (#1867).
- Where a value set gives its own display for an enumerated code, `$expand`
  keeps the code system's display as a designation with the use SNOMED CT
  `900000000000003001` (#1867).
- A request whose `Parameters`, or a value set, code system, supplement or
  concept map it uses, has `implicitRules` the server does not understand is
  refused with a `422` and a `business-rule` issue at
  `<Resource>.implicitRules`, as for an unknown modifier extension. The
  ecosystem's `omitted-mandatory-interversion-code` rules are understood. The
  eight `implicit-rules` cases of the ecosystem suite pass (#1867).
- `[server] compression_level`, the level gzip and Brotli compress a
  response at, 1 (fastest) to 9 (smallest), 3 by default
  (`ferrohealth-server` 0.17.0). Responses were compressed at gzip 6 and
  Brotli 4 before; a level outside 1 to 9 is refused at startup (#1874).
- The console has Preferences and Help. Preferences keeps the language,
  density, date format, time zone, single-key shortcuts and the default FHIR
  version in one sealed cookie of this browser, and the Overview reads the
  chosen version. Help links the book, states what is new in this release,
  and its About names the console's version, commit, build date, licence and
  components beside what each FHIR root of the server names itself. Report a
  problem copies those versions and the request ids of your last five pages,
  and nothing else. `G` then a letter opens Code systems, Value sets,
  Concept maps, Operations or Releases (#1884).
- The console lists every code system a FHIR root declares, with its
  versions, content, source and last update, searchable, sortable, paged
  and filtered by source. A code system's page shows its details, its
  editions with their filters and properties, the properties it defines
  and the resource as JSON. The Overview links each system to its page (#1885).
- The console searches concepts by words, by code or with an expression
  constraint on the code systems that declare one, filtered by code system,
  status and language and paged by the server, and opens a concept in a
  side sheet with its names, parents and mappings. A concept's page shows
  it in its hierarchy with its names, properties, mappings and children,
  and on a phone leads with its parent. A code system the server stores
  opens in an editor that saves over the version it was opened on with
  `If-Match`; a save someone overtook keeps the draft and names the newer
  version. The code systems list offers Browse concepts and Edit per row,
  and a code system's editions keep their optional columns in the View
  menu (#1885).
- The console lists every value set a FHIR root publishes, filtered by
  status, origin and publisher. A value set's page shows its clauses with
  what each selects, its expansion paged and searched, and the resource as
  JSON. A composer writes a stored value set from include and exclude
  clauses, previews the codes the unsaved draft selects, names the
  invariant a clause breaks, and refuses a save someone overtook. A stored
  value set can be deleted after typing its name. A concept's page starts a
  new value set from that concept (#1886).
- The console's History page lists every revision written to the stored
  code systems, value sets and concept maps. One resource's history
  compares a revision with the current version, element by element, and
  restores it as a new version (#1886).
- The console lists the concept maps the server serves, with the code
  systems each maps between and its mapping count. A concept map's page
  shows its mappings by source code and relationship, a graph from source
  codes to target codes, and its JSON. With the `user/ConceptMap.cud`
  scope you edit a stored concept map group by group, create a new one and
  delete one; a target with no relationship, or a relationship that needs a
  comment in the FHIR version you read, is named on its row. The command
  menu finds concept maps too (#1887).
- The console's Operations page runs `$lookup`, `$validate-code`,
  `$subsumes` and `$expand` with every parameter in the address, and lists
  each output parameter, the request and the answer as JSON. The Translate
  page runs `ConceptMap/$translate` and lists each match with its
  relationship and concept map. A refusal shows the server's
  `OperationOutcome`. The command menu finds code systems and value sets by
  name (#1888).
- The console's Releases and Sync runs pages. Releases lists what the server
  reads and what waits in staging, led by the import being built, and a
  release's page offers its build log and Stop serving, which asks first and
  shows the sync service's refusal of the last release of a code system.
  Import a release, on the code systems list and on Releases, streams an RF2
  archive or one FHIR resource with its sha256 to the sync service without
  holding it in memory. Sync runs lists every run under the last run, what
  waits to be activated and the last run's findings; a run's page shows what
  it took, the steps of an import, which it follows until the build ends,
  with cancel, its findings, its errors and the downloads of its record and
  build log (#1889).
- The console has a Server page (each FHIR root's statement, the health route, the served and staged releases, and the reload of the served set), API usage per token client with a client's page, and the audit trail of the server and the sync service with an event's page (#1890).
- The console has a Settings page: the sync service's runtime settings, each marked with where its value comes from and saved where the deployment leaves it open, and the console's sign-in, which shows no secret (#1890).
- The sync service imports a release from a file: `POST /releases` takes an RF2
  archive or one FHIR terminology resource with the publisher's sha256, checks
  the digest first, and builds it to stage or serve. The run record carries
  the import's steps and the one it reached, `POST /runs/{id}/cancel` ends a
  build, `GET /runs/{id}/log` downloads the build log, `GET /releases` lists
  what the server reads, and `POST /releases/{name}/stop` takes a release out
  of the served set, refusing the last release of a code system. The new
  `admin_timeout` setting bounds a request to the admin listener, one hour by
  default (#1891).
- The admin listener answers `GET /usage`: the requests to the FHIR bases per
  token client and per operation over the last 1 to 336 hours, with refusals,
  failures, the 95th percentile latency and the last call, kept in memory by
  the hour. Requests without a verified credential count as one anonymous
  row, and no token or subject is kept (#1892).
- The server and the sync service keep an audit trail: every write through
  the FHIR API, every reload and every sync run is an event, the last 1000
  read at `GET /audit` and `GET /audit/{id}` on each admin listener, and each
  sent to an Audit Record Repository named in `[audit]` as an IHE ITI-20
  message over TLS syslog, spooled until the repository takes it (#1893).
- The sync service answers its runtime settings on `GET /settings`: the
  activation, the schedule and its time zone, the retention, the webhook
  (its scheme, host and port alone) and each source's subscription, each
  with where its value comes from (`default`, `file`, `environment`, `set`
  or `runtime`). `PATCH /settings` changes them with a JSON Merge Patch
  (`application/merge-patch+json`, RFC 7396) without a restart: a new
  schedule plans the next run at once, and the next run reads the rest. A
  key the deployment's file, a variable or `--set` sets is refused
  (`setting-fixed`), and the changed values survive a restart in
  `settings.json` beside the state file. Each change is an event on the
  audit trail (#1894).

### Changed

- The conformance runs use the HL7 terminology ecosystem test cases at
  `c624672`. The `general` mode counts 1167 cases: `/r4` passes 1061, `/r4b`
  1052 and `/r5` 1072. Fourteen new cases pass. `translate-6b`, and in the
  `icd-11` mode `translate-ciel2b`, now expect an `issues` output on
  `$translate` (#1866), and 24 new cases are missing
  behaviour (#1867). In the `loinc` mode the three LOINC to SNOMED CT
  translations pass now that the suite makes their `note` optional (#1798). In
  `snomed`, `snomed-expand-property` and two new cases pass. In the
  `tx.fhir.org` mode, four UCUM `$validate-code` cases expect UCUM version 2.2,
  where the server serves 2.3 (#1690).
- The open-format reader crates `rf2`, `sct-ecl`, `sct-scg`, `loinc`,
  `rxnorm-rrf`, `icd11`, `classification`, `gstandaard`, `labcodeset` and
  `dhd-thesaurus` are licensed under MIT OR Apache-2.0 from 0.19.2 on, each
  shipping `LICENSE-MIT` and `LICENSE-APACHE`; versions published earlier
  keep their licence. The terminology engine, the server and the tools stay
  under the Business Source License 1.1, and `scripts/checks/licences.sh`
  holds the split (#1853).
- The UCUM code system serves UCUM 2.3, which adds the units `D` (debye),
  `[Shore_A_scale]`, `[Shore_D_scale]`, `[Shore_OO_scale]`, `[Torr]`, `[UA]`,
  `[acr_ft]` and `[acr_i]` and corrects the values of the astronomical unit,
  the phot, the unified atomic mass unit and the electric and magnetic
  constants; `$lookup` and `$validate-code` answer version 2.3. The
  terminology ecosystem suite runs on the FHIR Validator 7.0.10 (#1855).
- FerroTERM and its published crates build with Rust 1.100.1 and declare
  Rust 1.99 as their minimum supported version; it was 1.98. The bench image
  builds on `rust:1.100.1-bookworm` (#1857).
- A resource created through the version store takes a version 7 UUID as
  its id, so its id sorts by creation time (#1858).
- The build takes `fhir-types` 0.9.1 and `ferrobridge-term` 0.35.1, in the
  server, the console and the fuzz targets alike. No configuration or behaviour
  changes (#1863).
- `ConceptMap/$translate` says why a map the request names gives no
  translation, in an `issues` OperationOutcome with one `error` per reason:
  a map the server does not know (`not-found`), a code outside the map's
  source scope or targets outside the requested target scope (`not-in-vs`),
  and no group to the target or no mapping for the code (`code-rule`). Each
  issue names the map and the code. A request that names no map gets, for
  each map with a group to the target, the source-scope issue of a code the
  map's scope leaves out and the `code-rule` issue of a code it has no
  mapping for. A named map the server does not know now answers HTTP 200
  with `result = false`, where it answered 404 before, as the terminology
  ecosystem IG requires; a named map the server cannot use (a modifier
  extension or implicit rules it does not understand) is still refused. The
  build takes `fhir-types` 0.10.0, which declares the output, and
  `ferrobridge-term` 0.37 (#1866).
- The console builds on `ferrohealth-session` 0.43.0 and
  `ferrohealth-smart` 0.45.0. A code exchange the provider refuses with
  `invalid_grant` now ends the sign-in as refused (401) and offers a fresh
  sign-in, where it named the provider as failing (502) (RFC 6749 §5.2,
  RFC 7636 §4.6); the console still lands on the refused sign-in page.
  The console also answers `GET /launch`, the SMART App Launch 2.2.0 EHR
  launch, and refuses every launch, since it configures no `[oidc.launch]` (#1880).
- The console is a Laravel for Rust app with Inertia and React pages drawn
  with FerroUI's `@ferrohealth/ui` 0.21.0, signed in through
  `ferrohealth-session` 0.45.0. Every answer carries `Cache-Control: no-store` and a nonce-based
  Content-Security-Policy, and no token reaches the browser. The listener,
  the cookie key and the log are Laravel's environment variables
  (`SERVER_HOST`, `SERVER_PORT`, `APP_URL`, `APP_KEY`, `LOG_LEVEL`); the
  console's own file is the one `FERROTERM_CONSOLE_CONFIG` names, and its
  new `[site]` section names the organisation, the reader's profile page and
  the site's other FerroHEALTH consoles. The image serves the pages' bundle
  from `/app` and takes `APP_KEY` from the environment (#1883).
- A new `[site] time_zone` in the console, an IANA name checked at start and `UTC` when unset, is the zone dates are
  shown in for a reader who chose none; Preferences offers it in place of
  the browser's own, and refuses a zone the IANA database does not hold.
  Dates follow the reader's time zone and date format, lists follow their
  density, and Preferences keeps the default FHIR version under
  Terminology. Help's search reaches the book, and Report a problem lists
  the tab's last requests. `G` then a letter is answered by the shell and
  listed under Go to. A visitor's user menu ends in Sign in, Preferences
  says the choices stay in this browser, and the Overview's copy buttons
  are icons named by what they copy (#1884).
- Breaking: a `[site] products` entry names its product by `id` alone, one
  of `ferrobridge`, `ferroehr`, `ferrofed`, `ferropix`, `ferrosmart` and
  `ferrotask`, and the console refuses any other id at start; `name` is
  gone. The product switcher draws each product with its own mark and
  name. A stopped sign-in
  is the library's page with one reason per stop, and Log out posts a
  real form, so the browser follows the session to the provider's
  end-session endpoint. Help's About shows each FHIR root's software above
  its address, and Report a problem names the request of the page you
  opened first as well (#1884).
- The console's concept search mode
  is a radio group, a concept's hierarchy is a tree with expandable rows,
  and every conflict or refusal banner is an alert (#1888).
- In the console, an import's
  steps read as a stepper that says where the build stands, the release file
  is a drop area that shows the chosen file's name and size, and an upload
  shows its progress as a bar (#1893).
- The console's
  operation runner and translate show their answer with its run result
  (the verdict, the answer, Copy request and a Parameters JSON disclosure),
  every JSON view uses its JSON block with a copy action, and a list of one
  page shows no pager (#1911).
- The console's root
  element names the FerroTERM brand, so buttons and badges take the teal
  palette and its hover colour, and a concept map's graph names each
  relationship once, as the edge's drawn and accessible label (#1915).
- In the console, a read the server did not answer, or answered with a 5xx,
  offers Retry, and the Releases page shows one note when the sync service
  answers neither of its reads (#1929).
- The console image's SBOM attestations, one per platform, name the npm
  packages the console's pages are built from beside the Rust crates, as the
  SBOM of the console's release archive already did (#1932).
- The console's Overview takes the shape every FerroHEALTH console's first
  page shares: four figures with a context line
  each, one Needs attention list that also names every part that could not be
  read, the day's requests by operation, the state of the server and the sync
  service, and the latest changes with repeated writes folded into one. The
  code systems table moves to the Code systems page alone, and Settings shows
  where each value comes from with the library's own badges (#1927, #1937).
- In the console, a long
  setting name on the Server and Settings pages wraps inside its column, and
  on a phone a setting's source sits under its value (#1939).

### Removed

- The console's server-drawn pages, its `[server]` and `[telemetry]`
  sections and its `--config` and `--set` flags. A configuration that names
  `[server]` or `[telemetry]` is refused at start (#1883).

### Fixed

- An R4 or R4B `ConceptMap/$translate` with `reverse=true` answers the
  translated code in `match.concept`, the "translation outcome" R4 defines,
  and the sent Coding in `sourceConcept`. From 0.4.9 it answered the sent
  code as `concept`, so a client that reads `concept` got its own code back.
  The R5 `target*` inputs and the R4 `targetcode` form keep their shape; the
  ecosystem case `translate-reverse-r4`, which expects the earlier answer, is
  held on `/r4` under an upstream report (#1860).
- The console's value set composer no longer opens a new value set with an
  error count and a missing include warning. A field shows its error once
  you leave it, and the form counts what is missing once you send it (#1908).
- The sync service reads a `PATCH /settings` body to 64 KiB and refuses a
  larger one as `413 settings-too-large`. It read the body under the admin
  listener's archive limit (4 GiB by default), so a caller with the admin
  scope could make it buffer gigabytes before the patch was parsed (#1931).

## [0.6.1] - 2026-12-12

This release takes `serde_json` 1.0.157 for RUSTSEC-2026-0649 and
RUSTSEC-2026-0650, puts X25519 first again in the key exchange of every
client FerroTERM builds over the rustls defaults, and reports every unknown
code system of a `$validate-code` request. No configuration changes.

### Changed

- The conformance runs use the HL7 terminology ecosystem test cases at
  `e4288d2`, which add ten `validation-unknown-systems` cases and correct
  `omop-lookup-code3`: the `general` mode now counts 1125 cases on every
  surface, and the `omop` lane passes `omop-lookup-code3` (#1823).
- `CodeSystem/$validate-code` with a `codeableConcept` and no `url` validates against the first coding whose code system the server serves, so the order of the codings no longer changes the answer, and every coding of an unserved system gets its own `not-found` issue, with each system named once in `x-caused-by-unknown-system` or `x-unknown-system`. `ValueSet/$validate-code` over a value set that selects from an unserved system reports that system as the cause and no longer adds a `not-in-vs` error or a `this-code-not-in-vs` issue for its codings. The `general` mode passes 7 more cases on every surface: `/r4` 1049, `/r4b` 1039 and `/r5` 1059 of 1125 (#1827).
- The HL7 terminology ecosystem suite runs on the FHIR Validator 7.0.9. The `general` mode keeps its counts on every surface across the move, and `mimetypes` passes 47 of 59 (#1830).
- The build takes `serde` 1.0.230, off the yanked 1.0.229. No configuration or behaviour changes (#1833).

### Fixed

- A client FerroTERM builds over the rustls defaults, the console's and the
  sync service's clients and the ICD-API client of `ferroterm-build`
  included, falls back to X25519 again with a peer that lacks
  X25519MLKEM768, where rustls 0.23.48 made it agree on P-384. FerroTERM
  takes `ferrohealth-server` 0.16.5, whose `run::Run` installs the family
  provider as the rustls process default, with `ferrohealth-config` 0.5.3,
  `ferrohealth-telemetry` 0.6.4 and `ferrohealth-usage-report` 0.9.1;
  `ferroterm-build` installs the same order itself, and no manifest enables
  rustls's retired `prefer-post-quantum` feature (#1843).

### Security

Shipped with functional changes because: the `$validate-code` change and the rustls key exchange fix landed in the three days after the `serde_json` fix, and one patch release of 0.6.0 carries all three where two releases would follow each other within days; the re-pin of the terminology ecosystem test cases changes only the published conformance counts.

- FerroTERM takes `serde_json` 1.0.157, which fixes RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 (`security/vex/serde-json.openvex.json`). Through
  1.0.156, with the `raw_value` feature FerroTERM compiles in, a `RawValue`
  read from a `Map` was not validated as one JSON value, and an input that
  nests the `$serde_json::private::RawValue` key bypassed the nesting limit
  of 128, so reading it into a `Value` could overflow the stack and abort
  the process. `ferrohealth-smart` reads a bearer token into a `Value`
  before it checks the signature, so 0.6.0 and the earlier releases are
  judged affected (#1824).

## [0.6.0] - 2026-12-07

### Added

- `CodeSystem/$lookup` on ICD-11 in a display language WHO does not publish now answers the `warning` output beside the English display, on every FHIR release the server mounts (#1682).
- `$expand` imports a value set that has no compose with the codes its stored
  expansion lists, even when the server does not hold their code system. The
  import is refused when that expansion is only part of one or in another
  display language. A request's `filter` now restricts imported codes as well (#1723).
- `ValueSet/$validate-code` answers membership from the expansion a value set
  with no compose carries, checking the code against its code system. The
  request is refused with a `VALUESET_STORED_EXPANSION_*` message id when the
  stored expansion is only part of an expansion, was made with `activeOnly`
  the request does not ask for (or with another narrowing parameter), or was
  made from a code system version the request does not accept (#1723).
- `$expand` answers from the expansion a value set carries when the value set
  has no compose, or its compose names a code system the server does not hold.
  The answer applies `count`, `offset`, `filter`, `activeOnly`,
  `excludeNotForUI` and `excludeNested` to the stored codes. A request the
  stored expansion cannot answer is refused with a 400 and the
  `VALUESET_STORED_EXPANSION_PARTIAL`, `_PARAMETER`, `_MISSING` or `_VERSION`
  message id. Those requests are one for only part of an expansion, one that
  leaves out or contradicts what the expansion was made with, one that asks for
  content it lacks, and one that names another code system version (#1723).
- `$translate` reads the R5 `ConceptMap` elements that name a value set in
  place of a code: `group.element.valueSet` maps every code in it,
  `group.element.target.valueSet` maps to every code in it, and
  `group.unmapped.valueSet` maps every unmapped code to every code in it, in
  both directions. A target value set with no code in the target system
  leaves the source unmapped. A stored map keeps the three elements when the
  server returns it (#1733).
- ICD-11 `$validate-code` warns once for each stem of a code or expression
  whose required postcoordination axis has no value, naming the stem as
  written with its own `&` qualifiers and the axis
  (`ICD11_PC_REQUIRED_AXIS_EMPTY` in the terminology ecosystem's cases). The
  code stays valid: a `/` member fills an axis of the root only, and a member
  written twice is warned about once (#1739).
- `$expand` declares the properties a supplement in use defines in
  `expansion.property` with the `uri` the supplement gives them, on every
  code system, SNOMED CT and LOINC included, and a supplement property can be
  asked for by that `uri` (#1740).
- The server serves an OMOP artifact as `https://fhir-terminology.ohdsi.org`.
  The concept name is the display. `$lookup` returns the OMOP columns, the
  domain, class and vocabulary concept ids, `source-concept-code` as a
  `Coding`, and each relationship as a `Coding`. The `domain` filter and the
  implicit value sets `https://fhir-terminology.ohdsi.org/ValueSet/[domain]`
  select one domain. A concept with an `invalid_reason` is inactive, as FHIR
  defines `inactive` (#1748).
- `ferroterm-build --omop` reads an OMOP Standardized Vocabularies export as
  OHDSI Athena delivers it (`CONCEPT`, `CONCEPT_SYNONYM`,
  `CONCEPT_RELATIONSHIP`, `RELATIONSHIP`, `VOCABULARY`, `DOMAIN`,
  `CONCEPT_CLASS`) into an artifact for the system
  `https://fhir-terminology.ohdsi.org`, versioned by the release the export
  names. `--omop-vocabularies` keeps only the vocabularies an operator is
  licensed for. The reader is the new crate `omop-vocabulary` (#1748).
- `$translate` from the OMOP system to a vocabulary FHIR names a system for,
  LOINC among them, finds the implicit concept map
  `https://fhir-terminology.ohdsi.org/ConceptMap/[vocabulary_concept_id]`
  without a named map. A concept of that vocabulary translates to its own
  code, `equivalent`, and any other concept answers "No translations found".
  The map is built from the loaded OMOP release (#1759).

### Changed

- An ICD-11 MMS or ICF value set that enumerates classification codes (`1A00`), or a short-code expression, now expands to the entity ids (`257068234`), the code and normal form of the terminology ecosystem IG's `icd-11.md`, with the classification code as the entry's `classificationCode` property. Before, the entry kept the value set's short-code spelling. An expression written in entity ids keeps the value set's spelling, and a display the value set fixes stays the entry's display (#1684).
- `CodeSystem/$validate-code` itemises a code-rule advisory, such as several values on an ICD-11 axis that takes one, in `issues` alone and no longer repeats it in `message` on a valid code, as `ValueSet/$validate-code` already did (#1686).
- Breaking for a user of the `fhir-terminology` crate: `Standing` and `DisplayStanding` move from `fhir_terminology::provider` to `fhir_terminology::provider::standing`, beside `provider::subproperty`. Nothing they mean changes (#1696).
- The post-quantum inventory counts TLS certificate authentication and the outbound verification of a chain to a platform root as safe with ML-DSA certificates in TLS 1.3 (RFC 9881, the `mldsa44`, `mldsa65` and `mldsa87` signature schemes IANA lists), and tests hold both in FerroTERM's listeners and clients. `docs/post-quantum.md` records what WHO's ICD-API and the NTS negotiate. The badge reads 16/17 (#1698).
- The FerroPULSE usage report speaks TLS 1.3 alone by default, with
  X25519MLKEM768 first, where it accepted TLS 1.2 as well
  (`ferrohealth-usage-report` 0.8.0); the post-quantum inventory listed it
  as TLS 1.3 before this was true. `usage_report.min_version = "1.2"`
  lowers the minimum (#1712).
- The revocation check asks its CRL and OCSP sources over TLS 1.3 alone
  unless `min_version` is lowered, with X25519MLKEM768 first, where it took
  the HTTP client's defaults, which spoke TLS 1.2; `healthcheck` speaks the
  versions its listener speaks (`ferrohealth-server` 0.16.3). The
  post-quantum inventory lists the revocation sources (#1714).
- The conformance runs use the HL7 terminology ecosystem test cases 1.12.0
  (`54ae123`), which add 310 `general` cases: the `general` mode now counts
  1115 cases on every surface, and the cases that do not pass yet are
  grouped by cause on the book's conformance page (#1722).
- The `omop` mode of the terminology ecosystem suite now runs against the OMOP
  provider, over a fixture its CI lane builds from the suite's own omop files
  (`scripts/checks/omop-suite-fixture.sh`). No public OMOP source allows CI to
  load one, and the fixture is never committed. The mode stays unclaimed, and
  its badge reads `n/a: suite fixture` (#1748).

### Fixed

- LOINC's `answer-list` filter selects the answer lists an answer is in, as the
  terminology ecosystem IG defines it, where it compared the answer with the
  lists a term links to and selected nothing (#1383).
- A LOINC property filter (`=`, `in`, `not-in`) compares values without case,
  as HL7 Terminology's LOINC page says, and a `CLASSTYPE` filter takes the
  class type names (`Laboratory class`, `Clinical class`, `Claims
  attachments`, `Surveys`) as well as the numbers (#1383).
- `http://loinc.org/cm/sct` also maps an answer to the SNOMED CT code its
  answer list gives it, either way. An artifact built before this change has
  no answer rows; rebuild it with `ferroterm-build --loinc` (#1383).
- An ICD-11 `$lookup` lists an entity's index terms before its inclusions, so
  a text WHO publishes as both comes out in the order the ecosystem's
  `lookup-mms-text` case expects. The change takes effect when the ICD-11
  artifacts are next built (#1391).
- `$lookup` with `post-coordination-metadata=true` lists an ICD-11 `/` member's own `postcoordination` as it lists the root's: every axis of the member, valued or not, with `allowMultipleValues`, `axis`, `required`, its values and `valueSet`. It listed only the member's valued axes, with `axis` and values (#1681).
- ICD-11 `$lookup` with a `displayLanguage` WHO publishes the release in
  names the code system by WHO's title of the release in that language, as
  it already displayed the entity's title. A language WHO does not publish
  keeps the English display (#1682).
- ICD-11 `$lookup` returns each entity's long definition, coding note and
  diagnostic criteria as designations, their use coded in
  `http://id.who.int/icd/schema` and each with the language of its text, as
  the ecosystem IG's ICD-11 page lists them; the text filter still matches
  titles, index terms, inclusions and fully specified names alone (#1683).
- `ValueSet/$validate-code` accepts an ICD-11 MMS or ICF postcoordinated expression as a member of a value set that includes the whole system, as `CodeSystem/$validate-code` does, with the display built from its parts and the `classificationCode` output. The terminology ecosystem IG's `icd-11.md` makes such an expression a code of the system, and an include with no codes or filters takes the entire code system. A filtered include still admits no expression (#1685).
- `TerminologyCapabilities.expansion.parameter` lists every `$expand` input the server honours: `valueSetVersion`, `useSupplement` and the three `*-valueset-version` parameters join the list (#1687).
- The NTS add-on reaches the NTS with its shipped `[nts]` table: the table's `tls.min_version` now defaults to `"1.2"`, since `terminologieserver.nl` speaks TLS 1.2 alone and refuses 1.3. Every other outbound table keeps the `"1.3"` minimum. The default moves back to `"1.3"` once the NTS offers it (#1699).
- A `NamingSystem` or `Provenance` in a `terminology.code_systems` package that does not decode in the package's FHIR version no longer stops the server. The load refuses that one resource and serves the rest of the package, as it now does for HL7's `hl7.terminology.r4` 7.5.0, whose MeSH and v3-loinc `NamingSystem` resources carry a `uniqueId` without the `type` R4 requires. Each refusal is logged with its package, file, id and the rule it broke, the start log counts them, the readiness indicator `packages` reports `degraded` while one is refused, and the `POST /reload` answer lists them under `refused` (#1704).
- An invalid `CodeSystem`, `ValueSet` or `ConceptMap` in a `terminology.code_systems` package no longer stops the server. The load refuses that one resource and serves the rest, reported like a refused `NamingSystem`: logged with its package, file, id and the rule it broke, counted in the start log, on the readiness indicator `packages` and in the `POST /reload` answer. A resource that depends on a refused one finds it absent: a `ValueSet` over a refused `CodeSystem` answers `not-found` for that system, and `$translate` over a `ConceptMap` whose system is refused answers as for an unknown system. A supplement of a refused `CodeSystem` is refused too, naming its target. A `CodeSystem` that decodes but does not build, and a supplement that names no `supplements`, are refused the same way instead of stopping the start (#1706).
- The ICD-11 walk asks WHO's ICD-API for each entity's diagnostic criteria
  (`include=diagnosticCriteria`), which the API leaves out of an entity's
  default output, so `$lookup` returns them as `diagnosticCriteria`
  designations (#1718).
- A request that carries a modifier extension the server does not understand
  is refused with `422` and a `business-rule` issue at the element that carries
  it. This covers a modifier on a parameter, anywhere in a resource a
  parameter carries as input (`valueSet`, ...), or in a `tx-resource` the
  request uses, a supplement included. A `tx-resource` the request never
  resolves still costs it nothing (#1724).
- A value set filter on the built-in concept properties `notSelectable`,
  `status`, `inactive` and `deprecated` reads each property by its meaning.
  `notSelectable` is found under whatever local code its `concept-properties`
  uri gives it. `status` falls back to what `inactive` or `deprecated` say.
  `inactive` and `deprecated` always have a value, and a concept with no value
  is selected only by `not-in` and `exists false` (#1725).
- A `deprecated` property of `true` makes a concept deprecated, and an
  expansion states `status` `deprecated` on a deprecated concept as it states
  the status of an inactive one (#1725).
- A designation of a FHIR code system that states no language is answered in
  the code system's own language (`CodeSystem.language`) by `$lookup` and
  `$expand`, where it was answered with no language (#1726).
- `check-system-version` no longer chooses the version. The version a value
  set or the server's default selects is used, and one the check does not
  allow is a `VALUESET_VERSION_CHECK` error (in `$validate-code`) or a
  refused `$expand` (#1727).
- A `system-version` or `force-system-version` given twice for the same
  version counts once and is echoed once. Two different versions of one
  system are refused as the client's error (#1727).
- `$validate-code` of a code from a code system marked `versionNeeded` warns
  (`CODESYSTEM_VERSION_NEEDED`) when the code states no version (#1727).
- `$lookup` describes a code's `parent` and `child` by the display of the code
  each names, in the language asked for by `displayLanguage` or
  `Accept-Language`, from the supplements in use as from the code system. The
  code system's own display stays among the designations, in its own language,
  when a supplement gives the display (#1729).
- An `Accept-Language` entry that is not a valid language tag is ignored and
  the rest of the header used, where the request was refused with a 400 before.
  A `displayLanguage` parameter that is not valid is still refused (#1729).
- `$expand` leaves out an enumerated code the code system lacks and says so in
  an `expansion-issue`: a contained `OperationOutcome` with the
  `VALUESET_EXPANSION_INCLUDE_UNKNOWN_CODE` warning. A filter on such a code is
  refused as an invalid code (`VALUESET_EXPANSION_FILTER_UNKNOWN_CODE_ERROR`).
  `ValueSet/$validate-code` against a value set that names codes its code
  system lacks adds `VALUESET_INVALID_FOR_VALIDATION`: an error beside a code
  the value set does not hold, a warning beside a member, which stays valid (#1730).
- An expansion warns, in the same contained `OperationOutcome`, about a
  supplement that shares the url of the code system it supplements
  (`CODESYSTEM_CS_SUPP_SAME_URL`) (#1730).
- `$validate-code` of a wrong display for a code with no display of its own,
  only designations that are not displays, says there is no known display and
  names those designations under the `NO_KNOWN_DISPLAY` message id.
  `CodeSystem/$validate-code` of a `codeableConcept` with no `url` takes the
  system from its first coding, and a coding that fails keeps its own issues
  at its own path (#1731).
- A designation whose use is `designation-usage#display` is named among the
  valid displays when `$validate-code` reports a wrong display (#1732).
- `$translate` with an R5 `targetScope`, or an R4B `target`, reads every map
  into the code systems that value set draws on and keeps only the targets
  that are members of it, as the operation defines. Before, it read only the
  maps whose own target scope was that value set. When no map goes from the
  source into the value set, the message names the source's code system, the
  version the server took it to be, and the value set (#1733).
- `$expand` lists a code of a case-insensitive FHIR code system as the code
  system spells it, whatever case the value set wrote it in (#1734).
- `$expand` applies a value set's own `system-version`, `check-system-version`
  and `force-system-version` (`valueset-expansion-parameter` on the compose,
  `valueCanonical` included) before it pins an include, and a version the
  request gives for the same system wins (#1734).
- `$expand` reports a global language pack as a `used-supplement` when its
  designation is what the text filter matched (#1734).
- `ValueSet/$validate-code` of a coding whose system is unknown and named by
  the value set with no version reports the system as unknown
  (`UNKNOWN_CODESYSTEM`) and echoes the coding's version (#1734).
- A supplement that has the url of the code system it supplements is warned
  about (`CODESYSTEM_CS_SUPP_SAME_URL`) when its version is asked for: the
  refused `$expand` carries the warning after its error, and
  `ValueSet/$validate-code` reports the supplement named as the system. An
  include version equal to the coding's version is no longer reported as a
  difference (#1734).
- A BCP 13 media type reads a `;` or `=` inside a quoted parameter value as
  part of the value, accepts a quoted value a token cannot hold, and writes
  its normal form with the parameters sorted by name and such a value quoted
  (RFC 9110 §5.6.4) (#1741).
- `CodeSystem/$validate-code` of a `codeableConcept` whose coding names a
  code system version the server does not hold echoes the `codeableConcept`,
  leaves out `system` and `version`, and places the issue at the coding
  (`CodeableConcept.coding[0].system`) (#1757).
- When no coding of a `codeableConcept` is in the value set,
  `ValueSet/$validate-code` names each code the value set lacks in the
  message, before "No valid coding was found for the value set" (#1758).
- `$translate` with an R5 `sourceScope`, or an R4B `source`, reads every map
  whose groups fit and keeps only the matches whose source code is a member
  of that value set, as the operation defines. Before, it read only the maps
  whose own source scope was that value set. A code outside the value set has
  no translation, and the message names it and the value set (#1790).

## [0.5.0] - 2026-12-05

### Added

- The book explains how FerroTERM serves terminology on one page: the five
  FHIR terminology operations and the version bases, the provider behind each
  code system, the four sources content is loaded from, how a new release is
  served, the tx ecosystem conformance, and the licensing of software and
  content apart, each part citing the specification that governs it or
  marked as FerroTERM's own design (#1346).
- The book opens with a tutorial, "Your first requests": it loads a small code
  system, value set and concept map of your own and sends `$lookup`,
  `$validate-code`, `$subsumes`, `$expand` and `$translate`, with no licensed
  content, and a test runs every file and request on the page. A command-line
  reference for `ferroterm`, `ferroterm-build` and `ferroterm-sync` is
  generated from their definitions, and a test fails when a page falls behind (#1347).
- The book has an upgrade page for operators: read the release's changelog,
  verify it, check the configuration with the new binary, rebuild the indexes
  when the artifact layout moves, switch, check that it serves, and roll back.
  The install and loading pages link it and the reload of a new release (#1350).
- Global supplements and reserved code spaces, as the HL7 terminology ecosystem IG requires them. A global language pack or `extension-codes` supplement (`codesystem-supplement-global`) applies to the code system it supplements without being named, and `$expand` reports it as `used-supplement`. Any other supplement applies only when `useSupplement` or the value set names it. A code in a reserved code space (`codesystem-reservedCodeSpace`) is a valid code, with its `default-display` or `User-assigned`, which is a placeholder any display may replace. An `extension-codes` supplement gives such a code its display: a global one's is binding, and another one's is a suggestion, so a different display is only a warning. An expansion lists a reserved code only where the value set lists it, never through a filter, and an expansion of all of such a code system is marked unclosed. The tx-ecosystem suite passes 26 more `general` cases on each surface: 742 of 805 on `/r4` and `/r5`, and 728 on `/r4b` (#1358).
- `CodeSystem/$lookup` reports every supplement it applied as a `used-supplement` output on each surface, a global language pack among them, as the HL7 terminology ecosystem IG requires (#1358).
- `ConceptMap/$translate` on `/r4` and `/r4b` accepts the `targetcode` form of a reverse translation beside `reverse`, as the HL7 terminology ecosystem IG requires of an R4 server: `targetcode` is the code to translate back, `targetsystem` its code system and `system` the one to translate into. A match whose target is not in its code system's normal form, such as a code of a case-insensitive code system written in another case, keeps `concept` as the map states it and adds the ecosystem's `normalized-concept` part with the code as the code system defines it. The tx-ecosystem suite passes one more `general` case on `/r4`: 745 of 805 (#1359).
- Post-quantum JOSE signatures (RFC 9964). `[jose] post_quantum_only = true` in the server's and the sync service's configuration verifies access tokens (and DPoP proofs on the server) with ML-DSA-44, ML-DSA-65 or ML-DSA-87 alone: every issuer `algorithms` list and `[auth.dpop] algorithms` left at the default becomes the three ML-DSA parameter sets, and a list naming another algorithm stops the start. The console's sign-in now accepts an ID Token signed with ML-DSA beside the classical algorithms, and its own `[jose] post_quantum_only = true` accepts ML-DSA alone. The sync page shows a `private_key_jwt` client with an ML-DSA-65 key. The post-quantum inventory states what `ferrohealth-smart` 0.35.0 accepts and signs on each JOSE row (an ML-DSA parameter set is accepted only where an algorithm list names it), counts those rows in the post-quantum configuration, and cites RFC 9881 and draft-ietf-tls-mldsa-06 for the TLS certificate row (#1363).
- `ferroterm-sync` takes at most `download_limit` bytes per download, `4GiB`
  by default: a response whose `Content-Length` passes it is refused before
  anything is written, and a body that passes it while it streams is cut off,
  with its partial file removed and the run record naming the item (#1374).
- An expansion of all of `urn:ietf:bcp:47` now returns the common languages of HL7 Terminology (`http://terminology.hl7.org/ValueSet/Languages`, vendored from `hl7.terminology.r4` 7.5.0 by `scripts/vendor/tho.sh`), marked unclosed. A BCP 47 `region` or `script` filter on its own now answers `too-costly`, where a `script` filter used to answer `not-supported`. Both follow the HL7 terminology ecosystem IG. A BCP 47 expansion's unclosed reason now names that base value set (#1381).
- A UCUM value set that selects by `canonical` or `property` expands: the expansion lists the units of the UCUM essence that pass the filter, each metric unit also under every prefix, and is marked unclosed with its reason, since UCUM's grammar makes unboundedly many more. The HL7 terminology ecosystem IG requires the canonical-units value set; which units such an expansion lists is FerroTERM's own choice (#1384).
- The standalone ICF releases (`http://hl7.org/fhir/sid/icf`, `2001a` and `2017a`) are served from an operator-supplied `CodeSystem`, with the qualifier grammar of the HL7 terminology ecosystem IG's ICF page. Qualified codes such as `s7300.183` and `e310+3` validate and get their generated displays, report their qualifiers as properties, and sit under their category. The `exists` and `qualified` filters select by what a code states, and an expansion that admits qualified codes is marked unclosed. An `extension-codes` supplement can give a qualified code a display, and the generated display stays valid. FerroTERM ships no ICF content. Over the `fhir.tx.support` releases, the tx-ecosystem `icf` mode passes 79 of 96 cases, where it passed 1 (#1391).
- The README shows a badge for each tx-ecosystem mode run by hand (`snomed`,
  `icd-11`, `icf`, `loinc`, `tx.fhir.org`, `mimetypes`, `omop`), with its pass
  count, the cases it ran and the day it was measured, and one naming the FHIR
  versions served. The badges come from the committed pass lists and
  `conformance/tx-ecosystem/hand-run.tsv`, and a CI check fails when the
  README's badges or the pass-list table disagree with them (#1395).
- `ferroterm-sync` reads at most `listing_limit` bytes, `64MiB` by default, of
  a terminology service's feed or of one page of its FHIR API search: a longer
  `Content-Length` is refused before reading, and a body that passes the limit
  while it streams is refused. A listing is parsed in memory, so it has a bound
  of its own, far below `download_limit`, which bounds bytes streamed to disk (#1398).
- `$validate-code` checks a post-coordinated SNOMED CT expression against the concept model the edition carries in its MRCM reference sets: each attribute's domain, grouping, cardinality and range, concrete values against their `int()`, `dec()`, `str()` and `bool()` ranges, and that every attribute is a concept model attribute. Only the rules for postcoordinated content apply; a mandatory rule broken refuses the expression and an optional one is a warning beside a `true` result. A refused expression answers the `invalid-code` error and an `information` issue naming every rule it breaks. The snomed mode passes 294 of 378 on `/r4b` (#1438).
- A post-coordinated SNOMED CT expression that writes a grouped attribute loose, once, has it moved into a relationship group of its own before it is validated, rendered or compared, the "Adding a Self-grouped Attribute" transformation of the SNOMED CT postcoordination guide, which the tx-ecosystem IG requires for every attribute the MRCM groups. So `40468003:363698007=10200004` and `40468003:{363698007=10200004}` are one expression. An edition without an MRCM leaves expressions as written (#1440).
- SNOMED CT `$lookup` returns a concept's LOINC code as the `loinc` property, a Coding of `http://loinc.org`, read from the LOINC Extension's rows in the RF2 identifier file (scheme `30051010000102`), and an edition with such rows declares the property. The tx-ecosystem IG's test edition notes are the only source naming the property, which is pending review by SNOMED International (#1452).
- `$translate` answers the LOINC Extension map `[edition]/version/[date]?fhir_cm=11010000107` both ways, between a SNOMED CT concept and the LOINC code the RF2 identifier file gives it. The map is provisional: the tx-ecosystem IG's test edition notes are its only source. A `$translate` that names no map now finds the implicit maps of the loaded code systems between the source and the target system, a `targetSystem` may carry `|version`, and implicit URIs work on an unpublished edition's `http://snomed.info/xsct/` URIs (#1457).
- SNOMED CT `$expand` takes the filter `mapped:[scheme]` `exists` `true` or `false`, the concepts that do or do not have a code in an identifier scheme of the RF2 identifier file, such as `mapped:30051010000102` for the LOINC Extension's LOINC codes, and the CodeSystem declares one per scheme the edition carries. The filter is provisional: the tx-ecosystem IG's test edition notes are its only source (#1458).
- `$translate` converts an extension's SNOMED CT concepts into an edition it depends on through `[edition]/version/[date]?fhir_cm=edition/[module]`, found by `targetSystem=http://snomed.info/sct|http://snomed.info/sct/[module]`: a target concept to itself, an inactive one through SAME AS or REPLACED BY, a defined one to the target concept with the same definition or else to an expression over the target's concepts, and a primitive one to its nearest target supertypes as wider. The build keeps the Module Dependency rows, which give the target version, so an index must be rebuilt for the map to answer (#1459).
- SNOMED CT value sets take the `display` `regex` filter the terminology ecosystem IG requires: a concept matches when an active fully specified name or synonym in one language matches the whole pattern, case-sensitively, the language being the first of `displayLanguage` the edition has descriptions in, else the edition's own (#1471).
- `CodeSystem/$validate-code` accepts `useSupplement` on every served FHIR version and validates against the supplements it names, as `$lookup` and `ValueSet/$validate-code` do; an unknown supplement answers 404 as it does there. The display of every supplement's concept now counts as a designation in the supplement's language, which with no `CodeSystem.language` is any language, as the R5 `CodeSystem.concept.designation` definition reads; before, only an `extension-codes` supplement's display counted (#1547).
- `CodeSystem/$validate-code` and `ValueSet/$validate-code` validate the
  ICD-11 `classificationCode` extension on an input `Coding`, as the
  terminology ecosystem IG's ICD-11 page defines it: a value that is not the
  code's classification code, the extension on a code that has none or that is
  already given as its classification code, and the extension on a `Coding` of
  any system other than the MMS or ICF each make the `Coding` invalid, with an
  error at `Coding.extension[n]`. The tx-ecosystem `icd-11` mode passes 34 of
  145 (#1555).
- `$lookup` gives the LOINC `CLASSTYPE` property a `description` with the meaning "Using LOINC with HL7 Standards" gives each value: Laboratory class, Clinical class, Claims attachments, Surveys (#1571).
- `$translate` serves the maps a LOINC release publishes: `http://loinc.org/cm/sct` (Parts to SNOMED CT and back, from `PartRelatedCodeMapping.csv`) and `http://loinc.org/cm/mdc` (terms to IEEE 11073-10101, from the LOINC/IEEE Medical Device Code Mapping Table). `ferroterm-build --loinc` carries both into the artifact (#1572).
- `$lookup` accepts `post-coordination-metadata`. With `true`, an ICD-11 code
  lists every postcoordination axis it declares, valued or not, each with
  `allowMultipleValues`, `axis`, `required`, its values and `valueSet`, as the
  ecosystem IG's ICD-11 page defines it (#1605).
- `$validate-code` returns the `classificationCode` output for an ICD-11 code
  given with entity ids, the short form of its normal form, as the ecosystem
  IG's ICD-11 page defines it (#1607).
- An ICD-11 MMS or ICF expansion carries each entry's short code as the
  `classificationCode` property, asked for or not, declared under
  `http://id.who.int/icd/schema/code` (#1609).
- `CodeSystem/$lookup` on an ICD-11 MMS or ICF entity answers `property=source.details`, as the terminology ecosystem's ICD-11 page defines it. The answer is `source` (the Foundation entity's Coding), with the Foundation entity's `definition` and every `parent` URI as subproperties, and its designations as `designation` parts carrying language, use and value. `*` does not imply it. When the server holds no Foundation release at the linearization's version, the request answers `not-found` naming the missing system and version, not a bare `source` (#1642).
- FerroTERM moves to `fhir-types` 0.8.2, with no change in behaviour (#1642).
- `ferroterm-build` loads the HL7 terminology ecosystem's own SNOMED CT test edition, which the IG repository ships under `tx-source/snomed`. `--rf2-unpublished` names an edition under `http://snomed.info/xsct/`, as the SNOMED CT URI Standard names an unpublished release. The build now reads every concept file and every module dependency file of a release, one per namespace, where it used to read only the first. A module dependency member that names its own module no longer hides the edition module. A concrete value of `true` or `false` loads as a boolean, which ECL's boolean comparison reads. Over that edition, the tx-ecosystem `snomed` mode passes 189 of 378 cases, where it passed 2 (#344).

### Changed

- The book follows the Diátaxis structure: tutorials, how-to guides for
  integrators and for operators, reference, explanation, compliance and
  contribute. Its first page routes integrators, operators, terminologists and
  decision makers to their path. The FHIR API page gives writing resources,
  batch requests and closure tables, and FerroTERM's FHIR extensions pages of
  their own, and the configuration page gives the reload and the index roots
  one. Every published page keeps its address (#1348).
- FerroTERM moves to `fhir-types` 0.4.0, whose `terminology` feature carries the ecosystem's `$lookup` `used-supplement` output, the R4 `$translate` `targetcode` input and the `normalized-concept` match part, and to `ferrobridge-term` 0.24.0, built on it. With them the server and the sync service move to `ferrohealth-smart` 0.36.0 and the console to `ferrohealth-session` 0.33.0. The crate line moves to 0.15.0: `fhir-terminology`'s `MatchOrigin` carries `normalized_concept`, so a caller that builds it by its fields adds it (#1359).
- The hand-run tx-ecosystem modes are re-measured on the pinned validator 7.0.6 and test cases 1.11.0, and the evidence screen states the new counts. The new `loinc` mode, to which 1.11.0 moved the LOINC cases, passes 56 of 110 on `/r4b` and 57 on `/r5`. `tx.fhir.org` passes 29 and 31 of 189, `mimetypes` 36 of 52, `snomed` 2 of 378 and `omop` 1 of 40. The suite rewrites `icd-11` against the IG's own ICD-11 page: it passes 10 of 145, where the 1.9.3 suite measured 44 of 52, and the new `icf` mode passes 1 of 96. Every residual cluster in the conformance README now names an open issue (#1360).
- The book's conformance page names how many of the 805 `general` cases do not apply on each surface: 5 on R4, 20 on R4B and 9 on R5. The count comes from `conformance/tx-ecosystem/not-applicable.tsv`, which lists each case and its reason: the case's own mode or version gate skips it, or it fails on `/r4b` only because the suite targets R4 and R5. Every `general` run holds that file to the runner's skips, and the badge script holds the page to it (#1361).
- The CRA risk assessment, revision 2, covers the synchronisation service
  `ferroterm-sync`, released from v0.3.0: its purpose and environment, its
  foreseeable misuse, its assets, five risks with their controls, its status
  under each point of Annex I Part I(2), and its outbound data flows. It
  records the gaps the service has: a resource from a FHIR API has no digest
  to check, a plain `http` endpoint is not refused, the feed parser has no fuzz
  target, and a download has no size cap (#1365).
- `ferroterm-sync` refuses to start on a plain `http` URL outside loopback for
  every endpoint it sends a credential to or takes content from: a source's
  `feed_url` and `fhir_api_url`, `[nts]`, the issuer and token endpoint of each
  client credentials grant, `[server_admin]` and `[webhook]`. The refusal names
  the key. The compose overlay now runs the sync in the server's network
  namespace and binds the server's admin listener to `127.0.0.1:8081`. To
  upgrade, point `[server_admin] url` and `[fhir] url` at `127.0.0.1` with the
  new overlay, or give a server on another host `[server.tls]` and the sync
  `[server_admin.tls]` (#1372).
- The syndication feed parser the synchronisation service reads a terminology
  service's Atom feed with is fuzzed weekly by the new `atom_feed` target, and
  the CRA risk assessment records it under Annex I Part I(2)(k) (#1373).
- The synchronisation overlay `compose.sync.yaml` changes how the server and
  the sync service are deployed together: the sync runs in the server's network
  namespace (`network_mode: service:ferroterm`) and the server's admin listener
  binds `127.0.0.1:8081`, so no other container reaches the admin listener or
  the sync's listener, the console included. To upgrade, take the new overlay
  and point the sync's `[server_admin] url` and `[fhir] url` at `127.0.0.1` (#1375).
- The CRA risk assessment records the integrity of a resource read from a
  terminology service's FHIR API as a residual risk: no specification defines
  an integrity field for it, and the transport is held to `https` (#1375).
- ICD-11 MMS and ICF codes are entity ids, as the HL7 terminology ecosystem IG's ICD-11 page defines them. The entity id (`257068234`, `1363559646/other`) is the code and the normal form. The short classification code (`1A00`) is still accepted as an alternative spelling: `$validate-code` reports it valid but not in normal form, with the id as `normalized-code`. A postcoordination expression's code is its entity-id form, so an expression written in classification codes is answered in id form. `$lookup` and expansions answer the `code` property as the id, the short code as the new `classificationCode` property, and `parent` and `child` as ids. The implicit scale value sets include their values by id. A text filter also matches the start of a classification code (`XN8` finds `XN8P1`). A code outside the value set is named as given in the `not-in-vs` message and gets no `normalized-code`. The tx-ecosystem `icd-11` mode passes 25 of 145, up from 10. The crate line moves to 0.16.0 (#1391).
- ICD-11 postcoordination expressions follow the grammar and normal form of the HL7 terminology ecosystem IG's ICD-11 page. The first code is the root, `&` qualifies the code before it, every `/` member qualifies the root, and a `/` before `other` or `unspecified` is part of a residual's id (`344162786/other&1088044739/916407020`). The normal form, which is the expression's code, puts each qualifier group in the order its code declares its axes and by entity id within an axis, puts the `/` members the same way against the root's axes with those on no axis last, deletes duplicates, and keeps `/`, `&` and ICF's `.` as written. Which axis a code binds to is decided in entity id order, so the normal form does not depend on the order written. `$validate-code` answers an expression written out of order with its normal form as `normalized-code`, and warns when an axis that takes one value is given several. The display renders the expression as written, duplicates kept. `$lookup` answers `stem` as a `Coding`, and one `postcoordination` property per axis of the root that has a value, with an `axis` and its `value` Codings as subproperties, plus one for the members on no axis of the root. The tx-ecosystem `icd-11` mode passes 27 of 145, up from 25. In the `fhir-terminology` crate, `Property::value` is an `Option`, since a property may carry only subproperties. The crate line moves to 0.18.0 (#1391).
- Every README conformance badge shows its count alone, within 30 characters of label and 20 of message: a hand-run badge reads `tx 1.11.0 tx.fhir.org R4B | 29/189 2026-11-27`, a general one `tx-ecosystem 1.11.0 R4 | 744/805`. The cases that do not apply on a surface, the synthetic fixtures and the ballot status move to the book's conformance page, which the badge script holds to the data, and the script fails a badge that runs longer (#1404).
- `$validate-code` on a SNOMED CT expression answers `code` as you sent it, in `ValueSet/$validate-code` too. The normal form is written with no whitespace and no `===` (`39607008:272741003=24028007`), and so is an expression's display, with the terms written in. A code that differs from the normal form only by whitespace, terms or a leading `===` is in normal form. Any other spelling gets the normal form as `normalized-code` with a `CODE_NOT_IN_NORMAL_FORM` information issue, which replaces the "alternate form" note on every code system. The display keeps each term you wrote that is an active description of its concept (#1418).
- A refused ECL constraint in an inline value set names its filter as `ValueSet.compose.include[i].filter[j]`, the place in the value set being validated, where it named the filter's `.value` by its place in the request. A well-formed constraint that names a concept the edition lacks, or a `^` on a reference set with no concept members, is now refused as `invalid` with `tx-issue-type` `vs-invalid` at its filter, where it was `code-invalid` with `invalid-code` and no expression (#1430).
- A SNOMED CT value set without an `expressions` filter now admits post-coordinated expressions, as the terminology ecosystem IG's agreed post-coordination scope requires ("Any value set that does not say `expressions = false` admits post-coordinated expressions"). Only `expressions = false` refuses them. Before, an include had to state `expressions = true` (#1431).
- `concept-store` reads designations and properties without allocating for the entries a reader skips. `Store::properties` and the new `Store::property` return borrowed `PropertyValueRef` values, `Store::scan_designations` and `Store::find_designation` visit borrowed `DesignationRef` designations, and `record::Designations::at` returns a `DesignationRef`. `PropertyValue::decode_list` is removed; decode with `PropertyValueRef::decode_list`. The crate line moves to 0.13.0 (#1435).
- The tx-ecosystem `icd-11` mode runs in CI, weekly and on demand, over WHO's
  ICD-API local deployment started from its image digest and walked for the
  run; `loinc` and `tx.fhir.org` stay measured by hand, since they need a full
  LOINC release (#1437).
- The tx-ecosystem `icf` mode runs in CI, weekly and on demand, over the ICF
  releases of the `fhir.tx.support` package fetched for the run and checked by
  its sha256 (#1437).
- The tx-ecosystem `mimetypes` mode runs in CI, weekly and on demand, beside
  `snomed`; it needs no content beyond the IANA media types registry the
  server ships (#1437).
- The tx-ecosystem `snomed` mode runs in CI, weekly and on demand, over the
  suite's SNOMED CT test edition fetched for the run, checked by its sha256 and
  deleted at the end; every mode badge now shows its count alone, and the day
  and reason of each mode still measured by hand are on the book's conformance
  page (#1437).
- The tx-ecosystem `omop` mode runs in CI, weekly and on demand; it fetches
  nothing, since the server loads no OMOP vocabulary (#1437).
- A system the server holds from its release (SNOMED CT, LOINC, ICD-11 and the other loaded editions) expands flat, since its hierarchy gives a concept many parents; a `CodeSystem` resource still nests a whole-system or `is-a` expansion, and `excludeNested=true` is flat everywhere. A SNOMED CT implicit value set or concept map may name an unpublished edition by its `xsct` URI or by the `sct` URI of the same module and date (#1468).
- Every outbound TLS table takes `trust_roots_without_revocation_file` beside `trust_roots_file`. A chain to a `trust_roots_file` root connects only once a revocation check (CRL or OCSP) has cleared it, failing closed when no source answers, and FerroTERM keeps those endpoints cleared for as long as each client lives. A chain to a `trust_roots_without_revocation_file` root, for a private PKI with no revocation service, is trusted with no check and logged at start. Any other chain goes to the platform's verifier. The server's only outbound connections are now the issuer `[auth]` names, the usage report, and these revocation sources. FerroTERM moves to `ferrohealth-server` 0.14.1, `ferrohealth-config` 0.5, `ferrohealth-telemetry` 0.6.1, `ferrohealth-usage-report` 0.7, `ferrohealth-smart` 0.39.1, `ferrohealth-session` 0.37.1, `fhir-types` 0.6 and `ferrobridge-term` 0.28 (#1475).
- The book documents `oauth.dpop_key_file` for the sync service's client credentials grant. Its post-quantum example binds the tokens to an ML-DSA-65 DPoP key, so every DPoP proof is signed with ML-DSA (RFC 9964, RFC 9449 §4.2). The post-quantum inventory counts the outbound DPoP proofs as safe in that configuration: 13 of 15 uses (#1478).
- An ECL alternate identifier's scheme alias (`LOINC` in `LOINC#14394-1`)
  resolves through the new `[terminology] ecl_scheme_aliases` table, which
  maps each alias to its identifier scheme concept and ships with
  `{ LOINC = 30051010000102 }`, the LOINC Extension's scheme. A scheme
  concept's term is no longer an alias; an alias with no entry is refused as
  before (#1492).
- SNOMED CT `$lookup` follows the terminology ecosystem IG and the HL7
  Terminology SNOMED CT page: `property=*` returns every property except
  `normalForm` and `normalFormTerse`, which answer only when named; the new
  `semanticTag` property is the phrase in the last brackets of the fully
  specified name; `effectiveTime` is a `dateTime` (`2005-01-31`) where it was
  the RF2 string `20050131`. With no property named, `sufficientlyDefined`
  and `semanticTag` are left out (#1498).
- `$lookup` answers its `code` output as the request sent it, as `$validate-code` already does, for every code system. A code system's normal form, such as an ICD-11 expression's entity-id form, stays the `code` property, and the tx-ecosystem `icd-11` mode passes 28 of 145. Before, an ICD-11 short code or an expression written out of order came back as its normal form (#1504).
- The HL7 terminology ecosystem suite runs on the FHIR Validator 7.0.8. The `general` mode keeps its counts on every surface: `/r4` passes 745 of 805, `/r4b` 730 and `/r5` 744, and `mimetypes` 40 of 52 (#1536).
- FerroTERM moves to `jiff` 1.0.3, so the `jiff::Timestamp` that `fhir-terminology`'s `clock::now` and `terminology-syndication`'s feed model expose is the jiff 1.0 type; a caller on jiff 0.2 moves with it. Behaviour is unchanged (#1539).
- The tx-ecosystem badges count only the cases that apply on their surface: the `general` badges leave out the cases gated to another version or mode and the ones the suite writes for R4 (R4 `745/800`, R4B `730/785`, R5 `744/796`), and each mode badge on `/r4b` leaves out the `metadata` case the suite writes for R4. `conformance/tx-ecosystem/not-applicable.tsv` gains a `mode` column, and every mode run is held to its rows (#1544).
- A tx-ecosystem badge whose every failing case is held by an open upstream report reads yellow-green: `conformance/tx-ecosystem/upstream.tsv` names the issue that holds each case, every run checks that each still fails, and CI fails a row whose issue is closed or not an upstream report. The `omop` and `tx.fhir.org` badges read `n/a` with their reason, since the IG makes OMOP conditional on its mode and the suite calls `tx.fhir.org` the reference server's internal QA. The book's conformance page carries a table of what each badge passes, leaves out, sees held upstream and leaves for FerroTERM to fix (#1545).
- The `loinc` and `tx.fhir.org` tx-ecosystem badges no longer count the cases whose own `mode` or `version` gate makes the runner skip them in that mode, so `loinc` applies to 98 cases on `/r4b` and 99 on `/r5` and lists 25 as FerroTERM's to fix. `scripts/checks/tx-ecosystem.sh` now holds every mode run's skips to the `gated` rows of `not-applicable.tsv`, not only the `general` runs (#1562).
- The `loinc` tx-ecosystem badges hold 13 more failing cases on each surface as upstream: the ten that need the reference server's private Uzbek language pack and the one that expects a total no LOINC 2.83 count gives (#1564), and the two that send `limit` on `$expand` (#349). The book now counts 12 cases on each surface as FerroTERM's to fix (#1565).
- `$validate-code` reports a LOINC code whose `STATUS` is `TRIAL` or `DISCOURAGED` with that status as its `status` output and a `code-comment` warning. The code stays active: "Using LOINC with HL7 Standards" makes only `STATUS = DEPRECATED` inactive (#1570).
- The `snomed` tx-ecosystem badge holds 25 more failing cases as upstream:
  the 23 that #1419 adjudicates and the 2 that send `limit` or
  `allowMaximumSizeExpansion` on `$expand` (#349). The book now counts 2
  cases as FerroTERM's to fix, the `useSupplement` cases of #1547 (#1596).
- The `general` badges hold `vs-deprecation` (#1107) and `simple-lookup-zxx`
  (#1069) as upstream on every surface, and the `icf` badge holds
  `ec-icf-lookup-local-unreferenced` (#1376). The book now counts 10 `general`
  cases on each surface and 2 `icf` cases as FerroTERM's to fix, all of them
  the `useSupplement` cases of #1547 (#1598).
- The server reads the NamingSystem search with `fhir-search` 0.2.1, the release that moves its optional date support to `jiff` 1.0. FerroTERM keeps that feature off, so the NamingSystem search answers are unchanged (#1604).
- The server and the console move to `fhir-types` 0.7.0 and `ferrobridge-term` 0.29.0, and the fuzz targets move from `fhir-types` 0.3.0 to 0.7.0, so they fuzz the model the server reads (#1622).
- FerroTERM moves to `ferrohealth-smart` 0.40.0, `ferrohealth-session` 0.38.0, `ferrohealth-server` 0.15.0 and `ferrobridge-term` 0.30.0. A FHIR request whose handler is still running at `server.request_timeout` is answered `503 Service Unavailable` with an `OperationOutcome` of issue type `timeout`, where it was a `408`; a request whose body has not arrived by then is still answered `408` `timeout`. A client may repeat a `408` and should not repeat a `503` write blindly, since the handler may have made it (#1636).
- An ICD-11 postcoordination scale value set is named `ICD11_<linearization>_<entity id>_<axis>` and titled `<axis> for <short code>`, as the terminology ecosystem's ICD-11 cases expect (#1645).
- The concept store and the server's resource store move from `redb` 4.6.0 to 5.0.1. Both keep their files: a code system artifact and a `resources.redb` written by an earlier FerroTERM open and serve as they are, with no rebuild and no migration, since redb 5 keeps file format version 3 and neither store holds a type whose encoding it changed. redb 5 locks a file with byte-range locks only, so stop an older FerroTERM before this one opens the same files: a redb 4.3 or 4.4 read-only handle makes the open fail with `LockProtocolMismatch`, and on Linux redb 4.2 or earlier cannot see the new locks (#1653).
- FerroTERM moves to `fhir-types` 0.8.1, `ferrobridge-term` 0.31.0 and, in its performance gate, `ferrohealth-perf` 0.26.0. An ICD-11 `$lookup` of a postcoordinated expression now answers a `/` member's own qualifiers as that member's `postcoordination` parts, one level down inside its `value`, as the terminology ecosystem IG's `icd-11.md` (Properties) defines: each axis of the member that has a value, with its `axis` and `value`s, then the values on no axis of it. `fhir-terminology`'s `provider::Subproperty` carries `subproperties`, of the new `NestedSubproperty` and `LeafSubproperty`, so a caller that builds it by its fields adds them (#1662).
- FerroTERM moves to `ferrohealth-smart` 0.41.0, `ferrohealth-session` 0.39.0, `ferrohealth-server` 0.16.1 and `ferrobridge-term` 0.32.0, one copy of each. `ferrohealth-server` 0.16 answers the stack's own refusals as RFC 9457 problem details when a product names no body. FerroTERM names an `OperationOutcome` under a FHIR base and a problem elsewhere for each, so no answer changes. 0.16.1 watches a request body for at most one allocation (#1669).
- The ICD-11 Foundation's synonyms are no longer read as index terms, because the terminology ecosystem IG's `icd-11.md` leaves them out. Display Terms lists the designations as index terms, inclusions, coding notes, definitions and fully specified names, and Filter Properties lists what the text filter matches as titles, index terms, inclusions and fully specified names. So a Foundation `$lookup`, the designations `source.details` returns under `source`, and a Foundation `$expand` text filter carry no synonym. A `$lookup` of a linearization (MMS, ICF) still returns its index terms (#1674).

### Removed

- The book's pages describe the current release only: the release ranges, the
  "today" and milestone wording, the synchronisation service's test diary, the
  hand-typed memory figures of the sizing page and the performance gate's
  incident history are gone, and the worked examples, which no test ran, give
  way to the tutorial at the same address. The changelog holds the history (#1349).
- Breaking: the console's `[session] store = "sealed"` is gone with `ferrohealth-session` 0.33, and so are `key` and `key_file`. The memory store is the only store, so the console runs as one instance or routes each session to one replica at its ingress. A configuration that names `sealed`, `key` or `key_file` is refused when it loads; remove them (#1359).
- Breaking: the ICD-11 `$lookup` properties `postcoordinationScale`, `postcoordinationValues`, and the `stem` subproperties `stemLabel` and `stemUri` are removed. An expression's axes and values are the new `postcoordination` properties, and its root is the `stem` Coding, which carries the title. A concept that is no expression no longer lists its axes; its scales stay available as the implicit value sets `<entity uri>/postcoordinationScale/<axis>` (#1391).
- Breaking: in ICD-11 MMS and ICF, a full entity URI is no longer a code, in either its unversioned or versioned form, alone or in an expression. A client that sent `http://id.who.int/icd/release/11/mms/257068234` as `Coding.code` sends the entity id `257068234`. The `$lookup` property `id`, the entity URI, is removed; derive the URI from the system and the id. The Foundation keeps the entity URI as its code (#1391).
- Breaking: the server's and the sync service's `[jose] post_quantum_only` is removed in favour of `[auth] post_quantum_only`, `ferrohealth-smart`'s own rule with the same effect: every JWT issuer's `algorithms` and `[auth.dpop] algorithms` left at their default become ML-DSA-44, ML-DSA-65 and ML-DSA-87, and a list naming another algorithm refuses the start. Upgrade: move the key under `[auth]` (`FERROTERM__AUTH__POST_QUANTUM_ONLY`); a configuration that still names `[jose]` is refused as an unknown key. The console's `[jose] post_quantum_only`, which governs its sign-in ID Token, stays (#1477).

### Fixed

- The book's pages agree with the server again: every served FHIR version and the
  `fhir-types` crate it comes from, the post-coordinated expressions and the
  synchronisation service on the overview pages, the stability promise of the
  current release line, the three binaries of a release tarball and the comma
  that separates the paths of a list variable on the install page, the
  `jwks_max_age` and `jwks_refresh_interval` keys and the `$closure` scope on the
  reverse proxy page, and the synchronisation service in the CRA scope (#1345).
- `SECURITY.md` names the `ferroterm-sync` binary and its image among the
  supported artefacts and the reporting scope, and says each image is scanned;
  the quickstart's `compose.yaml` says that several resource directories are
  separated by commas (#1367); the extension definition pages link the
  extensions reference (#1369) (#1366).
- A FHIR code system whose concepts name no parent, with `hierarchyMeaning` absent or `is-a`, is now served as an is-a hierarchy with no edges. The hierarchy filter operators answer over it as the FHIR filter-operator definitions read: `concept is-not-a X` selects every code but `X`, and `is-a X` selects `X`. `$subsumes` answers too, where these systems used to refuse every hierarchy operator. The terminology capabilities declare those operators for such systems. The tx-ecosystem suite passes `ec-vs-expand-is-not-a` and `ec-vs-validate-is-not-a-undefined` on every surface (#1377).
- `$subsumes` over BCP 13 media types reads the parameter defaults the defining RFCs give into the bare type, as the HL7 terminology ecosystem IG requires: `text/plain` is `charset=us-ascii` (RFC 6657 §4) and `format=fixed` (RFC 3676 §4). So `text/plain` and `text/plain; charset=us-ascii` are `equivalent`, and `text/plain; charset=utf-8` is `not-subsumed` where it used to be subsumed. A `text/*` type whose default charset is not stated, such as `text/csv`, is refused when a charset is compared with its absence (#1382).
- `$expand` and `CodeSystem/$lookup` report a global supplement as a `used-supplement` only when it gave the answer a display or a designation, as the HL7 terminology ecosystem IG requires, so an expansion no longer names a language pack it did not depend on (#1383).
- A LOINC `CLASS` filter takes the Part code of a class as well as the class name, and an axis filter that names a Part by its name matches the Part's `PartName` alone, never another Part's `PartDisplayName`, as the HL7 terminology ecosystem IG's LOINC section requires. A LOINC index built before this release has no Part types, so rebuild it with `ferroterm-build --loinc` to filter `CLASS` by a Part code (#1383).
- LOINC's implicit value sets carry the fields the FHIR LOINC page's templates give them: the LOINC version on every form, and for an answer list (`http://loinc.org/vs/[id]`) or a Multi-Axial Hierarchy Part (`http://loinc.org/vs/[partcode]`) the template's `name` and `description` (#1383).
- A text `filter` in `$expand` that names no language searches the code system's display language, the server's configured `terminology.default_language` where the code system carries terms in it, instead of every language at once. A LOINC release now follows `terminology.default_language` for its displays too, where the release carries that language (#1383).
- The console page's example address of the synchronisation service names the
  port its listener uses, `8181`, and says that the service listens on
  loopback unless its `listen` names an address the console reaches (#1399).
- A SNOMED CT display follows the dialect it is asked for. `displayLanguage=en-US` (or `Accept-Language`) selects the US English preferred term and `en-GB` the GB English one, by the language reference set that ECL Appendix C names for each dialect alias. `terminology.default_language` may name a dialect too, such as `en-US`. A bare `en` takes the edition's English reference sets in ascending SCTID order (#1421).
- `^` over a set of reference sets (`^ *`, `^ (< 900000000000455006 |Reference set|)`, a disjunction) answers the members of the concept reference sets in it, and a concept in the set with no concept members, such as a language reference set or a grouper, adds no concept. A concept `^` names directly that is not a reference set with concept members is still refused (ECL 7.3) (#1422).
- ECL attribute group cardinality counts only role groups: a relationship in group 0 is in no group (RF2 §4.2.3), so `[0..0] { [0..0] … }` no longer refuses a concept for its ungrouped attributes. A group whose attributes carry an upper bound or a zero minimum, such as `{ [1..1] 363698007 = << 10200004 }`, now finds every concept with a group that matches, also when the concept has more such rows across its groups (#1428).
- A `constraint` filter tests a post-coordinated expression itself, as ECL defines constraints over precoordinated and postcoordinated expressions. A refined expression is below its focus concepts and their ancestors, and a refinement is counted over the attributes it states beside those of its focus concepts. So `39607008:272741003=24028007` is in `< 39607008`. It is never a child, an ancestor, a top or a bottom of a concept, because that takes a classifier, and no reference set holds it (#1431).
- A post-coordinated expression passes an `is-a` or `descendent-of` filter on `concept` when one of its focus concepts is in the selection, since the meaning of an expression is a subtype of every focus concept. So an expression `A + B` is in `concept is-a A`. Every other filter still needs all focus concepts (#1433).
- SNOMED CT `$lookup` gives every concept-valued property (`parent`, `child`, `moduleId` and the defining relationships) the concept's display as its `description`, and lists a relationship value a concept carries in more than one role group once. A display read in the default language no longer allocates a lowered copy of the language for each comparison (#1445).
- A SNOMED CT post-coordinated expression's display is the one its grammar generates, so an `extension-codes` supplement that gives the expression a display applies to it: a global one's display is the display, another one's a suggestion, and the generated display stays valid (#1462).
- A SNOMED CT `concept in` filter selects each concept it lists, as the `in` operator defines, and the members of each reference set it lists; before, a listed concept that was not a reference set was refused as unknown (#1470).
- SNOMED CT `$subsumes` answers `cannot-determine` (422) where a refined expression and the other code entail each other neither way, as the terminology ecosystem IG requires instead of `not-subsumed`; codes with no refinement of their own keep the answer the hierarchy gives, and `$closure` records no entry for such a pair (#1476).
- A SNOMED CT implicit value set that names a concept or reference set the edition does not hold, or an identifier with a wrong check digit, answers `not-found` naming the value set, as the terminology ecosystem IG requires; a text that is no identifier is still a malformed URI (#1484).
- An ECL refinement that mixes `AND` or the comma with `OR` without round
  brackets, such as `< 404684003 : 363698007 = * AND 116676008 = * OR
  42752001 = *`, is refused at the offending junction, as ECL 6.4
  Conjunction and Disjunction requires; before, the attribute-set junction
  bound first (#1489).
- An ECL match search term that holds punctuation splits into words as the
  matched text does, so `{{ M mapTarget = "J45.9" }}` selects the map rows
  with `mapTarget` `J45.9` and `"J45"` those with `J45.0`, the ECL 6.10
  Member Filters examples; before, such a term matched nothing (#1491).
- SNOMED CT `$subsumes` meets a sufficiently defined concept with its
  definition over its proximal primitive supertypes, so a concept whose
  parent is defined too is `equivalent` to its definition written out, as
  `9551004 |Hepatic amyloidosis|` is to
  `64572001:{116676008=68790008,363698007=10200004}`; before, the answer was
  `subsumed-by` (#1495).
- An expansion of SNOMED CT, LOINC, RxNorm or a classification leaves the
  concept's inactive descriptions out of its designations, and `$lookup`
  lists them marked `withdrawn`, as the terminology ecosystem IG requires of
  an inactive designation; `$validate-code` given one as the display warns
  that it is no longer a correct display and stays valid. Before, an inactive
  description came back as a plain designation (#1500).
- SNOMED CT `$lookup` types a concrete number by its attribute's MRCM range,
  as the terminology ecosystem IG requires: an `int(...)` attribute answers
  `valueInteger` and a `dec(...)` one `valueDecimal`, and with no range a
  number without a decimal point is an integer. Before, every number was a
  decimal (#1502).
- An ICD-11 postcoordination expression's display follows the spelling the request sent, in `$validate-code`, `$lookup`, value set validation and expansion. Before, two spellings of one expression shared one stored display, so a concurrent request, or a value set that enumerates the expression in another spelling, could answer with the other spelling's display. With no spelling to follow, the display renders the normal form. Code system providers gain `CodeSystemProvider::spelled_display`, which answers as `display` unless the system's display follows the spelling, and `MapSelection` and `Successor` move to `provider::concept_map` (#1505).
- SNOMED CT `$lookup` of a post-coordinated expression lists a refinement
  attribute whose value is a nested expression, with that expression's terse
  form as its `code` value (`405813007` =
  `85562004:272741003=24028007`); before, the attribute was left out (#1512).
- The `CapabilityStatement` names only the terminology ecosystem parameters the
  server implements, from one list the request path shares, so a newer
  generated operation contract cannot add a claim the server does not honour;
  an ecosystem input the contract declares and the server does not implement
  is refused with `not-supported` (#1522).
- The `CapabilityStatement` names the terminology ecosystem parts the server
  implements under a parameter the FHIR version defines itself, by their dotted
  path (`match.originMap`), and an ecosystem input part the server does not
  implement is refused with `not-supported`, the way top-level ecosystem
  parameters already are (#1542).
- Every `OperationOutcome` issue the server writes now carries a `tx-issue-type` coding in `details.coding`, as the terminology ecosystem IG requires of every issue: refusals of the server layer (a malformed or undeclared parameter, an unknown resource, a store conflict, a SMART or stack refusal, a server error) used to carry none. A refused query parameter names `http.url` in `expression`, and a refused body parameter `Parameters.parameter[i]` (#1543).
- `$lookup` of a not-selectable code returns the `notSelectable` property, `true`, whether or not the request asks for it, as the terminology ecosystem IG 1.11.0 requires; a selectable code returns it only when asked (#1548).
- `$expand` reports a concept the value set deprecates (`valueset-deprecated`, or a `deprecated` standards status on `compose.include.concept`) with the `status` property `deprecated` when the request asks for `status` or `*`, as it reports one its code system deprecates (#1549).
- The `codeableConcept` output of `CodeSystem/$validate-code` and
  `ValueSet/$validate-code` echoes the concept the request sent, its codings'
  extensions, `userSelected` and element ids included (#1557).
- A `CodeSystem` concept with a `status` property of `inactive`, or with no
  `status` property and the standards-status extension set to `withdrawn`, is
  now inactive: expansions flag it, `activeOnly` drops it and `$validate-code`
  warns about it. A stated `status` property now outranks the extension, as
  the tx-ecosystem IG's "Inactive, Deprecated and Not-Selectable Codes" says (#1566).
- A request that names no version now resolves a code system, value set or
  concept map to the latest version approved for production use: an `active`
  version is chosen over a draft or retired one, and the versions are ordered
  by the resource's `versionAlgorithm[x]` (the R5 and R6 element, or the R4
  and R4B cross-version extension), with every code of the
  `version-algorithm` code system supported. With none declared, versions
  compare by dot-separated numbers, so `2.10` follows `2.9`, and SNOMED CT
  edition version URIs choose the International Edition when it is loaded (#1567).
- The book's `$translate` page cites the tx-ecosystem IG and HL7 Terminology's
  SNOMED CT implicit concept maps for the fallback a request with no `url`
  takes, and names the part that stays FerroTERM's own choice (#1568).
- `$validate-code` on a `CodeSystem` concept that states `status = inactive`
  now returns `status = inactive` beside `inactive = true`, as the
  tx-ecosystem IG asks (§223). A concept made inactive only by
  `inactive = true` or a past `retirementDate` states no status and still
  returns none (#1576).
- A `CodeSystem` property declared under a `concept-properties` URI (`status`,
  `inactive`, `deprecated`, `deprecationDate`, `retirementDate` or
  `notSelectable`) is now read as that standard property whatever local code
  the code system gives it, and a property coded `status` or `inactive` but
  declared under another URI is no longer read as the standard one, as the
  tx-ecosystem IG's "Concept Properties" asks (#1577).
- The SNOMED CT implicit concept map code cites HL7 Terminology's
  SNOMEDCT.html, where the FHIR SNOMED CT page has moved (#1578).
- `ValueSet/$validate-code` checks the display of a coding the value set does not hold, so a wrong display adds its issue and the message names the valid display and its language. `valueset-membership-only` still leaves the display unchecked (#1582).
- `$lookup` now returns a `CodeSystem` property coded `inactive` or
  `notSelectable` but declared under a URI of its own as the system stated it.
  It is a different property from the standard one (tx-ecosystem IG, "Concept
  Properties", §74), and the derived standard property no longer replaces it (#1588).
- A `CodeSystem` whose parent property goes by a local code declared with the
  `concept-properties#parent` URI now has its hierarchy, so subsumption,
  `is-a` filters and nested expansion see it. A property coded `parent` or
  `subsumedBy` but declared under another URI no longer feeds the hierarchy
  (tx-ecosystem IG, "Concept Properties") (#1589).
- `$translate` keeps the version of the translated Coding in the `sourceConcept`
  of each match, which the tx-ecosystem IG defines as "the Coding that was
  translated" (#1592).
- `$translate` through an implicit concept map (the SNOMED CT edition and
  LOINC Extension maps, the LOINC maps) now reports the map the way the
  tx-ecosystem IG's cases do: `used-system` with the code system version
  that defines the map, `used-conceptmap` with each implicit map a match came
  from, and the map's bare URL in `originMap`. A stored `ConceptMap` keeps
  `url|version` and reports neither. The IG's `$translate` section says
  "where they disagree, the tests are right". The CapabilityStatement's claim
  of `used-system` is now true (#1594).
- A target in the code system that defines the implicit map, such as an
  International Edition concept from the edition map, no longer carries the
  `note` that its code system is not known. A primitive extension concept
  whose nearest International supertypes are top-level gets a message saying
  so (#1594).
- `$lookup` on the standalone ICF releases describes each `parent` and `child`
  property by its concept's display, the `property.description` of the R4
  `CodeSystem-lookup` (#1600).
- `$validate-code` returns no `classificationCode` for an ICD-11 expression
  written with classification codes in another order, as for one in normal
  order (#1611).
- An ICD-11 MMS or ICF `concept` filter that names a code by its full entity
  URI is refused as an invalid code, since the URI is no code in either
  system (#1614).
- `$lookup` of a code the code system does not hold answers issue type `not-found` with tx-issue-type `invalid-code`, as the terminology ecosystem's test cases fix it; it answered `code-invalid`. An unknown code on `$subsumes` and a malformed code keep `code-invalid` (#1632).
- An ICD-11 chapter, block or window is abstract (`notSelectable`), with or without a short code, as the terminology ecosystem's ICD-11 page defines a grouper; only an entity with no short code was. `$lookup` of a grouper returns `abstract` and the `notSelectable` property whether or not the request asks for it (#1638).
- `$lookup` returns the ICD-11 `source` property as a Coding in the Foundation, the entity URI as its code and the entity's title as its display, as the terminology ecosystem's ICD-11 page defines it; it returned a code (#1641).
- `$expand` states `offset` only when the request sends one, as the terminology ecosystem's test cases expect; `count` alone stated it. An expansion of all of ICD-11 MMS or ICF is marked `valueset-unclosed` with its reason, since it lists no postcoordinated expression; a filtered expansion and the Foundation stay closed (#1644).
- An `$expand` of an ICD-11 MMS or ICF subtree nests each concept's children inside it, since both are strict trees; it came back flat. The Foundation and `excludeNested` stay flat (#1646).
- `$translate` checks a target in a code system served whole whose resource holds no concepts (`not-present`, such as ICD-11, SNOMED CT and LOINC), as it did for a `complete` one: a target not in normal form also comes back as `normalized-concept`, and an invalid one adds an `error`. A fragment or an example is still not held to it (#1658).
- `$translate` looks for a map element under the code as given and then under its normal form, before the map's `unmapped` rule applies, so an element written in the normal form applies to the code in any form; a match found that way reports the normal form as `sourceConcept`. The map's own codes are not normalised (#1659).
- An ICD-11 designation names its `use` as the terminology ecosystem IG's `icd-11.md` (Display Terms) does: the title is `preferredForLanguage` (`http://terminology.hl7.org/CodeSystem/hl7TermMaintInfra`), and every other designation (`fullySpecifiedName`, `inclusion`, `indexTerm`) is a code of `http://id.who.int/icd/schema` with no display. Before, the use was a code of the code system itself, with the code repeated as its display. This holds for a `$lookup`'s designations, for those `source.details` returns under `source`, and for an expansion's (#1674).

## [0.4.9] - 2026-11-26

### Added

- `ConceptMap/$translate` checks every target code it returns against its
  code system on every version, as the terminology ecosystem IG 1.11.0 asks:
  a target code its code system does not hold keeps its match and adds one
  `error` parameter, and a match whose target code system the server does not
  know carries a `note` part saying the code has not been validated. A code
  system whose content is not complete cannot call a code invalid, so it
  triggers neither. The console shows both beside the server's message (#1308).
- Every TLS listener and outbound client prefers the hybrid key exchange
  X25519MLKEM768 (RFC 10024) and still connects to a classical-only peer,
  through `ferrohealth-server` 0.12.4 and rustls's `prefer-post-quantum`,
  which the offline build's ICD-API client now turns on as well. The
  post-quantum inventory (`docs/post-quantum.md`,
  `conformance/post-quantum.tsv`) lists every cryptographic use, CI holds
  it to the tree, and the README badge counts its safe uses (#1321).
- The server serves `NamingSystem` read and search on every version: it keeps
  the `NamingSystem` resources of each package directory beside its
  terminology (`ferroterm-build --fhir-package` imports them too), stores
  written ones with a resource database, and answers the search parameters
  `kind`, `value`, `type`, `id-type` and `status`, so a client resolves an
  OID, a URI or a local name such as an HL7 v2 assigning authority to its
  namespace. The capability statement declares the resource (#1322).

### Changed

- FerroTERM moves to `fhir-types` 0.3.0, whose `terminology` feature carries the `NamingSystem` model and the ecosystem `$translate` `error` output and `match.note` part, and `ferrobridge-term` 0.22.0, built on it (#1322).
- A request that leaves out an input the operation needs (no code system,
  no code) answers `issue.code` `invalid` with the `invalid-data`
  `tx-issue-type`, and every refusal carries its sentence once, in
  `issue.details.text`, with no copy in `issue.diagnostics`. The
  `OperationError::Required` variant of `fhir-terminology` is gone; such
  a request is `OperationError::Invalid` (#1326).

### Fixed

- `$lookup` with `property=*` returns `abstract` false and the
  `notSelectable` property for a selectable concept, and returns
  `definition` only when the request names no property, `*` or
  `definition` (#1325).
- `ValueSet/$validate-code` reports a coding with no system inside a
  CodeableConcept that matches nothing as a warning at that coding, and
  names a Coding with neither system nor code with the message id
  `Coding_has_no_system_or_code__cannot_validate` (#1327).
- An R4 and R4B value set's `compose.property`, carried in the R5
  cross-version extension
  `http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.compose.property`,
  selects the properties of its expansion as `ValueSet.compose.property`
  does on R5 (#1328).
- An R4 and R4B `$translate` with `reverse=true` reports each match as the
  map states it, the map's target in `concept` and its source in
  `sourceConcept`, as R5's `targetCode` does, and a reverse translation
  that finds nothing names the code, its system and the target system (#1329).

## [0.4.8] - 2026-11-25

FerroTERM runs behind FerroSMART, the FerroHEALTH SMART App Launch
authorization server, with an issuer table that names the issuer alone, and
reads every caller from the token's standard claims. The configuration of
`[auth]` changes shape: read **Changed** and **Removed** before you upgrade.
For the European Health Data Space, `ferroterm-build` loads the code systems
the draft EEHRxF implementing act binds and an operator-supplied MyHealth@EU
Master Value Sets Catalogue, a `ConceptMap`'s `Provenance` reads by the map's
canonical, and `/r6` serves FHIR R6 6.0.0-snapshot1. FerroTERM ships none of
the licensed releases it loads.

### Added

- `ferroterm-build --fhir-package <TGZ>` imports an operator-supplied FHIR
  NPM package, such as the MyHealth@EU Master Value Sets Catalogue, into
  `<out>/<name>-<version>/` for `terminology.code_systems`, keeping each
  `CodeSystem`, `ValueSet`, `ConceptMap` and `Provenance` with its canonical
  and version. `--fhir-package-sha256` refuses a file whose digest differs
  from the pin, and two releases load side by side and answer by
  `valueSetVersion` (#1281).
- `ferroterm-build` loads the code systems the draft EEHRxF act binds from
  the release file you download from each publisher, each served under the
  canonical URI HL7 Terminology or the published FHIR `CodeSystem` names,
  versioned from the release, through `$lookup`, `$validate-code` and
  `$expand`:
  - ORPHAcodes (`--orpha`, the Orphadata nomenclature files, one per
    language), the DICOM Controlled Terminology (`--dicom`, NEMA's `dcm.owl`,
    with the PS3.16 context group value sets expanding over the loaded DCM
    codes) and EDQM Standard Terms (`--edqm`, saved Standard Terms API
    responses) (#1282);
  - EMA SPOR master data from saved SPOR API responses (`--spor`: RMS terms
    of one list, OMS organisations, SMS substances and PMS products), and the
    SNOMED CT Global Patient Set freeset as a value set over the loaded
    edition (`--gps`) (#1282);
  - NPU (`--npu`, the IFCC code file), ICD-O-3 (`--icdo`, the WHO topography
    and morphology tables), EMDN (`--emdn`, the Commission's workbook) and
    ISCO-08 (`--isco`, the ILO structure workbook) (#1282);
  - the UDI device identifiers (UDI-DI) of one issuing entity from a device
    table you export (`--udi` with `--udi-issuer` and `--udi-version`): the
    AccessGUDID `device.txt`, or an EUDAMED or issuing entity export as a
    delimited file or workbook, served under the URI FHIR names for the
    issuer (`Device.udiCarrier.issuer`) (#1295).
- The EHDS identifier types of the EEHRxF act (Annex X: the HL7 identifier
  type with NI, HI, HIN, SS, REGPID and REGION) expand as one value set,
  `https://ferroterm.eu/fhir/ValueSet/ehds-identifier-type`, on every FHIR
  version, with FerroTERM's own code system for the four codes HL7 v2 table
  0203 lacks (#1282).
- A `ConceptMap`'s `Provenance` (who validated the map, and when) reads by
  the map's canonical: `GET {base}/Provenance?target=<url|version>` answers
  a `searchset` of every `Provenance` whose `target.reference` is that
  canonical, and `Provenance/{id}` reads one. The server keeps the
  `Provenance` resources of every package directory it loads, and a
  deployment with a resource database accepts them over the REST API like
  the terminology resources, behind the same SMART write scopes. Every
  `$translate` match names its map as `url|version`, so a receiver records
  which mapping version produced a code (draft EEHRxF implementing act
  Art 6(3)) (#1283).
- The README shows two EHDS badges, labelled self-tested: the MyHealth@EU
  MVC 10.1.0 (CI) import over a synthetic fixture, and the loaders of the
  draft EEHRxF act's Art 6 code systems that a synthetic fixture proves (16
  of 16). `scripts/checks/ehds-matrix.sh` holds each counted loader to an
  existing test, and the badge script refuses a label that claims a
  certification (#1284).

### Changed

- Breaking: FerroTERM moves to `ferrohealth-smart` 0.34, with
  `ferrohealth-session` 0.29, `ferrohealth-server` 0.12,
  `ferrohealth-telemetry` 0.5.1 and FerroUI 0.6.11, and reads every caller
  from the token's standard claims. `[auth.issuer.<name>]` trusts a SMART
  authorization server such as FerroSMART with its `issuer` alone: with no
  `audience` key the audience is the served version bases under
  `fhir.base_url`, and such an issuer opens the write routes and not the
  admin listener. A token's `typ` is `at+jwt` or `application/at+jwt`,
  `scope` is required, a token whose `sub` is its `client_id` is a backend
  service, and any other names a user by its `fhirUser`. The authorization
  server's registry decides which clients reach FerroTERM, through the `aud`
  it writes. The book gains
  [Running behind FerroSMART](https://ferroterm.eu/docs/operate/behind-ferrosmart.html)
  (#1255).
- Breaking: in the server and the sync service every issuer is a named
  table, `[auth.issuer.<name>]`, in place of the `[[auth.issuer]]` array. A
  key of a named issuer can be set as
  `FERROTERM__AUTH__ISSUER__<NAME>__<KEY>`, and the `party`, `federation`,
  `attributes` and `profile` tables sit under their issuer (#1265).
- The SMART discovery document and the capability statement name the issuer
  `ferrohealth-smart`'s shared rule describes, never the first issuer table:
  the one `[auth] described_issuer` names, which the server accepted without
  reading before, else the one SMART issuer whose metadata the server holds,
  never a `federation` issuer unnamed. Breaking: several SMART issuers and no
  `described_issuer` refuse the start, naming them and the key, and so does
  a `described_issuer` naming an unknown issuer or one without metadata
  (#1250).
- Breaking: a Basic user's scopes and roles move from `[[auth.basic.users]]`
  to the new top-level `[basic_grants]` table of the server and the sync
  service, one `[basic_grants.<user>]` table per user-id. A `scopes` or
  `roles` key under `[[auth.basic.users]]` is refused as an unknown key. A
  grant naming a user `[[auth.basic.users]]` does not list refuses the
  start, and so does a grant of a `system/` scope (#1249).
- Every `401` and `403` challenge carries the refusal's stable reason code
  as `error_description` (RFC 6750 §3), such as `expired` or
  `scope-not-granted`; the `OperationOutcome` stays the same for every
  invalid token (#1265).
- `[server] max_concurrent_requests` is always on, 256 by default, where it
  was unbounded when unset (#1249). A request past it waits up to
  `server.admission_wait` (100 ms by default) in a queue of at most
  `server.max_waiting_requests` places (256 by default) before it is
  answered `503`, and the server's metrics count the waits and the refusals
  (#1265).
- `[server] request_decompression`, off by default, decodes a request body
  sent in gzip or Brotli, with `server.body_limit` holding the decoded bytes
  as well (FerroHEALTH/FerroSYS#408) (#1268).
- `/r6` serves FHIR R6 6.0.0-snapshot1 in place of 6.0.0-ballot5: its
  `CapabilityStatement` and `TerminologyCapabilities` state that
  `fhirVersion`, and the R6 core terminology is regenerated from
  `hl7.fhir.r6.core` 6.0.0-snapshot1. The surface stays ballot-tracking and
  says so (#1301).
- A value set whose include pins a version of a code system the server does
  not hold answers with that system and version named ("A definition for
  CodeSystem … version … could not be found"), so the operator sees which
  release to load (#1281).
- FerroTERM moves to `fhir-types` 0.2.0, whose `terminology` feature carries
  the `Provenance` model and whose `r6` model is 6.0.0-snapshot1, and to
  `ferrobridge-term` 0.19.0, built on it (#1283, #1301).

### Removed

- The issuer keys `kind` (other than `federation`), `profile = "…"` (the
  preset name), `profile_file` and `scopeless_subjects`, the `[auth.idp]`
  table, the `persons`, `patients` and `machines` kinds and the profile keys
  that listed clients or described a vendor's tokens (`first_party_clients`,
  `delegates`, `audience_delegates`, `issuer_client_is_person`,
  `act_represents_patient`, `app_only`, `client_claims` and the rest). A
  configuration that sets one is refused as an unknown key: drop `kind` and
  `preset` from a SMART issuer's table and register its clients at the
  authorization server (#1255).

### Fixed

- `ferroterm config check` and every error that names an issuer render an
  issuer identifier written with userinfo (`https://user:password@…`) as
  `https://***@…`, in every table that names an issuer and in the refusal of
  a role issuer (`ConfigError::RoleIssuer`) (#1235, #1240).
- The server, the sync worker and the operator console move to
  `ferrohealth-telemetry` 0.5, whose subscriber installs its own bridge from
  the `log` crate in place of `tracing-log`'s `LogTracer`. Under a console
  filter that lets a target through above its default level, such as
  `info,ferrohealth_smart=debug`, a dependency's `log::log_enabled!` check no
  longer drops the next event on its thread, which lost the request line of
  a request that ran such a check (FerroHEALTH/FerroSYS#388) (#1246).
- A `tx-resource` supplement for a code system version the request does not
  hold no longer refuses the request with `404`: it applies to nothing, as
  the terminology ecosystem IG says a supplement applies only to the version
  it names, and a request that requires it with `useSupplement` is refused
  as naming a missing supplement (#1287).
- A value set whose compose, include, exclude, concept or filter carries a
  modifier extension refuses expansion and validation with `422`,
  `business-rule` and the `vs-invalid` classification, naming the extension
  and the element, where the server ignored the extension and processed the
  element (FHIR Extensibility, modifierExtension) (#1288).
- `ValueSet/$validate-code` with `inferSystem` refuses with `404` naming the
  code system when the value set includes a code system the server does not
  hold that may contain the code, where it inferred the system from the
  other includes (#1289).
- A value set filter on a property that a supplement in use gives selects
  the codes the supplement gives that value, alone or beside filters on the
  code system's own properties, in `$expand` and `$validate-code`, where it
  answered `422`. Of two versions of one supplement in scope, only the one a
  request names by version applies, else the latest, and `used-supplement`
  reports that one (#1290).
- The `$expand` text filter searches one language: the first language the
  request asks for that the code system has, else the code system's own,
  over the designations of supplements in use as well. A request that names
  no language no longer matches designations in other languages (#1291).

### Security

Shipped with functional changes because: only the newest release is supported (`SECURITY.md`), so a security-only patch published beside this release would be out of support the moment this release lands; the fix is a lockfile move with no behaviour change of its own.

- The server takes `url` 2.5.9 in place of 2.5.8 (RUSTSEC-2026-0592,
  GHSA-hrj5-67jp-wqp9): every earlier `url` lets `Url::origin()` recurse
  without a bound on a nested `blob:` URL, so a crafted URL overflows the
  stack (#1270).
- The operator console takes `cookie` 0.18.3 in place of 0.18.2
  (RUSTSEC-2026-0594, GHSA-8wcq-xq25-7fhm): in 0.14.0 up to 0.18.2 a private
  cookie added in more than one process after a `fork()` could reuse an
  AES-GCM nonce. The console does not fork, so no shipped build met the
  conditions; the upgrade closes the advisory (#1275).

## [0.4.7] - 2026-11-11

### Changed

- ferroterm.eu takes the FerroHEALTH family layout: the hero badge is
  rendered from the workspace version at assembly, every page's stylesheet
  link carries a content hash, the console section shows the console as its
  own image with its screenshot, the book opens in its teal light and navy
  themes with its parts in the order Evaluate, Integrate, Operate,
  Contribute and a Changelog page, and the README quick start is the
  anchored steps of `scripts/quickstart/tour.sh`, which a new CI job runs
  against the published image
  ([#1226](https://github.com/FerroHEALTH/FerroTERM/issues/1226)).
- The quick start downloads the release's self-contained `compose.yaml`,
  now attached with its `.sha256sum`, and starts it with an empty index
  directory in place of a `docker run` of the image. CI runs the README's
  quick start over the repository's `compose.yaml`, the file each release
  attaches, and refuses a host path it would read from the repository
  ([#1228](https://github.com/FerroHEALTH/FerroTERM/issues/1228)).

### Fixed

- `ferroterm config check` no longer prints the password of an
  `[[auth.issuer]]` issuer written with userinfo (`https://user:password@…`):
  it renders as `https://***@…`. The server moves to `ferrohealth-smart`
  0.18, which holds every configured issuer identifier as a `SecretUrl`,
  with `ferrohealth-session` 0.12 and `ferrobridge-term` 0.5, the releases
  on the same line (#1230).
- `ferroterm-console config check` and every other rendering of the console's configuration
  show an `[oidc]` issuer, `redirect_uri` or `post_logout_redirect_uri`
  written with userinfo as `https://***@…`, never its password. The console
  moves to `ferrohealth-session` 0.13, which holds the three URLs as
  `SecretUrl` (#1232).

## [0.4.6] - 2026-11-10

### Removed

- The named refusals of the configuration keys 0.4.5 retired. The console's
  `[ferroterm] base_url`, `timeout`, `sync_url` and `admin_url`, the sync
  service's `server_admin_url`, `[server_admin_credentials]`,
  `fhir_base_url`, `webhook_url` and `[nts] client_id`, `client_secret` and
  `client_secret_file`, and `base_url` and `issuer` in a `[[source]]` block's
  `config` are now unknown keys, which the strict load refuses like any other
  key it does not read. A deployment that moved to the endpoint tables in
  0.4.5 changes nothing (#1202).

## [0.4.5] - 2026-11-10

### Changed

- Every outbound call of the console and the synchronisation service goes
  through the family endpoint table of ferrohealth-smart: `url`,
  `timeout`, `connect_timeout`, `retry`, `tls` and, for the sync service,
  `credentials`. The client follows no redirect, and a call that did not
  connect, timed out or met a `5xx` is tried again as `retry` allows; the
  console sends a create once. In 0.4.5 alone each earlier key refuses the
  start naming its replacement. Upgrade step for the console: write
  `[ferroterm.server] url` and `timeout` for `[ferroterm] base_url` and
  `timeout`, `[ferroterm.sync] url` for `sync_url` and `[ferroterm.admin]
  url` for `admin_url` (`FERROTERM_CONSOLE__FERROTERM__SERVER__URL` and so
  on); `public_url` stays, and an endpoint table takes no `credentials`.
  Upgrade step for the sync service: write `[server_admin] url` for
  `server_admin_url`, `[server_admin.credentials.oauth]` for
  `[server_admin_credentials.oauth]`, `[fhir] url` for `fhir_base_url` and
  `[webhook] url` for `webhook_url` (`FERROTERM_SYNC__SERVER_ADMIN__URL` and
  so on). A `[fhir]` URL whose last segment names no served release now
  refuses the start, and the revalidation sends `$validate-code` and
  `$expand` as `POST` (#1196).
- The server, the synchronisation service and the console take the family
  rounds of 2026-11-09 and 2026-11-10: ferrohealth-config 0.4.1,
  ferrohealth-telemetry 0.4, ferrohealth-server 0.8.1,
  ferrohealth-usage-report 0.4, ferrohealth-smart 0.17.0,
  ferrohealth-session 0.11.0, ferrobridge-term 0.4.0 and fhir-types
  0.1.130, with the performance gate on ferrohealth-perf 0.8 (#1196).
- A `patients` issuer may set `act_represents_patient = true` on its
  `[[auth.issuer]]` table (ferrohealth-smart 0.14): a patient's token that
  carries an RFC 8693 `act` claim is then the patient's representative.
  Without the key such a token is refused `401` as no caller of the issuer,
  and on another kind of issuer the key refuses the start. A terminology
  resource sits in no patient's compartment, so the representative, like the
  patient, is refused every write with `403`. Upgrade step: set
  `act_represents_patient = true` on a `patients` issuer whose tokens name
  the person acting for the patient in `act` (#1197).
- The server and the synchronisation service exit with code 78
  (`EX_CONFIG`, `sysexits(3)`) on a configuration they refuse, as the
  console already did, so an orchestrator tells a bad configuration from a
  failure to serve. `healthcheck` on a configuration that does not load
  writes `<binary>: not up: <reason>` and exits 1. All three binaries run
  through the family run path of ferrohealth-server 0.8.1: one
  `<binary>: cannot start: <reason>` line with every cause on a refusal,
  `config check` printing the running tree with every secret redacted, and
  the telemetry started and flushed by the family. Upgrade step: a
  supervisor or script that matched exit code 1 for a refused configuration
  matches 78 (#1198).
- The synchronisation service calls the Nationale Terminologie Server
  through the family outbound client of ferrohealth-smart 0.17, built
  from `[nts]`, which is now the family endpoint table: `url`, `timeout`
  (`"1h"`, since a download of a whole edition is one call),
  `connect_timeout` (`"30s"`), `retry`, `tls` and the client credentials
  grant under `[nts.credentials.oauth]`, whose `issuer`, `client_auth =
  "client_secret_post"` and `refresh_margin = "1m"` default to the
  service's realm. A listing, a page of the FHIR API or a download that did
  not connect, timed out or met a `5xx` is tried again as `retry` allows.
  In 0.4.5 alone each earlier key refuses the start naming its
  replacement. Upgrade step: write `[nts.credentials.oauth] client_id`,
  `client_secret` and `client_secret_file` for `[nts] client_id`,
  `client_secret` and `client_secret_file`
  (`FERROTERM_SYNC__NTS__CREDENTIALS__OAUTH__CLIENT_ID` and so on), and
  `[nts] url` and `[nts.credentials.oauth] issuer` for a `[[source]]`
  block's `base_url` and `issuer` (#1203).
- A key an endpoint table leaves out keeps the product's default for it.
  The synchronisation service's `[server_admin]` keeps `timeout = "30min"`
  and one try when the file writes only its `url`, and the console's
  `[ferroterm.server]` keeps `timeout = "30s"`; `[fhir]`, `[webhook]`,
  `[ferroterm.sync]` and `[ferroterm.admin]` take the family's defaults.
  Upgrade step: none (#1206).
- The published crates (`rf2`, `concept-graph`, `sct-ecl`,
  `fhir-terminology` and the rest of the line) follow The Cargo Book's
  SemVer rules, judged by cargo-semver-checks 0.51.0 on every pull request
  and merge-queue entry that moves the line and again in the release plan
  against crates.io: a compatible change moves the patch, and a breaking
  change, a public dependency moved to another compatibility line included,
  moves the minor at patch 0, so a caret requirement such as `rf2 = "0.1"`
  never takes a break. Upgrade step: none (#1208).
- A TLS refusal of an outbound endpoint table names the key under its own
  `tls` table, `server_admin.tls.trust_roots_file` where 0.4.4 named
  `server_admin.trust_roots_file` (ferrohealth-smart 0.17). Every OAuth and
  OpenID Connect endpoint URL a table names, such as the console's
  `[oidc] token_endpoint` and the sync service's
  `[server_admin.credentials.oauth] token_endpoint`, renders with any
  userinfo and query masked in `config check` and the logs. Upgrade step:
  none (#1215).

### Removed

- The console no longer names `[ferroterm] timeout_ms` when it refuses the
  key: the 0.4.4 refusal is gone, and the key is now an unknown key that the
  strict load refuses like any other. Upgrade step: write `[ferroterm]
  timeout` as a duration such as `"30s"` (#1184).
- The named refusals of the keys 0.4.4 retired in the family crates are
  gone, so each is now an unknown key that the strict load refuses: the
  `[server]` keys that named their unit (`request_timeout_ms`,
  `body_limit_bytes` and the rest), the `[auth]` and issuer keys that named
  theirs (`clock_skew_seconds`, `timeout_ms` and the rest), `auth.ca_file`,
  the console's `[session]` and `[oidc]` keys that named their unit,
  `oidc.ca_file`, and `telemetry.otlp.trust_roots_file` and
  `client_identity_file`. The earlier `[auth]` shape, a flat
  `issuer = "…"` or an issuer setting on `[auth]` itself, is refused the
  same way. Upgrade step: none for a configuration that started on 0.4.4 (#1196).

## [0.4.4] - 2026-11-09

### Changed

- `SECURITY.md` and the post-market record name `security@cadasto.com` as
  the email route for a vulnerability report, in place of
  `info@cadasto.com`, which stays the address for licensing and other
  business questions (#1175).
- The server, the synchronisation service and the console read every span of
  time as a duration and every amount of data as a size (ferrohealth-config
  0.3): a whole number and a UCUM unit (`"500ms"`, `"30s"`, `"10min"`,
  `"12h"`, `"7d"`) or an IEC binary unit (`"1MiB"`). A key that holds one no
  longer names its unit, and in 0.4.4 alone the old key refuses the start,
  all of them at once, each naming its replacement. Upgrade step: in `[server]`, write
  `request_timeout`, `header_read_timeout`, `idle_timeout`, `body_limit`,
  `drain_delay`, `shutdown_timeout`, `retry_after`, `compression_min_size`
  and `[server.tls] reload_interval` for the keys ending in `_ms`, `_s` or
  `_bytes`; on each `[[auth.issuer]]`, `clock_skew`, `jwks_max_age`,
  `jwks_refresh_interval`, `timeout` and `introspection.cache_max_age`; in
  `[auth.basic]`, `cache_ttl`; on `[server_admin_credentials.oauth]`,
  `refresh_margin` and `timeout`; in the console, `[ferroterm] timeout`,
  `[oidc] timeout` and `[session] sign_in_timeout`, `idle_timeout` and
  `absolute_timeout`. The `FERROTERM__…`, `FERROTERM_SYNC__…` and
  `FERROTERM_CONSOLE__…` variables follow the keys (#1182).
- `[schedule] every` of the synchronisation service is a duration of the
  same form, so `"24h"` and `"90min"` read as before, while the ISO 8601
  `"PT24H"`, a compound such as `"1h 30m"` and `m` for minutes refuse the
  start. Upgrade step: write one whole number and one unit, `min` for
  minutes (#1182).
- Every outbound TLS table takes the same keys (`trust_roots_file`,
  `client_identity_file` or `client_identity`, `min_version`), read once at
  start through ferrohealth-server: `[auth.tls]` replaces `auth.ca_file`,
  `[telemetry.otlp.tls]` replaces `telemetry.otlp.trust_roots_file` and
  `client_identity_file`, a client credentials grant's `tls` table replaces
  its `ca_file`, `client_certificate_file` and `client_key_file`, and the
  console's `[oidc.tls]` replaces `oidc.ca_file` and `[oidc.tls]
  client_certificate`, `client_key` and `client_key_file`. In 0.4.4 alone,
  each old key refuses the start naming its replacement. Upgrade step: move each file
  under the table's `tls` key, and join a separate certificate and key into
  one PEM for `client_identity_file` (#1182).

### Security

Shipped with functional changes because: the fixes arrive in ferrohealth-smart 0.13, whose line FerroTERM takes at 0.14 together with the configuration types that release requires, so the advisories and the key changes cannot ship apart.

- ferrohealth-smart moves from 0.10.1 to 0.14.0. A token, a key set, a token
  endpoint answer or an introspection or metadata body the server, the
  synchronisation service or the console refused could reach their log
  through the error that refused it: the JSON reader's error quoted the
  value it stopped at (GHSA-mhv7-3975-6xq3, fixed in 0.13.0), and a refused
  key set, introspection or metadata answer kept its body up to 1 MiB in an
  error whose `Debug` printed it (GHSA-5qm7-v4fw-p2v9, fixed in 0.13.1).
  Affected: every FerroTERM release up to 0.4.2 (CWE-532, CWE-209) (#1182).

## [0.4.3] - 2026-11-09

### Changed

- The console's `$lookup`, `$validate-code`, `$subsumes`, `$translate` and
  `$expand` requests and readings, and the sync service's revalidation, now
  go through FerroBRIDGE's `ferrobridge-term` client, which writes each
  input under the name the serving release's `OperationDefinition` gives it,
  in the order it declares them. The address the console shows for a run
  lists its parameters in that order, and an answer that leaves out a
  required output (`result`, `outcome`, or a `$lookup` `name` or `display`)
  is shown as an answer that did not read. The sync service takes the FHIR
  release it writes in from the last segment of `fhir_base_url` (`r4`,
  `r4b`, `r5` or `r6`), and reports the revalidation as not run when that
  segment names none (#1164).
- The NTS add-on obtains its token through `ferrohealth-smart`'s client credentials `TokenSource`, which reads the token endpoint from the realm's OpenID Connect Discovery metadata, caches the token and renews it a minute before it expires. A `[[source]]` block of the add-on takes `issuer`, which defaults to `https://terminologieserver.nl/authorisation/auth/realms/nictiz`, in place of reading `<base>/fhir/.well-known/smart-configuration`. `nts.client_id` has no default any more (#1165).
- The server, the sync service, the console and the add-ons move to `ferrohealth-smart` 0.10.1, `ferrohealth-session` 0.4.0 and `ferrohealth-config` 0.2.10. An array of tables in the configuration, such as `[[auth.issuer]]`, can now be set from the environment by element index (`FERROTERM__AUTH__ISSUER__0__URL`) or with `--set auth.issuer.0.url=…`, so a deployment configured only through the environment can declare its issuers; an index with a leading zero or one that skips an element is refused at load (#1166).
- The published crates move to 0.1.146 and require `fhir-types` with the `r4`, `r4b`, `r5`, `r6` and `terminology` features and no default features, so they no longer pull in the STU3 model. A crate consumer that read `fhir_types::stu3` through them names the `stu3` feature on its own `fhir-types` requirement. The server requires `ferrobridge-term` 0.1.148 with the same four FHIR releases (#1170).

### Removed

- The NTS add-on no longer logs in with the resource owner password grant or a refresh token, and the sync service's `[nts]` section no longer takes `username`, `password` or `password_file`; each is refused at load. RFC 9700 §2.4 says the password grant MUST NOT be used, and the NTS realm publishes the client credentials grant. Set `nts.client_id` and `nts.client_secret` (or `nts.client_secret_file`) to a confidential client Nictiz issues (#1165).

### Fixed

- `ferroterm-sync` refuses to start with a `schedule.every` interval of zero
  or less and names the key and the value. It used to accept one and start
  each run the moment the last one ended, writing a run record each time (#1152).

## [0.4.2] - 2026-11-06

### Changed

- The server, the synchronisation service and the console take
  `ferrohealth-smart` 0.9.0 and `ferrohealth-session` 0.3.0. Every issuer of
  `[auth]` is an `[[auth.issuer]]` table of its own, with a required `kind`
  (`machines` for backend services, `persons` for people signing in to an
  app such as the console, which the table lists in `first_party_clients`),
  an optional `profile` (`rfc9068` by default, or `keycloak`, `entra`,
  `okta`) and the issuer's `audience`, `algorithms`, `mode`,
  `[auth.issuer.introspection]`, `role_claims` and key set settings. Every
  token is classified by its issuer's kind, and one that matches no caller of
  that kind answers `401`. Upgrade step: move `issuer`, `audience` and every
  other issuer setting from `[auth]` onto an `[[auth.issuer]]` table with its
  `kind`, in the configuration file, since a table cannot be a variable;
  write each `scopeless_subjects` entry as `{ issuer = "…", sub = "…" }`. The
  old shape refuses the start, naming the key and the table it moves to, and
  an issuer without `kind` refuses it naming `auth.issuer.kind` (#1140).
- A `[[auth.basic.users]]` entry is a person, on the server and on the
  synchronisation service's admin listener: a user granted a `system/` scope
  refuses the start, naming the user, and a machine calls with a client
  credentials token (RFC 6749 §4.4) of a `machines` or `persons` issuer.
  Upgrade step: give each machine that used Basic a client at the
  authorization server, and keep Basic for people (#1140).
- `compose.sync.yaml` mounts the server's configuration file
  (`FERROTERM_SERVER_CONFIG`, `./ferroterm.toml` by default), which holds its
  `[[auth.issuer]]` table or `[auth] enabled = false`, and no longer passes
  `FERROTERM__AUTH__ISSUER` and `FERROTERM__AUTH__AUDIENCE` through (#1140).
- The crate line moves to 0.1.144, and two published crates move public
  items into child modules of the module that held them. In
  `fhir-terminology`, `ProviderError`, `InvalidValue` and
  `MalformedValueSet` move to `provider::error`, `operations::Sources` to
  `operations::sources`, and `snomed::Footprint` to `snomed::edition`. In
  `rf2`, `refset::RefsetKind` moves to `refset::kind`, and the function
  `refset::kind` is now `refset::kind::read`. Upgrade step: import each item
  from its new path. No answer on the wire changes (#1147).

### Removed

- The HTTP Basic form of the synchronisation service's
  `[server_admin_credentials]` (`user`, `password`, `password_file`): the
  reload is a machine's call, and the server admits a Basic user as a person
  only. Upgrade step: create a client for the service at the authorization
  server the server trusts and name it under
  `[server_admin_credentials.oauth]` (`issuer` or `token_endpoint`,
  `client_id`, `client_secret_file`, `scope = "__ferroterm.admin"`); a file
  that still sets the Basic keys fails to load, naming `oauth` (#1140).
- The flat `[auth] issuer = "…"` key, `[auth] token_profile`, the
  section-level issuer settings, and with them the variables
  `FERROTERM__AUTH__ISSUER`, `FERROTERM__AUTH__AUDIENCE` and
  `FERROTERM__AUTH__TOKEN_PROFILE`. Upgrade step: see the `[[auth.issuer]]`
  table under Changed; an issuer that mints plain JWTs takes
  `token_types = ["JWT"]` on its table (#1140).

### Security

Shipped with functional changes because: the ferrohealth-smart 0.9.0 move replaces the per-issuer form that the 0.8.9 fix introduced, so a security-only release would teach deployments a configuration that the next release removes.

- `[auth] scopeless_subjects` and `role_claims` hold per issuer
  (GHSA-pfgx-xq28-2629, CWE-863, CWE-639). Before, beside several
  `[[auth.issuer]]` entries both lists applied to every trusted issuer's
  tokens: a token from any of them whose `sub` was listed was granted every
  write without a scope. Through `ferrohealth-smart` 0.9.0 a
  `scopeless_subjects` entry is a table `{ issuer = "…", sub = "…" }` that
  admits a `System` caller of that issuer alone, an entry naming an issuer
  the section does not trust refuses the start, and `role_claims` is a key of
  each `[[auth.issuer]]` table, read from that issuer's tokens only. Upgrade
  step: write each `scopeless_subjects` entry as `{ issuer, sub }`, and set
  `role_claims` on the issuer tables that need other claims than the default
  (the server grants nothing by role) (#1138).
- A Basic user is refused a `system/` scope by `ferrohealth-smart` 0.9.1
  (GHSA-jhg2-jwjp-hq74, CWE-269, CWE-863). An `[[auth.basic.users]]` entry
  granted one fails to load in the server and in the sync service, naming
  the user and the scope, and a Basic caller is never handed a `system/`
  scope, the reach of a backend service. FerroTERM refused such a user at
  start with its own check before, which is removed now that the crate
  holds the rule. Upgrade step: none for a configuration that starts today (#1145).

## [0.4.1] - 2026-11-04

### Changed

- The server, the sync service and the console run on the newest
  FerroHEALTH family releases: `ferrohealth-config` 0.2.8, which masks a
  refused configuration value of any type in its message,
  `ferrohealth-server` 0.4.3, `ferrohealth-telemetry` 0.2.4, whose panic
  line names the request id and whose exported request span is named
  `{method} {route}`, `ferrohealth-session` 0.2.2, `ferrohealth-smart`
  0.8.8 and FerroUI 0.6.6 (#1120).
- The console's **Sign out** takes you to the provider's end-session
  endpoint only when the session holds an ID Token (OpenID Connect
  RP-Initiated Logout 1.0 §2), as `ferrohealth-session` 0.2.1 does; a
  sign-out with no such session lands on the signed-out page (#1120).
- The concept graph and the designation index are built on `roaring`
  0.12.0, which writes the portable Roaring format faster on little-endian
  machines. The bytes are the same, so an index built before this release
  is read unchanged (#1128).

## [0.4.0] - 2026-11-04

### Added

- `$expand` echoes the extensions the terminology ecosystem guide lists on
  each `expansion.contains` entry, where the code system or the value set
  states them on the concept: `valueset-label` (from `valueset-label`, else
  `codesystem-label`), `valueset-conceptOrder` (likewise from
  `codesystem-conceptOrder`) and `rendering-style` on the entry, and
  `rendering-xhtml` on its `display`. A value set's own statement wins over
  its code system's. `valueset-concept-definition` is echoed when the
  request asks for the `definition` property. `itemWeight` and
  `valueset-deprecated` are not echoed, because their published contexts
  (`Coding`, `ValueSet.compose.include.concept`) admit no expansion
  element. The crate line moves to 0.1.142 (#1106).
- An inactive designation in an expansion, one whose
  `structuredefinition-standards-status` is `withdrawn` or `deprecated`,
  carries the SNOMED CT use code `900000000000546006` (Inactive value), as
  the terminology ecosystem guide asks. That extension's context does not
  admit `contains.designation`. A designation that already states a use
  cannot carry both, so it is left out of the expansion (#1106).

## [0.3.3] - 2026-11-04

### Added

- `$expand` on the R5 and R6 surfaces returns the properties a value set's
  `compose.property` names (`*` for every one) when the request names none (#1064).
- The console's keyboard shortcuts are back on FerroUI 0.6.2's `keys`
  module: `g` then a letter opens a screen of the navigation, `Ctrl Enter`
  runs an operation or the composer's preview from inside a field, and
  `Ctrl S` saves an editor. The legend and `/shortcuts` list all three
  groups; with scripts off every action keeps its button (#945).
- ECL 2.3 (released 2026-03-31): `^R X` is the reference sets with an
  active member whose referenced component is in `X`, and member filters
  after it choose the members that count (`^R 73211009 {{ M mapTarget =
  "C01" }}`). The `active` filter of a description, concept or member
  filter takes `*` for either status: `{{ D active = * }}` matches active
  and inactive descriptions, and `active != *` matches nothing. A member
  filter `active = *` is refused like `active = 0`, because the served
  reference set tables hold active members only. The crate line moves to
  0.1.124 (#965).

### Changed

- The console signs operators in and keeps their sessions through
  `ferrohealth-session` 0.1.0, the FerroHEALTH consoles' shared sign-in, in
  place of its own code. The sign-in routes move: `GET /auth/login?back=` is
  `GET /login?return=`, `POST /auth/sign-out` is `POST /logout`, and the
  session watch `/auth/session` is `/session`; the sign-in page stays at
  `/auth/sign-in` and the redirect URI registered at the provider stays
  `/auth/callback`. `[oidc]` may leave out `authorization_endpoint`,
  `token_endpoint`, `jwks_uri`, `end_session_endpoint` and
  `revocation_endpoint`, which the console then reads from the provider's
  metadata when it starts (`config check` reads none and works offline), and
  gains `ca_file` and `timeout_s`; `[session]` gains `store` (`memory`, the
  default, or `sealed` with `key` or `key_file`). `session.absolute_timeout_s`
  below `session.idle_timeout_s` is now refused. A sign-out on a console
  with no `[oidc]` ends the local session and lands on the signed-out page,
  where it answered `503`, since no provider session exists to end.
  Upgrade: change any link or bookmark to the old sign-in, sign-out or
  session paths; the configuration keys a deployment already sets keep
  their meaning (#1005).
- The console's concept map editor refuses to save a map whose source or
  target scope names a code system the map's groups map between. FHIR
  defines both scopes as value sets (`ConceptMap.source[x]` and
  `target[x]` in R4 and R4B, `sourceScope[x]` and `targetScope[x]` in R5),
  and `$translate` cannot read such a map's scope (#1010).
- The console reads each root's `CapabilityStatement` and
  `TerminologyCapabilities` through `fhir-types`, decoding at the release of
  the root that served it. A document that lacks a required element, or
  carries a member its release does not define, draws the screen's error
  state, which names the release, the resource and the element path, where
  the console used to draw whatever it could read (#1027).
- The console reads the code system screens and the listings' narrowed
  `_elements` search through `fhir-types`, decoding at the release of the
  root that served each. A code system or a listing that lacks a required
  element, or carries a member its release does not define, draws the
  screen's error state, which names the release, the resource and the
  element path, where the code system screen, the code system listing and
  the dashboard used to draw what they could read (#1028).
- The console reads value sets, their searches, `$expand` answers and the
  value set the composer opens through `fhir-types`, decoding at the
  release of the root that served each. An answer that lacks a required
  element, or carries a member its release does not define, draws the
  screen's error state, which names the release, the resource and the
  element path, where the console used to draw whatever it could read. The
  composer no longer opens an unreadable value set as an empty one (#1029).
- The console reads concept maps, their searches and `$translate` answers
  through `fhir-types`, decoding at the release of the root that served
  each. A map that lacks a required element, or names its scope in another
  release's element, draws the screen's error state, which names the
  release, the resource and the element path, where the console used to
  draw whatever it could read (#1030).
- The console reads `$lookup`, `$validate-code` and `$subsumes` answers,
  and the `OperationOutcome` a refusal carries, through `fhir-types`,
  decoding at the release of the root that served each, and writes the
  concept browser's inline `$expand` through the same release. An answer
  that lacks a required element, or carries a member its release does not
  define, draws the screen's error state, which names the release, the
  resource and the element path. A refusal whose `OperationOutcome` does
  not decode at its release shows the status and the body the server sent (#1031).
- The console's editors and history read and write through `fhir-types`, at
  the release of the root that serves each: the code system editor, the
  concept map editor and the value set composer open the stored resource
  decoded at its release and save it written over that resource, the
  composer's preview posts its `Parameters` through the same release, and
  the history screen, the dashboard's recent writes and the answer to a
  write decode the `Bundle` and the resource at it. A stored resource or a
  history that does not decode draws the screen's error state, which names
  the release, the resource and the element path (#1032).
- The console takes `ferrohealth-session` 0.1.1. The crate now refuses an
  `[oidc]` a console cannot sign in with safely (a provider URL that is
  not `https` off loopback, a redirect URI with a fragment, `scopes`
  without `openid` or with `offline_access`), so the console's own checks
  are gone. A `post_logout_redirect_uri` without an `end_session_endpoint`
  is no longer refused. The session watch again answers a session that is
  gone with an RFC 9457 problem whose detail says to sign in again, and a
  sign-in never returns to a page under the sign-in page (#1041).
- `$lookup` leaves out a requested `property` that neither the FHIR
  specification nor the code system defines, with no issue, where it
  answered 400 `invalid`. A property the code system defines and the server
  does not generate still answers `not-supported` (#1062).
- `ValueSet/$validate-code` refuses a bare `code` with no `system` and no
  `inferSystem` as a request error, as the operation requires; it inferred
  the system from a value set with one system (#1063).
- `$validate-code` answers `result` false with an `invalid-data` warning at
  the coding for a `Coding` or `CodeableConcept` that states no code, or,
  on `CodeSystem/$validate-code` with no `url`, no system, where it answered
  400. The warning for a coding with no system now names the coding itself
  (`Coding`, `CodeableConcept.coding[0]`) rather than its `system` (#1063).
- `$validate-code` names the code system version in the case-difference
  message, and a coding that names a version of a code system the server
  serves no version of gets an `UNKNOWN_CODESYSTEM_VERSION_NONE` issue that
  names the version asked for (#1065).
- `[server] idle_timeout_ms` (default `120000`) closes a kept-alive HTTP/1.1
  connection that sends no next request within that time, with a clean end
  of stream. `[server] header_read_timeout_ms` now counts from the first byte
  of each request head; it used to count from the previous response, so it
  also closed an idle connection after 30 s, sometimes while a client was
  sending its next request into it. A deployment that relied on the 30 s
  idle close sets `idle_timeout_ms` (#940).
- FerroTERM runs on `ferrohealth-server` 0.4.1, which keeps a product's own
  fallback and the layers around it when the stack merges its routes
  (FerroHEALTH/FerroSYS#199). FerroTERM was not exposed to the regression
  0.4.1 fixes: the FHIR listener, the admin listener and the `ferroterm-sync`
  admin listener each declare their own fallback inside their layers, so a
  path no route matches was already answered there, and on the admin listener
  an anonymous request to such a path is refused with `401` before and after (#942).
- The console moves to FerroUI 0.6 and draws every page on its own server:
  there is no WebAssembly and no Leptos in it any more, every page works with
  scripts turned off, and a link or a form loads the next page whole. Its
  Content-Security-Policy is `script-src 'self'; style-src 'self'` with no
  nonce and no `'wasm-unsafe-eval'`, and FerroUI's stylesheet, script modules
  and brand files are served by the console binary under
  `/ferrohealth-ui/0.6.0/`, cached as immutable. A reverse proxy that
  forwarded the old `/pkg/`, `/ferrohealth-ui.css` and `/theme.css` paths
  can drop them (#944).
- The console's own keyboard shortcuts (the `g` pairs that open a screen,
  `Ctrl Enter` to run an operation, `Ctrl S` to save an editor) are gone
  until FerroUI offers them as a module (#945); `/`, `?`, Escape and the
  concept tree's keys work as before, and every action keeps its button. The
  typed preferences (default FHIR version, display language, page size) are
  plain forms that save with their own button (#946) (#944).
- The display language and the page size in Your preferences are FerroUI
  0.6.2's typed preferences: each saves when you press Enter or leave the
  field changed, keeps the focus once saved, and is held in the browser to
  what the console keeps (a language tag of at most 64 characters, a page
  of 1 to 1000 rows). With scripts off, each still saves with its own
  button (#946).
- The FerroTERM Console moves to FerroUI 0.6.2 and `ferrohealth-server`
  0.4.2. A select in a dense options row and a long identifier or link in
  a stacked table no longer scroll the page sideways at 320 px, and the
  code editor keeps its typing speed as a JSON or XML document grows. The
  console's Content-Security-Policy is unchanged (`script-src 'self';
  style-src 'self'`, no nonce) and now comes from the family's
  server-rendered console headers, and FerroUI's script modules are served
  under `/ferrohealth-ui/0.6.2/` (#952).
- The console draws with FerroUI 0.6.5 (`ferrohealth-ui`), whose mapping
  rows wrap a relationship's words inside their cell, so a concept map's
  Mappings tab no longer reaches past a 320 px screen (WCAG 2.2 SC 1.4.10),
  and whose search submit no longer clips its word on a narrow top bar. A
  history comparison's key column is headed Path (#963).
- The ISO 3166 code system reads its English names from the Unicode CLDR
  49.0.0 release, pinned in `docs/VERSIONS.md` instead of a commit on `main`,
  and its version is `49`. Three displays change: `HM` is "Heard Island &
  McDonald Islands", `SH` is "St. Helena, Ascension & Tristan da Cunha" and
  `TF` is "French Southern and Antarctic Lands", for their alpha-3 and
  numeric forms too. The crate line moves to 0.1.123 (#965).
- A string value in an ECL refinement is an ECL 2.3 concrete string: it
  matches the attribute's value exactly and with its case, where it was
  read as word prefixes before (`3460481009 |Has product name| = "PANADOL"`
  no longer matches `PANADOL EXTRA`). The search term forms `wild:"..."` and
  `match:"..."` stay in the description `term` filter and in member field
  filters, and in a refinement they are now a syntax error (#965).
- The BCP 47 and BCP 13 code systems read the IANA registries as of
  2026-11-02: the Language Subtag Registry of File-Date 2026-09-17, which adds
  the description `Naoero` to region `NR`, and the media type registry, which
  adds 37 registrations (27 under `application/`, 5 under `text/`, 4 under
  `model/` and 1 under `audio/`) and removes none. The new media types carry
  `registered` true and enumerate in an expansion. The crate line moves to
  0.1.122 (#965).
- The HL7 terminology ecosystem conformance run moves to the test cases 1.10.0 (suite commit `f158ade`, 764 `general` cases) on FHIR Validator 7.0.4 (#965).
- `fhir-terminology` 0.1.132 serves SNOMED CT, LOINC, `RxNorm`, ICD-11 and
  the classifications through one `stored::system::StoredProvider`, generic
  over the `StoredSystem` each system implements (`snomed::Snomed`,
  `loinc::Loinc`, `rxnorm::RxNorm`, `icd11::Icd11`,
  `classification::Classification`). `SnomedProvider`, `LoincProvider`,
  `RxNormProvider`, `Icd11Provider` and `ClassificationProvider` name its
  five instances, open as before, and answer every operation as before. The
  open failures every artifact shares move to `stored::OpenError`, which each
  system's `OpenError` carries as `Artifact`, and the five `MANIFEST_VERSION`
  constants become `stored::MANIFEST_VERSION`. The default bodies of
  `CodeSystemProvider::inactive` and `filter_matches` are
  `filter::inactive_by_status` and `filter::selected_by` (#974).
- `fhir-terminology` 0.1.134 keeps the types the provider seam hands across
  under `provider`: `filter` moves to `provider::filter`, the
  `ValueSet.compose` model (`Compose`, `Include`, `ConceptRef`, `SystemRef`,
  `Side`, `FilterAt`) to `provider::compose`, `fhir_codesystem::model` to
  `provider::code_system` (with `defined_property_uri`),
  `conceptmap::model` to `provider::concept_map`, and `artifact::Source` to
  `provider::source`. `valueset::negotiation` moves to `compose::negotiation`,
  the `$expand` outcome types (`ExpansionOutcome`, `Contains`,
  `ExpansionParameter`, `ExpansionProperty`, `ParameterValue`) to
  `valueset::expansion`, and `language::check` returns its own
  `language::InvalidLanguage`. The `LoadError` of the resource loaders carries
  one `Model` variant, naming the resource type, for all three resources.
  No top-level module of the crate imports one that imports it (#975).
- `sct-scg` 0.1.129 carries `front`, the parser machinery both SNOMED CT
  languages run on, and `sct-ecl` depends on it. `ParseError`,
  `NESTING_LIMIT`, `LexError`, `Token` and `lex` now live in
  `sct_scg::front` (`Token` and `lex` generic over each crate's
  `lexer::Kind`), and `sct_ecl::ParseError`, `sct_scg::ParseError` and the
  two crates' own `NESTING_LIMIT`, `LexError`, `Token` and `lex` are gone.
  The parsers accept and refuse the same input with the same offsets (#976).
- `fhir-terminology` 0.1.130 serves BCP 13 and BCP 47 through one
  `registries::grammar::GrammarProvider`, generic over the `Grammar` each
  system implements (`bcp13::MediaTypes`, `bcp47::LanguageTags`).
  `Bcp13Provider` and `Bcp47Provider` name its two instances, and both
  answer every operation as before (#977).
- `fhir-terminology` 0.1.136 keeps what a provider declares about its code
  system in `provider::declaration`: `ContentMode`, `HierarchyMeaning`,
  `PropertyKind`, `PropertyDefinition`, `FilterDefinition`, `Capability`,
  `Compositional`, `Declaration`, `ImplicitForm`, and `ImplicitArgument` move
  there from `provider`. No other public path changes; the crate and tool
  files over 1000 lines are split by concern into child modules (#978).

### Removed

- The console's `[server] site_root` key and its
  `FERROTERM_CONSOLE__SERVER__SITE_ROOT` variable are gone, and so is the
  release's `ferroterm-console-site` archive: the `ferroterm-console` binary
  carries everything the browser loads. A configuration that still sets
  `site_root` is refused at start as an unknown key, so delete the line
  before you upgrade (#944).
- The crate line 0.1.131 drops the functions that only forwarded to another
  call: `Memberships::new`, `RefsetMembers::new`, `IndexBuilder::new`,
  `Interned::new`, `Registry::new`, `VersionedStore::new`, `Holdings::new`
  and `Subscription::new` (use `default()`), `fhir_terminology::artifact::reader`
  (use `concept_graph::read::buffered`), `registries::bcp47::analyze_tag`
  (use `analyze` with `subtags::REGISTRY_DATA`), `text_match::query_words`
  (use `designation_index::tokenize::prefixes`), and
  `terminology_syndication::download::to_file_unverified`: `download::to_file`
  now takes the expected digest as an `Option` (#973).

### Fixed

- The console's session watch (`GET` and `POST /auth/session`) no longer
  reports more time than a session has when its access token expires and no
  refresh token can replace it: `absolute` ends at that token's expiry and
  `idle` never passes `absolute`, so the warning before the end opens in
  time (#1007).
- The About page draws a failed `CapabilityStatement` read as its refusal,
  with the cause and the address asked, where it said the server did not
  answer whatever had gone wrong, and a server that names no software is
  said to name none (#1033).
- `_elements` keeps every top-level element the resource's definition at the
  served version makes mandatory, beside the elements asked for, so a
  `CodeSystem` listed with `_elements=url,name,title,version,status,meta`
  still carries `content` and decodes as a valid resource (#1038).
- `CodeSystem/$batch-validate-code` runs each validation as a
  `CodeSystem/$validate-code`, so the shared `url` names a code system; it
  was read as a value set and every validation answered that no such value
  set exists (#1061).
- An expansion of a value set whose compose names several versions of one
  code system keeps `contains.version` on those codes when
  `force-system-version` resolves them to one version (#1066).
- `$validate-code` warns of a concept the value set marks deprecated with
  `structuredefinition-standards-status` = `deprecated`, as it did for
  `valueset-deprecated` (#1066).
- `$closure` takes `tx-resource` parameters as every other operation does,
  and computes the closure over the code systems they supply; it refused
  them as undeclared (#1070).
- The console's operation pages, the concept browser, the editors and the
  value set and concept map screens draw the error state for a published
  names search that does not decode at its release, which names the release,
  the resource and the element path, where they used to offer an empty
  picker or unnamed canonicals. A refused search still leaves the picker
  empty (#1075).
- `ValueSet/$validate-code` answers `result` true for a `CodeableConcept`
  with a coding in the value set when another coding names a code system
  the server does not hold and the value set does not name, as the
  operation's `codeableConcept` input requires. That coding is reported as
  a warning that it was not checked (`UNKNOWN_CODESYSTEM_CODING_NOT_CHECKED`)
  and no longer as `x-unknown-system`; the answer failed before (#1105).
- `ConceptMap/$translate` answers `result` false when every match is `unmatched`, `disjoint` (`not-related-to`) or an explicit `noMap`, as the R4B and R5 operation define `result`; it answered true for any match (#965).
- A code system property coded `notSelectable` under another URI than the standard `notSelectable` property no longer marks a concept abstract in an expansion or a validation (#965).
- The `status-check` note on a draft code system carries the message id `MSG_DRAFT_SRC_STATUS`, the one the terminology ecosystem test cases 1.10.0 name (#965).
- An ECL expression whose numeric or time comparison meets a value that does not convert, in the expression or in the edition's data, is refused with a typed error instead of selecting nothing; an empty time value `""` is refused as unsupported (#987).
- The ISO 3166 code system refuses to load when the vendored CLDR data lacks its version, its territory names or its code mappings, instead of serving the version `unknown` or an empty table (#988).
- The ECL parser reads a reverse flag that touches the attribute name, `R363698007`, as ECL 2.3 `eclattribute` admits (#989).
- `ConceptMap/$translate` applies a map to a code only when the code is a
  member of the map's source scope (`sourceScope[x]` in R5, `source[x]` in R4
  and R4B), whether the map was chosen, named by `url` or reached through an
  `other-map` rule, so its `unmapped` rule no longer fires for a code outside
  that value set. A code outside every scope answers `result` false with a
  message naming the code and the maps. A source scope the server cannot
  resolve is an error naming the value set (#996).

## [0.3.2] - 2026-10-29

### Added

- A signed-in console page watches its session: it warns before the idle
  timeout with Stay signed in and Sign out, leaves for the sign-in page the
  moment the session ends, and a sign-out in one tab ends every tab of the
  console together. The console answers FerroUI's session route at
  `/auth/session`, where a read extends nothing and only the reader's own
  activity extends the session (#930).

### Changed

- The server, the sync service and the console take `ferrohealth-smart`
  0.8.6 and `ferrohealth-config` 0.2.6. Under `[auth] mode =
  "introspection"`, `[auth] ca_file` is now trusted for the issuer's
  metadata, the introspection call and the token call, as it already was
  in JWT mode, so an issuer behind a private certificate authority is
  reached with the same setting (#915).
- The console runs on FerroUI 0.5.7 and the browser hydrates the whole
  page: after the first page, a link, a `GET` form, a preference and the
  navigation rail draw the next page in place, with no document reload. The
  pages load in five groups as chunks of their own. The console's server
  reads each page once, recording the requests it sends the terminology
  server, and the browser draws the page from that recording, so a page
  after a navigation costs one round trip to the console. FerroUI's
  keyboard shortcut legend replaces the console's own, and a Configuration
  value set by a `--set` argument now says "From the command line" in place
  of "From the environment" (#916).
- **`fhir-types` 0.1.128.** The server and the published crates build on
  the generated FHIR model 0.1.128, and the crate line moves to 0.1.121 (#927).
- The server, the sync service and the console take `ferrohealth-server`
  0.3.9. A `[server.tls]` table that sets `client_ca_file` while
  `client_auth` is `none`, the default, is now refused at start: before, the
  CA was read and ignored, so a deployment that meant mutual TLS served
  without it. Set `client_auth = "required"` (or `"optional"`) beside the
  file, or remove it (#932).
- Every error FerroTERM answers outside its FHIR bases is now an RFC 9457
  problem, `application/problem+json`, with the status codes unchanged: the
  server's admin listener (`POST /reload` and its refusals), a path of the
  FHIR listener that names no FHIR base, the sync service's admin listener,
  and the refusals the HTTP stack writes itself on those routes. Each
  FerroTERM problem type links to its section of the book's new Problem
  types page, and a problem quotes nothing from the request. Under `/r4`,
  `/r4b`, `/r5` and `/r6` errors stay FHIR `OperationOutcome`s. The console
  draws an admin route's problem as its issue (#932).

### Fixed

- A response to a request whose body FerroTERM left unread, such as a `404`
  to a `POST` of a path it does not serve or a declared-length `413`, now
  carries `Connection: close`, so a client opens a new connection for its
  next request where it used to meet a closed socket (RFC 9112 §9.6) (#919).
- Every request leaves one request line, a timeout `408`, a declared-length
  `413` and the `500` of a panicked handler included, and a `413` for a body
  with no declared length that passes `[server] body_limit_bytes` is
  answered with an `OperationOutcome`, as the declared-length `413` is (#919).
- Every accepted connection sets `TCP_NODELAY`, so a small response no
  longer waits on the client's delayed acknowledgment, and an HTTP/2 request
  still running when the drain bound passes is cancelled before the server
  exits, as an HTTP/1.1 request already was (#919).

### Security

Shipped with functional changes because: the fix exists only in `ferrohealth-server` 0.3.7, which carries functional fixes in the same serving path beside it, so there is no security-only release of the crate for FerroTERM to take.

- The server, the sync service and the console take `ferrohealth-server`
  0.3.7 in place of 0.3.4 (GHSA-2mc2-h3jq-c5wg). Every earlier release held
  a plain-HTTP connection that never sent a byte for as long as the client
  kept it open, so silent connections from a client with no credentials
  could exhaust the process's file descriptors and stop it answering, health
  checks included; the listener then retried a failed `accept` at once and
  logged every failure. Such a connection now closes once
  `[server] header_read_timeout_ms` passes (30 s by default), counted from
  accept, and after an `EMFILE` or `ENFILE` the listener pauses up to 1 s
  before it accepts again and logs one warning every 10 seconds (#919).

## [0.3.1] - 2026-10-27

### Added

- `[auth] mode = "introspection"` checks an opaque access token at the
  issuer's introspection endpoint (RFC 7662), on the server's write routes
  and admin listener and on the synchronisation service's admin listener.
  The endpoint is the one the issuer's metadata names, or
  `[auth.introspection] endpoint`; the call authenticates with
  `[auth.introspection.client]` or a `[auth.introspection.bearer]` client
  credentials token. An inactive token answers `401`, an endpoint that
  cannot answer `503`, and an issuer that names no endpoint refuses the
  start. The discovery document and the capability statement name the
  introspecting issuer's endpoints (#881).
- The server, the synchronisation service and the console read their
  configuration through the FerroHEALTH loader, `ferrohealth-config`: the
  defaults, a TOML file named by `--config` or by `FERROTERM_CONFIG`,
  `FERROTERM_SYNC_CONFIG` or `FERROTERM_CONSOLE_CONFIG`, one variable per key
  (`FERROTERM__SECTION__KEY`, `FERROTERM_SYNC__SECTION__KEY`,
  `FERROTERM_CONSOLE__SECTION__KEY`), and `--set key=value` last. `ferroterm
  config check` and `ferroterm-sync config check` print every key with where it
  came from and every secret as `***` (#895).
- The server, the synchronisation service and the console serve the
  FerroHEALTH health routes from `ferrohealth-health` 0.1.1 and
  `ferrohealth-server` 0.3.0: `GET /health/liveness` answers `200` while the
  process runs, and `GET /health/readiness` answers the readiness document
  (state, phase and each indicator's state), `200` while ready and `503`
  otherwise. On the sync service both stay open without a credential, as
  `GET /health` does. Point a Kubernetes liveness probe at
  `/health/liveness` and its readiness probe at `/health/readiness` (#895).
- The server's `[server]` section takes the keys of the FerroHEALTH HTTP
  stack, for the FHIR listener and the admin listener alike:
  `request_timeout_ms`, `header_read_timeout_ms`, `body_limit_bytes`,
  `drain_delay_ms`, `shutdown_timeout_ms`, `max_concurrent_requests` with
  `retry_after_s` (past the bound a request is answered `503` with
  `Retry-After`, and the health routes are never refused), `trusted_proxies`
  with `forwarded_header`, `compression` with `compression_min_bytes`, and
  `base_path`, a path every route is served under. A `[server.tls]` table
  (`certificate_file`, `key_file`, `min_version`, `client_auth`,
  `client_ca_file`, `reload_interval_s`, `healthcheck_identity_file`) serves
  both listeners over TLS, reads the files again on `SIGHUP`, and
  `ferroterm healthcheck` then probes over TLS, accepting only the server's
  own certificate. `[server.caller_rate]` is refused, since the server limits
  no caller's rate (#895).
- `ferroterm serve` and `ferroterm-sync serve` name the default command, as
  `ferroterm-console serve` does (#895).
- The server, the synchronisation service and the console read the
  FerroHEALTH `[telemetry]` section: `format` and `filter` as before (with
  `RUST_LOG` setting the filter in all three), `logged_query_parameters` for
  further query parameters the request line may carry, `environment`, and a
  `[telemetry.otlp]` table that pushes the spans and the metrics to an
  OpenTelemetry collector over OTLP/gRPC (`endpoint`, `traces`, `metrics`,
  `sample_ratio`, `trust_roots_file`, `client_identity_file`). A panic is
  logged as one line before the process ends (#895).

### Changed

- The console's command bar answers under the field as you type: from the
  second character a panel asks `GET /find/answer?q=` and shows the code
  systems, value sets and concept maps whose name or canonical holds the
  words, five of a kind, then the screens that take what was typed; the
  arrow keys walk them, Enter opens one and Escape closes the panel. Find
  lists every match in the page, with no cap of ten, and a read the server
  refuses is said on the page and in the panel, where it was shown as no
  match before. The console moves to FerroUI 0.4.0 (#876).
- The server and the synchronisation service take `ferrohealth-smart`
  0.6.0, the release every FerroHEALTH product runs. The default
  `[auth] mode = "jwt"` checks tokens exactly as before (#880).
- The console's Configuration screen marks a value an environment override
  sets with From the environment and one nothing sets with Default, through
  FerroUI's setting source; a value the configuration file sets carries no
  mark. The configuration loader records which keys the file and the
  environment set (#886).
- Breaking: an override variable that names no key refuses the start, naming
  the variable and the closest key it knows (`FERROTERM__…` for the server,
  `FERROTERM_SYNC__…` and `FERROTERM_CONSOLE__…` for the other two), as each
  binary refuses an unknown key in its file. Any other variable under the
  prefix is left alone, so the three binaries can share one environment.
  Upgrade: correct a misspelt override (#895).
- Breaking: a secret file the console reads through a `_file` key loses only
  its trailing line ending, the FerroHEALTH rule, where the console trimmed
  every surrounding space; a file that holds only whitespace other than line
  endings is now a secret, not a refusal. Upgrade: write the secret file with
  the secret alone (#895).
- Breaking: `GET /health` on the server, the synchronisation service and the
  console answers the family's summary, `{"state":"up"}`, where the server
  and the sync service answered an empty body and the console
  `{"status":"up"}`. It answers `503` with `{"state":"down"}` from the moment
  the process receives `SIGTERM` or `SIGINT` until it exits, so a load
  balancer stops sending requests while the ones in flight finish. Upgrade: a
  probe that reads only the status needs no change; one that parses the
  console's body reads `state` in place of `status` (#895).
- Breaking: `ferroterm healthcheck`, `ferroterm-sync healthcheck` and
  `ferroterm-console healthcheck` ask `GET /health/readiness` and exit 1 while
  the process drains, where they asked `GET /health`. The reason on stderr
  reads `unhealthy: readiness answered 503`, `unhealthy: cannot connect to
  <address>: …` or `unhealthy: readiness did not answer in time`, and the
  console prints `healthy` on success. Upgrade: a script that matched the old
  reasons (`cannot reach`, `answered`, `did not answer within`) matches the
  new ones (#895).
- Breaking: the server refuses a request body larger than 1 MiB with `413`,
  the default of `server.body_limit_bytes`, where the limit of 2 MB applied.
  Upgrade: a deployment that writes larger resources raises
  `server.body_limit_bytes` (#895).
- Breaking: `server.listen` takes an IP address and a port, and a host name
  such as `localhost:8080` refuses the start. Upgrade: write the address,
  such as `127.0.0.1:8080` (#895).
- The boot banner names the build as `ferroterm <version> (<commit>)` and
  lists the served FHIR versions, the site and the maintainer, the banner
  every FerroHEALTH product prints (#895).
- The synchronisation service's admin listener runs the FerroHEALTH HTTP
  stack: a request id on every request, a request timeout of 30 seconds, a
  body limit of 1 MiB and a panic answered `500`. The console sends the
  FerroHEALTH console headers, which add
  `Cross-Origin-Opener-Policy: same-origin`, and marks its stylesheets
  `no-cache` so a new release is fetched (#895).
- The server and the synchronisation service take `ferrohealth-smart`
  0.7.5. A secret or a masked URL in a rendered `[auth]` table now reads
  `***` in place of `[redacted]`, and a URL's query is masked beside its
  userinfo. `[auth] ca_file` names a PEM file of trust roots for an issuer
  behind a private certificate authority, and `[auth.basic]
  cache_ttl_seconds` keeps a verified Basic credential for 300 seconds by
  default, so a repeat request skips the Argon2id derivation; set it to `0`
  to verify every request (#895).
- Breaking: the server's request metrics follow the OpenTelemetry HTTP
  semantic conventions, the metric every FerroHEALTH product exports through
  `ferrohealth-telemetry`. `ferroterm_http_requests_total` and
  `ferroterm_http_request_duration_seconds` are gone with no alias; one
  histogram, `http_server_request_duration_seconds`, takes their place, with
  the labels `http_request_method`, `http_route`, `http_response_status_code`,
  `network_protocol_version`, `url_scheme` and, on a `5xx`, `error_type`, and
  the buckets the conventions advise (5 ms to 10 s) where the old ones started
  at half a millisecond. Upgrade: count requests with
  `http_server_request_duration_seconds_count`, and rename `method`, `route`
  and `status` in every query and alert (#895).
- Breaking: `GET /metrics` on the server and on the synchronisation service
  answers in the Prometheus text format (`text/plain; version=0.0.4`), where it
  answered in OpenMetrics. The `ferroterm_code_system_loaded`,
  `ferroterm_reloads_total` and `ferroterm_sync_*` series keep their names and
  labels. Upgrade: a scraper that asked for OpenMetrics only reads the text
  format (#895).
- Breaking: the request log carries the server's own id, a UUID it makes for
  every request, in `request_id`, and `client_named` says whether the client
  sent an `X-Request-Id`; the client's value is still echoed on the response
  and never logged, the FerroHEALTH request-id rule, where the log carried the
  client's value. The system and code a request named are fields of their own
  (`system`, `url`, `version`, `code`, `code_a`, `code_b`), where they were
  one `named` field. Upgrade: correlate a client report by its time and route,
  or by the response's `X-Request-Id` when the client sent none, and read the
  new fields in a log pipeline (#895).
- The usage report runs on `ferrohealth-usage-report`, the reporter every
  FerroHEALTH product sends with; the `[usage_report]` keys and the report's
  contents stay as they were. The boot line says "no clinical content,
  identifiers, URLs or request paths", the family's wording (#895).
- Breaking: the daily report's `counters` carry only what counted something
  in the window, where the four per-version counters were always sent, and
  add `responses_4xx`, the `4xx` answers under a FHIR base. Upgrade: read a
  missing version counter as zero (#895).
- Breaking: the request log and the `http_route` label of
  `http_server_request_duration_seconds` name a request under a FHIR base that
  no route matched `/r4/{*unmatched}`, `/r4b/{*unmatched}`, `/r5/{*unmatched}`
  or `/r6/{*unmatched}`, where it was `<unmatched>`; any other unmatched
  request stays `<unmatched>`. Upgrade: match those four routes where a query
  or alert matched `<unmatched>` under a FHIR base (#895).

### Removed

- Breaking: the server's flat variables are gone with no alias. Each is now a
  key of the configuration tree: `FERROTERM_LISTEN` is `server.listen`
  (`FERROTERM__SERVER__LISTEN`), `FERROTERM_ADMIN_LISTEN` is `admin.listen`,
  `FERROTERM_INDEX`, `FERROTERM_CODESYSTEMS`, `FERROTERM_RESOURCES` and
  `FERROTERM_DEFAULT_LANGUAGE` are `terminology.index`,
  `terminology.code_systems`, `terminology.resources` and
  `terminology.default_language`, `FERROTERM_BASE_URL` and
  `FERROTERM_SECURITY_SERVICE` are `fhir.base_url` and
  `fhir.security_services`, `FERROTERM_LOG_FORMAT` is `telemetry.format`, and
  `FERROTERM_USAGE_REPORT`, `FERROTERM_USAGE_REPORT_ENDPOINT`,
  `FERROTERM_STATE_DIR` and `FERROTERM_DEPLOYMENT` are
  `usage_report.enabled`, `usage_report.endpoint`, `usage_report.state_dir`
  and `usage_report.deployment`. `RUST_LOG` still sets the filter. A list is a
  TOML array in the file or comma-separated in a variable, where
  `FERROTERM_INDEX` and `FERROTERM_CODESYSTEMS` took the platform's path
  separator, and `usage_report.enabled` takes `true` or `false`, where
  `FERROTERM_USAGE_REPORT` took `on` or `off`. An old name is not read and
  does not refuse the start, so the server runs on the default. Upgrade:
  rename each variable, or move the values into a file (#895).
- Breaking: `FERROTERM_AUTH_FILE` and its `FERROTERM_AUTH__<KEY>` overrides are
  gone. The `[auth]` table is a section of the server's configuration file, and
  one key is set as `FERROTERM__AUTH__<KEY>`. Upgrade: move the table into the
  file `FERROTERM_CONFIG` names, and rename each `FERROTERM_AUTH__` variable to
  `FERROTERM__AUTH__` (#895).
- Breaking: the NTS add-on reads its account from the synchronisation
  service's `[nts]` section. `FERROTERM_NTS_USERNAME`, `FERROTERM_NTS_PASSWORD`,
  `FERROTERM_NTS_CLIENT_ID` and `FERROTERM_NTS_CLIENT_SECRET` are
  `FERROTERM_SYNC__NTS__USERNAME` and the other three, the JSON credential
  file and the `credentials` key of the `[source.config]` block are gone, and
  each secret takes a mounted file through `nts.password_file` or
  `nts.client_secret_file`. Upgrade: rename the variables, and point the
  `_file` key at a file that holds the secret alone (#895).
- Breaking: `ferroterm-sync` reads no file unless `--config` or
  `FERROTERM_SYNC_CONFIG` names one, where it read `/etc/ferroterm/sync.toml`
  by default; the container image sets `FERROTERM_SYNC_CONFIG` to that path (#895).
- Breaking: `ferroterm healthcheck --url` and `ferroterm-sync healthcheck
  --url` are gone with no alias. The probe follows the configured listen
  address, on the loopback when the process listens on every interface.
  Upgrade: set `server.listen` (or the sync service's `listen`) to the
  address to probe, or probe the URL with an HTTP client of your own (#895).

### Fixed

- The console's settings name the configuration file they were read from
  wherever they are resolved: `Config::load` keeps the path it read and
  `Config::resolve` carries it, where only the command line's own start
  filled it in before (#888).
- The server, the synchronisation service and the console bound the drain on
  `SIGTERM` or `SIGINT`: readiness turns `503` at once, the listeners keep
  accepting for `server.drain_delay_ms`, then close, and the requests in
  flight get `server.shutdown_timeout_ms` (10 seconds by default) to finish
  before the process exits, where a connection held open by a slow client
  kept the process up until the container runtime killed it. The server's
  admin listener drains with the FHIR listener under the same bound (#890).
- The server answers a request that runs past `server.request_timeout_ms`
  with `408`, a body larger than `server.body_limit_bytes` with `413`, and a
  handler that panics with `500`, each as an `OperationOutcome` (`timeout`,
  `too-long`, `exception`), where a panic dropped the connection with no
  answer and a slow request had no deadline. The `500` names the request id,
  and the panic message reaches neither the body nor the log (#891).

### Security

Shipped with functional changes because: the fix is a dependency release that reached main beside the unreleased work of the next version, and a patch of the last release alone would ship the same pin.

- `ferrohealth-smart` 0.7.1 masks the userinfo of an OAuth section's
  `issuer` and `token_endpoint` in every rendering, a URL that does not parse
  included; before it a credential written into such a URL could reach a
  log through the section's `Debug` or serialized form (CWE-532,
  GHSA-vphj-3f8c-5hpx). FerroTERM moves to it from 0.6.0 (#893).

## [0.3.0] - 2026-10-24

### Added

- Every release publishes the synchronisation service as its own image,
  `ghcr.io/ferrohealth/ferroterm-sync`, for `linux/amd64` and `linux/arm64`,
  built by the same SLSA Build Level 3 lane as the server image with
  provenance and an SBOM per platform. The release tarballs carry
  `ferroterm-sync` beside `ferroterm` and `ferroterm-build`, with its own
  CycloneDX SBOM, and the release is not published until all three images
  are tagged at the digests their lanes pushed (#798).
- The console draws the synchronisation service's runs as screens of their
  own: the runs newest first, one run's summary with a download of its
  record, and its findings linked to the resources they name, with Run now
  and Activate behind a confirmation. Server offers Reload the served set
  through the server's admin listener (`[ferroterm] admin_url`), and a stored
  value set offers Delete. Each is drawn only for a reader whose token
  carries the scope it needs, and each works with no WebAssembly (#811).

### Changed

- `SECURITY.md` states the fix-time targets every product of the Ferro family
  commits to, counted from the confirmed assessment: a fixed release within
  7 days for a Critical vulnerability, 30 days for High, 90 days for Medium
  and with the next release for Low, beside the acknowledgement within about
  5 business days and the initial assessment within about 10, both best
  effort as before (#867).

### Fixed

- The landing page scrolls smoothly to an anchor only for a reader who has
  not asked for reduced motion (#785).
- The published book and landing page name only released versions. The Docs
  workflow refuses to deploy while the site names a version that is not a
  published release with its `compose.yaml`, and the release workflow
  dispatches the Docs deploy once the release is published, so a reader never
  meets install commands for an image that does not exist yet (#801).
- The History tab names the revision a restore put back and the one it wrote
  on the page answering the restore itself, as well as on the page its
  redirect leads to, so the outcome is stated whichever page the browser ends
  on (#870).

## [0.2.0] - 2026-10-24

The console is renamed `ferroterm-console` and rebuilt on FerroUI 0.3.6, which breaks a console deployment: its image, configuration variables, compose profile and secret, sign-in routes and preference cookies change. The two Breaking entries under Changed list each rename and what an operator changes. The server's FHIR surface does not change.

### Added

- The book carries FerroTERM's own Cyber Resilience Act documentation: the
  cybersecurity risk assessment of Art. 13(2) and (3), point by point against
  Annex I, and the information and instructions to the user of Annex II, each
  point stated or linked, with the manufacturer-level points linked to the
  FerroHEALTH book (#790).

### Changed

- The console's site bundle is built with `cargo leptos build --split`, which cuts FerroUI's lazy islands into chunks fetched on first use; without it no island hydrates. The bundle is 502,374 brotli bytes, entry and chunks together, 43% of the 1 MiB budget, where it was 97%, and `scripts/checks/console-bundle.sh` sums the chunks with the entry (#733).
- Every string the console draws comes from its Fluent catalog, the catalog carries the number marks FerroUI's number formatter writes with (`number-group`, `number-decimal`), and the unused messages are pruned; a test locale proves a second catalog needs no code change (#749).
- Breaking: the console is renamed from `ferroterm-viewer` to `ferroterm-console`: the crate and its binary (`app/ferroterm-console`), the image (`ghcr.io/ferrohealth/ferroterm-console`, built from `docker/console/Dockerfile` by the `release-console.yml` lane), the configuration file variable (`FERROTERM_CONSOLE_CONFIG`) and every environment override (`FERROTERM_CONSOLE__…` in place of `FERROTERM_VIEWER__…`), and the quickstart's compose service, profile and secret (`docker compose --profile console up`, `console_oidc_client_secret`, `FERROTERM_CONSOLE_OIDC_CLIENT_SECRET_FILE`). The old image is not published again. Upgrade: pull `ghcr.io/ferrohealth/ferroterm-console` in place of `ghcr.io/ferrohealth/ferroterm-viewer`, rename every `FERROTERM_VIEWER__` variable to `FERROTERM_CONSOLE__` and `FERROTERM_VIEWER_CONFIG` to `FERROTERM_CONSOLE_CONFIG`, start the quickstart with `--profile console`, and rename `./secrets/viewer_oidc_client_secret` to `./secrets/console_oidc_client_secret`. The book's console page moves to `operate/console.html` (#800).
- Breaking: the console is rewritten on FerroUI 0.3.2 (`ferrohealth-ui` =0.3.2) in Leptos islands mode. Every page is drawn whole on the console's server and works with scripting off; every change is a plain form post to the page's own address, answered by a redirect, and the WebAssembly carries only FerroUI's islands (the theme menu, the copy buttons, the concept tree, the toasts, the repeat rows) and the keyboard shortcuts. The server functions under `/api/` are gone. The sign-in routes move: `/login` is `/auth/login`, `/logout` is `/auth/sign-out`, and `/auth/sign-in` is a page of its own that says why a reader is there (signed out, expired, refused). The screens follow the FerroUI design: binder tabs on each resource (Overview, Versions, History and JSON for a code system; Definition, Expansion and JSON for a value set; Mappings, Overview and JSON for a concept map), the four runners under one Operations screen, About split into Server (the roots, their operations and the build's evidence), Configuration and About, and Your preferences opened from the menu under your name in three tabs. The navigation entries are plain paths, and the version menu keeps the FHIR version for the session. The editors draw their Save in a docked bar (`Ctrl S`) and keep a refused draft in the form; a restore on the revisions screen asks first in a dialog and the page says which revision it wrote. The preferences are one cookie each, named `ferroterm_console_<key>`: the display language moves from `ferroterm_console_language` to `ferroterm_console_display-language` (`ferroterm_console_language` is now the console's own language), the page size from `ferroterm_console_page_size` to `ferroterm_console_page-size`, and the default page size is 25 rows, where it was 50. The composer takes a clause's codes typed one per row, and the list of recent runs on the operation screens is dropped. Upgrade: point bookmarks and the identity provider's links at `/auth/login` and `/auth/sign-out` (the registered redirect address `/auth/callback` is unchanged); readers choose their display language and page size again once, in Your preferences (#808).
- The console moves to FerroUI 0.3.3 (`ferrohealth-ui` =0.3.3, with its `split` feature for the site's `--split` build) and drops the stand-ins 0.3.2 needed. The listings filter by several sources at once through T1's Source menu, sent with the find field's form (`?source=stored&source=loaded`), where they kept one source at a time. Configuration opens "How configuration works" as a dialog. A dashboard card that shows the start of a listing says so ("6 of 15"). A publication status is drawn as FerroUI's state mark, the resource pages show their canonical in the code face, the conformance table marks a mode that passed every case, the concept browser's matches link through FerroUI's own coding row with its focus ring, every revision's restore dialog is named by its revision, so a restore is offered on every earlier revision the screen lists, and Translate, Check the relation and Expand draw the design's glyphs. Upgrade: a link that names one `source` keeps working (#810).
- The release notes end with the support period, the month Cadasto B.V.'s
  commitment to ship security fixes for the release ends (five years from its
  date, Regulation (EU) 2024/2847 Art 13(8) and (19)), and a link to the CRA
  information and instructions to the user in the book (Art 13(18)). Every
  Security entry names its GitHub security advisory, published with the
  release, and a Security section that ships beside functional changes opens
  with the reason. `SECURITY.md` names `info@cadasto.com`, the manufacturer's
  single point of contact, as the second reporting route, and states how an
  advisory is drafted and published. `scripts/release/preflight.sh <tag>` runs
  the release's plan checks before the tag (#816).
- Each release scans the `ferroterm` and `ferroterm-console` images before it
  tags them: both are pushed by digest, a vulnerability record scans them and
  the server's glibc tarballs at every severity, and the release is refused
  while a finding has no OpenVEX statement under `security/vex/` judging it
  (Regulation (EU) 2024/2847 Annex I Part I(2)(a)). The record,
  `ferroterm-<tag>-vulnerability-record.json`, and the raw Trivy reports are
  release assets, and the image tags and the published release follow only a
  passing record and a scan with no fixable HIGH or CRITICAL finding. The one
  accepted Rust advisory (`paste`, RUSTSEC-2024-0436) is published as the
  generated `security/vex/rust-advisories.openvex.json`, and a weekly scan of
  the published images applies it. The stale `deny.toml` exception for
  RUSTSEC-2026-0173 (`proc-macro-error2`, no longer in the dependency graph)
  is dropped (#817).
- The console moves to FerroUI 0.3.4 (`ferrohealth-ui` =0.3.4, with its `split` feature for the site's `--split` build) and drops the stand-ins 0.3.3 needed. Code systems and Concept maps draw the design's book and two-way arrow in the sidebar and on the dashboard's cards, and Compare in the history draws the design's compare glyph. On Configuration, "How configuration works" is the end of the line that names the file and opens its dialog, so the title row no longer repeats it. Discard in the editors' docked bar leaves without the form's checks, so an empty required field no longer holds you on the page (#823).
- The console moves to FerroUI 0.3.5 (`ferrohealth-ui` =0.3.5, with its `split` feature). When the console was started with a configuration file, Configuration's title row has More, whose "Copy the file's path" puts the file's path on the clipboard, the path shown under it (#852).
- The console moves to FerroUI 0.3.6 (`ferrohealth-ui` =0.3.6, with its `split` feature). Nothing it draws changes: it draws no activity chart, the one part whose interface changed (#854).
- The book's CRA pages record the conformity route: FerroTERM is a default
  product under Regulation (EU) 2024/2847, the owner's decision of 2026-10-24,
  and its conformity is assessed by internal control, module A (Art. 32(1)(a),
  Annex VIII Part I). No assessment has been carried out and no EU declaration
  of conformity exists yet; both apply from 11 December 2027 (Art. 71(2)) (#858).

### Removed

- The revisions screen no longer lists what the newest synchronisation run found about the resource in view, and the console no longer reads the service's admin listener; `[ferroterm] sync_url` stays valid and is shown on Configuration. The runs and their findings return as screens of their own (#811) (#808).

### Fixed

- The concept browser's Hierarchy note reads its sentence from the catalog, naming the operator and the property, where it showed a raw catalog key, and a test fails when a `tr_with` call leaves out a variable its message names (#774).
- A concept map's Mappings table breaks a long canonical at its slashes and stays inside its card at 1440 and 390 px (#775).
- Look up and Expand draw one heading level where they stacked the Parameters heading on a section heading (#776).
- The weekly published-image scan skips an image not yet published at `latest` with a warning, so `ferroterm-console` no longer fails the run before its first release under that name (#821).
- The console's sign-in page says the identity provider refused the sign-in when its token endpoint refuses the code exchange, and that the provider's answer failed the console's checks when it carries no token response, no bearer token or no ID Token, where it said the provider could not be reached (#835).
- The console answers a request for a site-bundle file under `/pkg/` that is not there with a plain `404 Not Found` and no body, where it drew a page of the shell, which a browser loading its WebAssembly read as the module.
  The bundle is served from the site root on its own route, so a miss never reaches the page fallback (#844).

### Security

Shipped with functional changes because: only the newest release is supported (`SECURITY.md`), so a security-only patch published beside this release would be out of support the moment this release lands and give no one a release to stay on; both fixes are a dependency bump and a base-image digest with no behaviour change of their own.

- The server, sync and console images no longer trust the compromised
  eMudhra (emSign) intermediates in the system trust store (Debian
  DSA-6572-1, GHSA-7hfh-24x8-936h). The distroless base `gcr.io/distroless/static-debian13:nonroot`
  moves to index digest `d620678`, which ships `ca-certificates`
  20250419+deb13u1, in the `FROM` of `docker/Dockerfile`,
  `docker/Dockerfile.sync` and `docker/console/Dockerfile`, and the pin matrix
  records it. `rustls-webpki` 0.103.16 and `webpki-root-certs` 1.0.10 were
  already in the lock file (#803).
- The lock moves `ctutils` from 0.4.3 to 0.4.5, which the server and the synchronisation service reach through `argon2`, past RUSTSEC-2026-0385 (GHSA-2cmc-fgqj-cfcv): 0.4.3 could branch on a secret value while generating a constant-time mask (#812).

## [0.1.10] - 2026-10-22

The v0.1.9 tag was pushed but its release never published: the console tarball lacked its README. 0.1.10 is the same release with that README added, and no 0.1.9 artifacts exist.

### Changed

- A synchronisation run record counts the entries it left behind only because
  the subscription does not name them, one count per origin, in place of a
  line each, and the run summary carries the count as
  `entries_not_subscribed`; `entries_skipped` now counts only the entries left
  behind for another reason (#695).
- Every first-party file opens with the two SPDX lines naming Cadasto B.V. as copyright holder and the file's licence (`BUSL-1.1`, `Apache-2.0` in `rf2`), and two CI guards keep it so: `scripts/checks/spdx-headers.sh` and `scripts/checks/copyright-holder.sh` (#706).
- The viewer is now the FerroTERM Console, its own binary and image
  (`ghcr.io/ferrohealth/ferroterm-viewer`), rendered on the server and
  hydrated, built on the FerroHEALTH component library `ferrohealth-ui`. It
  reaches the server over the public FHIR API from its own server, adds a
  dashboard, listings and detail screens for code systems, value sets and
  concept maps, a `$lookup` screen, and the four operation screens laid out
  as forms with a result panel. Reading stays open; editing needs a sign-in
  at the OpenID Provider, which the console's server holds, revoking the
  token on sign-out where the provider publishes a revocation endpoint. Run
  it with the quickstart's `viewer` profile (#729).
- The console draws in FerroUI 0.1.4. Every date-time it shows (a
  resource's last change, a version's time in its history, the recent
  changes on the overview, a date-time parameter of an expansion, a property
  or a translation, and the time a benchmark record was taken) reads as
  "2026-10-18 23:18:37 UTC" on one line, with the value the server sent in
  its tooltip. The overview's recent changes no longer cut an instant to the
  minute in the zone it was written in. A disabled field inside a well keeps
  its edge in the dark theme, so the value set composer's "Find a code"
  field shows before a code system is chosen (#742).
- The console draws in FerroUI 0.1.5. The value set composer's code search
  in every clause is FerroUI's shared field, so each clause's label names
  its own search field, with no markup of its own (#745).
- The console draws in FerroUI 0.1.6, and every field it shows is FerroUI's
  shared field, so none is built by hand. A checkbox's help line sits under
  its words and follows the form's help switch, a picker over a canonical
  or a version is FerroUI's field that switches between the list and a
  typed value, and the browser's display language, filter and code system
  fields name their help lines with ids that end in `-help` (#747).
- The console draws with FerroUI 0.1.7 and is ready for more languages,
  English the one that ships (#749). The components' words and the console's
  come from Fluent catalogs, the console's under
  `app/ferroterm-viewer/locales/`, so a language joins as a catalog file with
  no code change. The locale is chosen once per request, the best language of
  `Accept-Language` the console's catalog holds or else the new
  `[server] locale` (default `en`), and the page writes it as `<html lang>`.
  `scripts/checks/stray-literals.sh` fails CI on a console string outside the
  catalog beyond the per-file baseline the remaining strings hold while they
  move. The review capture waits for the page height to hold before it
  measures a screen, so the concept browser is shot with its list.
- The console takes FerroUI 0.2.0 and reads every word it hands FerroUI
  from its catalog at run time (#749): table captions, column headers,
  pager nouns with their plurals, navigation, tabs, fields, dialogs and
  page titles come from `locales/en/ferroterm-viewer.ftl`, and the
  stray-literal baseline drops from 1388 to 115 literals. English remains
  the only locale.
- Only the newest release is supported. `SECURITY.md` says that every
  earlier release stops receiving fixes when a new one is published, with no
  maintenance branches, no long-term-support line and no backports, and that
  upgrading is free. Cadasto B.V. commits to keep publishing security fixes
  for at least five years after each release (Regulation (EU) 2024/2847
  Art 13(8)) and ships them only in the newest release (Art 13(10)) (#754).
- The server checks credentials through the FerroHEALTH resource-server crate
  `ferrohealth-smart` 0.1.1, and its own issuer, key set and scope code is
  gone. Authentication is configured by an `[auth]` table, read from the TOML
  file `FERROTERM_AUTH_FILE` names with `FERROTERM_AUTH__<KEY>` overrides
  (`FERROTERM_AUTH__ISSUER`, `FERROTERM_AUTH__AUDIENCE`,
  `FERROTERM_AUTH__ENABLED`, `FERROTERM_AUTH__PRODUCT_SCOPE`, and the rest of
  the keys the configuration page lists). It is on by default and fails
  closed: a server that names `FERROTERM_RESOURCES` or
  `FERROTERM_ADMIN_LISTEN` refuses to start until `[auth]` names an issuer and
  an audience, or says `enabled = false`. A read-only server starts as before (#762).
- An audience is required with an issuer (RFC 9068 §4); the write routes still
  accept every served version's base under `FERROTERM_BASE_URL` beside
  `[auth] audience`, and the admin listener accepts `[auth] audience` alone (#762).
- Access tokens are checked under RFC 9068 by default: the `at+jwt` type and
  the `sub`, `client_id`, `iat` and `jti` claims are required. An issuer that
  mints plain JWTs is admitted with `[auth] token_profile = "jwt"` (#762).
- The admin scope is a product scope in the SMART extension form,
  `[auth] product_scope`, `__ferroterm.admin` when unset; a value that is
  neither a `__` string nor a full URI refuses the start (#762).
- Machine callers authenticate with HTTP Basic as an `[[auth.basic.users]]`
  entry (Argon2id hashes) or with a client credentials token. Several issuers
  are trusted with `[[auth.issuer]]` (#762).
- A refusal names no claim and no scope: every invalid token gets the same
  `401` with `error="invalid_token"` and no `error_description`, a `403` names
  no missing scope, two `Authorization` headers answer `400`
  `invalid_request`, and a key set that cannot be read answers `503` (#762).
- The key set is read again once it is older than ten minutes
  (`jwks_max_age_seconds`), so a key the issuer withdrew stops verifying (#762).
- `scopes_supported` in the SMART discovery document lists
  `[auth] scopes_supported` and no longer republishes the issuer's list (#762).
- `ferroterm-sync` authenticates `POST /reload` with the credential its new
  `[server_admin_credentials]` table names: HTTP Basic (`user`, `password` or
  `password_file`) or the client credentials grant under
  `[server_admin_credentials.oauth]` (#762).
- `ferrohealth-smart` 0.4.1 (#764), a patch release with no API change.
- `ferrohealth-smart` 0.2.0 builds the `.well-known/smart-configuration`
  document. It still writes `issuer` only where `sso-openid-connect` is
  claimed, which needs an issuer that lists the `openid` scope. It declares
  `permission-v1` and `permission-user` and never `permission-patient`. The
  capabilities follow the crate's order and are no longer sorted, and
  `token_endpoint_auth_methods_supported` is always present. A refused write
  still answers an `OperationOutcome` in the format `Accept` asks for; the
  gate's renderer now reads it (#765).
- `ferrohealth-smart` 0.3.1. A write route and the admin listener refuse a
  token whose `sub` is empty or whitespace only (RFC 9068 §2.2, RFC 7519
  §4.1.2) and a bearer value outside the RFC 6750 §2.1 `b64token` syntax,
  each with the generic `401 invalid_token` and no `error_description` (#767).
- `ferrohealth-smart` 0.4.0 (#771). The sync service's
  `server_admin_credentials.oauth` table takes the keys the crate adds:
  `client_auth = "tls_client_auth"` or `"self_signed_tls_client_auth"` with
  `client_certificate_file` and `client_key_file` for RFC 8705 §2 mutual TLS
  to the token endpoint, `ca_file` for trust roots added to the built-in
  ones, and `assertion_audience = "issuer"` for a `private_key_jwt`
  assertion that names the issuer (RFC 7523 §3) in place of the token
  endpoint.
- The workspace builds with Rust 1.99.1 in place of 1.98.0, and the MSRV
  stays at 1.98: the FerroHEALTH family builds with the latest stable
  toolchain and declares the release before it as its MSRV. The crate line
  moves to 0.1.119 with no API change (#773).

### Removed

- The terminology server no longer serves a user interface: `/ui` and the
  `FERROTERM_UI` switch are gone, and the server image carries no viewer
  bundle (#729).
- The usage report's FerroTERM `status` no longer carries `viewer`, which was
  false on every report since the server stopped serving a user interface
  (#736).
- `FERROTERM_OIDC_ISSUER`, `FERROTERM_OIDC_AUDIENCE` and
  `FERROTERM_OIDC_ADMIN_SCOPE` are gone; `[auth] issuer`, `[auth] audience`
  and `[auth] product_scope` replace them. The default admin scope
  `ferroterm/admin` is now `__ferroterm.admin` (#762).

### Fixed

- A `CodeSystem` or `ConceptMap` loaded from a resource keeps its `publisher`, `description`, `date` and (for a `ConceptMap`) `experimental` on a read and a search, on every served FHIR version, where the server used to drop them (#732).
- On a phone the value set composer's code search puts its label above the
  field and the Search button on its own line below it, where the field used
  to narrow beside the button until its label wrapped (#740).
- The code system and concept map editors and the value set composer name
  their mode in the header and the page title (#756): "New code system",
  "New concept map" or "New value set" when they create, "Edit <name>" when
  they edit.
- An editor table with no rows draws FerroUI's shared empty state in place
  of a bare header row (#757).
- Two console source files carry their SPDX header (#760).
- The compose `build` service writes onto the host index directory with no
  `--out`: `docker compose run --rm build --loinc /releases/Loinc_2.83.zip`
  builds into `./index/loinc`. A relative `--out` used to land in the
  container's own filesystem, which `--rm` discarded after the build reported
  success. `ferroterm-build` takes `--index-root` (`FERROTERM_INDEX_ROOT`,
  which the service sets to `/data/index`): without `--out` it writes a child
  of the root named for the source, it refuses an `--out` outside the root,
  and every build prints the absolute path it wrote. The book's Install and
  run page walks through the LOINC build, serving, and a `$lookup` check with
  the host and container paths named, and lists the command for every other
  source (#769).

### Security

- A token minted for any audience of the issuer no longer passes a server that
  names no audience: the start is refused instead (#751) (#762).
- An invalid token's refusal no longer quotes the token's `kid` or the
  issuer's error text in `error_description` (#752) (#762).
- The synchronisation service's admin listener requires a credential carrying
  `__ferroterm.sync` (or `[auth] product_scope`) on every route but
  `GET /health`, through `ferrohealth-smart`, and refuses to start while its
  `[auth]` table admits no credential, unless it says `enabled = false` (#764).
  The console reads the run list with the signed-in reader's access token.
- `rustls-webpki` 0.103.16 and `webpki-root-certs` 1.0.10 in the lock, past
  RUSTSEC-2026-0382 and RUSTSEC-2026-0383 (certificate paths through the
  distrusted emSign intermediates) (#771).

## [0.1.8] - 2026-10-16

### Added

- The server sends a usage report to FerroPULSE, operated by Cadasto B.V.: one
  report at each start and one a day, with the instance id, the version, the
  deployment kind, coarse host size, the loaded code system families, and
  latency per operation group. It never carries a code, a URL, or a request
  path. It is on by default, `FERROTERM_USAGE_REPORT=off` stops it, and it is
  off in CI and without a writable `FERROTERM_STATE_DIR`. The compose file
  keeps the state on a named `/data/state` volume; a plain container sends
  nothing until it is given one. What is sent, what
  the collector stores (the source IP address and the country derived from
  it, for 13 months), and how to have it erased:
  <https://ferroterm.eu/docs/operate/usage-report.html>.

### Fixed

- The `ferroterm starting` and `listening` log lines name every served FHIR
  version (`fhir_versions=r4,r4b,r5,r6`, `bases=/r4,/r4b,/r5,/r6`) instead of
  `r4b` alone.

## [0.1.7] - 2026-10-16

### Changed

- The Licensor and copyright holder of the project's own work is Cadasto B.V.
  (#700), which replaces Vernum Projecten B.V. Every `Licensor:`, copyright and
  `SPDX-FileCopyrightText` line, the contribution grant, the governance text and
  the site footer name the company. The licence terms are unchanged, and
  maintainer credit stays a person.
- A commercial licence, and any other business or licensing question, goes to
  Cadasto B.V. at info@cadasto.com or https://www.cadasto.com/contact/ (#702).
  Every `LICENSE` copy, the README, the handbook licensing page,
  `MAINTAINERS.md`, `GOVERNANCE.md` and `SUPPORT.md` say so. The maintainer
  keeps the technical side, and the licence terms are unchanged.
- Pull requests record a user-visible change as a fragment under
  `changelog.d/`, which the release cut assembles into this file (#704).
- The `build` service in the release `compose.yaml` builds any code system
  `ferroterm-build` knows, so a deployment without a SNOMED CT licence builds
  LOINC or another system through Compose. It mounts a release directory
  (`./releases`, or `FERROTERM_RELEASES_DIR`) at `/releases` and takes the
  builder's own arguments:
  `docker compose run --rm build --loinc /releases/Loinc_2.82.zip --out /data/index/loinc`.
  `FERROTERM_RF2` is gone; a SNOMED CT build passes
  `--rf2 /releases/<zip> --out /data/index/snomed` (#713).

### Security

- `rustls` moves to 0.23.46, which fixes RUSTSEC-2026-0346, RUSTSEC-2026-0347,
  RUSTSEC-2026-0348 and RUSTSEC-2026-0349 in the server and sync service TLS
  stack, and `zip` moves to 9.0.3 because every 8.x release is yanked (#715).

## [0.1.6] - 2026-10-01

### Added

- **The sync lists a service's FHIR API beside its feed** (#692). The Nictiz
  NTS feed carries only the SNOMED CT binary index, and its `CodeSystem`,
  `ValueSet`, and `ConceptMap` resources answer on its FHIR endpoint. A source
  that names a FHIR API is searched per type and paged to the end, each
  resource becomes an entry the subscription and the replace rule read as they
  read the feed, and it goes through the resource lane with the digest of what
  arrived recorded, since the API advertises none. The run record carries the
  API address, how many resources it listed, each entry's origin, and the
  subscribed canonicals no listing carried, which the account could not see. A
  `CodeSystem` listed with `content` `not-present` is reported, never served.
  The NTS add-on lists its FHIR endpoint by default (`fhir_api = false` keeps a
  run to the feed).

### Fixed

- **`scripts/live/nts-feed.sh` follows the discovery redirect** (#602). The
  NTS answers its SMART configuration URL with a `301` to the Keycloak
  discovery document, and the script stopped there with "the discovery
  document names no token_endpoint"; it now follows up to three redirects,
  as the add-on already did.

- **A subscription to a SNOMED CT edition matches the live NTS feed** (#691).
  Ontoserver identifies an edition release by the bare code system
  `http://snomed.info/sct` and carries the edition in the version URI, so a
  subscription listing the edition URI admitted nothing and a run took nothing.
  A listed edition now admits a release whose version URI sits under it, the
  fixture feed carries the live shape, and a built artifact is held under its
  system as well as its edition, so a re-run recognises the release as served.

### Changed

- **The repository moved to the FerroHEALTH organisation**: it lives at
  <https://github.com/FerroHEALTH/FerroTERM>, and releases from this one on
  publish the image to `ghcr.io/ferrohealth/ferroterm` and sign their
  attestations as `FerroHEALTH/FerroTERM`. Releases up to v0.1.5 keep their
  `rubentalstra` signer identity, and the book's verification page says how to
  check them.
- **The NTS add-on names the Dutch canonicals the service serves** (#602):
  ICD-10-NL, the Labcodeset supplement and its three maps, NHG-Tabel 24, the
  NHG table prefix, and the zib value set prefix, read from the live service.
  The book's NTS section records what the feed and the FHIR API carry, the
  24 hour token lifetimes, and how an unlicensed system is hidden.

## [0.1.5] - 2026-09-24

### Added

- **The project extensions resolve on the website** (#671). Each of
  `terminology-artifact`, `implicit-value-set` and `operation-level` under
  `https://ferroterm.eu/fhir/StructureDefinition/` has a `StructureDefinition`
  in the R4B shape (`<name>.json`, with its context, its sub-extensions and
  their types) and a page at the canonical itself that links it, as FHIR asks
  of an extension's URL (<https://hl7.org/fhir/R4B/extensibility.html#defining>).
  The book's FHIR API page links each definition beside its wire example, and
  `scripts/checks/extension-definitions.sh` fails CI when the server emits a
  canonical the site does not define.
- **`metadata?mode=terminology` declares the implicit value sets each served
  version resolves** (#657). Every form is an extension
  `https://ferroterm.eu/fhir/StructureDefinition/implicit-value-set` on
  `codeSystem.version`, on R4, R4B, R5 and R6, with a `pattern` (the URL
  template as the code system's page spells it, placeholders in square
  brackets) and an `argument` (`none`, `code` or `expression`). SNOMED CT
  declares its five `?fhir_vs` forms, LOINC `/vs`, `/vs/[id]` and
  `/vs/[partcode]`, RxNorm `/vs`, UCUM `/vs` and `/vs/[expression]`, and an
  ICD-11 linearization `[entity]/postcoordinationScale/[axis]`; the ClaML
  classifications, BCP 13, BCP 47 and `CodeSystem` resources declare none. The
  composer's value set picker offers each declared form for the clause's code
  system and fills its placeholders, a code through the concept search and an
  expression through a text field.
- **The history interaction on the persisted resources** (#667).
  `GET {type}/{id}/_history` and `GET {type}/_history` answer a `history`
  `Bundle` on every served version, newest first, with `entry.request` naming
  the `POST`, `PUT` or `DELETE` that made each version and `entry.response`
  its status, `etag` and `lastModified`; the delete is an entry with no
  resource (<https://hl7.org/fhir/R4B/http.html#history>). `_since` narrows
  both levels, and `_count`, `_at` and `_list` answer `400` `not-supported`. A
  loaded resource answers an empty history. The `CapabilityStatement` declares
  `history-instance` and `history-type` wherever it declares `vread`. A delete
  is now recorded as a version of its own: a version read of it answers `410`,
  and a resource written again after a delete counts on from it, where it used
  to start again at version 1 and overwrite the first version in the store.
  The viewer's history screen keys a delete by the version its `etag` names.
- **`_summary` on read and search, and `_elements` on read** (#669). The read
  of a `CodeSystem`, `ValueSet` or `ConceptMap` takes `_elements`, with the
  projection and `SUBSETTED` tag a search already gave. Both interactions take
  `_summary` (<https://hl7.org/fhir/R4B/search.html#summary>): `true` keeps
  `id`, `meta` and the top-level elements the served version's definition
  marks `isSummary`; `text` keeps
  `text`, `id`, `meta` and the top-level elements the served version's
  definition makes mandatory, read from the element table of the pinned
  packages; `data` drops `text`; `false` is the whole resource; `count`, on a
  search only, answers `total` with no entries. A resource that lost an element
  carries `SUBSETTED`. A value the search-summary code system does not define
  is a `400`. The
  `CapabilityStatement` declares `_summary` beside `_elements`.
- **A refused expression constraint states where the parser stopped, as
  data** (#656). When `ValueSet/$expand` or `ValueSet/$validate-code` refuses
  a malformed filter value or `ecl/` implicit value set, the
  `OperationOutcome` issue names the input in `issue.expression`
  (`Parameters.parameter[i].resource.compose.include[j].filter[k].value` for a
  filter of an inline value set, `Parameters.parameter[i].valueUri` for a
  `url` in a body, `http.url` for the `url` query parameter) and carries the
  `operationoutcome-issue-line` (1) and `operationoutcome-issue-col`
  extensions. The column is 1-based and counts characters into the value
  `issue.expression` names; for `http.url` it counts into the query value as
  the client sent it, percent-encoding included. The answer is the same on R4,
  R4B, R5 and R6, and never sets the `issue.location` element R6 dropped. The
  viewer's composer marks the character from these two, and no longer reads a
  number out of the diagnostic's wording.

- **The viewer's editor bundle reads a resource's versions, compares two of
  them, and restores one** (#637). Every authoring screen links to
  `/ui/editor/history` for the resource it has open. The version list is read
  with whichever interaction the server's `CapabilityStatement` declares, the
  history interaction or the version read, and the screen says which it used
  and when the server declares neither. Any two versions can be compared, as
  the elements they disagree about rather than as text, with the two server-
  assigned `meta` elements left out; the pair is in the address, so a
  comparison is a link. **Restore this version** writes that version's whole
  resource back with `If-Match` of the version the server holds now, so a
  concurrent edit is refused with 412 and shown as one; it needs the write
  scope for the resource type, and a reader sees the versions and no restore
  control. Where a deployment puts the synchronisation service's admin listener
  behind the server's own origin, the screen also lists what the newest run
  found about the open resource; where nothing answers there, it shows nothing.

- **The viewer's editor bundle composes a local `ValueSet`** (#635).
  `/ui/editor/compose` builds a `ValueSet.compose` out of value sets the server
  already publishes, own codes picked through the concept search, the filter
  properties and operators the served code system version declares, and
  excludes. The composition rules are drawn as they apply, a clause that breaks
  `vsd-1`, `vsd-2` or `vsd-3` says so by number, and the preview is
  `ValueSet/$expand` by `POST` with the unsaved definition inline. Saving needs
  `user/ValueSet.cud` and goes through the REST API with `If-Match`, carrying
  back every element the form does not draw. Content the server serves from its
  loaded indexes opens read-only.

- A concept map is authored in the browser, at `/ui/editor/conceptmap` (#636).
  The screen carries the metadata, the value sets that scope the map, the
  groups of systems it maps between, and every code with the targets it maps
  to. The element a save writes is the served version's own: R4 and R4B take
  `source[x]`/`target[x]` and `group.element.target.equivalence`, R5 and R6
  take `sourceScope[x]`/`targetScope[x]` and `target.relationship`, R5 made a
  group's system a canonical carrying its own version, and R5 added
  `element.noMap` (<https://hl7.org/fhir/R4B/conceptmap.html>,
  <https://hl7.org/fhir/R5/conceptmap.html>). The relationship control offers
  what the served root expands that version's own value set to, and the form
  refuses what the version refuses: a target with no relationship, a code that
  both maps to nothing and carries a target (`cmd-4`), and an uncommented
  target on the relationship codes `cmd-1` names, which differ per version and
  are a warning rather than an error on the R6 ballot. Every code on both sides
  is picked out of the system its group names, through the same
  `ValueSet/$expand` search the concept browser runs, so a target arrives with
  the display the server gave it. A preview runs `ConceptMap/$translate` by
  `POST` with the map itself in the `conceptMap` parameter, which is how a map
  that has never been saved is translated through; a server may refuse a map
  sent that way
  (<https://hl7.org/fhir/R4B/conceptmap-operation-translate.html>), so the
  screen then runs against the saved map and says which it used. Saving sends
  the whole resource with `If-Match`, a `412` is shown as a concurrent edit
  with a reload, and every refusal renders the server's own `OperationOutcome`
  and announces its text. A map this deployment loaded opens the same screen
  read-only, because the server states no `meta.versionId` for it.

- A code system is authored in the browser, at `/ui/editor/codesystem` (#634).
  The screen carries the metadata (`url`, `version`, `status`, `content`,
  `caseSensitive`), the properties the system declares, and the concepts with
  their designations and property values, with every coded control offering
  what the served root expands that element's own value set to. A concept is
  retired rather than deleted: the lifecycle control writes exactly the
  standard concept properties the state implies (`status` always, `inactive`
  where the state means it, and `deprecationDate` or `retirementDate`,
  <https://hl7.org/fhir/R5/codesystem-concept-properties.html>), and after a
  save the screen runs `CodeSystem/$validate-code` on what it retired and shows
  the answer. Every write sends the whole resource with `If-Match`, so a change
  made elsewhere is refused with `412` and offered a reload rather than
  overwritten, and every refusal renders the server's own `OperationOutcome`
  and announces its text in the screen's live region. A code system this
  deployment built from a release opens the same screen read-only, because the
  capability statement marks it as served from an artifact.

- The viewer ships as two bundles, and the server serves both (#634). The
  reader bundle is what `/ui` has always served, unchanged in size and in
  content. The editor bundle is the same crate built with `--features editor`,
  served at `/ui/editor`, carrying every reading screen plus the authoring
  screens. A reader who never edits downloads no authoring byte, and a person
  who edits opens `/ui/editor`, signs in there, and reads there too. Each
  bundle has its own recorded size (`app/ferroterm-viewer/bundle-size.json` and
  `bundle-size-editor.json`), and the release lane embeds both trees in the one
  binary.

- The viewer signs a person in with SMART App Launch and gains a write client
  (#633). Where the deployment sets `FERROTERM_OIDC_ISSUER` and
  `FERROTERM_VIEWER_CLIENT_ID`, the server publishes the client as
  `ferroterm_viewer_client_id` in its `.well-known/smart-configuration`
  (RFC 8414 §2 admits the extra member), and the top bar gains a **Sign in**
  control. The viewer is a public client performing a standalone launch
  (<https://hl7.org/fhir/smart-app-launch/app-launch.html>): a PKCE verifier
  from the browser's own crypto with an `S256` challenge (RFC 7636), a `state`
  checked on return (RFC 6749 §10.12), the code exchanged at the token endpoint
  with the verifier and no client secret, and `/ui/callback` as the redirect
  address to register. The access token is held in memory for the life of the
  tab: never `localStorage`, never a cookie, so closing the tab signs out.
  Signing out drops the token and revokes it where the issuer publishes a
  `revocation_endpoint` (RFC 7009). The viewer reads the granted scopes the way
  the server's gate reads them, so it offers only what the server would allow,
  and a deployment that publishes no issuer shows no sign-in and no edit
  control anywhere.
- The FHIR client gains create, update with `If-Match` from the resource's
  version, delete, and `_history`, each presenting the bearer when one is held
  and each reading the server's own `OperationOutcome` into a typed refusal the
  editor screens render: `401` as sign-in required, `403` as no permission,
  `412` as a concurrent edit
  (<https://hl7.org/fhir/R4B/http.html#concurrency>). Nothing writes yet; the
  screens that call this seam are #631.

- The SMART write gate accepts `user/` scopes beside the `system/` ones, so a
  person signed in to an interactive client can write (#632). `user/` is "data
  that a user can access" and `system/` is a client authorized in its own
  right, and both address the same resource types
  (<https://hl7.org/fhir/smart-app-launch/scopes-and-launch-context.html>), so
  the route-to-letter mapping is unchanged: `user/ValueSet.u` opens a `PUT`,
  `user/CodeSystem.c` a `POST`, `user/ConceptMap.d` a `DELETE`, with the
  combined `cud` and `cruds` forms and the version 1 `.write` and `.*` mapped
  as the specification maps them. `patient/` is refused with a 403 and an
  `OperationOutcome`, because a terminology server holds no patient record and
  a patient-compartment scope selects nothing on it. A refusal names every
  scope that opens the route in its outcome text; the challenge's optional
  `scope` attribute is sent only where one scope does, since RFC 6750 §3 reads
  it as the scope a token must carry, a space-delimited set (RFC 6749 §3.3)
  rather than a choice.
- `.well-known/smart-configuration` publishes what a browser client needs for
  a standalone launch (#632): `launch-standalone` and `client-public` beside
  the confidential-client capabilities, `permission-user` for the scopes above,
  and `sso-openid-connect` with the required `issuer` member where the
  configured issuer lists `openid` in its `scopes_supported`
  (<https://hl7.org/fhir/smart-app-launch/conformance.html>). Every
  issuer-derived capability is still claimed only where the issuer's own
  document backs it.
- Post-coordinated SNOMED CT expressions are served (#638). An expression in
  Compositional Grammar is a valid `code` and is "subject to the same rules as
  precoordinated concepts" (<https://hl7.org/fhir/R4B/snomedct.html>), so
  `CodeSystem/$validate-code` checks its syntax and every concept it names,
  `$lookup` answers the expression in one canonical order with a display that
  carries the edition's terms, `$subsumes` takes an expression on either side,
  and `$closure` relates one to the concepts a table holds.
  `TerminologyCapabilities.codeSystem.version.compositional` is now `true` for
  SNOMED CT on every served version. The `expressions` filter decides whether a
  filtered include admits an expression: `true` admits one whose focus concepts
  it contains, and `false` or no filter refuses it. An include that enumerates
  an expression contains it whichever way either side spells it, and
  `excludePostCoordinated` drops those from an expansion. `$lookup` answers the
  expression's own refinement as the concept-model properties, and an
  expression over an inactive concept validates with `inactive = true`, the way
  an inactive concept does. Three boundaries are recorded in the code and in
  the book: no concept model (MRCM) check, no close-to-user transformation, and
  subsumption decided over the edition's inferred view without a description
  logic classifier.
- `crates/sct-scg`, a `logos` lexer and `winnow` parser for the SNOMED CT
  Compositional Grammar, faithful to the normative ABNF rule for rule, with a
  printer whose output parses back to the same tree. The ABNF and the official
  example corpus are vendored from the `IHTSDO/SNOMEDCT-Languages` repository
  by `scripts/vendor/scg-grammar.sh` and pinned in `docs/VERSIONS.md`.

### Changed

- **`fhir-types` 0.1.106** (#669). The FHIR model release whose element table
  carries the `isSummary` and `isModifier` flag of every element, which
  `_summary=true` reads.
- **A save the server refuses with 412 now offers one way back on every
  editor screen** (#666). The code system editor, the value set composer, the
  concept map editor, and the history screen each announce the server's own
  `OperationOutcome` wording in their live region, keep what was typed, and
  offer **Reload the current version**, which reads the resource again,
  replaces the form's content and the version the next save states, and moves
  the keyboard to the announcement. A resource created on the screen is named
  in the address by that reload. The composer's reload used to show the
  version it had read before the refusal, so the next save was refused again;
  it now reads the server's current one.
- **The viewer signs in at `/ui/editor`, so the redirect address registered
  with the identity provider becomes `{base}/ui/editor/callback`** (#634). The
  editing screens live in that bundle, and a token lives in the page that holds
  it, so a sign-in that ended on `/ui` would be spent by the load that opened
  the editor. On `/ui` the control is now a link into the editor bundle. A
  deployment that configured `FERROTERM_VIEWER_CLIENT_ID` registers the new
  address; nothing else about the launch changes.

- **The artifact layout moves to 7, so every index must be rebuilt with the
  `ferroterm-build` of this version** (#641). A server refuses an artifact of
  another layout with the error naming both versions, and an older server
  refuses this one the same way; nothing reads the other's files. The store's
  four dense columns (concepts, preferred displays, properties, acceptability)
  are now their own files beside `store.redb`, named `store.concepts.col` and
  its three siblings, and the server reads each one into the structure it
  serves from. Held in the database a column arrived twice, as the value
  `redb` materialized and as the copy the store served from, and the pages of
  the first stayed with the process. Measured on an Apple M2 with
  `ferroterm-residency --report`, a served edition's footprint falls from
  783.3 MB to 615.5 MB (Netherlands 20260630) and from 619.7 MB to 519.0 MB
  (International 20260901), with the unattributed remainder down from 222.8 MB
  to 55.1 MB and from 150.3 MB to 49.6 MB. The artifact is smaller on disk as
  well, 863.8 MB to 689.5 MB for the Dutch edition, and the build holds 0.7 GB
  less at its peak.
- **The SMART gate now checks the token audience wherever `FERROTERM_BASE_URL`
  is set, so an issuer that mints an audience of its own needs that value in
  `FERROTERM_OIDC_AUDIENCE`** (#650). A SMART client names the resource server
  it wants FHIR data from in `aud`
  (<https://hl7.org/fhir/smart-app-launch/app-launch.html>), and this server
  publishes one FHIR base per version. An issuer that mints the claim from
  that request gave a reader who signed in on `/r5` a token the gate refused
  when the operator had named the `/r4b` base. The write routes now accept
  every version's base derived from `FERROTERM_BASE_URL`, with and without a
  trailing slash, beside `FERROTERM_OIDC_AUDIENCE`. A token passes when its
  `aud` holds any of them, the string form and the array form alike
  (RFC 7519 §4.1.3). The admin listener is unchanged: it serves no FHIR
  interaction, so it still accepts `FERROTERM_OIDC_AUDIENCE` alone, and a
  deployment that names neither variable still checks no audience.
- `code_challenge_methods_supported` in the served SMART configuration is
  always `["S256"]` (#632). "SMART servers SHALL support the `S256`
  `code_challenge_method` and SHALL NOT support the `plain` method"
  (<https://hl7.org/fhir/smart-app-launch/app-launch.html>), and the member is
  required, so the server states its own support and drops a `plain` the
  issuer advertises. Before this it echoed the issuer's filtered list, which
  published an empty array when the issuer named no method.
- `scopes_supported` republishes only the scopes the write gate honours
  (#632). SMART says the server "SHALL support all scopes listed here", so a
  `patient/` scope, a `launch/` context scope, or a search-parameter-narrowed
  scope from the issuer's list is dropped instead of being promised and then
  refused with a 403.
- An issuer that omits `grant_types_supported` or
  `token_endpoint_auth_methods_supported` is read as its documented default,
  `["authorization_code", "implicit"]` and `client_secret_basic`
  (<https://openid.net/specs/openid-connect-discovery-1_0.html>, §3), instead
  of as an issuer that supports neither (#632). The served document then
  carries a non-empty `grant_types_supported`, which SMART makes required, and
  the capability list names the client type that issuer actually accepts.
- The eleven latency bars in `bench/bars.json` are tightened from the flat
- A served SNOMED edition holds a third less memory. The Dutch edition reads
  818 MB resident warm against 1.14 GB, and the International edition 654 MB
  against 942 MB, measured with the same harness on the same artifacts (#322).
  Two changes carry it. A provider no longer reads a side file whole before
  parsing it, so `hierarchy.bin`, `text.bin`, `members.bin`, `attributes.bin`,
  and `refsets.bin` are assembled through a buffered reader and the file never
  sits in memory beside the structure it becomes. And the `redb` page cache is
  capped at 64 MiB: its default is a gibibyte, and the dense columns are read
  once when the store opens and never again, so the default kept their pages
  for the life of the process. Every other served system gains too, from
  RxNorm's 132 MB to 109 MB down to ICD-10-NL's 66 MB to 64 MB. The published
  record set still carries the older figures: the machine could not give a
  measurement while this landed, so re-rendering the table is #642.
- The resident memory of a served edition is accounted for structure by
  structure, each figure counted from the structure's own allocations rather
  than inferred from a total (#322). `concept-graph`, `designation-index`, and
  `concept-store` answer `size_in_bytes` per structure,
  `SnomedProvider::footprint` collects them, and
  `ferroterm-residency --report` prints the accounting beside the process
  footprint so the remainder is named rather than left as a gap. The Dutch
  edition counts 560.4 MB of structure against a 782.2 MB process, and the
  book's hardware-sizing chapter carries the table. The two ends of the
  remainder are the capped page cache and the pages the allocator keeps from
  copying each column out of the database, which is #641.
- The fixed per-request cost of `$lookup` is the loopback round trip, not the
  server (#628). Three `served/*_lookup` benches now span 862 bytes to 63,134
  bytes in one process, and fitted over them a `$lookup` costs 11.9 µs plus
  3.74 ns per byte, against 97.6 µs plus 4.61 ns per byte over a socket in a
  record. Two new benches split the 11.9 µs: `fixed/axum_floor` puts routing
  at 0.7 µs and `fixed/served_floor` puts the request log, the metrics sample,
  and the request identifier at 1.2 µs on top, with the SMART gate adding
  0.7 µs when no issuer is configured. The 28 µs the fixed term appeared to
  gain since 2026-09-08 does not reproduce: the server built from that tree
  and the server built from this one, run by the same harness over the same
  artifact in six alternating passes, read a median 104.7 µs and 83.1 µs for
  the same 862-byte answer. The served bar stays at `100 µs + 6.0 ns/byte`,
  and the two new `fixed/` bars gate the part the server controls.
- `ferroterm-bench` and `ferroterm-residency` read a process's memory from one
  module. `ferroterm-residency` had its own reader over `ps -o rss=`, which on
  macOS counts only the pages that are resident and uncompressed, so the
  `resident_bytes` it wrote understated a served edition by an order of
  magnitude; both binaries now use `footprint`'s `phys_footprint` there (#322).

- The latency bars in `bench/bars.json` are tightened from the flat
  millisecond to a round number three to six times over the slowest median the
  bench has shown, so a regression fails `scripts/checks/bench-bars.sh` in CI
  instead of being noticed in a record months later (#304). A `$lookup` that
  got twenty times slower passed the old bar. The headroom covers both
  machines that run the check: this laptop and the shared runner of the
  `bench-bars` job, whose medians differ by up to 1.5x between runner
  instances.
- The served `$lookup` bar keeps its per-byte shape and its coefficients,
  `100 µs + 6.0 ns/byte`, confirmed against
  `bench/records/2026-09-23-apple-m2/`, the first committed set that carries
  the size of each answer (#512). Fitted over its seven code systems, a
  `$lookup` costs a fixed 97.6 µs plus 4.61 ns per byte, and all seven hold
  the bar: RxNorm's 387.7 µs for 63,134 bytes is the largest answer rather
  than the slowest read, since SNOMED CT International pays 216.8 µs for
  25,764 bytes at the same rate. The fixed term measured 70 µs on 2026-09-08
  and 97.6 µs here with the rate unchanged, which leaves the smallest answers
  4% under the bar; the bar is not raised for it, and the 28 µs was taken to
  #628, which found it in the machine rather than the code (below).
- The published record set states the condition of the machine it was taken
  on: `bench/records/2026-09-23-apple-m2/README.md` and the benchmarks chapter
  say what ran during the run and what did not, and that the resident and
  peak-build figures are the server's and the build tool's own processes
  rather than the machine's (#512).
- `docs/claims.md` is refreshed against the 2026-09-23 set. The five benchmark
  claims that had no evidence behind them are gone: the container wording they
  flagged has been replaced on the README and the benchmarks page, and the
  resident and footprint figures on the comparison pages now come from that
  set, read with `footprint` so the pages macOS compresses are counted.

- `terminology-syndication` is not published on crates.io (the owner's
  decision, 2026-09-23): it says `publish = false` and sits outside the
  release lane's crate list, consumed inside the workspace by the sync service
  and its add-ons. The v0.1.4 release run had published the other thirteen
  crates at 0.1.105 and failed on this one, since a Trusted Publishing token
  cannot create a new crate. `crate-version-guard.sh` no longer counts an
  unpublished member's files as packaged content.

- The FHIR API chapter states how a `$validate-code` names a code system the
  server does not hold, and corrects its claim that each operation's parameter
  set is the R4B `OperationDefinition`. The set is the served version's own
  definition plus the parameters the HL7 terminology ecosystem requires of
  every server (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>),
  which is what the server has accepted since the overlay landed (#537).

### Fixed

- **The browser journeys pass a second run against the same store** (#677).
  Every write journey in `e2e/` authors a canonical carrying the run's process
  id, through one helper in the harness, so a server whose resource store
  persists between runs no longer answers with the copy an earlier run left.
  The header of `scripts/ui-e2e.sh` states the whole managed topology and the
  manual recipe for the signed-in pair, with the `--public` issuer split and
  the Caddy upstream, and on macOS the managed mode points at that recipe.
- **A persisted resource can no longer take the canonical of a FHIR core
  resource** (#679). A create or update whose `url` and `version` a
  `CodeSystem` or `ValueSet` of the FHIR core terminology carries, on any
  served version, is refused with `409` and an `OperationOutcome` issue of
  code `duplicate` naming the FHIR version whose core terminology holds it
  (<https://hl7.org/fhir/R4B/resource.html#canonical>). Such a write used to
  be stored and to answer for the core code system or value set on every
  version, with nothing on the wire saying so. A store that already holds one
  keeps the record, leaves it out of what the operations resolve, answers
  from the core terminology, and logs a warning at startup naming the id.

- **A persisted resource under a core or loaded `url` hides only its own
  version** (#685). A `CodeSystem` persisted at
  `http://hl7.org/fhir/administrative-gender` with `version` `local-1` used to
  hide every version the FHIR core terminology defines for that `url`, so a
  `$validate-code` naming `4.3.0` answered from the local resource. The layers
  now resolve per `url` and `version` on R4, R4B, R5 and R6: a version the
  persisted layer holds answers from it, every other version answers from the
  core terminology or the loaded resources beneath, and the error for an
  unknown version lists the versions of every layer. A request without a
  version takes the default one registry holding every layer would pick: a
  configured default, else the greatest version, so `local-1` becomes the
  default over `4.3.0` and a persisted `1.0.0` leaves `4.3.0` the default
  (<https://hl7.org/fhir/R4B/references.html#canonical>). A persisted
  `ValueSet` over a core value set layers the same way.

- **Two resources of one type can no longer carry one canonical** (#670). A
  create or update whose `url` and `version` another `CodeSystem`, `ValueSet`
  or `ConceptMap` of the same type already carries, persisted or loaded from
  disk, is refused with `409` and an `OperationOutcome` issue of code
  `duplicate` naming the other resource's id, because the pair identifies one
  resource (<https://hl7.org/fhir/R4B/resource.html#canonical>). An update of
  the resource that holds the canonical, and the same `url` under another
  `version`, are written as before. A store written before this change may
  already hold a duplicate: the server now answers for it from the most recent
  write, where it used to answer from the id that sorted last, and logs a
  warning at startup naming every id that carries the canonical.

- **`_elements` keeps the extension member of a primitive it names** (#675).
  `_elements=title` now returns `_title` beside `title`, the member that
  carries a primitive's `id` and extensions in FHIR JSON
  (<https://hl7.org/fhir/R4B/json.html#primitive>), as the `_summary` views
  already did; it used to drop it. The `ValueSet` and `ConceptMap` instance
  lists are sorted by id as documented, where the persisted entries used to
  follow the loaded ones, and a persisted-resource route answers its `406` in
  one place.

- **An `Accept` header naming no format the server serves answers `406`**
  (#668). `Accept: text/csv` used to get FHIR JSON with a `200`; it now gets
  `406 Not Acceptable` with an `OperationOutcome` `not-supported` issue in
  JSON, on every route of every served version, the answer an unknown
  `_format` already gave (<https://hl7.org/fhir/R4B/http.html#mime-type>).
  Quality values count: each format takes the weight of the most specific
  media range that matches it, the heavier format wins with JSON on a tie, and
  `q=0` excludes (<https://www.rfc-editor.org/rfc/rfc9110#section-12.5.1>), so
  `application/fhir+xml;q=0.9, application/fhir+json` is JSON. `*/*`,
  `application/*`, an absent header and a list with one acceptable entry keep
  working, `_format` still overrides `Accept`, and the DSTU2 types
  `application/json+fhir` and `application/xml+fhir` are accepted.

- **A resource written on one served version no longer fails another version's
  search** (#659). A `ConceptMap` authored on `/r5` states a target's direction
  as `relationship`, which R4B spells `equivalence`, so
  `GET /r4b/ConceptMap` used to answer `422` and list nothing at all. A written
  resource is still never converted between FHIR releases. R4B states a
  target's direction with `concept-map-equivalence` and R5 with
  `concept-map-relationship`; `equal`, `subsumes`, `specializes`, `inexact` and
  `unmatched` have no code in the R5 set
  (<https://hl7.org/fhir/R4B/valueset-concept-map-equivalence.html>,
  <https://hl7.org/fhir/R5/valueset-concept-map-relationship.html>), and HL7's
  R4-to-R5 transforms live in a cross-version implementation guide that is
  informative and under development
  (<https://hl7.org/fhir/extensions/conversions-ConceptMap.html>), so no core
  specification states what a conversion should produce. Instead the search
  leaves the resource out of its matches and adds one entry carrying an
  `OperationOutcome` with `search.mode` of `outcome`, `severity` of `warning`
  and `code` of `not-supported`, naming the resource and the version it was
  written as, which is the shape a searchset has for reporting on the search
  itself (<https://hl7.org/fhir/R4B/http.html#search>); `total` counts the
  matches. The instance read of that resource on that base answers `404` rather
  than `422`: serving one release per base is the strategy the specification
  describes as one where "the same record has a different identity depending on
  the version of FHIR in use" (<https://hl7.org/fhir/R5/versioning.html>), and
  the read interaction names only `200`, `404` and `410`
  (<https://hl7.org/fhir/R4B/http.html#read>). The `OperationOutcome` names the
  release the resource does read as.

- **`ValueSet/{id}/$expand`, `ValueSet/{id}/$validate-code` and
  `ConceptMap/{id}/$translate` answer on R4, R4B, R5 and R6** (#663). All three
  operation definitions declare the instance level on every served version,
  where the operation runs on the resource the URL names
  (<https://hl7.org/fhir/R4B/operations.html#request>), and a client that
  listed value sets and expanded one by id met a `404`. The instance form
  dispatches to the same engine call as the type-level form with the instance's
  own canonical and version, for loaded and for persisted resources, including
  a resource that carries no `url` of its own; a `url`, a version, or an inline
  resource that contradicts the instance is a `400`, and a canonical that
  carries the instance's own version after a `|` is the instance.

- **A searchset's `entry.fullUrl` is absolute, and the bundle carries its
  `self` link** (#663). `fullUrl` is the absolute URL of the resource
  (<https://hl7.org/fhir/R4B/bundle.html#bundle-unique>), built from the base
  URL the deployment declares in `FERROTERM_BASE_URL` plus the version's own
  root, or, when it declares none, from the authority the request names. A
  deployment behind TLS declares the base URL, because a request carries no
  scheme. R5 and the R6 ballot require a `fullUrl` on every searchset entry
  (`bdl-15`) and a `self` link on every searchset (`bdl-18`,
  <https://hl7.org/fhir/R5/bundle.html>), so the outcome entry above carries a
  `urn:uuid:` and every searchset now carries the URL it was searched at.

- **A loaded `CodeSystem` supplement is read at its id and listed by search**
  (#663). A supplement is a `CodeSystem` resource the server holds
  (<https://hl7.org/fhir/R4B/codesystem.html#supplements>) and nothing lets a
  server withhold one from a read; it answers at the `id` it was authored with,
  or the minted fallback, with `content = supplement` and its `supplements`
  canonical intact, and it still applies to the system it names.

- An editor's coded control shows the code the resource carries rather than the
  first one the server offered (#636). The codes arrive from a
  `ValueSet/$expand` after the form is built, and a `<select>` whose `value`
  names an option it does not have yet falls back to its first one
  (<https://html.spec.whatwg.org/multipage/form-elements.html#the-select-element>),
  so opening a saved resource showed the wrong code and the next save wrote it.
  Each option now states its own selectedness, which the browser reads as the
  option is inserted. The code system editor's status, content mode and
  property type controls are fixed by the same change, and an expansion the
  root will not run now renders the server's own `OperationOutcome` beside the
  control rather than the status number it came with.

- **A `CodeSystem`, `ValueSet`, or `ConceptMap` the deployment loads is read at
  the `id` it carries** (#660). The server used to mint an id from the
  resource's canonical and version and drop the authored one, so
  `GET /r4b/ValueSet/e2e-taxonomy-all` answered `not-found` for a resource whose
  own `id` was `e2e-taxonomy-all`, and every resource a syndication feed
  delivers has an id its clients address it by. `Resource.id` is the logical id
  a read addresses (<https://hl7.org/fhir/R4B/http.html#read>,
  <https://hl7.org/fhir/R4B/resource.html#id>), and the read, the search
  `fullUrl`, the rendered `id`, and the instance-level operations now all use
  it. A resource that carries no `id`, an index built from an RF2 release for
  example, keeps the minted one. Two loaded resources of one type carrying the
  same id refuse the load, as does a loaded id a persisted record already
  answers on, with a diagnostic naming the canonicals; the server never renames
  a resource it loads. A `PUT` or `POST` onto an id a loaded resource is read at
  is refused with `409 Conflict` for the same reason. A client that addressed
  one of these resources by the minted id moves to the authored one, which a
  search now returns.

- The RF2 relationship reader admits only rows whose `characteristicTypeId` is
  `900000000000011006 |Inferred relationship|` (#545). A qualifying or an
  additional row "is not part of the definition of the concept" (release file
  specification, appendix E.5), so neither reaches the hierarchy, the concept's
  attribute properties, ECL refinement, or the normal form. The concrete value
  file carries the same column and gets the same filter, since §4.2.6 states
  that its rules are those of the relationship file. A current edition ships
  only inferred rows, so a build of one produces the same artifacts as before;
  an edition published before 2018 and an extension that ships other rows no
  longer put them into a concept definition. The build counts every row it
  leaves out and prints the count, so a release whose relationships sit
  outside the inferred view never builds a thin hierarchy in silence.

## [0.1.4] - 2026-09-23

### Added

- `app/ferroterm-sync`, the synchronisation service: one way from a terminology
  syndication feed into a running server (#579). It runs beside the server and
  never inside it. On a schedule (`every = "24h"`, `at = "03:00"` in a
  configured zone, no cron), on `POST /run`, or as `ferroterm-sync run-once`,
  it lists each configured source, takes what the deployment does not hold yet,
  and puts it through one of two lanes: an RF2 archive is built by
  `ferroterm-build` into a staging directory and renamed into the index root as
  a new release beside the previous one, and a FHIR resource is written into
  the managed resource directory with its service's corrections applied. It
  then asks the server to reload. `activation = "manual"` stops after staging
  and waits for `POST /activate`. Retention keeps the newest releases per code
  system and removes the rest only after a reload succeeded; nothing else is
  ever deleted, and the server's own write store is never touched. A build that
  fails or a reload the server refuses leaves the served set exactly as it was,
  rolling back what the run had moved, and still fires the webhook. Every run
  writes one JSON record (what the feed offered, what was taken, what was left
  behind and why, the builds, the activation, the reload replies, retention,
  and the errors), served with the metrics and the manual triggers on the
  service's own admin listener. The Nictiz NTS add-on is registered as the
  `nts` source kind. `docker/Dockerfile.sync` carries the service and the
  builder on the same distroless base, and `compose.sync.yaml` runs it beside
  the server over one volume with the server's admin listener turned on.
- The sync service revalidates the deployment's own content after a release is
  activated (#583). With `fhir_base_url` set it reads every locally authored
  `ValueSet` and `ConceptMap` over the server's public FHIR API, with
  `ValueSet/$validate-code` and `ValueSet/$expand` and their `activeOnly`
  parameter, and writes into the run record every local code the new release
  made inactive, removed, or left outside the value set it was included
  through, each with its system, its code, and the release that changed it. A
  run that finds nothing says so. The finding count travels in the webhook
  summary, and `/metrics` carries `ferroterm_sync_revalidation_findings` as a
  gauge per locally authored resource. The check reports and never edits local
  content.
- Optional SMART App Launch bearer validation over the write routes and the
  admin listener (#586). `FERROTERM_OIDC_ISSUER` turns it on: the server reads
  the issuer's OpenID Connect discovery document and its JWKS before it binds,
  refuses to start with the reason when either does not answer, and then
  requires an OAuth 2.0 bearer token on `POST`, `PUT`, and `DELETE` of
  `CodeSystem`, `ValueSet`, and `ConceptMap` on every served FHIR version, on
  `POST [base]/$closure`, and on every admin-listener route. The scope for a
  route is the SMART version 2
  one (`system/CodeSystem.c` to create, `.u` to update, `.d` to delete, the
  combined `cud` and `cruds` forms accepted), and the version 1 `.write` and
  `.*` forms are accepted as the specification maps them
  (<https://hl7.org/fhir/smart-app-launch/scopes-and-launch-context.html>);
  `FERROTERM_OIDC_ADMIN_SCOPE` names the scope the admin listener requires. A
  request with no token answers `401` with a `WWW-Authenticate: Bearer`
  challenge, a token that does not verify answers `401` with
  `error="invalid_token"`, and a token without the scope answers `403` with
  `error="insufficient_scope"`, each with an `OperationOutcome` (RFC 6750 §3).
  The signature is checked against the issuer's JWKS with an asymmetric
  algorithm only, and `iss`, `exp`, and `nbf` are required, as is `aud` when
  `FERROTERM_OIDC_AUDIENCE` names one; a `typ` header that names a kind other
  than an access token is refused (RFC 8725 §3.1, §3.8, §3.9, §3.12). A token
  naming a key the server has not read refreshes the key set, at most once a
  minute. The issuer URL is `https`, and a cleartext one is refused unless its
  host is the loopback.
  `[base]/.well-known/smart-configuration` is served per version from the
  issuer's document, and the capability statements declare `SMART-on-FHIR` with
  the `oauth-uris` extension
  (<https://hl7.org/fhir/smart-app-launch/conformance.html>). The read surface
  stays open, and a deployment that names no issuer behaves exactly as before.
- The server reloads the served set without a restart (#578). `SIGHUP` and
  `POST /reload` both make it read `FERROTERM_INDEX` and `FERROTERM_CODESYSTEMS`
  again, open everything read-only, and swap the whole registry; a request in
  flight finishes on the set it started on. `POST /reload` is served by an admin
  listener bound to `FERROTERM_ADMIN_LISTEN`, which serves nothing else and is
  absent when the variable is unset; the FHIR listener answers `/reload` with
  the `not-found` `OperationOutcome` any unknown path answers. A reload that
  meets an artifact it cannot open leaves the served set untouched, logs the
  reason, and answers the admin request with a `500` naming it.
  `FERROTERM_RESOURCES` is carried over rather than reopened. `/metrics` gains
  `ferroterm_reloads_total{outcome="ok"|"failed"}`, and
  `ferroterm_code_system_loaded` now describes the set being served rather than
  the set loaded at start.
- A concept of a `CodeSystem` resource the server loaded or a client persisted
  is inactive when its standard concept properties say so (#584). `inactive =
  true`, a `status` of `retired`, and a `retirementDate` the request is behind
  each retire the concept; `deprecated`, a `deprecationDate`, and a `status` of
  `deprecated` leave it active, because the specification says a concept that is
  deprecated but not inactive can still be used
  (<https://hl7.org/fhir/R5/codesystem-concept-properties.html>). `$expand` with
  `activeOnly=true` then leaves the concept out and `activeOnly=false` lists it
  with `contains.inactive = true`, `$validate-code` answers `result = true` with
  `inactive = true`, and `$lookup` returns the properties as written. The R5
  property set is data on every version prefix, so the answers match on R4, R4B,
  R5, and R6. Where two markers disagree the one that says inactive wins, a
  `retirementDate` that is not a readable `dateTime` reads as a retirement
  already in force, and the `status` output of `$validate-code` reports a status
  only where the resource stated one.
- `crates/terminology-syndication`, a client for the Atom syndication dialect
  national terminology services publish (#580). It reads a feed with the NCTS Atom
  Syndication Format extensions into a typed model, keeps a category term it
  does not name rather than dropping it, decides what a run takes (snapshot
  only, the binary index refused by name, Ontoserver's newer-date replace
  rule), and streams one content item to a file with its SHA-256 or MD5
  verified before it counts as fetched. The `Source` trait is the seam a
  service add-on implements, with the listing and the download authenticating
  separately. The crate names no country, operator, or code system.
- A path in `FERROTERM_INDEX` may name an index root as well as a single
  artifact (#592). A path holding no `manifest.json` is a root, and every child
  directory that holds one is opened as an artifact. The server lists the roots
  again on every reload, so a release directory that appeared is opened and one
  that disappeared is dropped, without a restart. A child without a manifest is
  passed over, which makes the stage-then-rename step a synchronisation job uses
  race-free; a child whose manifest the server cannot read refuses the reload
  and leaves the served set answering. Two releases of one system under a root
  are both served, and the greatest version stays the default.
- `scripts/checks/addon-boundary.sh`, the guard that keeps `addons/*` optional
  (#582). A source add-on is code the sync service compiles in and nothing else
  links, so the check reads the declared workspace edges from `cargo metadata`
  and fails when a member outside `app/ferroterm-sync` depends on an add-on, or
  when an add-on depends on a workspace crate other than
  `crates/terminology-syndication` and the leaf crates it names by hand. A dev
  dependency is test scaffolding and stays legal. `--self-test` judges synthetic
  metadata, so a tree whose every real edge is legal still shows the guard
  bites. It runs in CI beside the viewer boundary, and
  `scripts/checks/comment-style.sh --all` now runs there as a job of its own
  rather than only in the per-edit hook.
- `addons/nts`, the Nationale Terminologie Server source add-on and the first
  member of the new `addons/*` tree (#581). It reads the token endpoint from the
  service's SMART configuration document, logs in with the documented password
  grant (or the client-credentials grant when a client secret is configured),
  refreshes the access token inside a one-minute margin, and logs in again from
  the stored credentials when the refresh is refused, so an unattended run on
  any day needs no person. Credentials come from a file or the environment and
  never from the configuration body, and no rendering of the configuration, the
  credentials, or the source prints a secret. The subscription names systems by
  canonical identifier: an entry outside it is reported as skipped, and a system
  the service offers only as Ontoserver's binary index is reported as not
  syndicable. A FHIR resource file whose `experimental` element is the string
  `"true"` or `"false"` gets the boolean FHIR declares, with the correction
  returned beside the file; a file that needs nothing lands byte-identical. The
  add-on is verified against fixtures only until an account exists.

### Changed

- `fhir-types` 0.1.105 (#611). The generated codec now refuses a primitive
  outside its lexical form at decode time, with the regex read per FHIR
  version from the HL7 package (`structuredefinition-regex`): a `dateTime`
  that is no date, a `code` with a leading space, a `uri` with whitespace. On
  the write path a `POST` or `PUT` of such a resource answers `400 invalid`
  with the element path in `issue.expression` (a resource that "failed basic
  FHIR validation rules", <https://hl7.org/fhir/R4B/http.html>), and the
  path names the resource type (`CodeSystem.date`). R4, R4B, and the R6
  ballot require the timezone offset when a `dateTime` carries a time; R5
  makes it optional, as the packages state.
- Engine fixes, in one change: a concept property whose value element carries
  no value is a property the resource does not state, never an empty string, a
  zero, or `false`, and a concept or property without a code is refused as a
  defective resource (#610); a deprecation stated through the standard
  concept properties (`status = deprecated`, a past `deprecated` or
  `deprecationDate`) earns the `DEPRECATED_CONCEPT_FOUND` warning while the
  concept stays active (#609); the wall clock is read through one accessor,
  `fhir_terminology::clock::now`, with the panic contract recorded once (#612);
  the manifest file name has one definition, in `concept-store` (#597); the
  testkit's `sctid` takes a typed `Item`, so a bare ordinal no longer
  compiles where an item number belongs (#594).
- Repository hygiene, in one change: the `versions.sh` check reads the one
  published-crate list from `scripts/release/publish-crates.sh` and accepts a
  member declared unpublished with a reason; the ECL grammar and registry
  fetchers write to the renamed crate paths again, vendored trees are
  `linguist-vendored`, and `scripts/checks/vendor-dests.sh` fails when a
  fetcher's destination is missing; every workspace member is named in the
  repo map and the architecture table, kept so by `scripts/checks/repo-map.sh`;
  `docs/claims.md` cites symbols and tests instead of line numbers, kept so by
  `scripts/checks/claims.sh`; the install page and `compose.yaml` mount an
  index root; zizmor moves to 1.30.1 with its `self-repository` audit ignored
  by recorded reason while actionlint rejects the `$/` form; and the review
  rule names GitHub's Copilot code-scanning lane as advisory.
- The server binary carries no HTTP client, and a guard keeps it that way
  (#585). The WHO ICD-API walker is the one client in the workspace and now
  sits behind the `icd11` crate's `api` feature, which only the offline build
  tool enables, so `reqwest` leaves the server's dependency tree.
  `scripts/checks/no-client-in-server.sh` reads that tree on every pull request
  and fails when a client reaches it. The health probe keeps its loopback
  `GET /health`, which speaks to the server's own listener.
- The Licensor and copyright holder of the project's own work is Vernum
  Projecten B.V. (#569). Every `Licensor:`, copyright and
  `SPDX-FileCopyrightText` line names the company. The licence terms are
  unchanged, and maintainer credit stays a person.

### Security

- `rustls` moves to 0.23.45 for RUSTSEC-2026-0285, TLS 1.3 handshake
  messages incorrectly accepted across encryption level boundaries (#576).
  The lockfile moves; no source changes.

## [0.1.3] - 2026-09-12

### Added

- `ferroterm healthcheck`, a subcommand that sends one `GET /health` to the
  server's own listen address and exits 0 on `200 OK`, 1 otherwise with the
  reason on stderr. The distroless image has no shell or HTTP client, so this
  is what its new `HEALTHCHECK` runs, and the shipped `compose.yaml` states the
  same block: `docker compose up --wait` now waits for a serving instance, and
  another service sequences itself after the server with
  `depends_on: ferroterm: condition: service_healthy`, as the shipped `proxy`
  service now does. Because the server binds only after every artifact is
  open, a passing probe means the deployment answers terminology requests
  (#565).

### Changed

- The FHIR model now comes from crates.io. `fhir-types` and the generator that
  emits it, with the five vendored HL7 packages behind it, moved to the
  FerroBRIDGE repository, which publishes the crate; FerroTERM depends on it by
  version like any other dependency (#300). Consumers of the crate are
  unaffected: the same crate line continues on crates.io, published from
  FerroBRIDGE, and the published 0.1.98 source is byte for byte what this
  repository generated at 0.1.97. What leaves here is the generator, its
  vendored input, the `codegen-drift` CI job, and the `fhir-types` entry of the
  publish order. What replaces the drift job is a pin check:
  `scripts/checks/versions.sh` fails when the requirement in `Cargo.toml`, the
  row in `docs/VERSIONS.md`, and the version in `Cargo.lock` disagree, so a new
  release reaches the build only in a change that records it, and Dependabot
  opens that pull request on its own.

## [0.1.2] - 2026-09-12

### Added

- The viewer has a design system, and every screen is drawn from it. Colour is named by role on `:root` and redefined once under `:root.dark`, so a theme decision is never taken per element; type is six steps, spacing four on an 8-point grid, and motion one duration. A screen names a role and a step and nothing else, which `scripts/checks/viewer-tokens.sh` enforces as its own CI job: a palette entry, a per-element `dark:` variant, a raw type size, an off-scale spacing value, or a bracketed value fails the build. The point is measurement rather than tidiness: a pairing defined once is checked once, and the WCAG 2.2 AA contrast pass covers every pairing the viewer draws in both themes and both densities.

- A command bar sits above every screen, and the navigation is four labelled groups. One field takes a code, a canonical, or free text, decides which it is from the string's shape before any request, and offers what this root can do with it; every offer is a real link, so the keyboard contract is the browser's own and an offer can be shared. The screens are grouped by what a reader came to do rather than by resource type.

- Every runner picks its code system rather than waiting for a canonical to be typed. `GET /{version}/{type}?_elements=url,name,title,version` is about four kilobytes where the whole search is a quarter of a megabyte, so each control offers what this root publishes, the name leading and the canonical as the value, with the versions beside it being the ones that canonical was published in. A canonical the root does not publish is still typed, and the control opens on the text field for one rather than snapping back to a list it is not in. The screens are named for the question rather than the operation that answers it: Check a code, List a value set, Map a code.

- The overview reads a twenty-system deployment on one screen. It is one table rather than a card each, sortable by any system-level column, each row leading with the name its code system was published under and the canonical beside it, quieter and still selectable. Absence is a mark with the sentence behind it rather than a sentence in every cell. The top bar and the sidebar stay put while the screen scrolls under them.

- `_elements` is answered on every served version. The parameter is defined by every release this server speaks (`http://hl7.org/fhir/SearchParameter/Resource-elements`) and was refused as unsupported; a search now returns the elements it names plus the ones every resource keeps, and marks what it sends `SUBSETTED` so a client cannot store a subset back as the whole resource. Reading eleven code systems by name costs 4 KB where the whole search costs 255 KB.

- SNOMED CT's `normalForm` and `normalFormTerse` are generated and served. Both are the Necessary Normal Form of a concept, which the FHIR SNOMED CT page defines and does not say how to produce. The generation is a rendering rather than a computation: the necessary normal form of a precoordinated concept is what the release's inferred view already holds (the SNOMED CT Release File Specification, Appendix D), so the focus concepts are the concept's inferred `is a` parents and the attributes are its other inferred rows, and no reasoner and no supertype walk runs. The syntax is the Compositional Grammar specification §5, the definition status prefix its §6.7: `===` where the RF2 `definitionStatusId` says the concept is sufficiently defined, `<<<` where it does not, both always written because the grammar assumes `===` when none is. Three shapes are this server's own, because no specification fixes them, and each is recorded: the order of what is rendered, which term a reference carries, and the layout. A request naming no property is answered as before, which is what "the server chooses what to return" admits.

- An openEHR archetype's local terminology is served through the ordinary operations. An archetype constrains most of its coded fields with an archetype-local `at`-code list, and nothing publishes those as FHIR resources. The scope decision is recorded: this server ingests the resources a producer derives from an archetype and reads no openEHR artefact, so it keeps no openEHR dependency. The `at`-codes as a `CodeSystem`, an `ac`-code as a `ValueSet`, and `term_bindings` as a `ConceptMap` load through `FERROTERM_CODESYSTEMS` like any other supplied resource, and `$lookup`, `$expand`, `$validate-code` and `$translate` answer over them with no openEHR-specific request shape. No openEHR specification defines a canonical URI for a local value set, so whoever produces the resources mints the URL from the archetype id, and this server reads it as an opaque canonical: two deployers minting the same archetype under their own domains are served side by side, and two directories naming one canonical at one version refuse to load rather than picking a winner.

- The brand tokens state what each is safe for. Three of them are safe for the mark and not for text, and nothing said so: teal reaches 3.58:1 on the light surface, which clears the 3:1 a graphic needs and falls short of the 4.5:1 a label needs. Each token carries its measured ratio against both grounds, `--ferroterm-brand-text` is the brand colour as text (deep teal on light, teal on the tile, each at 4.5:1 or better), and `scripts/checks/brand-contrast.sh` fails when a token's own comment or the published table stops matching what the value measures. The mark is unchanged.

### Fixed

- An unresolvable `exclude.valueSet` is named rather than passed over. `ValueSet/$validate-code` walked the excludes only after an include had held the code, so an exclude naming a value set this server does not hold was never reached and the answer was a silent `result = false` over a definition it could not fully evaluate. The excludes are walked either way now, which changes what is reported and no answer: an exclude removes codes, so a `false` it could not evaluate was never going to become a `true`. The terminology ecosystem settles the reached case as an answer rather than a refusal, with the canonical named in an issue of `tx-issue-type#not-found`, and it requires `$expand` and `$validate-code` to differ in shape over one such value set; a refusal stays reserved for a definition that cannot be processed at all, which is a cycle.

- A cycle names the value set that closed it. The reference chain pushed the root as `url|version` and every reference as the bare reference string, so the two spellings could never match: a value set referencing itself was caught one hop late, and a two-hop loop was reported under the value set it reached rather than the one that closed it. One rule now decides whether a reference re-enters a chain entry, comparing the url and the versions where both name one, because a reference naming no version means the version the server resolves to.

- `check-system-version` is compared against the version an include resolved to. The check ran against the version or pattern a value set wrote, before that version had been resolved against what the server serves, so a value set naming `1.x.x` was reported as failing a `1.0.x` check under the pattern's own spelling rather than under the `1.2.0` it selects, and a value set naming a version nothing serves was reported as failing the check rather than as naming a version that does not exist. The pin now applies the defaults and the forces alone and the checks run over the versions the expansion actually used, so a version that resolves to nothing fails as unknown first, which is what it is. An answer that says a version is unknown also names the versions the server does hold.

## [0.1.1] - 2026-09-08

### Added

- The viewer runs `$validate-code` and `$subsumes`. `/ui/validate` validates one code against a code system or a value set, and asks how two codes of one system relate. What the form offers is the root's own capability statement: a resource type it does not declare `$validate-code` on is not offered, and where a root declares the instance level a stored resource's id stands in for the canonical. The answer states the verdict, the message the server gave, the display the system holds, the version it validated in, and whether the concept is inactive, with every issue the server itemised and the codes beside its text. Both runners put their parameters in the address, so a case is a link you can share.

- The viewer compares the four served roots. `/ui/versions` reads `GET /{version}/metadata` from `/r4`, `/r4b`, `/r5`, and `/r6` and draws two tables: what each root says about itself, and which of the terminology operations it declares and at which levels. The screen exists because the four genuinely differ; R4 and R4B declare `$lookup` at the type level and R5 added the instance level, and the viewer offers on every other screen only what the root you are on declares. Each root's own `operation.documentation` is drawn below, which is where a release states what it takes beyond its own `OperationDefinition`.

- The viewer carries the conformance and benchmark evidence this build ships. `/ui/evidence` is the one screen that asks the server nothing: every figure was read out of a committed file by the build script and names that file on the page, so a reader who doubts a number opens it in the repository. It draws the HL7 terminology ecosystem suite mode by mode with the cases each passed of the cases it ran, the latency bars the project claims with the run recorded against each, and the newest committed benchmark run system by system. The figures describe the FerroTERM build the bundle came from, never the deployment answering the page, and the screen says so.

- The viewer's screens sit in a left sidebar, each with its own icon, and the FHIR version selector stays in the top bar. The selector changes what every screen reads rather than moving you to a screen of its own, which is why it is not in the list. On a narrow window the sidebar folds behind a button. The icons are the viewer's own, drawn as inline SVG with no icon package in the bundle.

- The FHIR core code systems and value sets the specification defines are served without configuration. A deployment that loads no artifact still answers `$lookup`, `$validate-code`, and `$expand` for the code systems FHIR publishes itself, so a resource bound to `administrative-gender` or `publication-status` validates against the version of FHIR it was written for.

- Every ISO 3166 code form is a code of `urn:iso:std:iso:3166`. FHIR selects all three from it with a `code` regex per form, `[A-Z]{2}` for `ValueSet/iso3166-1-2`, `[A-Z]{3}` for `-1-3`, and `[0-9]{3}` for `-1-N`, so an alpha-3 or numeric country code the specification binds has to validate. Only the alpha-2 form was a code, and `NLD` and `528` were refused against a system that holds `NL`. Each territory is three concepts now, sharing a display and carrying all three forms as properties.

- The viewer browses the concepts of one code system. `/ui/browse` searches a system, reads one concept with `CodeSystem/$lookup`, and walks the hierarchy the served version declares. What the screen offers is read from `TerminologyCapabilities` alone. A version that declares a filter carrying `child-of`, the operator FHIR defines as "all concept ids that have a direct parent that matches", gets the taxonomy tree on the property that filter is declared on; a version that declares other hierarchy operators, or none at all, gets the flat searchable list with a sentence naming what it does declare. Every search and every level of the tree is a `POST ValueSet/$expand` whose value set travels inline as the operation's own `valueSet` input, so the screen names no implicit canonical and browses any served system the same way; each request asks for `excludeNested` so one level arrives as one list. The tree follows the ARIA tree view pattern: one tab stop that follows the browser's own focus, the arrow keys walking and opening, `Enter` selecting, and each row carrying its level, its position among its siblings, and whether it is expanded. A row is keyed by the path of codes above it, so one concept sitting under two parents draws two rows that never share state, exactly one of them is announced as selected, and an answer that loops back stops at the repeat. A node whose children the server counts higher than it listed says so on the node, so a level cut short by the page size never reads as the whole of it. Every pane renders the request its answer belongs to rather than the address as it stands, so a code is never shown paired with the concept that was read before it. The concept pane draws every designation and property the server answered, and links the parents and children it declares. Every parameter lives in the address, so a concept you are reading, the filter you typed, and the nodes you opened are all one link you can share, and a refusal renders the server's own `OperationOutcome`.

- The viewer lists the concept maps a root holds and translates codes with them. `/ui/conceptmaps` reads `GET /{version}/ConceptMap` the way the value set screen reads its own type, draws every fact a map's publisher declared, and lists the groups it maps with the code count of each. The scope elements are read under both spellings, because R4 and R4B carry `source[x]` and `target[x]` and R5 renamed them `sourceScope[x]` and `targetScope[x]`. The `$translate` runner below appears only where the root's `CapabilityStatement` declares `translate` on `ConceptMap`, so the screen never offers a run the server then refuses. Every parameter is sent under the name that FHIR version's own `OperationDefinition` declares: R4 and R4B take `code`, `system`, `version`, and `targetsystem`, R5 renamed the code to `sourceCode` and the target system to `targetSystem`, and the R6 ballot renamed `system` and `version` to `sourceSystem` and `sourceVersion`. The answer is read the same way: a match's relation is labelled `Equivalence` where R4 and R4B answered one and `Relationship` where R5 and the R6 ballot did, over two different sets of codes, so one version's answer is never drawn as another's. Each match also draws the target `Coding`, the map it came from, the source concept and comments, and any `product`, `dependsOn`, or `property` the answer carried. Matches keep the server's own order, which is the edition's concept order for a reverse translation. Every parameter of a run lives in the address, so a translation is a link you can share, and a refusal renders the server's own `OperationOutcome`.

- The viewer lists the value sets a root holds. `/ui/valuesets` reads `GET /{version}/ValueSet`, filtered by the `url` and `version` search parameters, and reads one of them by id. The filter, the page, and the resource you opened all live in the address, so a list is a link you can share and the back button walks it. This server answers a search in one `searchset` and pages none of it, so the pages the screen walks are its own over the answer that arrived, and it says so. A value set you open draws every fact its publisher declared, the clauses its `compose` selects with, and a link that opens its canonical in the expansion runner. A resource that carries no id says so rather than drawing a link that would answer nothing, and a refusal renders the server's own `OperationOutcome`. The screen only reads: the server answers create, update, and delete on this resource type and the viewer calls none of them.

- The viewer runs `$expand` and walks its pages. `/ui/expand` takes a value set canonical with `filter`, `count`, `offset`, `displayLanguage`, `activeOnly`, and `includeDesignations`, sends each one only when you set it, and draws the concepts with their designations, `expansion.total`, and the parameters the server says it applied. Every parameter lives in the address, so a page is a link you can share and the back button walks the run; an implicit canonical carrying its own query string is percent-encoded into the one parameter it belongs to. An expansion the server marks with `valueset-unclosed` says so above the table, in the server's own words where it states a reason, because a code missing from an unclosed list is not a code the server rejects. A refusal renders the `OperationOutcome` verbatim, with the codes of `issue.details` beside the text, and a `too-costly` refusal adds what to do about it: ask for a page size and the runner walks the selection instead. The screen names no code system.

- The viewer's first screen answers what a deployment loaded. `/ui` reads `GET /{version}/metadata?mode=terminology` and draws one card per code system: the canonical, every served version with the default marked, whether the server reads the system's compositional grammar, the designation languages, the declared filters with their operators, the artifact the version was read from with the release the offline build recorded, the content mode where the FHIR version has that element, and whether subsumption is supported. R4 and R4B declare no `codeSystem.content`, so the card says the version does not carry it rather than showing nothing, and the R6 ballot's `version.value` is read where R4, R4B, and R5 use `version.code`. A system that declares no version, no language, or no filter states the absence, and a system read from no artifact, such as a registry the server carries, says that rather than reading as a gap. The screen names no code system: every card is the capability statement rendered, so a system this server has never served draws with no change to the viewer, and a test proves it by feeding a document naming an invented system. Each section discloses the request it issued, as a URL and as a `curl` line, and renders the server's own `OperationOutcome` inline when a read is refused.

- The server serves the viewer at `/ui`, and `/` redirects onto it. The bundle Trunk builds rides inside the `ferroterm` binary as a table of files the build script writes, so a release tarball and the container image behave the same and a request path never reaches the filesystem. A path under `/ui` the bundle does not hold answers `index.html`, which is how a client-side route deep-links; the fallback is scoped to `/ui`, so an unknown path outside it still answers the `not-found` `OperationOutcome`. Content-hashed assets are served `public, max-age=31536000, immutable` and `index.html` `no-cache`, each with its own media type and `X-Content-Type-Options: nosniff`. Asset requests are outside the request log and the `/metrics` histograms, so the latency figures keep describing the terminology operations. `FERROTERM_UI=off` drops the routes and restores today's `/`, and a binary built without the viewer serves no `/ui` route and says so at start.

- `$expand` over `urn:ietf:bcp:47` answers when the value set fixes the primary language subtag. RFC 5646 §2.1 gives every position of a tag a bounded shape (`language = 2*3ALPHA / 4ALPHA / 5*8ALPHA`, `script = 4ALPHA`, `region = 2ALPHA / 3DIGIT`) and §3.1 registers a finite list of subtags for each, so a fixed language leaves a finite list of tags: the language itself with each registered region, and, once a region is fixed too, that tag with each registered script. A selection that leaves the primary language open still answers `not-supported`, and an unpaged enumeration past the server's own expansion limit answers `too-costly` like any other. The expansion is marked unclosed whatever it lists, because `extension = singleton 1*("-" (2*8alphanum))` and `privateuse = "x" 1*("-" (1*8alphanum))` build unboundedly many tags on any of them, and it now states that as its `valueset-unclosed-reason`.
- Every subtag of a registry range is registered. The IANA Language Subtag Registry writes the private-use blocks as ranges (`qaa..qtz`, `Qaaa..Qabx`, `QM..QZ`, `XA..XZ`), and RFC 5646 §3.1.1 defines the notation: "The sequence '..' (U+002E U+002E) in a field-body denotes a range of values. Such a range represents all subtags of the same length that are in alphabetic or numeric order within that range, including the values explicitly mentioned." The reader took each range as one literal subtag, so `en-QM`, `en-XX`, and the private-use language `qaa` were well-formed but not valid, and `$validate-code` refused them. The registry now holds 8795 language, 274 script, and 343 region subtags.
- An implicit SNOMED CT value set carries the template the FHIR SNOMED CT page prints for it. The page gives a template per `?fhir_vs=` form and says "the content of the resource must conform to the template provided", and each one carries `version`, `name`, `description`, and `copyright` beside the `compose` the server already answered. The `copyright` is the page's own SNOMED International notice, character for character, which tells a consumer the expansion holds licensed content; `name` and `description` interpolate the sctid, the reference set, or the expression constraint as the template shows, with the preferred term where the template says "[sctid or preferred description]". `description` and `copyright` travel with the definition, as `publisher` does, so an expansion without `includeDefinition` is unchanged. The page prints no template for the bare `?fhir_vs`, so that form carries only the two fields every template shares.
- `?fhir_vs=refset` lists the language reference sets the edition defines. The page defines the set as "all concept ids that correspond to reference sets that are explicitly defined in the specified SNOMED CT edition", with no category excluded, and a language reference set is one; their membership reaches the designation index rather than the reference set tables, so the list missed them. The Netherlands edition lists 80 reference sets where it listed 75, the International edition 27 where it listed 25. The member-facing forms stay refused and now say why: a language reference set references descriptions, so "all concept ids in the specified reference set" selects none of them.
- A `version` naming only a SNOMED CT edition resolves to the greatest loaded release of that edition. The page tells clients to send that form, "At minimum the URI SHOULD contain the sctid of the SNOMED CT distribution", and lets a service default, "if the date of release is not provided, the Terminology Service may default to the most recent version of the named SNOMED CT distribution". Every operation that takes a system version reads it through the same resolver. The date-only form stays an error, as the same section asks, and so does an edition no loaded release belongs to.

- An expansion that leaves out codes the value set admits says so: `ValueSet.expansion` carries `http://hl7.org/fhir/StructureDefinition/valueset-unclosed` with `valueBoolean` true. `$expand` describes the case as a value set "unbounded due to the inclusion of post-coordinated value sets (e.g. SNOMED CT, UCUM)". Which systems report it is decided one at a time: BCP 13 media types selected by a filter (each registered type carries unboundedly many parameterised forms), SNOMED CT unless the include states `expressions = false`, UCUM and BCP 47 language tags, and a `CodeSystem` resource whose `content` is `fragment`. An include that names its concepts is complete whatever the system admits, and LOINC, RxNorm, the ICD and ICPC classifications, ICD-11, and ISO 3166 expansions list every member and are unchanged.

- `$expand` on `/r6` takes `handle-unclosed-expansion`, the parameter the R6 ballot alone declares. The ballot states it as a pair of rules: "If true this asserts that you will correctly handle an unclosed expansion and the returned expansion SHALL include the valueset-unclosed extension if the value set is unclosed. If handle-unclosed-expansion is set to false the server SHALL return an error if the value set is unclosed." So `true` is answered with the expansion and its mark, and `false` over an unclosed value set is a 400 `not-supported` `OperationOutcome` instead of an expansion. The ballot fixes nothing for the absent parameter, so a request that names none keeps the mark, which is what R4B and R5 describe. R4, R4B, and R5 declare no such input and refuse the name as undeclared, as they refuse any parameter their `OperationDefinition` does not carry.

- An expansion drawing on a code system fragment says which fragment and why. `ValueSet.expansion` carries `valueset-unclosed-reason` beside `valueset-unclosed`, naming the system whose resource holds only "a subset of the code system", and `expansion.parameter` carries a `used-fragment` per fragment the expansion drew on, beside the `used-codesystem` already answered. The terminology ecosystem asks a server to report "all versions of code systems used (in 'used-*')", and its `fragment/fragment-expansion` case fixes both spellings; that case now passes on `/r4b`, `/r4`, and `/r5`.

### Fixed

- A concept whose `status` property is `deprecated` is no longer reported inactive. The specification's own property definition says the two are different: "Concepts that are deprecated but not inactive can still be used, but their use is discouraged, and they should be expected to be made inactive in a future release" (<https://hl7.org/fhir/R5/codesystem-concept-properties.html>). Only `retired` is read as inactive, which is the value the `inactive` definition points at. An expansion no longer marks a deprecated concept inactive, and `activeOnly` no longer drops it.

- A `displayLanguage` that lands on a designation keeps the system's own display. Where a request asks for a language the concept carries a designation in, that designation becomes the `display`, and the code system's own display had nowhere to go: the answer repeated the promoted designation and dropped the original. It moves into the designation list now, marked preferred for the language the system states, so the answer carries each translation once.

- A display language a request refuses is no longer answered anyway. RFC 9110 section 12.5.4 gives a zero-quality range one meaning, "not acceptable", and `displayLanguage` carries that syntax, so `de, *;q=0` refuses every language the list does not name. Zero-quality ranges were dropped while parsing, so the request was answered as plain `de` and a concept with no German designation came back with the system's own display. A concept with nothing acceptable now carries no `display`, and the system's own reaches the answer as a designation.

- A request for the code system's own language reads the concept's display. `CodeSystem.concept.display` is already written in `CodeSystem.language`, and the provider looked for a designation first, so an `en` request against an `en` system could be answered with an alternate `en` designation ahead of the concept's own display.

- An unknown code is reported as `code-invalid` rather than `not-found`. The two issue types are different: `code-invalid` is "the code or system could not be understood, or it was not valid in the context", and `not-found` is "the reference provided was not found" (<https://hl7.org/fhir/R4B/valueset-issue-type.html>). A code system that resolved and a code it does not have is the first; the unresolvable system is still the second, with a 404.

- An expansion says which supplement it applied. A request may name one without a version, so the answer states the versioned canonical it resolved to as `used-supplement`, beside `used-codesystem` and `used-valueset`, rather than echoing the request's own `useSupplement`.

- An R6 `ConceptMap` element comment is read from the field R6 declares for it. R6 has `ConceptMap.group.element.comment` and R5 and earlier carry the same fact in an extension; only the extension was read, so an R6 document that stated the comment natively lost it on load and rendered without it.

- A parameter the operation does not declare is refused on `POST` as it is on `GET`. A `GET` was checked while its query was decoded and a `POST` carried a `Parameters` the codec read without consulting the operation, so the same parameter went through, was ignored, and the request answered 200 as though it had been honoured.

- Three contrast failures in the viewer, found by measuring every screen in both themes rather than by eye: the version switcher's label at 4.35:1, its selected version at 3.72:1, and the submit button in the dark theme at 3.74:1. The dark theme inverts the pairing rather than darkening the tint further, which would have fixed the text and broken the control's own boundary against the page.

- A concept map the deployment loaded reads at its own id and is found by a search. `GET ConceptMap` answered `total` 0 for a map `$translate` was resolving through, and `GET ConceptMap/{id}` answered nothing at all, while the capability statement declared `read` and `search-type` on the type. Every loaded map now answers both, under every version prefix, rendered in the reading version's own vocabulary: R4 and R4B carry `source[x]`, a `uri` `group.source` beside `sourceVersion`, `equivalence`, the `provided` unmapped mode, and an element that maps to nothing as a target with `equivalence = unmatched` and no code (<https://hl7.org/fhir/R4B/conceptmap.html>); R5 and R6 carry `sourceScope[x]`, a canonical `group.source`, `relationship`, `noMap` with `target` empty beside it as `cmd-4` requires, and `unmapped.otherMap` (<https://hl7.org/fhir/R5/conceptmap.html>).
- A resource in a `searchset` carries its own `Resource.id`, "the logical id of the resource, as used in the URL for the resource" (<https://hl7.org/fhir/R4B/resource.html#id>). A loaded `ValueSet` came back with a `fullUrl` and no id, so a client could see what a search returned and not read it; the read of a loaded value set carries the id too.
- `fhir-types` no longer forces `serde_json`'s `arbitrary_precision` feature on the crates that depend on it. Cargo unifies features across a build graph, so every dependent inherited a feature it cannot switch off, under which a JSON number deserializes as a private map and anything that buffers, an internally tagged enum among them, stops reading its own floats back. The feature was carrying a real requirement: FHIR says "Do not use an IEEE type floating point type, instead use something that works like a true decimal" (<https://hl7.org/fhir/R4B/datatypes.html#decimal>), so a decimal keeps the precision it was given. The codec now meets that requirement itself. It reads and writes FHIR JSON through its own document model, `fhir_types::codec::Value`, which holds a number in the text the document carried, so `1.10` and a decimal past `f64` precision round-trip unchanged on all four served versions through both write paths, and the crate turns on no `serde_json` feature that changes how anything else reads JSON. `Json::to_json`, `Json::from_json`, `Primitive::value_json`, and the XML conversion now speak `fhir_types::codec::Value` and `fhir_types::codec::Object` where they took `serde_json`'s. The bytes on the wire are unchanged, asserted over every resource of the four vendored FHIR packages and over the conformance suite.
- A `tx-resource` the request never resolves no longer refuses the whole request. One supplied resource that failed to deserialize took the request with it, so a `$expand` or `$validate-code` was answered 400 for a defect in a resource it does not touch. Cardinality is an aspect of validating a resource, which a server performs at its discretion, and an implementation "should be conservative in its sending behavior, and liberal in its receiving behavior" (<https://hl7.org/fhir/R4B/validation.html>). A supplied resource is now read leniently, so a required primitive that states no value reads as the value-less element it would be with only an extension, and a value set missing its `status` serves the request that names it. One the server still cannot use is recorded and answers only the request that resolves its `url`, with `issue.code` `invalid`, "content invalid against the specification or a profile" in the `IssueType` definition, where `structure` stays for a body the server cannot parse at all. A `compose.include.filter` with no value is such a resource: it answers `invalid` with the `vs-invalid` classification and `issue.expression` naming the filter. A `tx-resource` carrying a resource of a type the server never serves is still refused where it is stated.
- `ValueSet/$validate-code` no longer claims a code is outside a value set it cannot check. When the code's system is one the value set itself selects from and the server does not hold that system, membership is undetermined, so the answer now carries only the unknown-system issue beside `x-caused-by-unknown-system`. A system the request names that the value set does not select from is unchanged and still gets both issues.
- `inferSystem` names the systems that competed when more than one holds the code. The answer said only that the system could not be determined; it now lists the matching systems in the issue text, so a client can see why no single system was inferred.
- `$lookup` answers a `property` the code system does not define instead of dropping it. A client naming a property the server does not serve got a 200 with no signal, so a missing answer was indistinguishable from a concept with nothing to say. R5 and R6 bound the parameter to the codes the operation names itself plus "any property codes defined by this specification or by the CodeSystem", so a code outside that set is now a client error, and a property the code system's own specification defines that this server does not generate is `not-supported`. The two SNOMED CT normal form properties, `normalForm` and `normalFormTerse`, are the only ones in the second class today.

- A supplemented code system answers as the system it supplements. Naming a supplement (`useSupplement`, or the `valueset-supplement` extension a value set carries) layered a wrapper over the provider that answered its designations and properties and left most other questions to a default, so a supplemented SNOMED CT resolved no `?fhir_vs=` or `?fhir_cm=` URI and a supplemented BCP 13 refused a two-filter include that expands unsupplemented. `$expand` says naming a supplement behaves "the same way as if the supplements were included in the value set definition", and a supplement "extends an existing code system with additional designations and properties", so the wrapper now answers every other question with the supplemented system's own answer: the implicit value sets and concept maps and their metadata, the successors of an inactive concept, the inactive and abstract concept sets, filter evaluation and the bound a set of filters puts on a selection, subsumption the system decides itself, post-coordination, and the `CodeSystem` resource a resource-backed system serves.
- `$translate` over a SNOMED CT map reference set costs its answer rather than the release. The server built the whole `ConceptMap` of the named reference set on every request, one element and one store read per member, and then looked one code up in it, so the ICD-10 extended map of the International edition (137,678 members) answered in 28 seconds and every map answered in proportion to its size. A provider is now told which mappings a request needs, and the SNOMED provider reads only the reference set rows that carry them: the same request answers in 0.21 ms warm, and the three implicit maps of that edition, from 23,551 to 137,678 members, answer alike. Reading the whole map is unchanged and still available.

### Changed

- Every viewer screen is measured against WCAG 2.2 Level AA rather than checked by eye. The browser battery tabs through each screen in both themes and reports any control the keyboard never reached and any stop the browser drew no outline on, computes the contrast ratio of every text the browser painted, reads the tables, labels, ids and headings out of the DOM, and checks that a search, an expansion and a validation each announce themselves in a live region. The contrast is measured on the painted colour rather than on the token the source names, because Tailwind writes its palette in oklch and a browser resolves `color` in the space the author wrote.

- A SNOMED CT implicit `ConceptMap` states `group.element` in the edition's own concept order, the order `$expand` already uses, instead of the order the reference set file holds its rows in. No FHIR version orders `group.element`, and a selection of the elements has to read back in the same order as the whole map for a translation to answer identically either way. The matches a reverse `$translate` reports move with it; the set of matches does not change.
- A `$lookup` and a `$translate` answer in a fraction of the time, because a parameter costs its own value instead of the widest one the wire admits. A Rust enum is as large as its largest variant, and the generated `value[x]` enum admits `Dosage`, which carries a whole `Timing`: it was 4512 bytes, so every `ParametersParameter` cost 4736 whether it held a dosage schedule or the string `RxNorm`. An RxNorm `$lookup` writes 423 parameters and 945 nested parts, so it moved megabytes to say sixty kilobytes. The emitter now boxes every choice variant holding a complex type and leaves the primitives inline, which is what a terminology answer is nearly all of: the open type is 80 bytes and a parameter 304. The answer is also built once rather than copied into the wire tree. Measured over the local RxNorm and Netherlands artifacts, `$lookup` through the router went from about 630 to 232 microseconds on RxNorm and from about 300 to 139 on SNOMED CT. The response bytes are unchanged, asserted over every operation on all four served versions in both JSON and XML.
- A response is written from the typed resource. The generated FHIR types now carry their own `Serialize`, so `$lookup`, `$validate-code`, `$expand`, `$subsumes`, `$translate`, and every `OperationOutcome` write their answer straight into the response body instead of building a `serde_json` document first and writing that. The bytes are unchanged: the two paths are asserted identical over every resource of the four vendored FHIR packages and over generated `Parameters` documents, per version, so the primitive-plus-`_element` rule, the element order, and the absent-versus-null distinction are pinned where they were.

## [0.1.0] - 2026-09-06

### Added

- `FERROTERM_BASE_URL`: the URL clients reach the server at, stated per version as `CapabilityStatement.implementation.url` and in the terminology capabilities. A server behind a reverse proxy answers on an address it never sees, so the endpoint is configured rather than guessed from a socket or a forgeable header; a deployment that names none states no URL. `compose.yaml` gains a `proxied` profile: Caddy terminates TLS in front and the server publishes no host port.
- `GET /metrics`: the Prometheus exposition of the requests answered (a counter and a duration histogram per method, matched route, and status) and the code system versions loaded (one gauge each). The route is off the FHIR base path, so a scrape is never a terminology request, and the labels name the matched route rather than the URI, so the series count stays bounded whatever codes clients ask about.
- `X-Request-Id` on every response: the client's own value when it sent a usable one, a fresh UUID otherwise, and the same id in the request's log line. An id that is empty, over 128 characters, or not printable ASCII is replaced rather than echoed.
- `$batch-validate-code` on `ValueSet` and `CodeSystem`, on every served version: one `POST` carries the shared inputs once, a `validation` parameter per validation, each a `Parameters` of that validation's own inputs, and the answer repeats `validation` in the same order with that validation's `$validate-code` outputs. A validation states its own value for an input the request also states, and a validation the server cannot run answers an `OperationOutcome` in its own slot while the others still answer. No `OperationDefinition` declares the operation anywhere, so the contract is the terminology ecosystem suite's cases, whose `batch/batch-validate` now passes on `/r4b`, `/r4` and `/r5`.
- The fuzz targets under `fuzz/`: every parser an untrusted input reaches (ECL, the FHIR JSON and XML bodies, the SNOMED CT implicit `?fhir_vs=` and `?fhir_cm=` forms, and the RF2 file names, effective times, and identifiers) is fed arbitrary bytes by `cargo-fuzz`, weekly in CI and by hand for longer runs. The seeds are committed; a crash uploads the input that reproduces it.

### Fixed

- The terminology capabilities no longer claim SNOMED CT post-coordination. `CodeSystem.compositional` is "The code system defines a compositional (post-coordination) grammar" and `TerminologyCapabilities.codeSystem.version.compositional` is "If the compositional grammar defined by the code system is supported", two different statements that one flag answered, so a client was told it could send expressions and then got "no such concept" for every one. A provider now declares the grammar and this server's support for it separately: SNOMED CT defines the grammar and this server evaluates none, UCUM, BCP 13, BCP 47, and the ICD-11 linearizations parse the grammars they declare, and a `CodeSystem` resource that declares a grammar is served without one. A post-coordinated code is refused as a grammar this server does not evaluate (`not-supported`) rather than as a concept the edition lacks.
- A code system the deployment loaded reads at its own id and is found by a search. `GET CodeSystem/{id}` on the id the server prints at startup was a `404` and `GET CodeSystem?url=…` answered `total` 0, while the capability statement declared `read` and `search-type` and the configuration page documented the id, so a documented instance path addressed nothing. Every loaded version now answers both, under every version prefix: a system held behind an index answers its definition with `content = not-present`, and one loaded as a `CodeSystem` resource answers with the `content` it declared. A supplement stays applied to the system it supplements and is not served as an instance.
- `CodeSystem/{id}/$lookup` answers under `/r5` and `/r6`, whose `OperationDefinition` declares the operation at the instance level. The engine refused the instance level on every version; the level is now the served version's own declaration, so `/r4` and `/r4b`, which declare the type level only, still offer no such route.
- A SNOMED CT implicit value set or concept map based on a non-default edition answers when several editions are loaded. The FHIR SNOMED CT page lets any edition version stand as the base URL, and the edition in the base decides the membership, but the server only asked the default version of the system, so every `?fhir_vs` form and `?fhir_cm=` on another loaded edition was refused as a malformed URI. The registry now asks every loaded version, default first, so the bare `http://snomed.info/sct` base still answers from the default edition. A base naming an edition version no loaded version serves is a `not-found` on that version rather than `vs-invalid`.
- `$translate` over a SNOMED CT map reference set returns a target `Coding` carrying both a `system` and a `code`. R4B needs `ConceptMap.group.target`, the "absolute URI that identifies the target system that the concepts will be mapped to", unless the target value set names a single system or every target equivalence is `unmatched`, and an implicit map states neither. RF2 records the scheme nowhere on a member row, so the reference set names it: the ICD-10 extended map (`447562003`), the ICD-9-CM equivalence map (`447563008`), the ICD-O map (`446608001`), the CTV3 map (`900000000000497000`), and the US Edition's ICD-10-CM map (`6011000124106`) each state the URI FHIR publishes for their scheme, on the served `ConceptMap` and on every match. A map reference set outside that table answers `not-supported` instead of a code with no system. An association reference set names SNOMED CT on both sides, whichever reference set it is.
- The LOINC and RxNorm builds name a property key they never registered instead of reporting "too many concepts": a defect in the build no longer surfaces as a capacity error. The RxNorm relationship-type lookup is split the same way, and `TooMany` keeps its own meaning.
- An expression constraint of deeply nested brackets no longer takes the server down. The ECL parser descends with the grammar, so an unbounded nesting exhausted the stack and aborted the process, which no `OperationOutcome` survives; the parser now refuses past `sct_ecl::NESTING_LIMIT` (64) and the server answers the refusal as an `OperationOutcome`. Found by the `ecl_parse` fuzz target.

### Changed

- A flat `$expand` answers in the order the compose selected: the includes in order, each include's named concepts as it named them, each filter's concepts in the code system's own order, and the first occurrence winning where includes overlap. `count` and `offset` page over that order. No FHIR version fixes the order of an expansion, and `ValueSet.compose.include.concept` says an expansion typically follows the compose; a compose of one filter still pages off the selection bitmap without reading a concept. The ICD-11 postcoordination axis now answers in the WHO's own scale order, which the terminology ecosystem suite's `icd-11/expand-pcs-count` and `icd-11/expand-pcs-offset` cases assert together.

## [0.0.11] - 2026-09-05

### Added

- The build layers derivative reference set packages onto the edition they depend on: `ferroterm-build --rf2 <edition> --rf2-refset <package>` takes the flag repeatably, and each package's concepts, descriptions, and language reference set members join the edition's while its reference sets serve as implicit value sets over it. Every package's module dependency is checked first, so an edition older than the date a package was authored against is refused, naming the module and both dates, and so is a package naming a module the edition does not contain. The manifest records what was layered. The SNOMED CT ICNP Nursing Practice package is the shape this serves.
- `ConceptMap/$closure` maintains a named transitive closure table for a client, over any code system with subsumption: `name` alone creates or empties the table at version `0`, `name` with concepts answers the relationships the client did not have at a new version, and `name` with a version replays everything sent after it. The tables live in the database `FERROTERM_RESOURCES` names and outlive a restart. Naming a table the server was not asked to create is a `404`, and a table whose code systems changed under it answers `422` with `must be reinitialized`. The relationship is read from target to source, and each version states it in its own vocabulary. The R6 ballot ships no `ConceptMap-closure` definition, so `/r6` offers no `$closure` and declares none.
- The batch interaction: `POST [base]` with a `Bundle` of type `batch` runs every entry and answers a `batch-response` with one entry per request, in order, on every served version. A `GET` entry carries the operation's inputs in the query of `request.url` and a `POST` entry in a `Parameters` resource; every terminology operation is reachable, at the type level and at the instance level. The entries are independent: one that fails answers the `OperationOutcome` the same request would have answered on its own, the rest still answer, and the batch answers `200`. A `transaction` Bundle is refused with `not-supported`, and the capability statement declares the `batch` system interaction.
- Persisted `CodeSystem`, `ValueSet`, and `ConceptMap` resources: a deployment that names a database in `FERROTERM_RESOURCES` accepts create, update, read, version read, search by `url` and `version`, and delete on every served version, with the FHIR status codes and the `ETag` and `Last-Modified` headers. `meta.versionId` starts at `1` and rises with every write, `If-Match` makes a write conditional, a deleted resource reads as `410 Gone` and keeps its history. Every operation sees a persisted resource exactly as it sees one loaded from `FERROTERM_CODESYSTEMS`, on every version, and the resources are served again after a restart. A deployment that names no database refuses every write with a `422` and declares no write interaction in its capability statement.
- SNOMED CT implicit concept maps: `ConceptMap/$translate` answers `url=http://snomed.info/sct?fhir_cm=[sctid]` over the reference sets of the loaded edition, on the bare system URI or on the edition or version URI. The four association reference sets the FHIR SNOMED CT page lists (`POSSIBLY EQUIVALENT TO`, `REPLACED BY`, `SAME AS`, `ALTERNATIVE`) each carry the relationship that page gives them, and the map follows the page's template. A map reference set answers from `mapTarget`, with the complex and extended columns (`mapGroup`, `mapPriority`, `mapRule`, `mapAdvice`, `correlationId`, `mapCategoryId`) as `product` parts; no RF2 file records which system a `mapTarget` belongs to, so the group names no target system. A `$translate` that names no map and finds none falls back to the historical associations of an inactive concept, so a retired code answers with its `SAME AS` and `REPLACED BY` successors. Where the specifications are silent, the choice is marked in the code as our own design.
- `$expand` carries the code system's hierarchy: a compose of one include that selects a whole system or an `is-a` subtree nests its `expansion.contains`, with `total` counting every concept and `count` and `offset` paging over the pre-order flattening. `excludeNested` keeps it flat, and so does a text `filter` over a whole system, whose matches have no root to hang from.

### Changed

- The four loader pipelines SonarQube reports as most complex are split along their phases, with no change in behaviour: the LOINC and RxNorm builds and the DHD thesaurus and G-Standaard readers each drop from roughly 250 lines to under 60, and the four `too_many_lines` suppressions they carried are gone. The designation and property-key accumulators become small owned structs rather than closures over the enclosing scope.

## [0.0.10] - 2026-09-04

### Added

- `CapabilityStatement.rest[mode = server].security.service` on every served version, which the terminology ecosystem requires. A deployment names the authentication in front of the server with `FERROTERM_SECURITY_SERVICE` (codes of the FHIR `restful-security-service` value set, comma-separated); the server itself authenticates nobody and says so in text when a deployment declares none.
- `property` on `ValueSet/$expand` on R4 and R4B, pre-adopted from R6 through the ecosystem overlay as the terminology ecosystem requires; the requested properties travel as the R5 cross-version extensions `extension-ValueSet.expansion.property` and `extension-ValueSet.expansion.contains.property`, since those versions have no `property` element. Each version's `TerminologyCapabilities.expansion.parameter` is derived from the parameters its generated `$expand` contract declares, so a version never advertises a parameter it refuses.
- `normalized-code` on both `$validate-code` operations (the terminology ecosystem's output): the code as the system spells it when the request spelled it otherwise, with a `code-rule` note for an alternate form; `code` echoes the request's spelling, on `$lookup` too. `$expand` keeps the compose's spelling of an enumerated code. The capability statements list `property` among the expansion parameters on every version and name the release date of a released build.

### Fixed

- The build warns and omits the release date when `CHANGELOG.md` cannot be read or its heading for the version being built carries no FHIR `date`; a malformed date no longer reaches `CapabilityStatement.software.releaseDate`.
- The compose's spelling of an enumerated code survives an include merge and an `include.valueSet` import in an expansion, and an enumerated concept is located once.
- `excludeNotForUI = true` on `$expand` drops the abstract (`notSelectable`) groupers and `excludePostCoordinated = true` drops post-coordinated expressions; both were accepted and ignored.
- A code a case-insensitive system locates under another spelling is noted as `information` on `$validate-code`, the terminology ecosystem's severity. The message id every issue carries on the wire is decided where the issue is raised, never read off its wording.
- ICD-11: a codeless grouper keeps its abstract status for expansions (`contains.abstract`) and for `$validate-code` with `abstract = false`; only the `$lookup` output `abstract` is withheld, as the ecosystem's icd-11 case expects. A bare ICF code no longer counts as the dotted qualifier form.
- ClaML: a code earns the period after its third character only when its three-character category is one of its ancestors, so the ICD-O morphology class `M953` under `M` keeps its spelling beside the ICD-10 subcategory `M95.3`; the ICD-10-NL 2021 release builds.
- ICD-11: `postcoordinationValues` subproperties carry each value under its own code; an unknown ICF dotted qualifier is an unknown code; a codeless entity answers `notSelectable` as a property, not `abstract`. The `icd-11` suite mode passes 41 of 52 cases (from 28).

### Changed

- The committed terminology ecosystem pass lists grow to 499 general cases on `/r4b`, 500 on `/r4`, and 505 on `/r5` (from 480, 481, and 503), the R4-family `property` and the ICD-11 changes behind the gains.
- The workspace lint table is FerroEHR's: `clippy::all` and `clippy::pedantic` at `deny`, `as_conversions`, `pub_use`, `dead_code`, `missing_assert_message`, `map_err_ignore`, `unused_qualifications`, `rc_buffer`, `create_dir`, `exit`, the feature-name lints, and `non_ascii_idents = forbid` among the additions. Every finding is fixed at its site: an error that wrapped a conversion or parse failure now carries it as its source or states why the cause adds nothing, and the generated `fhir-types` crate carries `unused_qualifications` and `map_err_ignore` in its allow list because every path is spelled from the crate root and a primitive that fails to parse is reported by its path and kind.
- The licence of the project's own code is the Business Source License 1.1
  (`LICENSE`, `NOTICE`): free for non-production use and
  for non-commercial production use, a commercial licence for any other
  production use, and Apache License 2.0 four years after each version. Every
  header, manifest, badge, page, and image label names it, and the versions
  guard fails on a stale Apache 2.0 claim (#221). The `fhir-types` and `rf2`
  crates stay Apache License 2.0 on crates.io, so the FHIR types and the RF2
  reader remain usable by any Rust project (#223).

## [0.0.9] - 2026-09-04

The wire release: FHIR R4, R5, and the R6 ballot are served beside R4B from
the generated per-version modules, the terminology ecosystem's requirements
are an overlay on every version, the tx-ecosystem general mode passes 500 of
670 cases on R5, every route speaks FHIR XML as well as JSON through a codec
generated from the same definitions, and the crates are published on
crates.io under plain names.

### Added

- FHIR R6 (6.0.0-ballot5) is served under `/r6`, marked ballot-tracking in
  both capability statements; the R5 and R6 wires share one family of
  modules, and the ballot's `manifest`, `filterProperty`, and
  `handle-unclosed-expansion` are refused as `not-supported`, never absorbed.
- FHIR XML on every route: `_format` or `Accept` selects
  `application/fhir+xml` for responses, `Content-Type` names an XML
  `Parameters` request body, and both go through `fhir-types::xml`, a codec
  driven by a per-version element schema the generator emits, so the JSON
  codec's strictness applies to both wires. The capability statements list
  both formats.
- The terminology ecosystem overlay: every version's operation contract
  carries the parameters the HL7 terminology ecosystem requires beyond its own
  `OperationDefinition`, pre-adopted from R6 where the ballot declares them
  (the value set and system version trios, `inferSystem`,
  `lenient-display-validation`, `valueset-membership-only`, `useSupplement`,
  the validated `code`, `system`, `version`, `issues`, and `codeableConcept`,
  the `$translate` `source*` and `target*` names and `originMap`) and
  declared by the generator otherwise (`x-caused-by-unknown-system`,
  `x-unknown-system`, `inactive`, `status`, `activeOnly`,
  `used-conceptmap`, `used-system`, the `$translate` match parts
  `sourceConcept`, `sourceComment`, `targetComment`, `noMap`), each marked by
  source in the generated descriptor and in the capability statement.
- Validation answers the ecosystem's shapes: `issues` with the
  `tx-issue-type` codings and `operationoutcome-message-id` extensions, the
  message rule, the `CodeableConcept` shape, version disagreements resolved
  against the value set's version, wildcard system versions, supplements
  applied only when asked, `inactive` and `status` outputs, status-check
  notes for draft, experimental, deprecated, and withdrawn resources,
  deprecated and withdrawn concepts and designations, a value set's own
  language as the display language, whitespace-only display differences,
  and `activeOnly` and membership-only validation.
- `$expand` lists every designation when none is named, filters them by
  `urn:ietf:bcp:47|<lang>`, applies a value set's `valueset-expansion-parameter`
  defaults, populates `contains.version` when a system appears at several
  versions, anchors the `regex` filter, and flags inactive concepts with their
  status.
- `$translate` answers every match with `originMap` and the ecosystem's
  parts, treats a `noMap` element and a `not-related-to` target as answers,
  reports chained (`other-map`) maps as `used-conceptmap`, and reads a
  `target*` input in reverse on every version.
- The Nederlandse Labcodeset: `ferroterm-build --labcodeset` reads the
  publication (the new `labcodeset` crate) and writes the value set over LOINC,
  the LOINC supplement with the Dutch names and the publication's facts, and
  the ordinal outcome value sets as FHIR resources for `FERROTERM_CODESYSTEMS`.
- Conformance badges per served version from the committed pass lists, and a
  Sonar project key that follows the rename to FerroTERM.
- FHIR R5 (5.0.0) is served under `/r5` with the shapes R5 declares: the
  validated `code`, `system`, `version`, and itemised `issues` on both
  `$validate-code` operations, `definition` on `$lookup`, `property` and
  `useSupplement` on `$expand` (with `expansion.property` and
  `contains.property`), and the R5 `$translate` parameter names
  (`sourceCode`, `targetCode`, `relationship`, `originMap`). The R4 and R4B
  endpoints now emit only the outputs their own OperationDefinitions declare.
  The tx-ecosystem suite runs against `/r5` in CI too
  (`conformance/tx-ecosystem/passing-r5.txt`).
- FHIR R4 (4.0.1) is served under `/r4` from the generated `fhir_types::r4`
  module: every terminology operation with R4's own `OperationDefinition`
  parameter set, `GET /r4/metadata` and `?mode=terminology` as R4 resources,
  `$versions`, `$cache-control`, and the `ValueSet` read and search. One set
  of macros instantiates the wire per version, so R4 and R4B cannot drift; a
  cache started on one version serves the other. The tx-ecosystem suite runs
  against `/r4` in CI too (`scripts/checks/tx-ecosystem.sh --fhir r4`,
  `conformance/tx-ecosystem/passing-r4.txt`).

### Changed

- The `crates/*` members are published on crates.io under plain names
  (`fhir-types`, `rf2`, `concept-graph`, `concept-store`, `designation-index`,
  `sct-ecl`, `fhir-terminology`, `loinc`, `classification`, `dhd-thesaurus`,
  `gstandaard`, `labcodeset`, `icd11`, `rxnorm-rrf`) on their own lockstep
  crate line, bumped with their packaged content and guarded in CI, and
  published through crates.io Trusted Publishing from the release and a
  dispatch lane.
- A parameter declared as a primitive reads the primitives that specialize it
  (a `code` for a `string`, a `canonical` for a `uri`), derived by the
  generator from the FHIR type hierarchy.
- The licence of the project's own code is the Apache License 2.0 (`LICENSE`,
  `NOTICE`), replacing MIT; every SPDX header, manifest, badge, image label,
  and page that named MIT follows. Releases up to v0.0.8 stay under the MIT
  terms they were published with. (A Business Source License change merged and
  was reverted the same day, before any release carried it.)

## [0.0.8] - 2026-09-03

The ECL release: the SNOMED CT Expression Constraint Language 2.2, parsed
from the official grammar and evaluated as set algebra over the closure, the
attribute graph, and the reference set tables, behind `?fhir_vs=ecl/` and the
`constraint` filter; the artifact gains the attribute, member, and identifier
files the evaluator reads; LOINC's class parts and axes are served as the
release defines them.

### Added

- ECL: `sct-ecl` parses the Expression Constraint Language 2.2 with a
  lexer and a parser that follow the official ANTLR grammar rule for rule
  (<https://github.com/IHTSDO/snomed-expression-constraint-language>, the tag
  pinned in `docs/VERSIONS.md`, vendored with the example corpus by
  `scripts/vendor/ecl-grammar.sh`). The syntax tree names the grammar's
  constructs; its `Display` prints a canonical form that parses back to the
  same tree; a malformed expression is a typed error with the byte offset and
  the token class expected there. Evaluation follows in the next change.
- SNOMED CT: `ferroterm-build --rf2` writes three more files beside the store
  for the ECL evaluator: `attributes.bin` (every active inferred relationship
  that is not is-a, with its role group and its concept, number, or string
  value, plus an inverted index by type and value), `members.bin` (the active
  member rows of every concept-referencing reference set with their fields,
  the OWL axiom reference sets left out), and `identifiers.bin` (the alternate
  identifiers of the RF2 identifier file). The provider opens them when the
  manifest names them; an older artifact still opens.
- ECL: `sct-ecl` evaluates a parsed expression constraint against an
  edition as set algebra over the closure, the attribute graph, and the
  reference set tables (`sct_ecl::eval`): every constraint operator
  (`<`, `<<`, `<!`, `<<!`, `>`, `>>`, `>!`, `>>!`, `!!>`, `!!<`), member of
  with field selection, refinements with attribute and group cardinalities,
  the reverse flag, dotted attributes, concrete values, conjunction,
  disjunction, exclusion, the description, concept, and member filters, the
  history supplements, and alternate identifiers. The SNOMED provider is the
  edition behind it; an unknown identifier, scheme, field, or dialect alias
  is a typed error, and a construct the artifact cannot answer (a description
  module or effective time filter, a filter on inactive members) is refused
  as unsupported.
- SNOMED CT: `?fhir_vs=ecl/[ecl]` (the expression URI-encoded, on the
  system, edition, or version URI) and the `constraint` filter of
  `ValueSet.compose` evaluate the expression constraint
  (<https://hl7.org/fhir/R4B/snomedct.html>); the `expressions` filter accepts
  `false` and refuses `true` as not supported. Malformed ECL is an
  `OperationOutcome` `invalid` with the byte offset, an identifier the
  edition lacks is `code-invalid`. Parsed expressions are cached.

### Fixed

- LOINC: the class parts that only the Component Hierarchy by System names
  (42,554 in 2.83, such as `LP442038-8 |Bacteria | Abscess | Microbiology|`)
  are concepts with the hierarchy's text as their name, so `concept is-a` and
  `ancestor` over a part reach the terms under it (they were dropped with their
  terms before). The six axes (`COMPONENT`, `PROPERTY`, `TIME_ASPCT`,
  `SYSTEM`, `SCALE_TYP`, `METHOD_TYP`) carry the part the primary part links
  name, as the FHIR LOINC page types them; a filter on an axis matches the
  part's code or its name with `=` and `in`, and its name, code, or column
  text with `regex`. `ferroterm-build --loinc` reads `LoincPartLink_Primary.csv`
  from the zip.
- LOINC: a part displays its `PartName` (`PANEL.HL7.CYTOGEN`), as the
  reference servers do where the FHIR page names no display; `PartDisplayName`
  follows as a synonym.
- `TerminologyCapabilities.codeSystem.version.language` lists the designation
  languages as `CommonLanguages` codes (a tag outside the set by its primary
  subtag, or left out): R4B binds the element to nothing, but the FHIR
  validator converts the resource to R5, whose binding is required, and
  stopped on `ar-JO` from the LOINC linguistic variants. `$lookup`
  designations keep every tag.
- LOINC: the release zip's `AccessoryFiles/PanelsAndForms/Loinc.csv` is no
  longer mistaken for the term table, and a published code whose check digit
  does not follow the Mod 10 algorithm (`11491-6`, deprecated, in 2.83) is
  read as the table lists it; the check digit still applies to codes a client
  submits.

## [0.0.7] - 2026-09-03

The code systems release: the ICD-11 code systems from the WHO ICD-API local
deployment, ATC/DDD, the DHD thesauri, and the G-Standaard product ladder join
the served systems; SNOMED CT gains its implicit value sets; `$expand` pages
over selection bitmaps before reading a concept; `Accept-Language` selects the
display language; and the README, the landing page, and the book describe the
shipped server.

### Added

- SNOMED CT: the implicit value sets `?fhir_vs` (every concept),
  `?fhir_vs=isa/[sctid]`, `?fhir_vs=refset`, and `?fhir_vs=refset/[sctid]` on
  the system, edition, or version URI (<https://hl7.org/fhir/R4B/snomedct.html>);
  `?fhir_vs=ecl/` is refused with an `OperationOutcome` until the ECL
  milestone. `concept in [sctid]` is reference set membership, as the page
  defines it. `ferroterm-build --rf2` writes the active concept members of
  every concept-referencing reference set to `refsets.bin` beside the store
  (an artifact without the file still opens, with no reference sets).
- ICD-11: `ferroterm-build --icd11 <cache> [--icd11-api <url>]` walks a local
  deployment of the WHO ICD-API into a cache of entity JSON and builds the
  MMS, the ICF, and the Foundation as three code systems
  (`http://id.who.int/icd/release/11/mms`, `.../icf`,
  `http://id.who.int/icd/entity`), served from `FERROTERM_INDEX`. A code is a
  short code, an entity URI in either form, or a postcoordination expression
  validated against the stem's axes, with `stem` and `postcoordinationValues`
  in `$lookup`; `id`, `parent`, and `child` are URIs; an entity without a
  short code is `notSelectable`; a stem's scale is an implicit value set
  (`<uri>/postcoordinationScale/<axis>`). `$lookup` properties now carry
  `description` and `subproperty` parts, and a `uri` value.
- The `Accept-Language` header selects the display language of `$lookup`,
  `$validate-code`, and `$expand` when the request names no
  `displayLanguage`; the parameter wins when both are given. Both carry a
  language range list (`en, en-AU; q=0.4`, `de,*`), resolved against the
  languages the code system carries by quality, then position; `*` is the
  system's own language.
- ATC/DDD: `ferroterm-build --atc <index.csv|BST801T> --atc-version <year>`
  builds the WHO index (exported as CSV) or the G-Standaard `BST801T` file
  into the classification layout under `http://www.whocc.no/atc`: the five
  levels as `kind`, the tree from the code prefixes, the names as
  designations by language, every DDD a `ddd` property.
- DHD thesauri: `ferroterm-build --dhd <delivery.zip|dir> [--dhd-version <v>]`
  builds a Diagnosethesaurus or Verrichtingenthesaurus delivery
  (Uitleverformaat 5.0 CSV tables) into a flat classification under
  `urn:oid:2.16.840.1.113883.2.4.3.120.5.1`: the terms as designations by
  type and language, the SNOMED CT identifier, the ICD-10, DBC, and ZA
  derivations, roles, code mappings, replacements, splits, and umbrella terms
  as properties, ended concepts inactive. The build writes
  `conceptmaps/dhd-to-snomed.json` and `dhd-to-icd10.json` (FHIR R4B
  `ConceptMap`) for `FERROTERM_CODESYSTEMS`. A classification without a tree
  (no `hierarchyMeaning`) is served without `parent`/`child` properties and
  without subsumption.
- G-Standaard: `ferroterm-build --gstandaard <dir> --gstandaard-version
  <release>` builds the product ladder from the fixed-length files (`BST711T`,
  `BST052T`, `BST031T`, `BST004T`, names through `BST020T`, thesauri through
  `BST902T`) into four flat classifications under `<out>/{gpk,prk,hpk,artikel}`
  (`urn:oid:2.16.840.1.113883.2.4.4.1`, `.10`, `.7`, `.8`): the full name as
  display, short and label names as designations, the rungs above a concept,
  the ATC code, substance, strength, form, route, brand, and firm as
  properties; removed records skipped, articles with a removal date inactive.

### Changed

- `ValueSet/$expand` pages before it reads: includes and excludes are bitmap
  algebra per code system version, `total` is the bitmap count, and only the
  `count` members after `offset` are read from the store. The order within a
  system is the provider's concept order (the ordinal the build assigns from
  sorted codes; a FHIR `CodeSystem` resource's concepts are numbered in code
  order too) instead of a string sort of the codes, so a page over 133,736
  SNOMED CT descendants answers in 0.6 ms instead of a second, the whole Dutch
  edition in 3 ms instead of four seconds. `activeOnly` over a large set
  subtracts the provider's inactive set, which SNOMED CT reads once from the
  store (0.4 s) and keeps.

## [0.0.6] - 2026-09-03

The ICD-10 and RxNorm release: a ClaML classification (WHO ICD-10, ICD-10-NL,
or any other) and the NCHS ICD-10-CM release build into the artifact layout
and are served with the FHIR ICD page's conventions, and an RxNorm release
(the full release or the Current Prescribable Content) is served with the five
FHIR filters over typed relationship edges.


### Added

- The ICD-10 family: `ferroterm-build --claml <xml|zip> --system <uri>` builds
  a ClaML classification (WHO ICD-10, ICD-10-NL, or any other) and
  `ferroterm-build --icd10cm <dir|zip>...` builds the NCHS ICD-10-CM release
  (the tabular XML and the order file) into the artifact layout, and the
  server serves them from `FERROTERM_INDEX` beside SNOMED CT and LOINC.
  Chapters, blocks, categories, and subcategories are the codes with the
  period the FHIR ICD page requires; the single-parent tree is the graph
  (`classified-with`); titles, inclusion terms, and short descriptions are
  designations; every other note kind is a property and a filter beside
  `kind`, `usage`, and `valid`; ClaML modifiers expand onto their leaves and
  the ICD-10-CM seventh-character codes hang under their stem. The provider
  answers the generic filters over the tree and `$subsumes` from the closure;
  the ICD page defines no filters and no implicit value sets, so there are
  none.
- RxNorm: `ferroterm-build --rxnorm <zip|dir>` builds the full release or the
  Current Prescribable Content into the artifact layout (the RXCUIs with an
  `RXNORM` atom as codes, the `RXNORM` string as the display, every kept atom
  as a designation, `TTY`, `SAB`, `STY`, and the `RXNORM` attributes as
  properties, the `RXNORM` relationships as typed edges both ways), and the
  server serves it from `FERROTERM_INDEX`. The provider follows the FHIR
  RxNorm page: the `STY`, `SAB`, and `TTY` filters, every `REL` code and
  `RELA` label as a filter over the edges (`=`, `in`, `CUI:` or `AUI:`
  values), the `/vs` implicit value set, no subsumption. Only the unrestricted
  sources are kept unless `--rxnorm-sources` names the licensed ones.



## [0.0.5] - 2026-09-03

The LOINC release: a LOINC release builds into the same artifact layout as a
SNOMED CT edition and is served beside it, UCUM ships with the server, and the
hierarchy closure and the designation index move out of the database into
files beside it, which brings the Dutch edition to 589 MiB on disk and 49 s to
build.


### Added

- LOINC: `ferroterm-build --loinc <release zip or directory>` builds a LOINC
  release into the artifact layout (terms, parts, answer lists, and answers as
  codes; the Component Hierarchy by System as the graph; every `Loinc.csv`
  field as a property; long common names, short names, consumer names, part
  and answer texts, and every linguistic variant as designations), and the
  server serves it from `FERROTERM_INDEX` beside SNOMED CT, the manifest
  naming the system. The provider follows the FHIR LOINC page: codes compared
  without case, `LONG_COMMON_NAME` (or a translation) as the display,
  `STATUS = DEPRECATED` inactive, `=` and `regex` on every field, `copyright`,
  `parent`, and `ancestor` over the hierarchy, and the implicit value sets
  `http://loinc.org/vs`, `/vs/[LL id]`, and `/vs/[part code]`.

### Changed

- The artifact layout: `ferroterm-build` writes the hierarchy closure and the
  designation index as `hierarchy.bin` and `text.bin` beside `store.redb`
  instead of as blobs inside it (manifest version 2, store layout 2), which
  removes the large-value pages and their fragmentation from the database.
  Artifacts built before this change must be rebuilt.

## [0.0.4] - 2026-09-03

The multi-terminology release: any FHIR `CodeSystem`, `ValueSet`, and
`ConceptMap` resource is served beside SNOMED CT, the `ValueSet` and
`ConceptMap` operations join the `CodeSystem` ones on R4B, the registry systems
(BCP 47, BCP 13, ISO 3166-1) ship with the server, request-scoped resources
and `$cache-control` make the HL7 terminology ecosystem suite runnable, and it
runs in CI against a committed pass list. The index builds from the release
zip with a tool that ships in the release and the image.

### Added

- UCUM (`http://unitsofmeasure.org`), served without configuration: expressions
  are parsed against the UCUM grammar over the vendored `ucum-essence.xml`
  (2.2, its licence alongside) and reduced to a magnitude over the seven base
  units; every valid expression is a code and its own display, with an English
  name composed from the essence; `canonical` and `property` are properties and
  filters; `$subsumes` answers `equivalent` for the same unit and
  `not-subsumed` otherwise; the implicit value sets `/vs` and
  `/vs/[expression]`; enumeration is refused.

- The registry systems, served without configuration: BCP 47 language tags
  (`urn:ietf:bcp:47`, the RFC 5646 grammar over the IANA Language Subtag
  Registry; a well-formed tag with an unregistered subtag is not a code), BCP
  13 media types (`urn:ietf:bcp:13`, the RFC 6838 grammar; `registered` and
  `base` filters, `registered = true` enumerates the IANA registry, and
  `$subsumes` decides by parameters, declining a parameter it does not know),
  and ISO 3166-1 country codes (`urn:iso:std:iso:3166`, from Unicode CLDR;
  case-insensitive alpha-2 codes with `alpha3` and `numeric`, `code regex`).
  The IANA and CLDR data is vendored with provenance
  (`scripts/vendor/registries.sh`).
- `ValueSet/$validate-code` decides membership include by include against
  the code itself, so a value set over a system that cannot be enumerated
  validates; `$expand` answers `too-costly` for more than 1000 concepts without
  `count`; every `OperationOutcome` issue carries `details.text` and a
  `tx-issue-type` coding.

- `ferroterm-build --rf2` takes the SNOMED CT release zip as distributed, not
  only the unpacked directory: the `Snapshot/` tree is unpacked to a temporary
  directory removed with the build, and the bytes written equal those of a
  build from the directory. The tool ships in every release tarball beside
  `ferroterm` (with its own CycloneDX SBOM and attestation) and in the
  container image at `/usr/local/bin/ferroterm-build`; `compose.yaml` gains a
  one-shot `build` service under the `build` profile, so the quickstart is
  `FERROTERM_RF2=<release.zip> docker compose run --rm build` then
  `docker compose up`.

- `ConceptMap/$translate` on R4B, type level. A map is inline (`conceptMap`),
  loaded from a `FERROTERM_CODESYSTEMS` directory (`url` and
  `conceptMapVersion`), or chosen by `source` and `target` scope and
  `targetsystem`; the input is `code` with `system`, a `coding`, or a
  `codeableConcept`; `reverse` reads the groups the other way. R4's
  `equivalence` and R5's `relationship` vocabularies reduce to one model, an
  element without a target or with `noMap` answers `unmatched`, and
  `unmapped` rules (`provided`, `fixed`, `other-map`) apply. Each `match`
  also carries `originMap`, `sourceConcept`, `sourceComment`, and `noMap`, as
  the terminology ecosystem expects. `ConceptMap` resources travel in
  `tx-resource` like the others.

- Request-scoped resources: `tx-resource` parameters on every operation carry
  `CodeSystem` and `ValueSet` resources served for that request only (a
  supplement applies to the system it names; another resource type is
  refused), `POST $cache-control?mode=start` front-loads them under a
  `cache-id` that the `X-Cache-Id` header names on later requests
  (`mode=end` releases it; an idle cache expires after 30 minutes), and
  `GET $versions` answers the FHIR version of the base. Loaded value sets are
  readable (`GET ValueSet/{id}`) and searchable by `url` and `version`. The
  capability statement gains its canonical, `instantiates` the terminology
  server statement, the `ValueSet` interactions and operations, `versions`
  and `cache-control`, and the ecosystem feature extensions; the terminology
  capabilities list the `$expand` parameters the server evaluates.

- `ValueSet/$expand` and `ValueSet/$validate-code` on R4B, type level, over the
  compose layer. A value set is inline (`valueSet`), loaded from a
  `FERROTERM_CODESYSTEMS` directory (`url` and `valueSetVersion`; the greatest
  version is the default), or a provider's implicit form; `include.valueSet`
  resolves through the same store and a cycle is refused. The expansion is
  flat, pages with `offset` and `count`, honours `activeOnly`, `filter`,
  `displayLanguage`, `includeDesignations` with `designation`,
  `includeDefinition`, `system-version`, `check-system-version`,
  `force-system-version`, and `exclude-system`, and echoes every effective
  parameter plus one `used-codesystem` per code system version used.
  Validation answers `result`, `message`, and `display`, infers the system
  when the value set draws on one, checks the display against the
  designations, marks inactive codes with a warning, and appends the
  `system`, `version`, and `code` echo and an `issues` `OperationOutcome` with
  `tx-issue-type` codings, as the terminology ecosystem expects.

- Any code system published as a FHIR `CodeSystem` resource is served:
  `FERROTERM_CODESYSTEMS` names directories of resources (a FHIR package's
  `package/` directory, such as HL7 Terminology 7.3.0, or plain JSON files) in
  R4, R4B, R5, or R6. Nested concepts and `parent`/`subsumedBy` properties
  form the hierarchy when `hierarchyMeaning` is `is-a`; `caseSensitive`,
  `content` (`example` and `not-present` refuse code lookup and enumeration),
  `versionNeeded`, the resource's own `property` and `filter` declarations,
  and the standard `inactive`, `notSelectable`, `parent`, and `child`
  properties are honoured. A `content = supplement` resource adds its
  designations and properties to the system it supplements; a designation in
  the requested language is the display when the system has none.
- `CodeSystem` instance ids carry the system URL when the version does not,
  so two systems at version `1` do not collide.

- The generated FHIR layer covers R4: `hl7.fhir.r4.core` 4.0.1 is vendored with
  provenance and `fhir-types` gains the `r4` module (131 root-set types,
  the terminology operation contracts, the JSON codec, and the `Parameters`
  conversions), with every terminology resource of the package round-tripping.
- The generated FHIR layer tracks the R6 ballot: `hl7.fhir.r6.core`
  6.0.0-ballot5 (published on packages2.fhir.org) is vendored with provenance
  and `fhir-types` gains the `r6` module (161 root-set types, the
  operation contracts including the new `tx-resource` parameters, the codec,
  and the `Parameters` conversions). Ballot content: every R6-only behaviour
  is re-verified when R6 publishes.

## [0.0.3] - 2026-09-02

The first release that serves: a built SNOMED CT edition answers `$lookup`,
`$validate-code`, and `$subsumes` on FHIR R4B, from a binary or the container
image, with a quickstart compose file and readable console logs.

### Added

- `ferroterm-build --rf2 <release> --out <dir>`: the offline build from a SNOMED
  CT RF2 Snapshot to the served artifacts. One `redb` store per edition version
  with the concepts, designations, language-reference-set acceptabilities, the
  `parent`, `definitionStatus`, and `module` properties, and every concept-model
  attribute keyed by its concept id; the is-a hierarchy and the designation
  search index in its blob slots; and a `manifest.json` naming the edition and
  version URIs, the release date, the languages, and the counts. Two builds of
  the same release are byte-identical; the Netherlands edition builds in about
  a minute.
- The first served operations on FHIR R4B: `CodeSystem/$lookup`,
  `CodeSystem/$validate-code`, and `CodeSystem/$subsumes` under `/r4b`, by `GET`
  with query parameters or `POST` with a `Parameters` resource, at the type
  level and (for the latter two) on a `CodeSystem` instance; every client input
  error is an `OperationOutcome`. `GET /r4b/metadata` returns the
  `CapabilityStatement` and `?mode=terminology` the `TerminologyCapabilities`
  describing the loaded editions. The server loads the artifact directories
  named by `FERROTERM_INDEX` at start and refuses a missing or damaged one.
- The code system provider seam and the compose layer the operations run on,
  with SNOMED CT as the first provider: identity by edition version URI,
  display by language reference set, the SNOMED-on-FHIR properties, subsumption
  from the closure, and text search from the index.
- The container image `ghcr.io/rubentalstra/ferroterm` (`linux/amd64` and
  `linux/arm64`; the static binary on `distroless/static-debian13`, numeric
  non-root user, listening on `0.0.0.0:8080`), built from the attested static
  binaries with SLSA Build L3 provenance on the index and each platform manifest
  and an SPDX SBOM per platform, all verifiable with
  `gh attestation verify oci://…`.
- A `compose.yaml` quickstart at the repository root, attached to every
  release: it pulls the released image, mounts a built index read-only, binds
  the loopback interface, and runs with every capability dropped and a
  read-only root filesystem. `docker compose up` beside an index is the whole
  install.
- Console logs an operator can read: a startup banner naming the version and
  the maintainer, one line per loaded code system version (id, system, version,
  concepts, languages, path), one line per request (method, route, status,
  latency, the system and code named), and one line on stop.
  `FERROTERM_LOG_FORMAT` chooses `pretty` (colour on a terminal) or `json` (one
  object per line); `auto`, the default, picks by whether stdout is a terminal.
  `RUST_LOG` filters; the HTTP stack's crates default to `warn`.
- The server stops cleanly on `SIGTERM` and `SIGINT`, finishing the requests in
  flight.

### Changed

- Release binaries ship for Linux only (`x86_64` and `aarch64`, gnu and musl):
  the server runs in a container or on a Linux host. The macOS build is
  dropped from the release; a developer on a Mac builds from source.

## [0.0.2] - 2026-09-02

The first published release. It carries the 0.0.1 contents below plus the
release-build fix; the 0.0.1 tag exists but never published (its build jobs
failed at the packaging step) and stays as an unpublished draft.

### Fixed

- The release build packages the server binary again: the binary is named
  `ferroterm`, as the release workflow, the install guide, and the container
  image expect. The 0.0.1 tag never published because the crate produced
  `ferroterm-server` and the packaging step found no file to strip.

## [0.0.1] - 2026-09-02

The first cut: the project foundation, the generated FHIR layer for R4B and
R5, and the first three SNOMED CT engine substrates (RF2 loading, the
subsumption graph, the concept store). Nothing is served yet; the server
binary answers `GET /health` only.

### Added

- The Cargo workspace: the seven engine crates, the `ferroterm-server` binary
  (with a `GET /health` route), and the two tools, with the pinned dependency
  set, the workspace lint table, and the Rust CI lanes active.
- Project foundation: architecture, `.claude/` project configuration (rules,
  agents, hooks, skills, memory), CI/CD + supply-chain scaffolding, the tracker
  work-style, and citation/funding metadata.
- `fhir-codegen` and the generated `fhir-types` crate: the
  vendored, pinned `hl7.fhir.r4b.core` 4.3.0 and `hl7.fhir.r5.core` 5.0.0
  packages (with provenance), the terminology root-set types per version (133
  for R4B, 154 for R5), the operation contracts (`$lookup`, `$validate-code`,
  `$subsumes`, `$expand`, `$translate`, `$find-matches`, `$closure`) as the
  version's `OperationDefinition` declares them, and a JSON codec that
  round-trips every terminology resource in both packages. A CI drift check
  regenerates and fails on any diff.
- `rf2`: the SNOMED CT RF2 Snapshot loader and typed component model
  (SCTID check digits and partitions, file-name grammar, concepts,
  descriptions, relationships, concrete values, reference sets with typed
  views, module dependencies resolved to an edition URI).
- `concept-graph`: integer-keyed CSR adjacency and roaring transitive-closure
  bitmaps over the inferred is-a hierarchy, the `$subsumes` outcome over them,
  and a versioned artifact layout.
- `concept-store`: the read-only `redb` concept and designation store with
  point reads, precomputed preferred designations per language reference set,
  typed properties, and blob slots for the graph and text artifacts.

### Changed

- The project has its official name, FerroTERM (Ferro for the Rust family it
  shares with FerroEHR, TERM for terminology), with the site at
  <https://ferroterm.eu>. The repository, every crate (`ferroterm-*`), binary,
  environment variable (`FERROTERM_LISTEN`), and document carry the name; the
  Notio codename is retired.
- The engine is code-system-neutral by design: the FHIR terminology operations
  talk to a code system provider seam, SNOMED CT is the first provider, and
  LOINC, UCUM, ICD-10, and the other systems in `docs/terminologies.md` follow
  through the same seam.
- No existing Rust terminology or FHIR crate is a dependency; the README
  records the evaluation and the reasons.

[Unreleased]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.8.6...HEAD
[0.8.6]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.8.5...v0.8.6
[0.8.5]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.8.4...v0.8.5
[0.8.4]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.8.3...v0.8.4
[0.8.3]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.8.2...v0.8.3
[0.8.2]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.8.1...v0.8.2
[0.8.1]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.10...v0.8.0
[0.7.10]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.9...v0.7.10
[0.7.9]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.8...v0.7.9
[0.7.8]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.7...v0.7.8
[0.7.7]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.6...v0.7.7
[0.7.6]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.5...v0.7.6
[0.7.5]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.4...v0.7.5
[0.7.4]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.3...v0.7.4
[0.7.3]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.2...v0.7.3
[0.7.2]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.9...v0.5.0
[0.4.9]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.8...v0.4.9
[0.4.8]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.7...v0.4.8
[0.4.7]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.6...v0.4.7
[0.4.6]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.5...v0.4.6
[0.4.5]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.4...v0.4.5
[0.4.4]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.3...v0.4.4
[0.4.3]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.3.3...v0.4.0
[0.3.3]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.10...v0.2.0
[0.1.10]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.8...v0.1.10
[0.1.8]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.7...v0.1.8
[0.1.7]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/FerroHEALTH/FerroTERM/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.1.1
[0.1.0]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.1.0
[0.0.11]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.11
[0.0.10]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.10
[0.0.9]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.9
[0.0.8]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.8
[0.0.7]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.7
[0.0.6]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.6
[0.0.5]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.5
[0.0.4]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.4
[0.0.3]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.3
[0.0.2]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.2
[0.0.1]: https://github.com/FerroHEALTH/FerroTERM/releases/tag/v0.0.1
