- A `CodeSystem` concept with a `status` property of `inactive`, or with no
  `status` property and the standards-status extension set to `withdrawn`, is
  now inactive: expansions flag it, `activeOnly` drops it and `$validate-code`
  warns about it. A stated `status` property now outranks the extension, as
  the tx-ecosystem IG's "Inactive, Deprecated and Not-Selectable Codes" says.
