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
  build log.
