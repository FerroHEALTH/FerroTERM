- The `omop` mode of the terminology ecosystem suite now runs against the OMOP
  provider, over a fixture its CI lane builds from the suite's own omop files
  (`scripts/checks/omop-suite-fixture.sh`). No public OMOP source allows CI to
  load one, and the fixture is never committed. The mode stays unclaimed, and
  its badge reads `n/a: suite fixture`.
