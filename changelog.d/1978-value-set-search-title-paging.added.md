- `GET ValueSet` searches by `title`, a FHIR string with `:contains` and
  `:exact`, over the loaded and the persisted value sets, and `_count` returns
  the matches in pages with a `next` link. A search of value sets now lists
  them in the order of their ids.
