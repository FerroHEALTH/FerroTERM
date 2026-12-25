// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { attribute, heading, note, opening, section, table, text } from '@ferrohealth/site';

export const address = '/benchmarks.html';

const REPO = 'https://github.com/FerroHEALTH/FerroTERM';

const operations = [
  ['lookup', '$lookup'],
  ['validate-code', '$validate-code'],
  ['subsumes', '$subsumes'],
  ['expand-small', '$expand (a small value set)'],
  ['expand-large', '$expand (the whole system, one page)'],
  ['search', '$expand with filter (designation search)'],
];

const cell = (value) => value ?? 'n/a';

const footprint = (systems) =>
  table({
    label: 'Footprint per code system',
    wide: true,
    head: [
      'Code system',
      'Release',
      'Concepts',
      'Build',
      'Peak build memory',
      'Index on disk',
      'Time to ready',
      'Resident, open',
      'Resident, warm',
    ],
    rows: systems.map((s) => [
      `<a href="${REPO}/blob/main/${s.record}">${attribute(s.name)}</a>`,
      cell(s.release),
      s.concepts,
      cell(s.build),
      cell(s.build_memory),
      s.disk,
      s.ready,
      s.memory_open,
      s.memory_warm,
    ]),
  });

const latency = (systems, [name, words]) =>
  heading(`<code>${words}</code>`) +
  table({
    label: `Latency of ${words}`,
    head: ['Code system', 'Cold', 'p50', 'p95', 'p99'],
    rows: systems.map((s) => {
      const one = s.latency[name];
      return [attribute(s.name), ...['cold', 'p50', 'p95', 'p99'].map((at) => cell(one?.[at]))];
    }),
  });

export default async ({ record }) => {
  const { conditions, systems } = await record('measured.json');
  return {
    title: 'FerroTERM benchmarks: build time, index size, memory, and latency per code system',
    description:
      'What each code system costs FerroTERM to build and serve, and how fast every FHIR terminology operation answers, rendered from committed benchmark records with the machine, the method, and the conditions beside every number.',
    main: [
      opening({
        title: 'What each code system costs to build and serve, and how fast it answers',
        lead: 'Every number on this page is rendered from a benchmark record committed to the repository, one file per code system and run; a check fails when this page and the records disagree. The machine, the method, and the conditions stand beside every figure, and a number that was not measured says so.',
      }),
      section({
        title: 'How a record is taken',
        id: 'method',
        body: [
          'The harness (<code>ferroterm-bench</code>, in the repository under <code>tools/</code>) builds the release into an index with <code>ferroterm-build</code>, timing the build and reading its peak resident memory from the operating system; starts the server over the index and times the wait until <code>/health</code> answers; reads the server’s resident memory after start and again after the warm requests; and, for each operation, sends one cold request followed by the warm requests, timing every HTTP round trip from the same machine. The latency columns are the cold request and the nearest-rank p50, p95, and p99 of the warm requests.',
          'A request that answers anything other than a 2xx status fails the run for that system and no record is written, so a record never holds the latency of an error response. Every record states the machine it was taken on, and whether that machine was a container; the repository carries one (<code>bench/compose.yaml</code>), which builds the server, the build tool, and the harness on digest-pinned images and mounts the licensed releases read-only, but a record is only from it when the record says so. Resident memory is what starting the server loads: the hierarchy, the text index, and the other structures it reads whole, which is why the figure when the server reports ready and the figure after the warm requests are close. Units fit the value: seconds, milliseconds, or microseconds; GB, MB, or KB.',
          'The repository ships no code system content. To take a record over the releases you are licensed for, follow the <a href="/docs/evaluate/benchmarks.html">benchmarks chapter</a> of the book; a record you take on your hardware is the number that matters for your deployment.',
        ]
          .map(text)
          .join('\n'),
      }),
      section({
        title: 'Per code system',
        id: 'records',
        body: [
          text(
            'Each row links to the record it was rendered from. A cell reads <code>n/a</code> when the system defines no such operation, for instance a code system with no whole-system value set to expand.',
          ),
          note(attribute(conditions)),
          heading('Footprint'),
          footprint(systems),
          heading('Latency per operation'),
          text('Each operation: the first request cold, then the nearest-rank p50, p95, and p99 over the warm requests.'),
          ...operations.map((operation) => latency(systems, operation)),
          heading('Reference-server comparison'),
          text(
            'A comparison is stated only when the reference server ran on the same machine over the same release, with its configuration recorded in the record.',
          ),
          `<ul class="points">${systems
            .map((s) => `<li><strong>${attribute(s.name)}:</strong> ${attribute(s.comparison ?? 'not run')}</li>`)
            .join('\n')}</ul>`,
        ].join('\n'),
      }),
    ].join('\n'),
  };
};
