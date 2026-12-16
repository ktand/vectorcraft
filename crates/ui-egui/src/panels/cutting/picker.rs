//! The material picker (C18.17): the Material fields open a list with a filter at the top and the
//! materials under their groups (Vinyl, Paper, Card & Board…, the built-in ones last as Starting
//! Points), so a long imported list stays easy to find things in.

use craft::ui::contract::{Bind, Entry as Row, Props as _, Show as _};
use craft::ui::pickers::Select;
use serde_json::Value;

/// A material as the picker lists it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub name: String,
    pub group: String,
    pub builtin: bool,
}

/// What was picked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Picked {
    /// The choice listed before the materials (a group's "Document's setup").
    First,
    Material(String),
}

/// The materials of a `cutting.materials` answer.
pub(crate) fn entries(listed: &Value) -> Vec<Entry> {
    listed["materials"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let name = m["name"].as_str()?.to_string();
            let group = m["group"].as_str().unwrap_or(vectorcraft_cutjob::OTHER_GROUP).to_string();
            Some(Entry { name, group, builtin: m["builtin"].as_bool() == Some(true) })
        })
        .collect()
}

/// Where a group is listed: the suggested ones in their order, the user's own after them by name,
/// then Other, then the built-in Starting Points.
fn rank(group: &str) -> (usize, String) {
    use vectorcraft_cutjob::{BUILTIN_GROUP, GROUPS, OTHER_GROUP};
    let n = GROUPS.len();
    let at = match group {
        g if g == BUILTIN_GROUP => n + 2,
        g if g == OTHER_GROUP => n + 1,
        g => GROUPS.iter().position(|(s, _)| *s == g).unwrap_or(n),
    };
    (at, group.to_lowercase())
}

/// A group's name as shown: the ones VectorCraft names translated, the user's as they are.
pub(crate) fn group_label(group: &str) -> &str {
    use vectorcraft_cutjob::{BUILTIN_GROUP, GROUPS, OTHER_GROUP};
    if group == BUILTIN_GROUP || group == OTHER_GROUP || GROUPS.iter().any(|(g, _)| *g == group) { tl!(group) } else { group }
}

/// The entries matching `query` (in a name or its group's, any case; empty: all) under their
/// groups, in [`rank`] order; each group's materials by name.
pub(crate) fn grouped<'a>(entries: &'a [Entry], query: &str) -> Vec<(&'a str, Vec<&'a Entry>)> {
    let q = query.trim().to_lowercase();
    let hit = |e: &Entry| q.is_empty() || e.name.to_lowercase().contains(&q) || group_label(&e.group).to_lowercase().contains(&q);
    let mut out: Vec<(&str, Vec<&Entry>)> = vec![];
    for e in entries.iter().filter(|e| hit(e)) {
        match out.iter_mut().find(|(g, _)| *g == e.group) {
            Some((_, list)) => list.push(e),
            None => out.push((e.group.as_str(), vec![e])),
        }
    }
    out.sort_by_key(|(g, _)| rank(g));
    for (_, list) in &mut out {
        list.sort_by_key(|e| e.name.to_lowercase());
    }
    out
}

/// The value of the choice listed before the materials: no material's name is empty.
const FIRST: &str = "";

/// The rows of the picker's list: `first` (such as "Document's setup"), then the materials under
/// their groups' headings ([`grouped`]), a built-in one saying it is a starting point.
fn rows(first: Option<&str>, entries: &[Entry]) -> Vec<Row<String>> {
    let mut rows = Vec::new();
    if let Some(first) = first {
        rows.push(Row::new(FIRST.to_string(), first.to_string()));
    }
    for (group, list) in grouped(entries, "") {
        rows.push(Row::heading(group_label(group).to_string()));
        for e in list {
            let row = Row::new(e.name.clone(), e.name.clone());
            rows.push(if e.builtin { row.description(tl!("A starting point: make a test cut first.")) } else { row });
        }
    }
    rows
}

/// A Material field named `label` showing `shown`, whose list filters and groups `entries`;
/// `first` (such as "Document's setup") is listed before them. `shown` that is none of them (a
/// setup made by hand, no material) is the field's text all the same.
pub(crate) fn picker(ui: &mut egui::Ui, label: &str, key: impl super::Key, shown: &str, first: Option<&str>, entries: &[Entry]) -> Option<Picked> {
    let rows = rows(first, entries);
    let current = if first == Some(shown) { FIRST.to_string() } else { shown.to_string() };
    let picked = Select::new(label.to_string(), Bind::given(current.clone()), &rows)
        .id_salt(("cutting-material", key))
        .searchable()
        .search_label(tl!("Filter materials"))
        .no_matches(tl!("No material matches."))
        .unlisted_label(shown.to_string())
        .show(ui)
        .events
        .committed()
        .cloned()
        .filter(|name| *name != current)?;
    Some(if picked == FIRST { Picked::First } else { Picked::Material(picked) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(name: &str, group: &str, builtin: bool) -> Entry {
        Entry { name: name.into(), group: group.into(), builtin }
    }

    /// The groups in their order (the user's own after the suggested ones, Starting Points last),
    /// names sorted in each; the filter matches names and groups.
    #[test]
    fn materials_are_listed_under_their_groups() {
        let all = [
            entry("Vinyl", "Starting Points", true),
            entry("Copy Paper", "Paper", false),
            entry("Glossy Vinyl", "Vinyl", false),
            entry("Bag", "Shop", false),
            entry("Cotton", "Fabric", false),
            entry("Matte Vinyl", "Vinyl", false),
            entry("Gift Wrap", "Other", false),
        ];
        let order: Vec<(&str, Vec<&str>)> = grouped(&all, "").into_iter().map(|(g, l)| (g, l.iter().map(|e| e.name.as_str()).collect())).collect();
        assert_eq!(
            order,
            [
                ("Vinyl", vec!["Glossy Vinyl", "Matte Vinyl"]),
                ("Fabric", vec!["Cotton"]),
                ("Paper", vec!["Copy Paper"]),
                ("Shop", vec!["Bag"]),
                ("Other", vec!["Gift Wrap"]),
                ("Starting Points", vec!["Vinyl"]),
            ]
        );
        let vinyl: Vec<&str> = grouped(&all, " VINYL").into_iter().map(|(g, _)| g).collect();
        assert_eq!(vinyl, ["Vinyl", "Starting Points"]);
        let fabric: Vec<&str> = grouped(&all, "fabric").into_iter().flat_map(|(_, l)| l).map(|e| e.name.as_str()).collect();
        assert_eq!(fabric, ["Cotton"], "a group's name matches its materials");
        assert!(grouped(&all, "felt").is_empty());
        let listed = json!({"materials": [{"name": "A", "group": "Paper", "builtin": false}, {"name": 3}]});
        assert_eq!(entries(&listed), [entry("A", "Paper", false)]);
    }
}
