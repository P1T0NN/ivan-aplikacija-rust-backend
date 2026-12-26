use rand::distr::{Alphanumeric, SampleString};

pub fn get_organization_slug(
    organization_name: &String
) -> String {
    let slugify_name = slug::slugify(organization_name);
    let random_slug_suffix = Alphanumeric.sample_string(&mut rand::rng(), 6);

    format!("{}-{}", slugify_name, random_slug_suffix.to_lowercase())
}