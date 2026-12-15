use super::*;

impl KagariStudio {
    pub(crate) fn sync_bindings_logged(&mut self) {
        if let Err(error) = self.sync_bindings() {
            log::error!("[kagari-studio] sync_bindings failed: {error}");
            #[cfg(debug_assertions)]
            {
                eprintln!("[kagari-studio:debug] sync_bindings failed: {error}");
            }
        }
    }

    pub(crate) fn sync_bindings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.sync_environment_bindings()?;
        let _ = self.ui.set_binding(
            "engine_hub_status",
            Value::String(self.engine_hub_status.clone()),
        );
        let node_graph_status =
            crate::ame_studio_status_i18n::translate_status(&self.node_graph_status)
                .unwrap_or_else(|| self.node_graph_status.clone());
        let _ = self
            .ui
            .set_binding("node_graph_status", Value::String(node_graph_status));
        let _ = self.ui.set_binding(
            "node_graph_live_preview",
            Value::Bool(self.node_graph_live_preview),
        );
        let _ = self.ui.set_binding(
            "audio_plugin_status",
            Value::String(self.audio_plugin_status.clone()),
        );
        let _ = self.ui.set_binding(
            "local_ai_status",
            Value::String(self.local_ai_status.clone()),
        );
        let rack_text = self
            .selected_layer_id
            .as_deref()
            .and_then(|id| {
                self.project_model
                    .active_composition()
                    .layers
                    .iter()
                    .find(|l| l.id == id)
            })
            .filter(|layer| !layer.audio_plugins.is_empty())
            .map(|layer| {
                layer
                    .audio_plugins
                    .iter()
                    .map(|s| {
                        if s.bypassed {
                            format!("[BYPASS] {} ({})", s.name, s.format.label())
                        } else {
                            format!("{} ({})", s.name, s.format.label())
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" → ")
            })
            .unwrap_or_default();
        let _ = self
            .ui
            .set_binding("selected_audio_plugin_rack", Value::String(rack_text));
        let _ = self
            .ui
            .set_binding("engine_hub_expanded", Value::Bool(self.engine_hub_expanded));
        let _ = self
            .ui
            .set_binding("tutorial_active", Value::Bool(self.tutorial_step > 0));
        let _ = self
            .ui
            .set_binding("tutorial_step_1", Value::Bool(self.tutorial_step == 1));
        let _ = self
            .ui
            .set_binding("tutorial_step_2", Value::Bool(self.tutorial_step == 2));
        let _ = self
            .ui
            .set_binding("tutorial_step_3", Value::Bool(self.tutorial_step == 3));
        let _ = self
            .ui
            .set_binding("tutorial_step_4", Value::Bool(self.tutorial_step == 4));
        let step_label = format!("{}/4", self.tutorial_step.clamp(1, 4));
        let _ = self
            .ui
            .set_binding("tutorial_step_label", Value::String(step_label));
        let tutorial_msg = match self.tutorial_step {
            1 => "右パネルで GlowPro の「強度」や「半径」を動かしてみましょう（操作で次へ）",
            2 => "下の「ノード」タブを押して DAG ノード結線を開きましょう",
            3 => "上部ツールバーの「色補正」を押して 3-Way ホイールを確認しましょう",
            4 => "右上の「書き出し」を押して QC 検査・書き出し画面へ進みましょう",
            _ => "",
        };
        let _ = self
            .ui
            .set_binding("tutorial_text", Value::String(tutorial_msg.to_owned()));
        let (sl, sct, sb, sr) = match self.tutorial_step {
            1 => (0.68, 1.0, 0.68, 1.0),
            2 => (0.68, 0.78, 1.0, 0.68),
            3 | 4 => (0.68, 1.0, 0.68, 0.68),
            _ => (1.0, 1.0, 1.0, 1.0),
        };
        let _ = self
            .ui
            .set_binding("spotlight_left_opacity", Value::Float(sl));
        let _ = self
            .ui
            .set_binding("spotlight_center_top_opacity", Value::Float(sct));
        let _ = self
            .ui
            .set_binding("spotlight_bottom_opacity", Value::Float(sb));
        let _ = self
            .ui
            .set_binding("spotlight_right_opacity", Value::Float(sr));
        let _ = self
            .ui
            .set_binding("effect_cat_all", Value::Bool(self.effect_category == "all"));
        let _ = self.ui.set_binding(
            "effect_cat_color",
            Value::Bool(self.effect_category == "color"),
        );
        let _ = self.ui.set_binding(
            "effect_cat_blur",
            Value::Bool(self.effect_category == "blur"),
        );
        let _ = self.ui.set_binding(
            "effect_cat_distort",
            Value::Bool(self.effect_category == "distort"),
        );
        let _ = self
            .ui
            .set_binding("effect_cat_key", Value::Bool(self.effect_category == "key"));
        let _ = self.ui.set_binding(
            "effect_cat_stylize",
            Value::Bool(self.effect_category == "stylize"),
        );
        let _ = self.ui.set_binding(
            "effect_cat_texture",
            Value::Bool(self.effect_category == "texture"),
        );
        let _ = self.ui.set_binding(
            "effect_cat_composite",
            Value::Bool(self.effect_category == "composite"),
        );
        let _ = self.ui.set_binding(
            "effect_cat_favorites",
            Value::Bool(self.effect_category == "favorites"),
        );
        if matches!(self.screen, Screen::Editor | Screen::Export) {
            self.sync_export_bindings()?;
        }
        if self.screen == Screen::Editor {
            self.ensure_composition_project_items();
            let visible_timeline_layers = self.sync_project_timeline_bindings()?;
            self.sync_scene_asset_bindings(visible_timeline_layers)?;

            self.sync_particle_layer_bindings()?;
            self.sync_graph_layer_bindings()?;
            self.sync_media_layer_bindings()?;
            self.sync_text_layer_bindings()?;

            self.sync_shape_bindings()?;
            self.sync_effect_bindings()?;
            self.sync_git_bindings()?;
        } else {
            self.sync_recent_projects_bindings()?;
        }
        Ok(())
    }
}
