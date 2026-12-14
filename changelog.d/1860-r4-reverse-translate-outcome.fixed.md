- An R4 or R4B `ConceptMap/$translate` with `reverse=true` answers the
  translated code in `match.concept`, the "translation outcome" R4 defines,
  and the sent Coding in `sourceConcept`. From 0.4.9 it answered the sent
  code as `concept`, so a client that reads `concept` got its own code back.
  The R5 `target*` inputs and the R4 `targetcode` form keep their shape; the
  ecosystem case `translate-reverse-r4`, which expects the earlier answer, is
  held on `/r4` under an upstream report.
