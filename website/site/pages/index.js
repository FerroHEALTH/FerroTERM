// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
  arrow,
  box,
  code,
  day,
  does,
  doors,
  drawing,
  facts,
  figures as measures,
  heading,
  label,
  main,
  note,
  opening,
  rule,
  say,
  section,
  stands,
  table,
  text,
} from '@ferrohealth/site';

import { groups } from '../code-systems.js';

const GH = 'https://github.com/FerroHEALTH';
const REPO = `${GH}/FerroTERM`;
const FAMILY = 'https://ferrohealth.eu';

// The addresses other sites link to are ids here, each at the words that now lead to its subject.
const at = (id, words) => `<span id="${id}">${words}</span>`;
const about = (what, name) => label(what) + main(name);

const picture = drawing(
  'ferroterm',
  'An application asks about the code I10. FerroTERM answers with its name, essential primary hypertension, with the group it belongs to, diseases of the circulatory system, and with the matching code in another code system.',
  [
    box(label('A code in a record') + main('I10', 'huge')),
    arrow,
    box(
      about('What is it called?', 'Essential (primary) hypertension') +
        rule +
        about('Where does it belong?', 'Diseases of the circulatory system') +
        rule +
        about('What is it in another code system?', 'The matching code, from a map you load'),
      { own: true, share: 4 },
    ),
  ],
);

const covers = [
  [
    at('answers', 'Operations'),
    '<code>$lookup</code>, <code>$validate-code</code>, <code>$subsumes</code>, <code>$expand</code>, <code>$translate</code> and <code>$closure</code>.',
    [
      ['The API', '/docs/integrate/fhir-api.html'],
      ['closure and batch', '/docs/integrate/batch-and-closure.html'],
    ],
  ],
  [
    'FHIR versions',
    'R4, R4B, R5 and the R6 ballot, at <code>/r4</code>, <code>/r4b</code>, <code>/r5</code> and <code>/r6</code>, in JSON or XML.',
    [['Versions', '/docs/integrate/fhir-versions.html']],
  ],
  [
    'Value sets',
    'Your own, and those that SNOMED CT, LOINC, RxNorm and ICD-11 define through an address. For SNOMED CT also its query language, ECL.',
    [['Value sets and ECL', '/docs/integrate/ecl-value-sets.html']],
  ],
  [
    'Your own resources',
    'Code systems, value sets and concept maps that you write to the server are kept with their history. They stand in one file, which you name and the server makes.',
    [['Writing resources', '/docs/integrate/persisted-resources.html']],
  ],
  [
    'National services',
    'A separate program reads a national terminology service on a schedule, builds what you chose and asks the server to load it. It only fetches.',
    [['Syncing', '/docs/operate/sync.html']],
  ],
  [
    at('console', 'Console'),
    'A program of its own. It uses the public API, and the admin listeners of the server and of the sync service.',
    [['Console', '/docs/operate/console.html']],
  ],
];

const ways = [
  [
    'First answer',
    'With nothing loaded, <code>$lookup</code> already answers for units, languages, media types and countries.',
    [['The first call', '/docs/operate/install.html#the-first-call-with-nothing-to-load']],
  ],
  [
    'Docker Compose',
    'The command above, pointed at the index you built. The <code>console</code> profile adds the console.',
    [['Compose', '/docs/operate/install.html#run-with-docker-compose']],
  ],
  [
    'Images',
    '<code>ghcr.io/ferrohealth/ferroterm</code> and <code>ferroterm-console</code>, for amd64 and arm64, each with signed proof of where it was built (SLSA Build Level 3) and a list of its components (SBOM).',
    [['Verify a release', '/docs/operate/verifying-releases.html']],
  ],
  [
    'Programs',
    '<code>ferroterm</code>, the server, and <code>ferroterm-build</code>, which makes the index, for Linux.',
    [['Releases', `${REPO}/releases/latest`]],
  ],
  [
    'It needs',
    'An index folder, built once per release of a code system. No database server.',
    [
      ['Loading', '/docs/operate/loading-snomed.html'],
      ['hardware', '/docs/operate/hardware-sizing.html'],
    ],
  ],
];

