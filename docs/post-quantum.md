<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Post-quantum inventory

This page lists every cryptographic use in FerroTERM, its services, its
offline build and its release workflows, the algorithm each uses, and
whether it resists a cryptographically relevant quantum computer. The
machine-readable copy is `conformance/post-quantum.tsv`: after its `#`
comment lines, a header and one row per use with five tab-separated
columns: `use`, `algorithm`, `safe` (`yes` or `no`), `pq_standard` (the
standard that defines the post-quantum form, or `no standard yet`) and
`location`. A change that adds, removes or changes a cryptographic use
updates the file in the same pull request. `scripts/checks/post-quantum.sh`
rewrites the table below from it, and CI fails when the file is malformed,
when the table disagrees with it, or when a file a location names is
missing. The README badge is drawn from the same file by the family's
shared badge helper (`scripts/checks/badge-logos/logo.sh`) when the
documentation site is published.

## The sources

- **NIST IR 8547 (final):** ECDSA, EdDSA and RSA signatures (§4.1.1) and
  ECDH, DH and RSA key establishment (§4.1.2) are deprecated after 2030 and
  disallowed after 2035. Symmetric primitives with at least 128 bits of
  classical security, AES-128 and up and SHA-256 among them, stay (§4.1.3).
- **The EU coordinated implementation roadmap (NIS Cooperation Group,
  v1.1):** a use case is high-risk when its confidentiality must hold for
  10 years or more, which health data needs, and high-risk use cases
  complete the transition by 31.12.2030 (§4.2). After 2030 they use no
  quantum-vulnerable public-key mechanism stand-alone, and standardised
  hybrid solutions are recommended (§4.1).
- **RFC 10024:** the TLS 1.3 hybrid group X25519MLKEM768 (codepoint
  0x11EC), within the hybrid design of RFC 9954.
- **RFC 9964:** ML-DSA for JOSE and COSE (key type `AKP`). **RFC 9881:**
  ML-DSA in X.509.

A row is `safe` when every key it depends on is established or verified by
a post-quantum or hybrid mechanism, or when it is a symmetric primitive at
128 bits or more. A row whose post-quantum form has no standard yet counts
as not safe and stays out of the badge, which counts the safe rows of the
rows a post-quantum standard covers; the `no standard yet` rows of the table
below are the rest. A failing row that an open upstream report holds is
listed in `conformance/post-quantum-upstream.tsv` with its issue, and the
badge then reads yellowgreen when every failing row is held: the MD5 digest
of the MLDS syndication feed is held by #1362, since SNOMED International
publishes no other digest there. The badge is a self-assessment and never a
certification.

## What FerroTERM does

The listeners of the server and the sync service come from
`ferrohealth-server` 0.16.1, which offers X25519MLKEM768 first in the TLS
1.3 key exchange, then X25519, P-256 and P-384 for a peer that lacks the
hybrid group. Its outbound `TlsClient` takes the same order, and every
outbound client FerroTERM builds goes through it by way of
`ferrohealth-smart`'s `OutboundClient`. An outbound client verifies a chain to
a root of its table's `trust_roots_file` or `trust_roots_without_revocation_file`
with webpki, which takes ML-DSA certificates (RFC 9881) on every operating
system, and any other chain with the platform's verifier. The server
and the sync service start through its `run::Run`, which installs that
provider as the rustls process default before the job runs
(`ferrohealth-server` 0.16.5), and the console installs the same provider
before it builds its clients, so the clients built on the default provider
take the same order: the family
clients (issuer key sets, the console's OpenID Provider, token endpoints, the
OTLP export and the usage report). The WHO ICD-API client of
`ferroterm-build`, which links no family crate, takes the same order from the
process default that binary installs itself (`ferroterm_build::tls`).
rustls's own default order puts P-384 before X25519, and no
manifest enables the `prefer-post-quantum` feature, which rustls 0.23.48
retired.
The console speaks plain HTTP behind an ingress that terminates TLS.

