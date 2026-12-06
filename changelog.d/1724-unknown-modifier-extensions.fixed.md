- A request that carries a modifier extension the server does not understand
  is refused with `422` and a `business-rule` issue at the element that carries
  it. This covers a modifier on a parameter, anywhere in a resource a
  parameter carries as input (`valueSet`, ...), or in a `tx-resource` the
  request uses, a supplement included. A `tx-resource` the request never
  resolves still costs it nothing.
