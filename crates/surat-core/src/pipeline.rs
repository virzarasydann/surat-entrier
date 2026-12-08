use std::collections::HashMap;

use crate::linking::{link_letters, merge_row_and_letter};
use crate::model::{ExportRow, Letter, Row};

/// Links `letters` to `rows` and builds `ExportRow`s for the selected `row_indices`.
pub fn build_export_rows(
    rows: &[Row],
    letters: &[Letter],
    selected_indices: &[usize],
) -> Vec<ExportRow> {
    let links = link_letters(rows, letters);
    let row_to_letter: HashMap<usize, &Letter> = links
        .iter()
        .filter_map(|l| letters.get(l.letter_index).map(|let_ref| (l.row_index, let_ref)))
        .collect();

    selected_indices
        .iter()
        .filter_map(|&idx| {
            let row = rows.get(idx)?;
            let linked_letter = row_to_letter.get(&idx).copied();
            Some(merge_row_and_letter(row, linked_letter))
        })
        .collect()
}
