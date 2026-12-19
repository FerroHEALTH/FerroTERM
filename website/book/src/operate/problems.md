<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Problem types

FerroTERM answers every error outside its FHIR bases as problem details,
the JSON document of [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457),
with the media type `application/problem+json`. That covers the server's
admin listener (`POST /reload`), a path of the FHIR listener that names no
FHIR base, the [sync service's admin listener](sync.md), and the refusals
the HTTP stack writes itself on those routes: a request past its timeout
(`408`), a body over the limit (`413`), a server at its request limit (`429`
or `503`) and a handler that failed (`500`). Under `/r4`, `/r4b`, `/r5` and
`/r6` every error stays the FHIR `OperationOutcome` the FHIR specification
prescribes.

A problem looks like this:

```json
{
  "type": "https://ferroterm.eu/docs/operate/problems.html#not-permitted",
  "title": "The credential does not permit this request",
  "status": 403,
  "detail": "the credential carries no scope that permits this request"
}
```

- `type` names the problem type. Each FerroTERM type is a link to its
  section on this page. `about:blank` means the status code says all there
  is to say, and `title` is then the status phrase, such as `Not Found`.
- `title` is the type's summary, the same for every occurrence.
- `status` is the HTTP status of the answer.
- `detail` says what happened, in a fixed sentence; a failed reload says why
  the served set could not be rebuilt.
- `instance`, on a refusal of the stack and a failed handler, is the
  request id as a `urn:uuid:` URI, the id the request log names.

A problem never quotes the request: no token, credential, query value or
path segment you sent appears in it, and it carries no stack trace and no
secret, so a problem is safe to show and to log. The `X-Request-Id` header of
the answer names the request when you report it. Every problem answer of the
admin listeners carries `Cache-Control: no-store`.

## The types

| Type | Status | When |
|---|---|---|
| [`unauthenticated`](#unauthenticated) | `401` | The request carries no valid credential. |
| [`not-permitted`](#not-permitted) | `403` | The credential does not permit the route. |
| [`authorization-unavailable`](#authorization-unavailable) | `503` | The credential could not be checked. |
| [`reload-failed`](#reload-failed) | `500` | The server could not rebuild its served set. |
| [`run-not-found`](#run-not-found) | `404` | The sync service holds no such run. |
| [`records-unreadable`](#records-unreadable) | `500` | The sync service could not read its run records. |
| [`run-in-progress`](#run-in-progress) | `409` | Another run or import is in progress. |
| [`import-invalid`](#import-invalid) | `400` | The import request is not one the service takes. |
| [`import-too-large`](#import-too-large) | `413` | The archive is larger than the service takes. |
| [`import-interrupted`](#import-interrupted) | `400` | The archive did not arrive whole. |
| [`digest-mismatch`](#digest-mismatch) | `422` | The archive does not carry the given sha256. |
| [`not-a-resource`](#not-a-resource) | `422` | The file is not a resource the FHIR lane takes. |
| [`upload-unwritable`](#upload-unwritable) | `500` | The sync service could not write the archive. |
| [`run-not-running`](#run-not-running) | `409` | The run is not in progress. |
| [`build-log-not-found`](#build-log-not-found) | `404` | The run has no build log. |
| [`release-not-found`](#release-not-found) | `404` | The server reads no such release. |
| [`last-served-release`](#last-served-release) | `409` | The release is the last of its code system. |
| [`releases-unreadable`](#releases-unreadable) | `500` | The sync service could not read the index root. |
| [`setting-fixed`](#setting-fixed) | `409` | The deployment's configuration sets the setting. |
| [`settings-invalid`](#settings-invalid) | `422` | The change leaves settings the service cannot run under. |
| [`settings-malformed`](#settings-malformed) | `400` | The body is no merge patch of the settings. |
| [`settings-media-type`](#settings-media-type) | `415` | A settings change is a JSON Merge Patch. |
| [`settings-too-large`](#settings-too-large) | `413` | A settings change is larger than the service reads. |
| [`settings-unwritable`](#settings-unwritable) | `500` | The sync service could not write its settings. |

## `unauthenticated`

The request carries no valid credential: no `Authorization` header, a token
the issuer did not sign or that has expired, or a Basic user and password
that do not match. Title: "The request carries no valid credential". The
answer carries the `WWW-Authenticate` challenge of the listener. Send the
request again with a valid access token or Basic credential.

## `not-permitted`

The credential is valid and carries no scope that permits the route. Title:
"The credential does not permit this request". The server's admin listener
asks for the scope `[auth] product_scope` names (`__ferroterm.admin` by
default), the sync service's for its own (`__ferroterm.sync` by default).

## `authorization-unavailable`

The credential could not be checked, because the issuer's keys or its
introspection endpoint could not be reached. Title: "The credential could
not be checked". Nothing about the request was decided; send it again once
the issuer answers.

## `reload-failed`

`POST /reload` could not rebuild the served set from the artifacts the
server is configured with. Title: "The served set could not be rebuilt; the
previous one still answers". The `detail` says what failed, such as an
artifact that does not open. The previous set keeps answering every FHIR
request, so fix the artifact and reload again.

## `run-not-found`

`GET /runs/{id}` names a run the sync service has no record of, or an id
that is no run id. Title: "The sync service holds no such run". `GET /runs`
lists the runs it holds.

## `records-unreadable`

The sync service could not read its run records from its `records`
directory. Title: "The sync service could not read its run records". The
service log names the file and the reason; check the directory's
permissions and free space.

## `run-in-progress`

`POST /releases` or `POST /releases/{name}/stop` arrived while another run
or import holds the sync service. Title: "Another run or import is in
progress". `GET /runs` shows the run that is going; send the request again
once it has ended.

## `import-invalid`

`POST /releases` carries no `lane`, `when`, `sha256` or `file`, or one of
them is not a value the service takes: `lane` is `rf2` or `fhir`, `when` is
`stage` or `serve`, `sha256` is 64 hexadecimal digits and `file` is a name
with no path. Title: "The import request is not one the service takes".

## `import-too-large`

The archive passes `download_limit`. Title: "The archive is larger than the
service takes". The partial file is removed and the run record says so.
Raise `download_limit` if the release is genuine.

## `import-interrupted`

The request body ended before the whole archive arrived. Title: "The
archive did not arrive whole". The partial file is removed; send the
archive again.

## `digest-mismatch`

The archive does not carry the sha256 the request gave. Title: "The archive
does not carry the given sha256". Nothing is built and the file is removed.
Check the digest the publisher gives against the file you sent.

## `not-a-resource`

The FHIR lane was given a file that is not a `CodeSystem`, `ValueSet` or
`ConceptMap` in JSON carrying a `url` and a `version`. Title: "The file is
not a resource the FHIR lane takes".

## `upload-unwritable`

The sync service could not write the archive under its `staging`
directory. Title: "The sync service could not write the archive". The run
record and the service log name the cause; check the volume's free space.

## `run-not-running`

`POST /runs/{id}/cancel` names a run that has ended. Title: "The run is not
in progress". Only an import that is still building can be cancelled.

## `build-log-not-found`

`GET /runs/{id}/log` names a run that built nothing, so it wrote no build
log. Title: "The run has no build log".

## `release-not-found`

`POST /releases/{name}/stop` names no release under the index root. Title:
"The server reads no such release". `GET /releases` lists the releases it
reads.

## `last-served-release`

`POST /releases/{name}/stop` names the only release of its code system the
server reads. Title: "The release is the last of its code system". Import
or activate another release of the code system first.

## `releases-unreadable`

The sync service could not list its `index_root`. Title: "The sync service
could not read the index root". The service log names the cause; check the
directory's permissions.

## `setting-fixed`

`PATCH /settings` changes a key the deployment's configuration file, an
environment variable or a `--set` argument sets. Title: "The deployment's
configuration sets the setting". `GET /settings` names the source of each
key; change a fixed key where the deployment sets it.

## `settings-invalid`

`PATCH /settings` leaves settings the service cannot run under: a schedule
or time zone that does not read, a webhook URL that is no `https` URL (or
plain `http` on a loopback host), a source the service does not read, or a
category term no feed names. Title: "The change leaves settings the service
cannot run under". Nothing changed; the detail names the reason.

## `settings-malformed`

The body of `PATCH /settings` is no JSON Merge Patch of the settings: it is
no JSON, names a member the settings do not hold, or gives a value of the
wrong type. Title: "The body is no merge patch of the settings".
`GET /settings` shows the members a change may name.

## `settings-media-type`

`PATCH /settings` arrived with a `Content-Type` other than
`application/merge-patch+json` (RFC 7396). Title: "A settings change is a
JSON Merge Patch".

## `settings-too-large`

The body of `PATCH /settings` passes 64 KiB, the most the service reads of
a settings change, so nothing was read and nothing changed. Title: "A
settings change is larger than the service reads". A merge patch names only
the members that change, which takes a few hundred bytes.

## `settings-unwritable`

The sync service could not write `settings.json` in its `state` directory,
so nothing changed. Title: "The sync service could not write its settings".
The service log names the cause; check the directory's permissions.
