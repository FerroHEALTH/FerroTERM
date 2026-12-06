- `$lookup` describes a code's `parent` and `child` by the display of the code
  each names, in the language asked for by `displayLanguage` or
  `Accept-Language`, from the supplements in use as from the code system. The
  code system's own display stays among the designations, in its own language,
  when a supplement gives the display.
- An `Accept-Language` entry that is not a valid language tag is ignored and
  the rest of the header used, where the request was refused with a 400 before.
  A `displayLanguage` parameter that is not valid is still refused.
