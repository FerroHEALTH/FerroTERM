// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! One window of a list page: the reader's search, filters, sort and page
//! from the query string, and the rows of that window with the total.
//!
//! A list page reads its whole list from the server in one answer (a
//! `TerminologyCapabilities` or a narrowed search), so the console filters,
//! sorts and pages it here and sends the browser only the window it draws.
//! No specification governs this: our own design.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// The page sizes a reader picks from, as `@ferrohealth/ui`'s `pageSizes`
/// names them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub(crate) enum PageSize {
    /// 25 rows.
    #[default]
    TwentyFive,
    /// 50 rows.
    Fifty,
    /// 100 rows.
    Hundred,
}

impl PageSize {
    /// The number of rows.
    const fn rows(self) -> usize {
        match self {
            Self::TwentyFive => 25,
            Self::Fifty => 50,
            Self::Hundred => 100,
        }
    }
}

impl TryFrom<u16> for PageSize {
    type Error = String;

    fn try_from(rows: u16) -> Result<Self, Self::Error> {
        match rows {
            25 => Ok(Self::TwentyFive),
            50 => Ok(Self::Fifty),
            100 => Ok(Self::Hundred),
            other => Err(format!("{other} is not a page size")),
        }
    }
}

impl From<PageSize> for u16 {
    fn from(size: PageSize) -> Self {
        match size {
            PageSize::TwentyFive => 25,
            PageSize::Fifty => 50,
            PageSize::Hundred => 100,
        }
    }
}

/// A filter of a list, `?source=index,stored`: the values picked, comma
/// separated, each one the filter knows.
///
/// # Errors
///
/// Returns the error of the value the filter does not know.
pub(crate) fn comma_list<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let text = String::deserialize(deserializer)?;
    text.split(',')
        .filter(|value| !value.is_empty())
        .map(|value| T::deserialize(serde::de::value::StrDeserializer::<D::Error>::new(value)))
        .collect()
}

/// What the reader asked of a list: `?q=&page=&size=&sort=&desc=`. A list
/// reads its own filters from the same query string beside it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Ask {
    /// The words a row's name or canonical holds, case-folded.
    pub(crate) q: String,
    /// The zero-based page.
    pub(crate) page: usize,
    /// The rows per page.
    pub(crate) size: PageSize,
    /// The column the rows sort by; none keeps the list's own order.
    pub(crate) sort: Option<String>,
    /// Whether the sort runs from the largest.
    pub(crate) desc: bool,
}

impl Ask {
    /// The offset of the first row of the page asked for.
    pub(crate) const fn offset(&self) -> usize {
        self.page.saturating_mul(self.size.rows())
    }

    /// How many rows the page asked for holds.
    pub(crate) const fn rows(&self) -> usize {
        self.size.rows()
    }

    /// Whether `texts` holds every word of the search, case-folded.
    pub(crate) fn matches(&self, texts: &[&str]) -> bool {
        self.q.split_whitespace().all(|word| {
            let word = word.to_lowercase();
            texts.iter().any(|text| text.to_lowercase().contains(&word))
        })
    }
}

/// The window the server sends: its page, its size and the rows in the
/// whole filtered list, as `@ferrohealth/ui`'s `DataTablePage` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Paged {
    /// The zero-based page shown.
    pub(crate) index: usize,
    /// The rows per page.
    pub(crate) size: PageSize,
    /// The rows of the filtered list.
    pub(crate) total: usize,
}

/// One sorted column, as `TanStack` Table's `SortingState` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Sorted {
    /// The column's id.
    pub(crate) id: String,
    /// Whether it runs from the largest.
    pub(crate) desc: bool,
}

/// The rows of one window, with what the toolbar shows.
#[derive(Debug, Serialize)]
pub(crate) struct Window<T> {
    /// The rows of the page shown.
    pub(crate) rows: Vec<T>,
    /// The page shown.
    pub(crate) page: Paged,
    /// The sort, empty for the list's own order.
    pub(crate) sorting: Vec<Sorted>,
    /// The search as the reader typed it.
    pub(crate) q: String,
}

