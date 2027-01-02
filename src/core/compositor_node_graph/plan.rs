use super::{FrameBufferF32, GraphEdge, HashMap, NodeId};

/// Count uses only within the requested output's ancestors. Topological
/// validation still covers the entire document before this plan is built.
pub(super) struct Plan<'a> {
    incoming: HashMap<NodeId, Vec<&'a GraphEdge>>,
    uses: HashMap<NodeId, usize>,
}

impl<'a> Plan<'a> {
    pub(super) fn new(edges: &'a [GraphEdge], output: NodeId, order: &[NodeId]) -> Self {
        let mut incoming: HashMap<NodeId, Vec<&GraphEdge>> = HashMap::new();
        for edge in edges {
            incoming.entry(edge.to).or_default().push(edge);
        }
        let mut uses = HashMap::from([(output, 1)]);
        for id in order.iter().rev() {
            if uses.contains_key(id) {
                for edge in incoming.get(id).into_iter().flatten() {
                    *uses.entry(edge.from).or_default() += 1;
                }
            }
        }
        Self { incoming, uses }
    }

    pub(super) fn needed(&self, id: NodeId) -> bool {
        self.uses.contains_key(&id)
    }

    pub(super) fn inputs(&self, id: NodeId) -> impl Iterator<Item = &GraphEdge> {
        self.incoming.get(&id).into_iter().flatten().copied()
    }

    pub(super) fn release(&mut self, id: NodeId, results: &mut HashMap<NodeId, FrameBufferF32>) {
        for edge in self.incoming.get(&id).into_iter().flatten() {
            if let Some(count) = self.uses.get_mut(&edge.from) {
                *count -= 1;
                if *count == 0 {
                    results.remove(&edge.from);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CompositorNodeGraph, NodeKind};
    use super::*;

    #[test]
    fn disconnected_missing_input_does_not_break_selected_viewer() {
        let mut graph = CompositorNodeGraph::new();
        graph.add_node(1, "Input", NodeKind::MediaIn);
        graph.add_node(2, "Selected", NodeKind::MediaOut);
        graph.add_node(3, "Unconnected", NodeKind::MediaIn);
        graph.connect(1, 2, 0).unwrap();
        let pixels = vec![0.25, 0.5, 0.75, 1.0];
        let inputs = HashMap::from([(1, FrameBufferF32::new(1, 1, pixels.clone(), None).unwrap())]);
        let eval = |id| {
            graph.evaluate(
                &inputs,
                id,
                #[cfg(feature = "wgpu")]
                None,
            )
        };
        assert_eq!(eval(2).unwrap().rgba, pixels);
        assert!(eval(3).is_err());
    }

    #[test]
    fn shared_input_lives_until_last_consumer_even_with_repeated_slots() {
        let edges = [
            (1, 2, 0),
            (1, 3, 0),
            (1, 3, 1),
            (2, 4, 0),
            (3, 4, 1),
            (1, 5, 0),
        ]
        .map(|(from, to, to_slot)| GraphEdge { from, to, to_slot });
        let mut plan = Plan::new(&edges, 4, &[1, 2, 3, 4, 5]);
        assert!(!plan.needed(5));
        let mut frames =
            HashMap::from([(1, FrameBufferF32::new(1, 1, vec![1.; 4], None).unwrap())]);
        plan.release(2, &mut frames);
        assert!(frames.contains_key(&1));
        plan.release(3, &mut frames);
        assert!(frames.is_empty());
    }
}
