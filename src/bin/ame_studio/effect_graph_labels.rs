use super::*;

pub(crate) fn effect_color_parameters(
    effect: &kagari_vfx::core::timeline::EffectType,
) -> Vec<(String, String)> {
    use kagari_vfx::core::effect_params::ParamRefRef;
    let labels = effect_panel_color_specs(effect, 0)
        .into_iter()
        .map(|(id, label, _)| (norm_param_id(id), label))
        .collect::<std::collections::HashMap<_, _>>();
    effect
        .animatable_params_ref()
        .into_iter()
        .filter_map(|(id, parameter)| {
            matches!(parameter, ParamRefRef::Vec4Color(_)).then(|| {
                let label = labels
                    .get(&norm_param_id(id))
                    .copied()
                    .unwrap_or_else(|| effect_color_parameter_label(id));
                (id.to_owned(), crate::ame_studio_rust_i18n::tr(label))
            })
        })
        .collect()
}
