// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

// The page of a project extension, drawn from its StructureDefinition. FHIR asks that an extension's
// URL lead to its definition (https://hl7.org/fhir/R4B/extensibility.html#defining); GitHub Pages
// answers the canonical, which has no ending, with the .html page.
import { facts, opening, section, text } from '@ferrohealth/site';

const html = (value) => value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

/** Each part of the extension that carries a value, with its type and cardinality: its sub-extensions, or the extension itself. */
function parts({ element }) {
  const of = (id) => element.find((one) => one.id === id);
  const slices = element.filter(({ id }) => /^Extension\.extension:[^.]+$/.test(id));
  return (slices.length ? slices : [of('Extension')]).map((part) => [
    `<code>${part.sliceName ?? '(the extension itself)'}</code>`,
    `<code>${of(`${part.id}.value[x]`).type.map(({ code }) => code).join(' | ')}</code>, ${part.min}..${part.max}. ${html(part.definition)}`,
  ]);
}

const addressOf = (name) => `/fhir/StructureDefinition/${name}.html`;

/** The page module of the extension `name`, at the address its canonical leads to. */
export const definition = (name) => ({
  address: addressOf(name),
  page: async ({ record }) => {
    const { url, title, description, context, differential } = await record(
      `public/fhir/StructureDefinition/${name}.json`,
    );
    return {
      title: `${title}: a FerroTERM FHIR extension`,
      description,
      main: [
        opening({ title: html(title), lead: html(description) }),
        section({
          title: 'FHIR extension',
          body:
            text(`Canonical: <code>${url}</code>`) +
            text(`Context: ${context.map(({ expression }) => `<code>${expression}</code>`).join(', ')}`) +
            text(
              `Definition: <a href="/fhir/StructureDefinition/${name}.json">${name}.json</a>, a <code>StructureDefinition</code> in the FHIR R4B shape. <a href="/docs/reference/fhir-extensions.html">FHIR extensions</a> describes them all.`,
            ) +
            facts(parts(differential)),
        }),
      ].join('\n'),
    };
  },
});
