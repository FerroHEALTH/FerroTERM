// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { opening } from '@ferrohealth/site';

export default () => ({
  title: 'Page not found: FerroTERM',
  description: 'Nothing on ferroterm.eu answers at this address.',
  hidden: true,
  main: opening({
    title: 'This page does not exist',
    lead: 'Nothing on ferroterm.eu answers at this address. The page may have moved when the documentation was reorganised; the documentation’s search finds it by its title.',
    actions: [
      ['Go to the home page', '/'],
      ['Open the documentation', '/docs/'],
    ],
  }),
});
