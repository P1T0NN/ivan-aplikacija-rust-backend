/// Returns the next page for a validated page number and page size.
pub fn calculate_next_offset_page(page: i32, page_size: i32, total: i64) -> Option<i32> {
    if i64::from(page) * i64::from(page_size) < total {
        page.checked_add(1)
    } else {
        None
    }
}
