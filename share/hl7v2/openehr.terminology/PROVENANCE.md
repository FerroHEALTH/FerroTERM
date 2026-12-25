# Provenance: openEHR's instruction states

Written by `scripts/vendor/openehr-states.sh`; never edit a file here, re-run
the script.

- Source: `computable/FHIR/codesystem-instruction_states.xml` of <https://github.com/openEHR/specifications-TERM> at
  commit cec544c91c1fbe4f0887b591e93aaea97e1a95ef, release 3.1.0 of the openEHR terminology
- Author: openEHR International (<https://openehr.org>)
- License: CC BY-SA 3.0 (<https://creativecommons.org/licenses/by-sa/3.0/>);
  `LICENSE` is openEHR's own file
- Changed: the FHIR XML is written as FHIR JSON, and the resource gets the id
  `openehr-instruction-states`, which openEHR's file lacks. Every other value
  is openEHR's. The changed file stands under the same licence.
- `package.json` is FerroTERM's, so that the server loads the directory.
- The maps to FHIR stand in `../openehr.maps` and are FerroTERM's own.

Fetched: 2026-12-25
