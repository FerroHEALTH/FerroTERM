- `ValueSet/$validate-code` answers the membership cases the ecosystem suite
  added at `c624672`. A filter on a code the system lacks selects nothing, and
  the value set is reported invalid. An exclude that names one of several
  included versions leaves the code in the others. An include of a version
  the server does not hold decides nothing while another include can, and
  where none holds the code the answer is caused by that version. A
  versionless code is judged in the version an imported value set names.
- A supplement a value set asks for, with `valueset-supplement` or a
  `useSupplement` expansion parameter on its compose, applies to that value
  set and the value sets it imports, and not to a value set that imports it.
  `$expand` reports it as `used-supplement`.
- Where a value set gives its own display for an enumerated code, `$expand`
  keeps the code system's display as a designation with the use SNOMED CT
  `900000000000003001`.
