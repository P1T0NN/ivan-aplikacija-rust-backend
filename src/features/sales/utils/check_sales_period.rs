use chrono::{DateTime, TimeDelta, Utc};

use crate::features::sales::{sales_config::MAX_SALES_PERIOD_IN_DAYS, sales_errors::SaleError};

// Checks the period of a sales list. With only one end or none there is nothing to measure, so that is always fine.
// InvalidPeriod if `to` is not after `from`, PeriodTooLong if they are more than MAX_SALES_PERIOD_IN_DAYS apart.
// One extra hour is allowed, because in the user's time zone the day the clocks go back has 25 hours.
pub fn check_sales_period(from: Option<DateTime<Utc>>, to: Option<DateTime<Utc>>) -> Result<(), SaleError> {
    if let (Some(from), Some(to)) = (from, to) {
        if to <= from {
            return Err(SaleError::InvalidPeriod);
        }

        let max_period = TimeDelta::days(MAX_SALES_PERIOD_IN_DAYS) + TimeDelta::hours(1);
        if to - from > max_period {
            return Err(SaleError::PeriodTooLong);
        }
    }

    Ok(())
}
