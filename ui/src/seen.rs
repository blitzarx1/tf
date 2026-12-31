//! What the owner sees, as a value that another page can show: the tab, the filters and the levels. The native window
//! gives it to the server, and `tf ui --web` opens the browser with it.
//!
//! A level goes as what opened it and what is unfolded in it (`Recipe`), never with its tasks: the other page counts them itself. The places of the
//! cards and the zoom are not here, for every page has them from the stored layout.

use crate::levels::{Cut, Recipe, Record};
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
    /// The custom base layer in use, whole: the other page may load before the store has it.
    pub base: Option<Record>,
    /// The levels over the base, the lowest first.
    pub levels: Vec<Recipe>,
    /// The tasks folded away at the base of every task.
    pub hidden: BTreeSet<u64>,
}
