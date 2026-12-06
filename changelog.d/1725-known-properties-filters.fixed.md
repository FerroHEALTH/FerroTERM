- A value set filter on the built-in concept properties `notSelectable`,
  `status`, `inactive` and `deprecated` reads each property by its meaning.
  `notSelectable` is found under whatever local code its `concept-properties`
  uri gives it. `status` falls back to what `inactive` or `deprecated` say.
  `inactive` and `deprecated` always have a value, and a concept with no value
  is selected only by `not-in` and `exists false`.
- A `deprecated` property of `true` makes a concept deprecated, and an
  expansion states `status` `deprecated` on a deprecated concept as it states
  the status of an inactive one.
