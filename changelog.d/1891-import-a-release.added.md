- The sync service imports a release from a file: `POST /releases` takes an RF2
  archive or one FHIR terminology resource with the publisher's sha256, checks
  the digest first, and builds it to stage or serve. The run record carries
  the import's steps and the one it reached, `POST /runs/{id}/cancel` ends a
  build, `GET /runs/{id}/log` downloads the build log, `GET /releases` lists
  what the server reads, and `POST /releases/{name}/stop` takes a release out
  of the served set, refusing the last release of a code system. The new
  `admin_timeout` setting bounds a request to the admin listener, one hour by
  default.