const documentation = [
  {
    title: at('audiences', 'Evaluate'),
    about: 'Does it fit?',
    links: [
      ['What FerroTERM is', '/docs/evaluate/what-ferroterm-is.html'],
      ['Conformance', '/docs/evaluate/conformance.html'],
      ['Benchmarks', '/benchmarks.html'],
      ['Comparison', '/comparison.html'],
      ['Licensing', '/docs/evaluate/licensing.html'],
    ],
  },
  {
    title: 'Integrate',
    about: 'How do I call it?',
    links: [
      ['First requests', '/docs/tutorials/first-requests.html'],
      ['The API', '/docs/integrate/fhir-api.html'],
      ['FHIR versions', '/docs/integrate/fhir-versions.html'],
    ],
  },
  {
    title: 'Operate',
    about: 'What does running it take?',
    links: [
      ['Install and run', '/docs/operate/install.html'],
      ['Loading code systems', '/docs/operate/loading-snomed.html'],
      ['Configuration', '/docs/operate/configuration.html'],
      ['Hardware', '/docs/operate/hardware-sizing.html'],
    ],
  },
  {
    title: 'Contribute',
    about: 'How is the work organised?',
    links: [
      ['Build and test', '/docs/contribute/build-and-test.html'],
      ['The speed test', '/docs/contribute/performance-gate.html'],
      ['Changelog', '/docs/changelog.html'],
    ],
  },
  {
    title: 'Project',
    links: [
      ['Releases', `${REPO}/releases`],
      ['Roadmap', `${REPO}/milestones`],
      ['Issues', `${REPO}/issues`],
      ['Security policy', `${REPO}/security/policy`],
    ],
  },
];

const description =
  'FerroTERM is a terminology server. It loads code systems such as SNOMED CT, LOINC and ICD-10 and answers questions about them.';

/** The table of the speed and the size of each code system, and the conditions it was measured under. */
function measured({ systems, warm_requests: requests, machine, version, fhir, taken }) {
  const where = `on one machine (${machine.cpu}, ${machine.memory})`;
  return (
    table({
      label: 'Speed and size per code system',
      head: ['Code system', 'One lookup', 'Memory', 'On disk', 'Build time'],
      rows: systems.map((system) => [
        `<a href="${REPO}/blob/main/${system.record}">${system.name}</a>`,
        system.latency.lookup.p50,
        system.memory_warm,
        system.disk,
        system.build ?? 'not recorded',
      ]),
    }) +
    note(
      `The middle value of ${requests} warm requests over HTTP ${where}, FerroTERM ${version} on FHIR ${fhir}, ${day(taken)}. Each row links to its record. <a href="/benchmarks.html">All operations, cold starts and the method</a> · <a href="/comparison.html">compared with other servers</a>.`,
    )
  );
}

