// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What Help's About states of this build: its commit, its date and the
//! components it is built on, as `build.rs` read them.

use serde::Serialize;

// The generated source binds `ABOUT`, or refuses to compile with the reason
// the build script could not read a component.
include!(concat!(env!("OUT_DIR"), "/about.rs"));

/// This build of the console.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct About {
    /// The commit the build was made from, empty when the build named none.
    pub(crate) commit: &'static str,
    /// The build date as `YYYY-MM-DD`, empty when the build named none.
    pub(crate) built: &'static str,
    /// The changelog's summary of this release, empty when it has none yet.
    pub(crate) notes: &'static str,
    /// The components the console is built on, with their pinned versions.
    pub(crate) components: &'static [Component],
}

/// One component and the version the build pinned.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Component {
    /// The package name.
    pub(crate) name: &'static str,
    /// The version its lockfile or manifest pins.
    pub(crate) version: &'static str,
}

/// This build, as `build.rs` read it.
pub(crate) const BUILD: About = ABOUT;

#[cfg(test)]
mod tests {
    use super::BUILD;

    #[test]
    fn the_build_names_the_components_it_is_built_on() {
        let names: Vec<&str> = BUILD
            .components
            .iter()
            .map(|component| component.name)
            .collect();
        assert_eq!(
            vec![
                "laravel-rust",
                "ferrohealth-session",
                "@ferrohealth/ui",
                "react"
            ],
            names,
            "About names each component the console is built on"
        );
        assert!(
            BUILD
                .components
                .iter()
                .all(|component| !component.version.is_empty()),
            "every component carries its pinned version"
        );
    }
}
