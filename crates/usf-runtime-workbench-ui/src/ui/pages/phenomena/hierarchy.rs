use crate::runtime::PhenomenonSnapshot;
use std::collections::{BTreeMap, BTreeSet};
use usf_core::phenomenon::PhenomenonId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DisplayRow {
    pub(super) index: usize,
    pub(super) depth: usize,
    pub(super) diagnostic: Option<String>,
}

pub(super) fn matches_filter(item: &PhenomenonSnapshot, filter: &str) -> bool {
    filter.is_empty()
        || item.name.to_lowercase().contains(&filter.to_lowercase())
        || item.kind.to_lowercase().contains(&filter.to_lowercase())
        || item.id.get().to_string().contains(filter)
}

/// Emit each source row once, even with duplicate IDs, missing parents,
/// self-links, or association cycles.
pub(super) fn rows(items: &[PhenomenonSnapshot]) -> Vec<DisplayRow> {
    let known: BTreeSet<_> = items
        .iter()
        .map(|item| (item.id, item.scale.clone()))
        .collect();
    let counts = items.iter().fold(
        BTreeMap::<(PhenomenonId, String), usize>::new(),
        |mut acc, item| {
            *acc.entry((item.id, item.scale.clone())).or_default() += 1;
            acc
        },
    );
    let children = |parent: (PhenomenonId, String)| {
        items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.parent_id == Some(parent.0) && item.scale == parent.1)
            .map(|(index, _)| index)
            .collect::<Vec<_>>()
    };
    let mut emitted = BTreeSet::new();
    let mut rows = Vec::with_capacity(items.len());

    fn visit(
        index: usize,
        depth: usize,
        diagnostic: Option<String>,
        items: &[PhenomenonSnapshot],
        children: &impl Fn((PhenomenonId, String)) -> Vec<usize>,
        counts: &BTreeMap<(PhenomenonId, String), usize>,
        emitted: &mut BTreeSet<usize>,
        rows: &mut Vec<DisplayRow>,
    ) {
        if !emitted.insert(index) {
            return;
        }
        let item = &items[index];
        let duplicate = counts
            .get(&(item.id, item.scale.clone()))
            .copied()
            .unwrap_or_default()
            > 1;
        rows.push(DisplayRow {
            index,
            depth,
            diagnostic: if duplicate {
                Some(format!(
                    "duplicate manifestation #{}@S{}",
                    item.id.get(),
                    item.scale
                ))
            } else {
                diagnostic
            },
        });
        for child in children((item.id, item.scale.clone())) {
            visit(
                child,
                depth + 1,
                None,
                items,
                children,
                counts,
                emitted,
                rows,
            );
        }
    }

    for (index, item) in items.iter().enumerate() {
        if item.parent_id.is_none()
            || item
                .parent_id
                .is_some_and(|parent| !known.contains(&(parent, item.scale.clone())))
        {
            let diagnostic = item
                .parent_id
                .filter(|parent| !known.contains(&(*parent, item.scale.clone())))
                .map(|parent| format!("missing parent #{}", parent.get()));
            visit(
                index,
                0,
                diagnostic,
                items,
                &children,
                &counts,
                &mut emitted,
                &mut rows,
            );
        }
    }
    for index in 0..items.len() {
        if !emitted.contains(&index) {
            visit(
                index,
                0,
                Some("unattached / cyclic associations".into()),
                items,
                &children,
                &counts,
                &mut emitted,
                &mut rows,
            );
        }
    }
    rows
}
