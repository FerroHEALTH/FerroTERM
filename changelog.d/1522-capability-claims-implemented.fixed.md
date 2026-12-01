- The `CapabilityStatement` names only the terminology ecosystem parameters the
  server implements, from one list the request path shares, so a newer
  generated operation contract cannot add a claim the server does not honour;
  an ecosystem input the contract declares and the server does not implement
  is refused with `not-supported` (#1522).
