- A request that names no version now resolves a code system, value set or
  concept map to the latest version approved for production use: an `active`
  version is chosen over a draft or retired one, and the versions are ordered
  by the resource's `versionAlgorithm[x]` (the R5 and R6 element, or the R4
  and R4B cross-version extension), with every code of the
  `version-algorithm` code system supported. With none declared, versions
  compare by dot-separated numbers, so `2.10` follows `2.9`, and SNOMED CT
  edition version URIs choose the International Edition when it is loaded.
