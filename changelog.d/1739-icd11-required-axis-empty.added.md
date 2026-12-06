- ICD-11 `$validate-code` warns once for each stem of a code or expression
  whose required postcoordination axis has no value, naming the stem as
  written with its own `&` qualifiers and the axis
  (`ICD11_PC_REQUIRED_AXIS_EMPTY` in the terminology ecosystem's cases). The
  code stays valid: a `/` member fills an axis of the root only, and a member
  written twice is warned about once.
