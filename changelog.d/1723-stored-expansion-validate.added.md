- `ValueSet/$validate-code` answers membership from the expansion a value set
  with no compose carries, checking the code against its code system. The
  request is refused with a `VALUESET_STORED_EXPANSION_*` message id when the
  stored expansion is only part of an expansion, was made with `activeOnly`
  the request does not ask for (or with another narrowing parameter), or was
  made from a code system version the request does not accept.
