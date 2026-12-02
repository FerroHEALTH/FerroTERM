- A `CodeSystem` property declared under a `concept-properties` URI (`status`,
  `inactive`, `deprecated`, `deprecationDate`, `retirementDate` or
  `notSelectable`) is now read as that standard property whatever local code
  the code system gives it, and a property coded `status` or `inactive` but
  declared under another URI is no longer read as the standard one, as the
  tx-ecosystem IG's "Concept Properties" asks.
