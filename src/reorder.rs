//! Dragging the rows of a Flux `ReorderList`: where a row lands, and how its
//! place among its parent's children changes. The DOM side is in
//! `platforms/web/reorder.rs`.

/// Where the row at `from` lands after moving `delta` down: the number of
/// other rows whose middle is above its middle. `rows` are (top, height).
pub fn drop_index(rows: &[(f64, f64)], from: usize, delta: f64) -> usize {
    let middle = |index: usize| rows[index].0 + rows[index].1 / 2.0;
    let dragged = middle(from) + delta;
    (0..rows.len()).filter(|index| *index != from && middle(*index) < dragged).count()
}

/// How far the row at `index` moves aside while the row at `from` hovers
/// over `to`.
pub fn shift(rows: &[(f64, f64)], index: usize, from: usize, to: usize) -> f64 {
    let gap = if rows.len() > 1 { rows[1].0 - rows[0].0 - rows[0].1 } else { 0.0 };
    let room = rows[from].1 + gap;
    if from < index && index <= to { -room } else if to <= index && index < from { room } else { 0.0 }
}

/// Move the row at `from` to `to`, where rows are the children `is_row`
/// accepts; other children keep their places around them.
pub fn moved<T: Copy>(children: &[T], is_row: impl Fn(&T) -> bool, from: usize, to: usize) -> Vec<T> {
    let mut rows: Vec<T> = children.iter().copied().filter(|child| is_row(child)).collect();
    if from >= rows.len() || to >= rows.len() { return children.to_vec(); }
    let row = rows.remove(from);
    rows.insert(to, row);
    let mut rows = rows.into_iter();
    children.iter().map(|child| if is_row(child) { rows.next().unwrap_or(*child) } else { *child }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: [(f64, f64); 4] = [(0.0, 40.0), (50.0, 40.0), (100.0, 40.0), (150.0, 40.0)];

    #[test]
    fn a_row_lands_where_its_middle_is() {
        assert_eq!(drop_index(&ROWS, 1, 0.0), 1);
        assert_eq!(drop_index(&ROWS, 1, 49.0), 1);
        assert_eq!(drop_index(&ROWS, 1, 51.0), 2);
        assert_eq!(drop_index(&ROWS, 1, -51.0), 0);
        assert_eq!(drop_index(&ROWS, 0, 9000.0), 3);
        assert_eq!(drop_index(&ROWS, 3, -9000.0), 0);
        assert_eq!(drop_index(&ROWS[..1], 0, 30.0), 0);
    }

    #[test]
    fn only_rows_in_between_move_aside() {
        let shifts = |from, to| (0..4).map(|index| shift(&ROWS, index, from, to)).collect::<Vec<_>>();
        assert_eq!(shifts(0, 2), [0.0, -50.0, -50.0, 0.0]);
        assert_eq!(shifts(3, 1), [0.0, 50.0, 50.0, 0.0]);
        assert_eq!(shifts(2, 2), [0.0; 4]);
    }

    #[test]
    fn other_children_keep_their_places() {
        let children = ["title", "a", "b", "line", "c"];
        let row = |child: &&str| child.len() == 1;
        assert_eq!(moved(&children, row, 0, 2), ["title", "b", "c", "line", "a"]);
        assert_eq!(moved(&children, row, 2, 0), ["title", "c", "a", "line", "b"]);
        assert_eq!(moved(&children, row, 0, 3), children);
    }
}