The server side of a handshake picks the group. A rustls server from
0.23.49 on picks by `NamedGroup::rank`, whatever order the client lists: a
post-quantum group first, then P-384, P-521 and X448, then X25519 and P-256,
in TLS 1.2 as in TLS 1.3. So FerroTERM's listeners agree on X25519MLKEM768
with every client that offers it, and its clients agree on X25519MLKEM768
with every peer that supports it. With a peer that lacks the hybrid, the
classical group is the peer's choice: P-384 from a rustls peer that supports
it, which is no weaker than X25519.

Tests show both server listeners agreeing on X25519MLKEM768 with a client
that offers it and on X25519 with one that does not
(`app/ferroterm-server/tests/it/tls.rs`). They show the console's three
clients preferring X25519MLKEM768 against a peer that offers X25519 first
and the hybrid group second, and agreeing on X25519 with a classical-only
peer. The sync service's admin and webhook clients and the ICD-API client
offer X25519MLKEM768, X25519, P-256 and P-384 in that order, recorded from
their ClientHello. They agree on X25519MLKEM768 with a peer that offers it,
on X25519 with a classical-only peer, and, over the process default, on
P-384 with a peer that offers P-384 beside X25519
(`app/ferroterm-console/tests/it/post_quantum.rs`,
`app/ferroterm-sync/tests/it/post_quantum.rs`,
`tools/ferroterm-build/tests/it/post_quantum.rs`, with the peer in
`tools/ferroterm-testkit/src/kx.rs`).

The key exchange protects what a session carries against an attacker who
records it now and decrypts it later.

## Certificate authentication

