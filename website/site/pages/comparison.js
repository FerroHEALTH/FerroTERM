// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

// Written by hand, with a source beside every claim. scripts/checks/measured-release.sh holds the release,
// the day and the sizes of the measured figures to the newest record set.
import { opening, section } from '@ferrohealth/site';

export const address = '/comparison.html';

const lead = `
  SNOMED International develops and maintains two terminology servers, Snowstorm and Snowstorm Lite. This page sets
  them beside FerroTERM on the points you choose by: what each one serves, what each one needs to run, and what each
  one costs to licence. Every claim about a Snowstorm server links the sentence in that project's own documentation
  that carries it.
`;

const sections = [
  {
    id: 'how-to-read',
    title: 'Sourced, dated, and free of numbers nobody measured',
    body: `
<p class="text">
  Every cell about Snowstorm or Snowstorm Lite comes from that project's own documentation, linked in the cell and
  listed again under <a href="#sources">Sources</a>. A claim that could not be sourced was left off the page, so a
  row you expect and do not find means the evidence was missing, never that the feature is. Every cell about
  FerroTERM is checkable in the FerroTERM repository, and the cell says where.
</p>
<p class="text">
  The Snowstorm documentation was read on 12 September 2026, from the <code>master</code> branch of each repository.
  The current release on that date was <a href="https://github.com/IHTSDO/snowstorm/releases/tag/11.0.0">Snowstorm
  11.0.0</a> (2 September 2026) and <a href="https://github.com/IHTSDO/snowstorm-lite/releases/tag/2.6.0">Snowstorm
  Lite 2.6.0</a> (9 September 2026). SNOMED International's <a
  href="https://www.implementation.snomed.org/terminology-services">terminology services page</a> was read the same
  day. The FerroTERM column was read against release 0.7.9 on 23 December 2026. Its measured figures name the
  release they were measured with beside them.
</p>
<p class="text">
  Snowstorm Lite serves SNOMED CT and nothing else, by design. Rows about other code systems read <em>not in
  scope</em> in its column. That is where the project drew its boundary, and reading it as a missing feature would
  misrepresent it.
</p>
<p class="text">
  This page compares features and carries no latency figure for any of the three. A latency number is worth reading
  when the servers ran on one machine over one release, and that run has not been made. The <a
  href="/benchmarks.html">benchmarks page</a> has FerroTERM's own measurements, each with the machine, the method,
  and the record it came from.
</p>
`,
  },
  {
    id: 'servers',
    title: 'What each project says it is',
    body: `
<h3 id="snowstorm">Snowstorm</h3>
<p class="text">
  &ldquo;An open source terminology server with special support for SNOMED CT&rdquo;, built on Elasticsearch
  &ldquo;with a focus on performance and enterprise scalability&rdquo;. It runs the SNOMED International Browser for
  the International edition and around fourteen national editions, and it runs the Authoring Platform. SNOMED
  International states that it is not able to offer commercial support for the product, and that support comes from
  the community.
</p>
<p class="src">SNOMED International. <a href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">Snowstorm README</a></p>
<h3 id="snowstorm-lite">Snowstorm Lite</h3>
<p class="text">
  &ldquo;A fast FHIR Terminology Server for SNOMED CT with a small memory footprint.&rdquo; Its use cases are
  scaling architectures, responsive search behind data entry, and SNOMED CT offline in places with poor connectivity
  or in trusted research environments. The readme states plainly that it is &ldquo;<em>Not</em> suitable as a
  national terminology server&rdquo;.
</p>
<p class="src">SNOMED International. <a href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">Snowstorm Lite readme</a></p>
<h3 id="ferroterm">FerroTERM</h3>
<p class="text">
  A pure-Rust FHIR terminology server for SNOMED CT, LOINC, ICD-10, ICD-11, RxNorm, UCUM, and any FHIR
  <code>CodeSystem</code>, served from one binary over an index built once per release and read at startup. No JVM,
  no Elasticsearch, no database server to run. Snowstorm is its behavioural reference for the cases the
  specification leaves open.
</p>
<p class="src"><a href="https://github.com/FerroHEALTH/FerroTERM#readme">FerroTERM README</a></p>
`,
  },
  {
    id: 'serves',
    title: 'What each one serves',
    body: `
<div class="scroll sheet" role="region" aria-label="What each one serves" tabindex="0">
<table class="compare">
<thead><tr><td></td><th scope="col">FerroTERM</th><th scope="col">Snowstorm</th><th scope="col">Snowstorm Lite</th></tr></thead>
<tbody>
<tr>
  <th scope="row">
    Code systems
  </th>
  <td>
    SNOMED CT, LOINC, UCUM, ICD-10 in the WHO, Dutch, and US versions, ICD-11, RxNorm, ATC/DDD, ICPC-2, the Dutch
    national code systems, the BCP and ISO registries, and any FHIR <code>CodeSystem</code>, <code>ValueSet</code>,
    and <code>ConceptMap</code> resource. <span class="src"><a href="/docs/evaluate/code-systems.html">Code systems
    page</a></span>
  </td>
  <td>
    &ldquo;Supports SNOMED CT, LOINC, ICD-10, ICD-10-CM and other code systems&rdquo;. Anything else loads through a
    custom code system format that carries a single display term, a simple hierarchy, and properties. <span
    class="src"><a href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">README</a>, <a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-the-fhir-api.md">Using the FHIR API</a></span>
  </td>
  <td>
    SNOMED CT only: &ldquo;A fast FHIR Terminology Server for SNOMED CT&rdquo;. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    SNOMED editions in one server
  </th>
  <td>
    Each artifact directory is one code system version, and a server loads several. Resolving a default across
    several SNOMED editions through the Module Dependency Reference Set is still an open item on the checklist.
    <span class="src"><a
    href="https://github.com/FerroHEALTH/FerroTERM/blob/main/docs/implementation.md">implementation.md</a></span>
  </td>
  <td>
    &ldquo;Hosting multiple extensions alongside the International Edition of SNOMED CT&rdquo;. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">README</a></span>
  </td>
  <td>
    One: &ldquo;Only supports one release of SNOMED CT Edition at this time&rdquo;. Extension and derivative
    packages import on top of that edition. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    FHIR version
  </th>
  <td>
    R4 (4.0.1) under <code>/r4</code>, R4B (4.3.0) under <code>/r4b</code>, R5 (5.0.0) under <code>/r5</code>, and
    the R6 ballot under <code>/r6</code>, each in its own version's shapes, in JSON or XML. <span class="src"><a
    href="/docs/integrate/fhir-versions.html">FHIR versions</a></span>
  </td>
  <td>
    R4: &ldquo;The Snowstorm HL7 FHIR API implements the terminology module, version R4.&rdquo; JSON or XML, by the
    <code>Accept</code> header. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-the-fhir-api.md">Using the FHIR API</a></span>
  </td>
  <td>
    R4: the readme's FHIR features cite the R4 implicit value sets and implicit maps, and no other version is
    documented. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    Terminology operations
  </th>
  <td>
    <code>CodeSystem/$lookup</code>, <code>$validate-code</code>, <code>$subsumes</code>,
    <code>ValueSet/$expand</code>, <code>ValueSet/$validate-code</code>, <code>ConceptMap/$translate</code>,
    <code>ConceptMap/$closure</code>, <code>$versions</code>, <code>metadata</code>, and
    <code>metadata?mode=terminology</code>. <span class="src"><a href="/docs/integrate/fhir-api.html">The FHIR
    terminology API</a></span>
  </td>
  <td>
    <code>CodeSystem</code> lookup, validate-code, and subsumes; <code>ValueSet</code> expand and validate-code,
    with search, create, replace, update, and delete; <code>ConceptMap</code> translate; <code>metadata</code> and
    <code>metadata?mode=terminology</code>. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-the-fhir-api.md">Using the FHIR API</a></span>
  </td>
  <td>
    <code>CodeSystem</code> lookup and <code>$validate-code</code>; <code>ValueSet</code> create, edit, delete,
    <code>$expand</code>, and <code>$validate-code</code>; <code>ConceptMap</code> create, edit, delete, and
    <code>$translate</code>. <code>CodeSystem $subsumes</code> arrived in 2.3.0. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a>, <a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/CHANGELOG.md">changelog</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    Client-authored value sets and maps
  </th>
  <td>
    A server reads and searches the <code>ValueSet</code> and <code>ConceptMap</code> resources loaded with its
    artifacts, and takes a client's resource inline in the request or through <code>$cache-control</code>. A
    deployment that names a database in <code>FERROTERM__TERMINOLOGY__RESOURCES</code> also serves
    <code>POST</code>, <code>PUT</code>, <code>GET</code>, <code>DELETE</code>, <code>_history</code> reads, and
    <code>?url=</code> search of <code>CodeSystem</code>, <code>ValueSet</code>, and <code>ConceptMap</code>, with
    <code>ETag</code> and <code>If-Match</code>. <span class="src"><a
    href="https://github.com/FerroHEALTH/FerroTERM/blob/main/app/ferroterm-server/src/version/store.rs">store.rs</a></span>
  </td>
  <td>
    <code>ValueSet</code> search, create, replace, update, and delete over the FHIR API. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-the-fhir-api.md">Using the FHIR API</a></span>
  </td>
  <td>
    <code>ValueSet</code> and <code>ConceptMap</code> create, edit, and delete over the FHIR API. <span
    class="src"><a href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    SNOMED implicit value sets and maps
  </th>
  <td>
    <code>?fhir_vs</code>, <code>?fhir_vs=isa/[sctid]</code>, <code>?fhir_vs=ecl/[ecl]</code>,
    <code>?fhir_vs=refset</code>, <code>?fhir_vs=refset/[sctid]</code>, and <code>?fhir_cm=[sctid]</code>. <span
    class="src"><a href="/docs/integrate/ecl-value-sets.html">Value sets and ECL</a></span>
  </td>
  <td>
    &ldquo;The SNOMED CT URI, filters, properties, implicit value sets, and implicit concept maps&rdquo;. <span
    class="src"><a href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-the-fhir-api.md">Using the FHIR
    API</a></span>
  </td>
  <td>
    SNOMED CT implicit value sets, with the <code>isa</code> and <code>ecl</code> filters supported, and SNOMED CT
    implicit maps. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    ECL
  </th>
  <td>
    ECL 2.3, from a parser written to the official ANTLR <code>ECL.g4</code> grammar, vendored with its example
    corpus; malformed ECL comes back as an <code>OperationOutcome</code>. <span class="src"><a
    href="https://github.com/FerroHEALTH/FerroTERM/blob/main/docs/VERSIONS.md">VERSIONS.md</a>, <a
    href="https://github.com/FerroHEALTH/FerroTERM/blob/main/docs/implementation.md">implementation.md</a></span>
  </td>
  <td>
    &ldquo;Fully ECL v2.0 compliant&rdquo; in the README; SNOMED International's terminology services page says
    &ldquo;Fully ECL v2.1 compliant&rdquo;. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">README</a>, <a
    href="https://www.implementation.snomed.org/terminology-services">terminology services</a></span>
  </td>
  <td>
    &ldquo;ECL Core, a subset of ECL&rdquo;, and &ldquo;Full ECL support is not planned&rdquo;: the readme says it
    covers the most used features without the complexity and memory demands of the full specification. <span
    class="src"><a href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    Languages
  </th>
  <td>
    Displays and designations per language from the language reference set and RF2 acceptability, selected with
    <code>displayLanguage</code>. <span class="src"><a
    href="https://github.com/FerroHEALTH/FerroTERM#readme">README</a></span>
  </td>
  <td>
    &ldquo;Multi-lingual search and content retrieval&rdquo;, with a documented guide to language-specific search
    behaviour. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">README</a></span>
  </td>
  <td>
    &ldquo;Multiple language support with configurable character folding&rdquo;, and a language-aware preferred term
    in the mini-browser. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    SNOMED authoring, browser, history
  </th>
  <td>
    None. The server reads SNOMED CT from an index built from a finished release. <span class="src"><a
    href="https://github.com/FerroHEALTH/FerroTERM#readme">README</a></span>
  </td>
  <td>
    Authoring of the International edition, nine national editions, and community extensions; the API behind the
    SNOMED International Browser; &ldquo;Full history (depends on full RF2 import)&rdquo;. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">README</a></span>
  </td>
  <td>
    &ldquo;Does not support SNOMED CT authoring or the SNOMED CT Browser&rdquo;. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    A web UI in the box
  </th>
  <td>
    Not in the server. The FerroTERM Console is a program and an image of its own, <code>ferroterm-console</code>,
    which you run beside it. It is a FHIR client over the public API, so it runs <code>$lookup</code>,
    <code>$validate-code</code>, <code>$subsumes</code>, <code>$expand</code>, and <code>$translate</code> against
    whatever this deployment publishes. <span class="src"><a href="/docs/operate/console.html">The
    console</a></span>
  </td>
  <td>
    Not claimed in the documentation. Snowstorm provides the terminology server API for the SNOMED International
    Browser, which is a separate application. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">README</a></span>
  </td>
  <td>
    A Dashboard at the server root, used to pull an edition through the syndication service and to administer the
    index. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
</tbody></table></div>
`,
  },
  {
    id: 'runtime',
    title: 'Runtime and licence',
    body: `
<div class="scroll sheet" role="region" aria-label="Runtime and licence" tabindex="0">
<table class="compare">
<thead><tr><td></td><th scope="col">FerroTERM</th><th scope="col">Snowstorm</th><th scope="col">Snowstorm Lite</th></tr></thead>
<tbody>
<tr>
  <th scope="row">
    Runtime dependencies
  </th>
  <td>
    The binary and its artifact directory. No JVM, no Elasticsearch, no database server. Resources that clients
    write go to one embedded database file, where the deployment names it. <span class="src"><a
    href="https://github.com/FerroHEALTH/FerroTERM#readme">README</a></span>
  </td>
  <td>
    Java 17 and Elasticsearch 8, tested against 8.11.1; an HTTP proxy for SSL is recommended. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/getting-started.md">Getting started</a></span>
  </td>
  <td>
    JDK 17. Apache Lucene runs inside the application, so there is &ldquo;no need for Elasticsearch&rdquo;. <span
    class="src"><a href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a>, <a
    href="https://www.implementation.snomed.org/terminology-services">terminology services</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    Memory each project asks for
  </th>
  <td>
    The sizing guide puts an edition on a 2 to 4 GB box with two cores. Measured with FerroTERM 0.1.4 on 2026-09-22:
    943 MB resident for the International edition and 1.14 GB for the Dutch one. The repository holds no record of a
    later release. The figures were taken with <code>footprint</code> so the pages macOS compresses are counted;
    <code>ps</code> does not count them, and every figure published before that set understated what a served
    edition holds. <span class="src"><a href="/docs/operate/hardware-sizing.html">Hardware sizing</a>, <a
    href="/benchmarks.html">benchmarks</a></span>
  </td>
  <td>
    &ldquo;At least 8G of memory&rdquo;: as a minimum 2G for Snowstorm and 4G for Elasticsearch, with another 4G
    left free for disk caching. The Docker quickstart uses 8Gb across its three containers. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/getting-started.md">Getting started</a>, <a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-docker.md">Using Docker</a></span>
  </td>
  <td>
    &ldquo;After creating the index the app can run with just 500mb memory&rdquo;, and the index for the
    International edition builds inside 1 GB. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a>, <a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/docs/running-with-java.md">running with
    Java</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    Deployment shape
  </th>
  <td>
    The server is one binary or a distroless container image, over an artifact directory built once per release by
    <code>ferroterm-build</code>. The console and the sync service are images of their own. Releases carry signed
    SLSA Build Level 3 provenance and SBOMs. <span class="src"><a href="/docs/operate/install.html">Install and
    run</a></span>
  </td>
  <td>
    A Spring Boot jar on the JVM beside an Elasticsearch install, or <code>docker compose</code> with a Snowstorm
    container, an Elasticsearch container, and the browser. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/getting-started.md">Getting started</a>, <a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-docker.md">Using Docker</a></span>
  </td>
  <td>
    A &ldquo;self-contained application&rdquo;: the <code>snomedinternational/snowstorm-lite</code> Docker image
    over a Lucene index volume, or the jar on Java 17. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a>, <a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/docs/running-with-java.md">running with
    Java</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    Getting the content in
  </th>
  <td>
    You bring the release you are licensed for and build it into an index offline, once per release. Or the sync
    service, an image beside the server, takes the releases you subscribe to from a national terminology service's
    syndication feed and builds them. <span class="src"><a href="/docs/operate/loading-snomed.html">Loading code
    systems</a>, <a href="/docs/operate/sync.html">Syncing</a></span>
  </td>
  <td>
    RF2 import through the native SNOMED CT API, which is also the only way to create a SNOMED CT code system. Other
    systems load through the HAPI FHIR CLI or a FHIR package upload. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-the-fhir-api.md">Using the FHIR API</a></span>
  </td>
  <td>
    Upload an RF2 archive, or let the server download a release from SNOMED International's MLDS syndication service
    by itself. The import takes about five minutes. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a></span>
  </td>
</tr>
<tr>
  <th scope="row">
    Licence of the software
  </th>
  <td>
    Business Source License 1.1: free outside production and for non-commercial production use, a commercial licence
    for other production use, Apache 2.0 four years after each version. <span class="src"><a
    href="https://github.com/FerroHEALTH/FerroTERM/blob/main/LICENSE">LICENSE</a></span>
  </td>
  <td>
    Apache 2.0. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm/blob/master/LICENSE.md">LICENSE.md</a></span>
  </td>
  <td>
    Apache 2.0. <span class="src"><a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/LICENSE.md">LICENSE.md</a></span>
  </td>
</tr>
</tbody></table></div>
<p class="note">
  The memory row is what each project states for its own deployment on its own hardware, so the three figures were
  measured in different places under different loads. Read it as a sizing starting point. None of the three code
  systems' content is included with any of these servers: SNOMED CT stays licensed by SNOMED International, and you
  bring the release you hold a licence for.
</p>
`,
  },
  {
    id: 'ahead',
    title: 'Where the Snowstorm servers are ahead',
    body: `
<ul class="points">
  <li>
    <strong>Snowstorm authors content; FerroTERM only serves it.</strong> Snowstorm maintains the International
    edition, nine national editions, and community extensions, and it answers for the SNOMED International Browser.
    FerroTERM reads SNOMED CT from an index built from a finished release and authors none.
  </li>
  <li>
    <strong>Both Snowstorm servers write client resources with no extra configuration.</strong> You can create,
    replace, and delete <code>ValueSet</code> resources in Snowstorm, and <code>ValueSet</code> and
    <code>ConceptMap</code> resources in Snowstorm Lite. FerroTERM serves the same interactions only where the
    deployment names a database in <code>FERROTERM__TERMINOLOGY__RESOURCES</code>; a deployment that names none
    refuses every write with a <code>422</code>.
  </li>
  <li>
    <strong>Snowstorm Lite fetches its own content by itself.</strong> Give it your MLDS credentials and it
    downloads the edition you are licensed for. FerroTERM needs a second service for that, its sync image, which
    reads the feed of a national terminology service.
  </li>
  <li>
    <strong>Both Snowstorm servers are Apache 2.0.</strong> That is a more permissive licence than FerroTERM's
    Business Source License 1.1, which asks for a commercial licence for commercial production use until each
    version converts to Apache 2.0 four years after its release.
  </li>
  <li>
    <strong>Both have years of production behind them.</strong> Snowstorm carries the SNOMED International Browser
    and the Authoring Platform. FerroTERM is younger and states its open items on its checklist.
  </li>
</ul>
`,
  },
  {
    id: 'sources',
    title: 'Every document behind a cell',
    body: `
<p class="text">
  Read on 12 September 2026 from the <code>master</code> branch of each repository.
</p>
<h3>Snowstorm, release 11.0.0 of 2 September 2026</h3>
<ul class="points">
  <li>
    <a href="https://github.com/IHTSDO/snowstorm">The repository</a> and its <a
    href="https://github.com/IHTSDO/snowstorm/blob/master/README.md">README</a>: the APIs, the code systems, ECL
    v2.0, multi-lingual search, extensions, history, authoring, the licence.
  </li>
  <li>
    <a href="https://github.com/IHTSDO/snowstorm/blob/master/docs/getting-started.md">Getting started</a>: Java 17,
    Elasticsearch 8, and the memory requirements.
  </li>
  <li>
    <a href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-docker.md">Using Docker</a>: the three
    containers and their 8Gb.
  </li>
  <li>
    <a href="https://github.com/IHTSDO/snowstorm/blob/master/docs/using-the-fhir-api.md">Using the FHIR API</a>:
    FHIR R4, the operations, the code systems and how each loads, JSON and XML.
  </li>
  <li>
    <a href="https://github.com/IHTSDO/snowstorm/blob/master/LICENSE.md">LICENSE.md</a>: Apache 2.0.
  </li>
</ul>
<h3>Snowstorm Lite, release 2.6.0 of 9 September 2026</h3>
<ul class="points">
  <li>
    <a href="https://github.com/IHTSDO/snowstorm-lite">The repository</a> and its <a
    href="https://github.com/IHTSDO/snowstorm-lite/blob/master/readme.md">readme</a>: the use cases, the features,
    the limitations, ECL Core, the technical details, the quick start.
  </li>
  <li>
    <a href="https://github.com/IHTSDO/snowstorm-lite/blob/master/CHANGELOG.md">Changelog</a>: <code>CodeSystem
    $subsumes</code> in 2.3.0, <code>CodeSystem $validate-code</code> and the syndication dashboard in 2.5.0.
  </li>
  <li>
    <a href="https://github.com/IHTSDO/snowstorm-lite/blob/master/docs/running-with-java.md">Running with Java</a>:
    the jar, the index build inside 1 GB, the syndication and load options.
  </li>
  <li>
    <a href="https://github.com/IHTSDO/snowstorm-lite/blob/master/LICENSE.md">LICENSE.md</a>: Apache 2.0.
  </li>
</ul>
<h3>SNOMED International</h3>
<ul class="points">
  <li>
    <a href="https://www.implementation.snomed.org/terminology-services">Terminology services</a>: how SNOMED
    International describes both servers, including ECL v2.1 for Snowstorm and &ldquo;no need for
    Elasticsearch&rdquo; for Snowstorm Lite.
  </li>
</ul>
<h3>FerroTERM, release 0.7.9</h3>
<ul class="points">
  <li>
    <a href="https://github.com/FerroHEALTH/FerroTERM#readme">README</a> and the <a href="/docs/">book</a>: the API,
    the code systems, the languages, the deployment.
  </li>
  <li>
    <a href="https://github.com/FerroHEALTH/FerroTERM/blob/main/docs/implementation.md">implementation.md</a>: what
    is built and what is open, including multi-edition resolution.
  </li>
  <li>
    <a href="https://github.com/FerroHEALTH/FerroTERM/blob/main/docs/VERSIONS.md">VERSIONS.md</a>: the pinned FHIR
    packages and the ECL 2.3 grammar tag.
  </li>
  <li>
    <a href="/benchmarks.html">Benchmarks</a>: the committed records the resident-memory figure comes from.
  </li>
</ul>
<p class="text">
  The book's <a href="/docs/evaluate/comparison.html">How it compares</a> page sets FerroTERM beside Ontoserver and
  Hermes as well. If a cell here is out of date, or a claim reads unfairly, <a
  href="https://github.com/FerroHEALTH/FerroTERM/issues">open an issue</a> and it gets corrected against the source.
</p>
`,
  },
];

export default () => ({
  title: 'FerroTERM, Snowstorm, and Snowstorm Lite compared',
  description:
    "A sourced feature comparison of FerroTERM and SNOMED International's two terminology servers, Snowstorm and Snowstorm Lite: code systems served, FHIR versions, ECL coverage, the terminology operations, runtime dependencies, deployment shape, and licence. Every claim about a Snowstorm server links that project's own documentation.",
  main: [opening({ title: 'FerroTERM, Snowstorm, and Snowstorm Lite, side by side', lead: lead.trim() }), ...sections.map(section)].join('\n'),
});
