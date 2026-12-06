- `$translate` with an R5 `sourceScope`, or an R4B `source`, reads every map
  whose groups fit and keeps only the matches whose source code is a member
  of that value set, as the operation defines. Before, it read only the maps
  whose own source scope was that value set. A code outside the value set has
  no translation, and the message names it and the value set.
