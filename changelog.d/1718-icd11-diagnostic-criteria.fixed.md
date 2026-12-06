- The ICD-11 walk asks WHO's ICD-API for each entity's diagnostic criteria
  (`include=diagnosticCriteria`), which the API leaves out of an entity's
  default output, so `$lookup` returns them as `diagnosticCriteria`
  designations.
