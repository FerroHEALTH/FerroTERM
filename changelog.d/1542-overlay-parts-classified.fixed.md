- The `CapabilityStatement` names the terminology ecosystem parts the server
  implements under a parameter the FHIR version defines itself, by their dotted
  path (`match.originMap`), and an ecosystem input part the server does not
  implement is refused with `not-supported`, the way top-level ecosystem
  parameters already are (#1542).
