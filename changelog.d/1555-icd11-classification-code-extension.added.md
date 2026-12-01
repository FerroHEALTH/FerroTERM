- `CodeSystem/$validate-code` and `ValueSet/$validate-code` validate the
  ICD-11 `classificationCode` extension on an input `Coding`, as the
  terminology ecosystem IG's ICD-11 page defines it: a value that is not the
  code's classification code, the extension on a code that has none or that is
  already given as its classification code, and the extension on a `Coding` of
  any system other than the MMS or ICF each make the `Coding` invalid, with an
  error at `Coding.extension[n]`. The tx-ecosystem `icd-11` mode passes 34 of
  145 (#1555).
