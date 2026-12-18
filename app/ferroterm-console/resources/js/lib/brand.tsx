// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { ShellProduct } from '@ferrohealth/ui';

import mark from '../../images/ferroterm-icon.svg';
import type { Sibling } from '@/types/global';

/** The FerroTERM mark. */
export function Mark() {
    return <img src={mark} alt="" />;
}

/** FerroTERM as the shell names it. */
export const product: ShellProduct = { id: 'ferroterm', name: 'FerroTERM', logo: <Mark />, href: '/' };

/** The products the site runs, FerroTERM first, for the switcher. */
export function siblings(products: readonly Sibling[]): ShellProduct[] {
    return [
        product,
        ...products
            .filter((sibling) => sibling.id !== product.id)
            .map((sibling) => ({ id: sibling.id, name: sibling.name, logo: null, href: sibling.url })),
    ];
}
