use std::{
    future::Future,
    time::Duration
};
use sqlx::Error::PoolTimedOut;

// We use Fut here as type because maybe function can be awaited and we do not know which function has been passed
// to retry_with_delays.
pub async fn retry_with_delays<F, Fut, T>(mut sql: F) -> Result<T, sqlx::Error>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, sqlx::Error>>,
{
    for delay in [Duration::from_millis(250), Duration::from_secs(1)] {
        match sql().await {
            Ok(value) => return Ok(value),
            Err(PoolTimedOut) => {
                tokio::time::sleep(delay).await;
            },
            Err(error) => return Err(error),
        }
    }

    // After two timeouts, the loop has used both delays (250 ms and 1 second).
    // This makes the third and final call after the 1-second wait.
    sql().await
}


// ALTERNATIVE CODE: This would be alternative DRY code to this. This is only here so I understand
// why I wrote for loop, for cleaner code and less lines of code while achieving the same thing

/* pub async fn retry_with_delays<F, Fut, T>(mut sql: F) -> Result<T, sqlx::Error>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, sqlx::Error>>,
{
    let first_function_retry = sql().await;

    match first_function_retry {
        Ok(value) => Ok(value),
        Err(sqlx::Error::PoolTimedOut) => {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;

            let second_function_retry = sql().await;

            match second_function_retry {
                Ok(value) => Ok(value),
                Err(sqlx::Error::PoolTimedOut) => {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;

                    let third_function_retry = sql().await;

                    match third_function_retry {
                        Ok(value) => Ok(value),
                        Err(error) => Err(error),
                    }
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
} */