impl<T> Window<T> {
    /// The window of `rows` the server already paged for `ask`, of `total`
    /// rows in all, in the server's own order.
    pub(crate) fn paged(rows: Vec<T>, ask: &Ask, total: usize) -> Self {
        Self {
            rows,
            page: Paged {
                index: ask.page,
                size: ask.size,
                total,
            },
            sorting: Vec::new(),
            q: ask.q.clone(),
        }
    }

    /// The window `ask` names of `rows`, already filtered, sorted by
    /// `order` on the column `ask.sort` names when `order` knows it. A page
    /// past the end shows the last page.
    pub(crate) fn of(
        mut rows: Vec<T>,
        ask: &Ask,
        order: impl Fn(&str, &T, &T) -> Option<Ordering>,
    ) -> Self {
        let mut sorting = Vec::new();
        if let Some(column) = ask.sort.as_deref()
            && let [first, second, ..] = rows.as_slice()
            && order(column, first, second).is_some()
        {
            rows.sort_by(|left, right| {
                let ordering = order(column, left, right).unwrap_or(Ordering::Equal);
                if ask.desc {
                    ordering.reverse()
                } else {
                    ordering
                }
            });
            sorting.push(Sorted {
                id: column.to_owned(),
                desc: ask.desc,
            });
        }
        let total = rows.len();
        let size = ask.size.rows();
        let last = total.div_ceil(size).saturating_sub(1);
        let index = ask.page.min(last);
        let rows = rows
            .into_iter()
            .skip(index.saturating_mul(size))
            .take(size)
            .collect();
        Self {
            rows,
            page: Paged {
                index,
                size: ask.size,
                total,
            },
            sorting,
            q: ask.q.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::{Ask, PageSize, Window};

    fn numbers(count: u32) -> Vec<u32> {
        (1..=count).collect()
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "a window's order compares its rows by reference"
    )]
    fn by_value(column: &str, left: &u32, right: &u32) -> Option<Ordering> {
        (column == "value").then(|| left.cmp(right))
    }

    #[test]
    fn a_window_holds_one_page_of_rows_and_the_whole_count() {
        let ask = Ask {
            page: 1,
            ..Ask::default()
        };
        let window = Window::of(numbers(60), &ask, by_value);
        assert_eq!((26..=50).collect::<Vec<_>>(), window.rows);
        assert_eq!(60, window.page.total);
        assert_eq!(1, window.page.index);
    }

    #[test]
    fn a_page_past_the_end_shows_the_last_page() {
        let ask = Ask {
            page: 9,
            size: PageSize::Fifty,
            ..Ask::default()
        };
        let window = Window::of(numbers(60), &ask, by_value);
        assert_eq!(1, window.page.index);
        assert_eq!((51..=60).collect::<Vec<_>>(), window.rows);
        let empty = Window::of(Vec::<u32>::new(), &ask, by_value);
        assert_eq!(0, empty.page.index);
        assert_eq!(0, empty.rows.len());
    }

    #[test]
    fn a_known_column_sorts_both_ways_and_an_unknown_one_keeps_the_order() {
        let descending = Ask {
            sort: Some(String::from("value")),
            desc: true,
            ..Ask::default()
        };
        let window = Window::of(numbers(3), &descending, by_value);
        assert_eq!(vec![3, 2, 1], window.rows);
        assert_eq!(1, window.sorting.len());
        let unknown = Ask {
            sort: Some(String::from("colour")),
            ..Ask::default()
        };
        let window = Window::of(vec![2, 1, 3], &unknown, by_value);
        assert_eq!(vec![2, 1, 3], window.rows);
        assert!(window.sorting.is_empty(), "an unknown column sorts nothing");
    }

    #[test]
    fn every_word_of_the_search_must_appear_in_any_text_of_the_row() {
        let ask = Ask {
            q: String::from("Ward  CODES"),
            ..Ask::default()
        };
        assert!(ask.matches(&["Acme ward codes", "https://acme.example/ward"]));
        assert!(ask.matches(&["Acme ward", "https://acme.example/codes"]));
        assert!(!ask.matches(&["Acme ward", "https://acme.example/"]));
        assert!(
            Ask::default().matches(&["anything"]),
            "no search keeps every row"
        );
    }

    #[test]
    fn a_page_size_is_one_the_table_offers() {
        assert_eq!(Ok(PageSize::Hundred), PageSize::try_from(100));
        assert!(PageSize::try_from(30).is_err());
    }
}
