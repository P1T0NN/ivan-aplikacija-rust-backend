/// Returns the requested rows and a cursor when the query fetched an extra row.
pub fn calculate_cursor_pagination<Row, Cursor>(
    mut rows: Vec<Row>,
    page_size: usize,
    cursor_from_row: impl FnOnce(&Row) -> Cursor,
) -> (Vec<Row>, Option<Cursor>) {
    if rows.len() <= page_size {
        return (rows, None);
    }

    rows.truncate(page_size);
    let next_cursor = rows.last().map(cursor_from_row);
    
    (rows, next_cursor)
}
