- `$translate` reads the R5 `ConceptMap` elements that name a value set in
  place of a code: `group.element.valueSet` maps every code in it,
  `group.element.target.valueSet` maps to every code in it, and
  `group.unmapped.valueSet` maps every unmapped code to every code in it, in
  both directions. A target value set with no code in the target system
  leaves the source unmapped. A stored map keeps the three elements when the
  server returns it.
