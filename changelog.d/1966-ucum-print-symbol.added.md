- `$lookup` for a UCUM unit atom, with or without a prefix, answers its UCUM
  print symbol as the `printSymbol` property (`mm[Hg]` answers `mm Hg`, `Cel`
  answers `°C`), read from the `ucum-essence.xml` the binary carries; the
  display stays the code. A composed unit, a power, an annotated unit and a
  unit the essence gives no print symbol answer none. The crates move to
  0.21.0 because the UCUM essence records gain a public `print_symbol` field.
