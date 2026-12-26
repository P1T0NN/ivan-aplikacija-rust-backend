use std::collections::HashMap;

use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::{
    clock::clock_utils::clock_now,
    errors::FieldError,
    features::{
        organizations::{
            helpers::check_organization_membership::check_organization_membership,
            organizations_errors::OrganizationError,
        },
        sales::{
            helpers::get_sale_fields::get_sale_fields, sales_errors::SaleError, sales_types::SaleFieldAnswer,
            utils::check_sale_field_answer::check_sale_field_answer,
        },
        user::user_types::UserId,
    },
};

// The caller records a sale of their own in an organization. Any member may do it, there is no permission for it.
// `amount` is in the smallest unit of the organization's currency (12.50 is 1250).
// `team_id` is the team the sale counts for, for good: leaving the team later does not move the sale.
// `typed_fields` is what the seller typed into the organization's custom fields, by field id. Ids that are not this
// organization's fields are ignored (someone may delete a field while the page is open).
// Organization(NotAMember) if the caller is not in the organization (or it is archived),
// TeamRequired if no team was sent although the caller is in at least one there,
// InvalidTeam if the caller is not in the team that was sent,
// InvalidFieldAnswers if a required custom field is blank or an answer doesn't match its field,
// InvalidAmount if the amount is not more than 0 and at most 100,000,000.00 (the request's garde rules catch it first).
pub async fn record_sale(
    db: &PgPool,
    caller_id: &UserId,
    organization_id: Uuid,
    team_id: Option<Uuid>,
    amount: i64,
    typed_fields: &HashMap<Uuid, String>,
) -> Result<(), SaleError> {
    // 1. The caller must be a member of the organization.
    check_organization_membership(db, caller_id, organization_id).await?;

    // 2. The team must be one of the caller's teams, or missing if they are in none.
    // Reads the ids of the teams the caller is in inside this organization. Changes nothing.
    // Returns one id per team, or an empty Vec if they are in none. Err(sqlx::Error) if the database call fails.
    let my_team_ids = sqlx::query_scalar!(
        r#"
        SELECT "teamId" FROM "teamMember"
        WHERE "organizationId" = $1 AND "userId" = $2
        "#,
        organization_id,
        caller_id.0
    )
    .fetch_all(db)
    .await?;

    match team_id {
        Some(team_id) if !my_team_ids.contains(&team_id) => return Err(SaleError::InvalidTeam),
        None if !my_team_ids.is_empty() => return Err(SaleError::TeamRequired),
        Some(_) | None => {}
    }

    // 3. Check every custom field, and collect the problems, so the seller sees all of them at once.
    let mut answers = Vec::new();
    let mut problems = Vec::new();

    for field in get_sale_fields(db, organization_id).await? {
        let typed = match typed_fields.get(&field.id) {
            Some(typed) => typed.as_str(),
            None => "",
        };

        match check_sale_field_answer(&field, typed) {
            Ok(Some(value)) => answers.push(SaleFieldAnswer { name: field.name, value }),
            Ok(None) => {}
            Err(message) => problems.push(FieldError::new(format!("fields.{}", field.id), message)),
        }
    }

    if !problems.is_empty() {
        return Err(SaleError::InvalidFieldAnswers(problems));
    }

    // 4. Save the sale.
    // Inserts one row into "sale", with the caller's name copied from "user" as it is right now.
    // "fields" gets the answers as a JSON list [{ "name", "value" }]; `as Json<...>` tells sqlx the type to send.
    // Returns how many rows were inserted: 1, or 0 if the caller's account no longer exists.
    // Fails with "saleAmountRange" if the amount is out of range (SaleError::InvalidAmount),
    // or "saleTeamIdFkey" if the team was deleted after step 2 (SaleError::InvalidTeam).
    let insert_sale = sqlx::query!(
        r#"
        INSERT INTO "sale" ("id", "organizationId", "userId", "name", "teamId", "amount", "createdAt", "fields")
        SELECT $1, $2, "user"."id", "user"."name", $4, $5, $6, $7
        FROM "user"
        WHERE "user"."id" = $3
        "#,
        Uuid::now_v7(),
        organization_id,
        caller_id.0,
        team_id,
        amount,
        clock_now(),
        Json(answers) as Json<Vec<SaleFieldAnswer>>
    )
    .execute(db)
    .await?;

    if insert_sale.rows_affected() == 0 {
        return Err(OrganizationError::NotAMember.into());
    }

    Ok(())
}
