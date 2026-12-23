//! Vector magnitude marks, computed while representing vector samples.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings, ScalarSettings};
use crate::ui::visualization::Dataset;

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Magnitudes,
    label: "Vector magnitudes",
    accepts: super::super::DatasetKind::WorldVectors,
    defaults,
    draw,
    show_settings: super::scalars::show_settings,
};

fn defaults() -> MethodSettings {
    MethodSettings::Magnitudes(ScalarSettings {
        radius_pixels: 4.0,
        range: [0.0, 1.0],
    })
}

fn draw(context: &mut DrawContext<'_>, settings: MethodSettings) -> Result<(), String> {
    let (Dataset::WorldVectors(samples), MethodSettings::Magnitudes(settings)) =
        (&context.data.data, settings)
    else {
        return Err("Vector magnitudes expects world vector data".into());
    };
    super::scalars::draw_values(
        context,
        settings,
        samples.iter().map(|sample| {
            (
                sample.position,
                sample
                    .value
                    .as_ref()
                    .map(|vector| vector[0].hypot(vector[1]).hypot(vector[2]))
                    .map_err(Clone::clone),
            )
        }),
    )
}
