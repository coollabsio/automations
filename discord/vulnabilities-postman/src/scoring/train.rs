use crate::{
    advisory::Advisory,
    config::Config,
    scoring::{features::advisory_to_features, model::Model},
};

pub fn train_one_advisory(
    model: &mut Model,
    advisory: &Advisory,
    label: i64,
    weight: f64,
    config: &Config,
) {
    let features = advisory_to_features(advisory, config.ml.n_features);
    model.train_one(&features, label as f32, weight as f32);
}