export default async ({ figures, record }) => {
  const { version, published } = figures.release('FerroTERM');
  // What scripts/checks/conformance-badges.sh counts in this checkout; assemble.sh writes it there.
  const badge = (name) => record(`generated/conformance/${name}.json`);
  const [catalogue, format, encryption] = await Promise.all(['ehds-mvc', 'ehds-art6', 'post-quantum'].map(badge));
  const [, release] = /(\d+(?:\.\d+)+)/.exec(catalogue.label);
  const [safe, uses] = encryption.message.split('/');

  return {
    title: 'FerroTERM: what a medical code means, for every system that asks',
    description,
    data: {
      '@context': 'https://schema.org',
      '@type': 'SoftwareSourceCode',
      name: 'FerroTERM',
      description,
      url: 'https://ferroterm.eu/',
      codeRepository: REPO,
      programmingLanguage: 'Rust',
      license: `${REPO}/blob/main/LICENSE`,
      runtimePlatform: 'Linux',
    },
    main: [
      opening({
        title: 'What a medical code means, for every system that asks',
        lead: description,
        actions: [
          ['Run it', '#run'],
          ['Read the documentation', '/docs/'],
        ],
        picture,
      }),
      section({
        title: 'What it does',
        id: 'does',
        body: does([
          ['Checks a code', 'Does it exist, and does the name with it fit?'],
          ['Finds a code', 'By the words in its name.'],
          ['Makes lists', 'Such as every kind of diabetes, for one field of a form.'],
          [
            'Loads what you are licensed for',
            'You bring the release of a code system. A build tool makes the index.',
          ],
          ['Keeps up', 'It can fetch new releases from a national terminology service.'],
        ]),
      }),
      section({
        title: 'Measured',
        id: 'measured',
        body:
          text('How fast FerroTERM looks up one code, and what each code system costs to run.') +
          measured(await record('measured.json')) +
          heading('For the European Health Data Space') +
          measures([
            [
              `Value sets of a made-up package in the form of the MyHealth@EU catalogue ${release}, imported and answered`,
              catalogue.message,
              '/docs/evaluate/conformance.html',
            ],
            [
              'Code systems of the draft exchange format, each loader tested with made-up or freely licensed files',
              format.message,
              '/docs/evaluate/conformance.html',
            ],
          ]) +
          note(`Self-tested and self-assessed. <a href="${FAMILY}/ehds/">What this means</a>.`),
      }),
      section({
        title: 'What it covers',
        id: 'covers',
        body:
          facts([
            ...covers,
            [
              'Encryption',
              `Counted as safe against quantum computers: ${safe} of the ${uses} uses that a standard covers. The list says how each use is counted.`,
              [['Every use', `${REPO}/blob/main/docs/post-quantum.md`]],
            ],
          ]) +
          heading('Code systems it loads', 'code-systems') +
          facts(groups.map(({ group, words }) => [group, words])) +
          note(
            '<a href="/docs/evaluate/code-systems.html">Each with its address, versions, build command and licence</a>. UCUM, BCP 47, BCP 13 and ISO 3166-1 are inside the program. FerroTERM ships no content you need a licence for.',
          ),
      }),
      section({
        title: 'Standards it speaks',
        id: 'standards',
        body: text('HL7 FHIR R4, R4B, R5 and the R6 ballot, and the SNOMED CT Expression Constraint Language.'),
      }),
      section({
        title: 'Run it',
        id: 'run',
        body:
          text('With Docker, on your own machine:') +
          code(
            `curl -fsSLO \\\n${REPO}/releases/latest/download/compose.yaml\ndocker compose up --wait`,
          ) +
          note(
            'Between the two, make a folder and one secret file. The <a href="/docs/operate/install.html">installation page</a> has the commands. Units, languages and countries work at once, other code systems after you load them.',
          ) +
          heading('Other ways') +
          facts(ways),
      }),
      section({
        title: 'In the family',
        id: 'family',
        // FerroTASK's own domain serves no page yet.
        body:
          text(
            `<a href="https://ferroehr.eu/">FerroEHR</a>, <a href="https://ferrobridge.eu/">FerroBRIDGE</a>, <a href="https://ferrofed.eu/">FerroFED</a>, <a href="https://ferropix.eu/">FerroPIX</a> and <a href="${GH}/FerroTASK">FerroTASK</a> ask FerroTERM. Any other FHIR system can.`,
          ) + text(`<a href="${FAMILY}/">All seven products on ferrohealth.eu</a>`),
      }),
      section({ title: 'Documentation', id: 'documentation', body: doors(documentation) }),
      section({
        title: 'Where it stands',
        id: 'status',
        deep: true,
        body:
          say(`Release ${version}, <span class="whole">${day(published)}</span>.`) +
          stands([
            `FerroTERM is not certified and has no CE marking. The <a href="/docs/evaluate/conformance.html">test results</a> we publish are our own.`,
            `Free to test, and free for non-commercial use. A hospital that runs it for its patients, or a company in its business, needs a <a href="${FAMILY}/licence/">commercial licence</a>.`,
          ]),
      }),
    ].join('\n'),
  };
};
