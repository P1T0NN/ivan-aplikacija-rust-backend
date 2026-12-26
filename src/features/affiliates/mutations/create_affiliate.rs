
use sqlx::PgPool;

use crate::{
    clock::clock_utils::clock_now, features::affiliates::{affiliates_errors::AffiliateError, affiliates_types::{Affiliate, AffiliateCode}}, features::user::user_types::UserId,
};

pub async fn create_affiliate(
    db: &PgPool,
    user_id: UserId, 
    affiliate_code: AffiliateCode
) -> Result<(), AffiliateError> {
    let now = clock_now();

    let new_affiliate: Affiliate = Affiliate { 
        user_id: user_id, 
        affiliate_code: affiliate_code, 
        is_active: true, 
        created_at: now 
    };

    // Reads the affiliate table and returns whether the user is enrolled and the code is taken.
    let check_affiliate_conflicts = sqlx::query!(
        r#"
        SELECT
            EXISTS (
                SELECT 1 FROM "affiliate" WHERE "userId" = $1
            ) AS "user_already_enrolled!",
            EXISTS (
                SELECT 1 FROM "affiliate" WHERE "affiliateCode" = $2
            ) AS "affiliate_code_taken!"
        "#,
        new_affiliate.user_id.0.as_str(),
        new_affiliate.affiliate_code.0.as_str()
    )
    .fetch_one(db)
    .await;

    // We cannot call here let ... else ... we need match both values
    let conflicts = match check_affiliate_conflicts {
        Ok(row) => row,
        Err(error) => return Err(error.into())
    };

    if conflicts.user_already_enrolled {
        return Err(AffiliateError::AlreadyEnrolled);
    }

    if conflicts.affiliate_code_taken {
        return Err(AffiliateError::CodeTaken);
    }

    // Inserts the affiliate enrollment and reports the number of rows affected.
    let insert_affiliate = sqlx::query!(
        r#"
        INSERT INTO "affiliate" ("userId", "affiliateCode", "isActive", "createdAt")
        VALUES ($1, $2, $3, $4)
        "#,
        new_affiliate.user_id.0.as_str(),
        new_affiliate.affiliate_code.0.as_str(),
        new_affiliate.is_active,
        new_affiliate.created_at
    )
    .execute(db)
    .await;

    // NOTE FOR ME: Since I understood now how if let functions, this below can also be written as:
    /* match insert_affiliate {
        Ok(_) => Ok(()),
        Err(error) => return Err(error.into())
    } */ 
    // But for me this is cleaner with if let. Then I ask myself, but why do I need Ok(()) at the end?
    // Well because this function returns Result<(), AffiliateError>, so it expects "()" which is Ok(()), without that it would be compiler error
    if let Err(error) = insert_affiliate {
        return Err(error.into());
    }

    Ok(())
}
