use chrono::{ DateTime, TimeDelta, Utc };

use super::clock_errors::ClockError;

pub fn clock_now() -> DateTime<Utc> {
    Utc::now()
}

pub fn duration_in_seconds<T>(value: T) -> Result<TimeDelta, ClockError> 
where 
    i64: TryFrom<T>
{
    let Ok(seconds) = i64::try_from(value) else {
        return Err(ClockError::OutOfRange);
    };

    // ALTERNATIVE: This below is alternative to up above. Code up above reads cleaner and does the same thing.
    // KEEP IN MIND that if I was to use this I need to write in the function itself <T: TryInto<i64>> instead of <T> with where
    /*
    let seconds: i64 = match value.try_into() {
        Ok(n) => n,
        Err(_) => return Err(ClockError::OutOfRange),
    };
    */
    
    TimeDelta::try_seconds(seconds).ok_or(ClockError::OutOfRange)
}