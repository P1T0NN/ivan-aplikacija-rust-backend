/// Extracts JSON and rejects requests that fail the request type's Garde rules.
pub struct ValidatedJson<T>(pub T);
