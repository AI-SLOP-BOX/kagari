//! Serializable snapshot of a composition's node graph, bypasses, groups, and viewer assignments.

use crate::core::color_wheel_gpu::ColorWheelGradeParams;
use crate::core::compositor_node_graph::{
    CompositorNodeGraph, GraphEdge, GraphNode, NodeId, NodeKind,
};
use crate::core::pro_keyer::ProKeyerParams;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum NodeKindDoc {
    MediaIn,
    ColorWheelGrade(ColorWheelGradeParams),
    Transform2D {
        translate: [f32; 2],
        scale: [f32; 2],
        rotate_deg: f32,
    },
    GaussianBlur {
        radius: f32,
    },
    DeepMerge {
        z_epsilon: f32,
    },
    DeepHoldout,
    OverMerge,
    ProKeyer(ProKeyerParams),
    OpenFx {
        plugin_name: String,
        frame: f64,
    },
    Frei0r {
        plugin_name: String,
        binary_path: String,
        time_sec: f64,
    },
    MediaOut,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphNodeDoc {
    pub id: NodeId,
    pub label: String,
    pub node: NodeKindDoc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdgeDoc {
    pub from: NodeId,
    pub to: NodeId,
    pub to_slot: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CompositionNodeGraphDoc {
    #[serde(default)]
    pub nodes: Vec<GraphNodeDoc>,
    #[serde(default)]
    pub edges: Vec<GraphEdgeDoc>,
    #[serde(default)]
    pub bypassed_ids: Vec<NodeId>,
    #[serde(default)]
    pub groups: Vec<(String, Vec<NodeId>)>,
    #[serde(default)]
    pub viewer_1: Option<NodeId>,
    #[serde(default)]
    pub viewer_2: Option<NodeId>,
    #[serde(default)]
    pub live_preview: bool,
}

impl CompositionNodeGraphDoc {
    pub fn from_runtime(
        graph: &CompositorNodeGraph,
        bypassed_ids: &[NodeId],
        groups: &[(String, Vec<NodeId>)],
        viewer_1: Option<NodeId>,
        viewer_2: Option<NodeId>,
        live_preview: bool,
    ) -> Self {
        let mut nodes: Vec<GraphNodeDoc> = graph
            .nodes
            .values()
            .map(|n| {
                let kind = match &n.kind {
                    NodeKind::MediaIn => NodeKindDoc::MediaIn,
                    NodeKind::ColorWheelGrade(p) => NodeKindDoc::ColorWheelGrade(*p),
                    NodeKind::Transform2D {
                        translate,
                        scale,
                        rotate_deg,
                    } => NodeKindDoc::Transform2D {
                        translate: *translate,
                        scale: *scale,
                        rotate_deg: *rotate_deg,
                    },
                    NodeKind::GaussianBlur { radius } => {
                        NodeKindDoc::GaussianBlur { radius: *radius }
                    }
                    NodeKind::DeepMerge { z_epsilon } => NodeKindDoc::DeepMerge {
                        z_epsilon: *z_epsilon,
                    },
                    NodeKind::DeepHoldout => NodeKindDoc::DeepHoldout,
                    NodeKind::OverMerge => NodeKindDoc::OverMerge,
                    NodeKind::ProKeyer(p) => NodeKindDoc::ProKeyer(*p),
                    NodeKind::OpenFx { plugin_name, frame } => NodeKindDoc::OpenFx {
                        plugin_name: plugin_name.clone(),
                        frame: *frame,
                    },
                    NodeKind::Frei0r {
                        plugin_name,
                        binary_path,
                        time_sec,
                    } => NodeKindDoc::Frei0r {
                        plugin_name: plugin_name.clone(),
                        binary_path: binary_path.clone(),
                        time_sec: *time_sec,
                    },
                    NodeKind::MediaOut => NodeKindDoc::MediaOut,
                    #[cfg(feature = "wgpu")]
                    NodeKind::SapphireOptical(_) | NodeKind::SaberBeam { .. } => {
                        NodeKindDoc::OverMerge
                    }
                };
                GraphNodeDoc {
                    id: n.id,
                    label: n.label.clone(),
                    node: kind,
                }
            })
            .collect();
        nodes.sort_by_key(|n| n.id);
        let edges = graph
            .edges
            .iter()
            .map(|e| GraphEdgeDoc {
                from: e.from,
                to: e.to,
                to_slot: e.to_slot,
            })
            .collect();
        Self {
            nodes,
            edges,
            bypassed_ids: bypassed_ids.to_vec(),
            groups: groups.to_vec(),
            viewer_1,
            viewer_2,
            live_preview,
        }
    }

    pub fn to_graph(&self) -> CompositorNodeGraph {
        let mut graph = CompositorNodeGraph::default();
        for n in &self.nodes {
            let kind = match &n.node {
                NodeKindDoc::MediaIn => NodeKind::MediaIn,
                NodeKindDoc::ColorWheelGrade(p) => NodeKind::ColorWheelGrade(*p),
                NodeKindDoc::Transform2D {
                    translate,
                    scale,
                    rotate_deg,
                } => NodeKind::Transform2D {
                    translate: *translate,
                    scale: *scale,
                    rotate_deg: *rotate_deg,
                },
                NodeKindDoc::GaussianBlur { radius } => NodeKind::GaussianBlur { radius: *radius },
                NodeKindDoc::DeepMerge { z_epsilon } => NodeKind::DeepMerge {
                    z_epsilon: *z_epsilon,
                },
                NodeKindDoc::DeepHoldout => NodeKind::DeepHoldout,
                NodeKindDoc::OverMerge => NodeKind::OverMerge,
                NodeKindDoc::ProKeyer(p) => NodeKind::ProKeyer(*p),
                NodeKindDoc::OpenFx { plugin_name, frame } => NodeKind::OpenFx {
                    plugin_name: plugin_name.clone(),
                    frame: *frame,
                },
                NodeKindDoc::Frei0r {
                    plugin_name,
                    binary_path,
                    time_sec,
                } => NodeKind::Frei0r {
                    plugin_name: plugin_name.clone(),
                    binary_path: binary_path.clone(),
                    time_sec: *time_sec,
                },
                NodeKindDoc::MediaOut => NodeKind::MediaOut,
            };
            graph.nodes.insert(
                n.id,
                GraphNode {
                    id: n.id,
                    label: n.label.clone(),
                    kind,
                },
            );
        }
        graph.edges = self
            .edges
            .iter()
            .map(|e| GraphEdge {
                from: e.from,
                to: e.to,
                to_slot: e.to_slot,
            })
            .collect();
        graph
    }

    /// Returns `true` when at least one non-bypassed intermediate node would
    /// modify pixels (skipping empty graphs or default no-op ColorWheel nodes).
    pub fn has_active_processing(&self) -> bool {
        self.nodes.iter().any(|n| {
            if self.bypassed_ids.contains(&n.id) {
                return false;
            }
            match &n.node {
                NodeKindDoc::MediaIn | NodeKindDoc::MediaOut => false,
                NodeKindDoc::ColorWheelGrade(p) => *p != ColorWheelGradeParams::default(),
                _ => true,
            }
        })
    }

    /// Evaluates this node graph over an RGBA8 frame targeting `MediaOut` (999).
    pub fn evaluate_rgba8(
        &self,
        w: u32,
        h: u32,
        rgba8: Vec<u8>,
        fps: u32,
        pixel_aspect: f32,
    ) -> Vec<u8> {
        self.evaluate_rgba8_for_output(w, h, rgba8, fps, pixel_aspect, 999)
    }

    /// Evaluates this node graph over an RGBA8 frame targeting `output_id`.
    pub fn evaluate_rgba8_for_output(
        &self,
        w: u32,
        h: u32,
        rgba8: Vec<u8>,
        fps: u32,
        pixel_aspect: f32,
        output_id: u64,
    ) -> Vec<u8> {
        if w == 0
            || h == 0
            || rgba8.len() != (w as usize).saturating_mul(h as usize).saturating_mul(4)
        {
            return rgba8;
        }
        if output_id == 999 && !self.has_active_processing() {
            return rgba8;
        }
        let mut graph = self.to_graph();
        graph.fps.set(fps.max(1));
        graph.pixel_aspect.set(pixel_aspect.clamp(0.1, 10.0));
        for id in &self.bypassed_ids {
            if let Some(node) = graph.nodes.get_mut(id) {
                if !matches!(node.kind, NodeKind::MediaIn | NodeKind::MediaOut) {
                    node.kind = NodeKind::OverMerge;
                }
            }
        }
        let target_id = if graph.nodes.contains_key(&output_id) {
            output_id
        } else {
            999
        };
        let rgba_f32: Vec<f32> = rgba8.iter().map(|&b| f32::from(b) / 255.0).collect();
        let mut inputs = std::collections::HashMap::new();
        if let Ok(fb) =
            crate::core::compositor_node_graph::FrameBufferF32::new(w, h, rgba_f32, None)
        {
            inputs.insert(1u64, fb);
        }
        #[cfg(feature = "wgpu")]
        let res = graph.evaluate(&inputs, target_id, None);
        #[cfg(not(feature = "wgpu"))]
        let res = graph.evaluate(&inputs, target_id);
        match res {
            Ok(out) => out
                .rgba
                .into_iter()
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                .collect(),
            Err(_) => rgba8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_graph_doc_json_roundtrip_preserves_nodes_bypasses_and_groups() {
        let mut graph = CompositorNodeGraph::default();
        graph.add_node(1, "MediaIn", NodeKind::MediaIn);
        graph.add_node(2, "Blur", NodeKind::GaussianBlur { radius: 12.5 });
        graph.add_node(999, "MediaOut", NodeKind::MediaOut);
        let _ = graph.connect(1, 2, 0);
        let _ = graph.connect(2, 999, 0);

        let doc = CompositionNodeGraphDoc::from_runtime(
            &graph,
            &[2],
            &[("Grade Group".to_owned(), vec![1, 2])],
            Some(1),
            Some(999),
            true,
        );
        let json = serde_json::to_string(&doc).unwrap();
        let restored: CompositionNodeGraphDoc = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, doc);
        let g2 = restored.to_graph();
        assert_eq!(g2.nodes.len(), 3);
        assert_eq!(g2.edges.len(), 2);
    }

    #[test]
    fn evaluate_rgba8_applies_blur_and_respects_bypass() {
        let mut graph = CompositorNodeGraph::default();
        graph.add_node(1, "MediaIn", NodeKind::MediaIn);
        graph.add_node(2, "Blur", NodeKind::GaussianBlur { radius: 3.0 });
        graph.add_node(999, "MediaOut", NodeKind::MediaOut);
        let _ = graph.connect(1, 2, 0);
        let _ = graph.connect(2, 999, 0);

        let mut pixels = vec![0u8; 8 * 8 * 4];
        let center = (4 * 8 + 4) * 4;
        pixels[center] = 255;
        pixels[center + 3] = 255;

        let active_doc = CompositionNodeGraphDoc::from_runtime(&graph, &[], &[], None, None, false);
        assert!(active_doc.has_active_processing());
        let blurred = active_doc.evaluate_rgba8(8, 8, pixels.clone(), 30, 1.0);
        assert_ne!(blurred, pixels);

        let bypassed_doc =
            CompositionNodeGraphDoc::from_runtime(&graph, &[2], &[], None, None, false);
        assert!(!bypassed_doc.has_active_processing());
        let passthrough = bypassed_doc.evaluate_rgba8(8, 8, pixels.clone(), 30, 1.0);
        assert_eq!(passthrough, pixels);
    }
}
