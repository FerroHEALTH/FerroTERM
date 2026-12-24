// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** @type {import('@ferrohealth/site').Site} */
export default {
  brand: 'ferroterm',
  name: 'FerroTERM',
  url: 'https://ferroterm.eu',
  mark: '/assets/brand/ferroterm-icon-dark.svg',
  favicon: '/assets/brand/favicon.svg',
  card: '/assets/brand/ferroterm-social.png',
  nav: [
    ['Documentation', '/docs/'],
    ['GitHub', 'https://github.com/FerroHEALTH/FerroTERM'],
    ['Part of FerroHEALTH', 'https://ferrohealth.eu/'],
  ],
  footer: {
    links: [
      ['info@cadasto.com', 'mailto:info@cadasto.com'],
      ['Security', 'https://ferrohealth.eu/security/'],
      ['Licence', 'https://ferrohealth.eu/licence/'],
    ],
    small:
      'Each code system is licensed by its own owner. SNOMED CT® is a registered trademark of SNOMED International, LOINC® of Regenstrief Institute, and HL7® and FHIR® of Health Level Seven International. None of them endorses FerroTERM.',
  },
};
