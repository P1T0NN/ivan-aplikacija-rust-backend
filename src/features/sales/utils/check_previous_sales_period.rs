use chrono::{DateTime, Utc};

use crate::features::sales::{
    sales_errors::SaleError, sales_types::SalesPeriod, utils::check_sales_period::check_sales_period,
};

// Checks the earlier period a sales list is compared with. It has the same rules as the list's own period
// (check_sales_period), but its own errors, so the app knows which of the two is wrong.
// It may have a different length than the list's period, and there may be a gap between them: "today until now" is
// compared with "yesterday until the same time".
// Ok(None) if no earlier period was sent, PreviousFromRequired or PreviousToRequired if only the other end was sent,
// InvalidPreviousPeriod if the end is not after the start, PreviousPeriodTooLong if they are more than 366 days apart.
pub fn check_previous_sales_period(
    previous_from: Option<DateTime<Utc>>,
    previous_to: Option<DateTime<Utc>>,
) -> Result<Option<SalesPeriod>, SaleError> {
    let (from, to) = match (previous_from, previous_to) {
        (None, None) => return Ok(None),
        (None, Some(_)) => return Err(SaleError::PreviousFromRequired),
        (Some(_), None) => return Err(SaleError::PreviousToRequired),
        (Some(from), Some(to)) => (from, to),
    };

    match check_sales_period(Some(from), Some(to)) {
        Ok(()) => Ok(Some(SalesPeriod { from, to })),
        Err(SaleError::InvalidPeriod) => Err(SaleError::InvalidPreviousPeriod),
        Err(SaleError::PeriodTooLong) => Err(SaleError::PreviousPeriodTooLong),
        Err(error) => Err(error),
    }
}
