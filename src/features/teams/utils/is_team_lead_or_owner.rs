use crate::features::user::user_types::UserId;

pub fn is_team_lead_or_owner(
    is_owner: bool,
    lead_id: &UserId,
    caller_id: &UserId
) -> bool {
    // NOTE FOR ME: We do not need to put lead_id.0 and caller_id.0 because of the derive PartialEq we have,
    // and both sides are the same type (&UserId). Without PartialEq compiler would get us error here.
    is_owner || lead_id == caller_id
}