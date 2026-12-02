- `$lookup` now returns a `CodeSystem` property coded `inactive` or
  `notSelectable` but declared under a URI of its own as the system stated it.
  It is a different property from the standard one (tx-ecosystem IG, "Concept
  Properties", §74), and the derived standard property no longer replaces it.
