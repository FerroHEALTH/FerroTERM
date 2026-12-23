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
