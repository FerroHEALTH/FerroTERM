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
    /// The changes the changelog lists for this release, none before it has any.
    pub(crate) notes: &'static [&'static str],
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

    #[test]
    fn the_build_lists_the_changes_of_its_release() {
        let changelog = include_str!("../../../CHANGELOG.md");
        let heading = format!("## [{}]", env!("CARGO_PKG_VERSION"));
        let entries = changelog
            .lines()
            .skip_while(|line| !line.starts_with(&heading))
            .skip(1)
            .take_while(|line| !line.starts_with("## "))
            .filter(|line| line.starts_with("- "))
            .count();
        assert_eq!(entries, BUILD.notes.len(), "one note for each entry");
        assert!(
            BUILD.notes.iter().all(|note| !note.trim().is_empty()),
            "every note says something"
        );
    }
}
