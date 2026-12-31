//! What the owner sees, as a value that another page can show: the tab, the filters and the levels. The native window
//! gives it to the server, and `tf ui --web` opens the browser with it.
//!
//! A level goes as what opened it and what is unfolded in it (`Recipe`), never with its tasks: the other page counts them itself. The places of the
//! cards and the zoom are not here, for every page has them from the stored layout.

use crate::levels::{Cut, Recipe};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    /// The name of the tab.
    pub tab: String,
    /// The filters that opened no level yet.
    pub filters: Cut,
    /// The older tasks fade at the base, as the page opens.
    pub look: bool,
    /// The levels, by branch, the one opened last first.
    pub branches: Vec<Path>,
    /// The tasks folded away at the base.
    pub hidden: BTreeSet<u64>,
    /// The first branch is open; else the page is at the base.
    pub current: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub levels: Vec<Recipe>,
    /// How many of them are open.
    pub at: usize,
}