RFC 9881 (October 2025, Proposed Standard) defines ML-DSA keys and
signatures in X.509 certificates. The TLS 1.3 signature schemes for ML-DSA
(`mldsa44` 0x0904, `mldsa65` 0x0905, `mldsa87` 0x0906) are defined by
draft-ietf-tls-mldsa-06, which waits in the RFC Editor queue
(<https://datatracker.ietf.org/doc/draft-ietf-tls-mldsa/>), and IANA's TLS
SignatureScheme registry lists the three code points with that document as
their reference
(<https://www.iana.org/assignments/tls-parameters/tls-parameters.xhtml#tls-signaturescheme>);
both read 2026-12-05. rustls 0.23.46 with its `aws-lc-rs` provider signs and
verifies the three schemes and loads a PKCS #8 ML-DSA key, and that provider
is the one `ferrohealth-server` 0.16.1 builds its listeners and its outbound
`TlsClient` on. The schemes exist in TLS 1.3 alone, so a listener or a
client whose `min_version` is `"1.2"` signs classically with a TLS 1.2 peer.

Tests use material whose every key is ML-DSA-65, so a handshake that passes
has signed and verified with ML-DSA alone:

- **Listeners:** the server's FHIR and admin listeners present an ML-DSA
  chain, require a client certificate, admit the ML-DSA one `ferroterm
  healthcheck` presents and refuse a probe without one
  (`app/ferroterm-server/tests/it/tls.rs`).
- **Outbound clients:** the sync service's admin and webhook clients verify
  an ML-DSA chain to their `trust_roots_without_revocation_file` and present
  an ML-DSA client certificate (`app/ferroterm-sync/tests/it/post_quantum.rs`).
- **Platform roots:** on Linux, `ferroterm-sync run-once` posts its webhook
  to a peer whose ML-DSA chain ends at a root it reads from `SSL_CERT_FILE`.
  On Linux `rustls-platform-verifier` 0.7.1 verifies with webpki over the
  same provider and reads its roots through `rustls-native-certs`, which takes
  that variable. The same run with a root of another ML-DSA PKI is refused,
  so the root came from the variable. Linux is the one release target
  (`release.yml`, `release-image.yml`, `release-console.yml`); macOS, whose
  verifier refuses ML-DSA, and Windows, untested, are not release targets.

The badge counts the certificate rows in that configuration: certificates the
operator issues with ML-DSA keys. A deployment whose certificates hold ECDSA,
RSA or Ed25519 keys authenticates classically, and those rows are then not
post-quantum safe for it. The MD5 checksum row stays `no` because MD5 is
broken without a quantum computer; FerroTERM checks it only where a feed
publishes nothing else. Of the feeds vendored under
`crates/terminology-syndication/vendor/feeds/`, SNOMED International's MLDS
feed publishes only `sct:md5Hash`, and the Ontoserver feeds (NCTS, NHS
England) publish `ncts:sha256Hash`. FerroTERM keeps accepting an MD5-only
entry, since refusing it would stop syndication from that feed, and the
download's integrity in transit rests on TLS; the row turns safe when the
publisher adds a SHA-256 digest (the upstream report is #1362).

## What the remote services negotiate

FerroTERM's side offers X25519MLKEM768 first, and the server picks the
group. Probed on 2026-12-05 with OpenSSL 4.1.0 `s_client` offering
X25519MLKEM768, X25519 and P-256:

| Host | Reached by | Protocol | Group | Certificate signature |
|---|---|---|---|---|
| `id.who.int` | the ICD-API client, when it is pointed at WHO's hosted API | TLS 1.3 | X25519 | RSA-PSS |
| `terminologieserver.nl` | the NTS add-on: feed, FHIR API and token endpoint | TLS 1.2 alone | ECDHE over P-256 | RSA PKCS #1 |

Neither offers a post-quantum key exchange today, which only the operator of
each service can change. A connection to the NTS speaks TLS 1.2 and so falls
under the TLS 1.2 row.

## JOSE signatures

`ferrohealth-smart` 0.41.0 signs and verifies every JWS in its `jws`
module, ML-DSA-44, ML-DSA-65 and ML-DSA-87 (RFC 9964, `AKP` keys) among the
algorithms. What it accepts on a verification is the list it is given:

- **Access tokens and DPoP proofs:** an issuer's `algorithms` and
  `[auth.dpop] algorithms` default to RS256, RS384, PS256, PS384, ES256 and
  ES384. An ML-DSA parameter set is accepted where a list names it; it is
  not accepted by default, which this page said before.
- **The console's sign-in ID Token:** the relying party's default is RS256
  to PS512, ES256, ES384 and EdDSA; the console adds the three ML-DSA
  parameter sets to it.
- **Client assertions:** a key signs with the algorithm of its kind, an
  ML-DSA key (RFC 9881 §6) with its parameter set and an RSA key with RS384.
- **DPoP proofs FerroTERM makes:** the crate's `DpopKey` reads a P-256,
  P-384 or ML-DSA key (RFC 9881 §6) and signs with the algorithm of its
  kind, ES256, ES384 or the key's ML-DSA parameter set.

`[auth] post_quantum_only = true`, `ferrohealth-smart`'s rule in the
server's and the sync service's configuration, narrows every algorithm list
of a JWT issuer (and of `[auth.dpop]` on the server) left at its default to
the three ML-DSA parameter sets, and stops the start when a list names
another algorithm. The console's `[jose] post_quantum_only = true` accepts an
ID Token signed with ML-DSA alone. All three are off by default, for the
issuers that still sign classically.

The badge counts the JOSE rows in that configuration: `post_quantum_only`
on and ML-DSA keys for the client assertions and the DPoP proofs, as the
book's examples set them. A deployment that leaves the settings off accepts the classical
algorithms the rows name, and those rows are then not post-quantum safe for
it.

## The inventory

<!-- post-quantum table -->
| Use | Algorithm | Safe | Post-quantum standard | Location |
|---|---|---|---|---|
| TLS 1.3 key exchange of the listeners: the server's FHIR and admin listeners and the sync service's admin listener | X25519MLKEM768 with a client that offers it; with one that does not, the classical group rustls 0.23.49 ranks highest of those both sides support: P-384, then X25519 or P-256 | yes | RFC 10024 | `ferrohealth-server tls, app/ferroterm-server/src/lib.rs, app/ferroterm-sync/src/cli.rs` |
| TLS 1.3 key exchange of the outbound clients FerroTERM builds: the console's clients of the server, the sync service and the admin listener, the sync service's reload, revalidation and webhook clients, and the NTS add-on with a service that speaks TLS 1.3 | X25519MLKEM768 offered first, then X25519, P-256 and P-384; a peer without the hybrid chooses among those, a rustls 0.23.49 server by its rank, P-384 first | yes | RFC 10024 | `ferrohealth-smart client outbound, app/ferroterm-console/src/state.rs, app/ferroterm-console/src/command.rs (install_tls_provider), app/ferroterm-sync/src/reload.rs, app/ferroterm-sync/src/revalidate.rs, app/ferroterm-sync/src/webhook.rs, addons/nts/src/source.rs` |
| TLS 1.3 key exchange of the WHO ICD-API client of the offline build | X25519MLKEM768 offered first (the process default its binary installs), then X25519, P-256 and P-384; a peer without the hybrid chooses among those, a rustls 0.23.49 server by its rank, P-384 first | yes | RFC 10024 | `crates/icd11/src/api.rs, tools/ferroterm-build/src/tls.rs` |
| TLS 1.3 key exchange of the family clients: the issuer key sets, the console's OpenID Provider, the token endpoints, the OTLP export, the FerroPULSE usage report (TLS 1.3 alone since ferrohealth-usage-report 0.8.0, pinned at 0.9.1) and the CRL and OCSP sources of the revocation check (since ferrohealth-server 0.16.2, pinned at 0.16.5) | X25519MLKEM768 offered first (the process default its binary installs), then X25519, P-256 and P-384; a peer without the hybrid chooses among those, a rustls 0.23.49 server by its rank, P-384 first | yes | RFC 10024 | `ferrohealth-smart, ferrohealth-session, ferrohealth-telemetry, ferrohealth-usage-report reporter, ferrohealth-server revocation` |
| TLS 1.2 key exchange where min_version lowers the floor (a listener, an outbound table or [usage_report]), and of the NTS add-on, whose default minimum is TLS 1.2 because terminologieserver.nl speaks only TLS 1.2 | ECDHE over X25519, P-256 or P-384, a listener choosing by the rustls 0.23.49 rank, P-384 first | no | no standard yet | `ferrohealth-server tls (min_version), ferrohealth-usage-report section (min_version), addons/nts/src/config.rs (RFC 9851 §2: TLS 1.2 gets no post-quantum key exchange)` |
| TLS server and client certificate authentication | ML-DSA-44, ML-DSA-65 or ML-DSA-87 in TLS 1.3, or ECDSA, RSA or Ed25519, as the operator's certificates hold | yes | RFC 9881; draft-ietf-tls-mldsa-06 (IANA TLS SignatureScheme 0x0904 to 0x0906) | `ferrohealth-server tls, ferrohealth-server tls_client, app/ferroterm-server/tests/it/tls.rs, app/ferroterm-sync/tests/it/post_quantum.rs` |
| Outbound certificate verification of a chain to a root of an outbound table's trust_roots_file (revocation checked, failing closed) or trust_roots_without_revocation_file (no revocation check) | webpki on every operating system: ML-DSA-44, ML-DSA-65, ML-DSA-87 beside ECDSA, RSA and Ed25519 | yes | RFC 9881 | `ferrohealth-server tls_client, ferrohealth-smart config` |
| Outbound certificate verification of a chain to any other root, on the release targets | the platform's verifier: on Linux, the one release target ({x86_64,aarch64}-unknown-linux-{gnu,musl}, linux/amd64 and linux/arm64 images), webpki over the provider, ML-DSA-44, ML-DSA-65, ML-DSA-87 in TLS 1.3 beside ECDSA, RSA and Ed25519; not release targets: macOS, whose verifier refuses ML-DSA (FerroHEALTH/FerroSYS#470), and Windows, untested | yes | RFC 9881; draft-ietf-tls-mldsa-06 (IANA TLS SignatureScheme 0x0904 to 0x0906) | `ferrohealth-server tls_client, app/ferroterm-sync/tests/it/post_quantum.rs, .github/workflows/release.yml, .github/workflows/release-image.yml, .github/workflows/release-console.yml` |
| TLS record protection | AES-128-GCM, AES-256-GCM, ChaCha20-Poly1305 | yes | NIST IR 8547 4.1.3 | `ferrohealth-server tls` |
| Access token and DPoP proof verification with [auth] post_quantum_only = true | ML-DSA-44, ML-DSA-65 or ML-DSA-87 (AKP) alone; off (the default), RS256, RS384, PS256, PS384, ES256 and ES384, and an ML-DSA parameter set where an algorithms list names it | yes | RFC 9964 | `ferrohealth-smart config, ferrohealth-smart resource, app/ferroterm-server/src/smart/mod.rs, app/ferroterm-sync/src/auth.rs` |
| Client assertions of the outbound client credentials grant (private_key_jwt) with an ML-DSA key, as the examples configure it | ML-DSA-44, ML-DSA-65 or ML-DSA-87, the parameter set of the key (ML-DSA-65 in the examples); with a classical key RS384 by default, RS256 to PS512, ES256, ES384 or EdDSA | yes | RFC 9964 | `ferrohealth-smart client assertion, app/ferroterm-sync/src/revalidate.rs, addons/nts/src/source.rs` |
| DPoP proofs of the outbound client credentials grant with an ML-DSA DPoP key, as the examples configure it | ML-DSA-44, ML-DSA-65 or ML-DSA-87, the parameter set of the key (ML-DSA-65 in the examples); with a P-256 or P-384 key ES256 or ES384 | yes | RFC 9964 | `ferrohealth-smart client dpop, app/ferroterm-sync/src/reload.rs, addons/nts/src/source.rs` |
| Console sign-in ID token verification with [jose] post_quantum_only = true | ML-DSA-44, ML-DSA-65 or ML-DSA-87 alone; off (the default), those beside RS256, RS384, RS512, PS256, PS384, PS512, ES256, ES384 and EdDSA | yes | RFC 9964 | `ferrohealth-smart oidc, app/ferroterm-console/src/config/mod.rs, app/ferroterm-console/src/state.rs` |
| Console sign-in PKCE challenge | SHA-256 (S256) | yes | NIST IR 8547 4.1.3 | `ferrohealth-smart oidc, ferrohealth-session routes` |
| Basic password hashing | Argon2id | yes | NIST IR 8547 4.1.3 | `ferrohealth-smart basic, app/ferroterm-server/src/smart/mod.rs, app/ferroterm-sync/src/auth.rs` |
| Syndication download checksums where the feed publishes a SHA-256 | SHA-256 | yes | NIST IR 8547 4.1.3 | `crates/terminology-syndication/src/download.rs, crates/terminology-syndication/src/model.rs` |
| Syndication download checksums where the feed publishes only sct:md5Hash | MD5, accepted because the publisher offers no other digest: SNOMED International's MLDS feed publishes only sct:md5Hash, while the Ontoserver feeds (NCTS, NHS England) publish ncts:sha256Hash (crates/terminology-syndication/vendor/feeds) | no | NIST IR 8547 4.1.3 | `crates/terminology-syndication/src/download.rs, crates/terminology-syndication/src/model.rs` |
| FHIR package pin of the offline build | SHA-256 | yes | NIST IR 8547 4.1.3 | `tools/ferroterm-build/src/package.rs` |
| crates.io publishing | Trusted Publishing (OIDC token from GitHub, RS256) | no | no standard yet | `.github/workflows/release.yml, .github/workflows/publish-crates.yml` |
| Documentation site deployment | GitHub Pages deployment (OIDC token from GitHub, RS256) | no | no standard yet | `.github/workflows/docs.yml` |
| Release provenance and SBOM attestations | Sigstore attestation (ECDSA P-256) | no | no standard yet | `.github/workflows/release-build.yml, .github/workflows/release-image.yml, .github/workflows/release-console.yml` |
<!-- end of the post-quantum table -->
