mod catalog;
mod codegen;
mod graph;

pub use catalog::{
    Catalog, CatalogError, CatalogResolveError, FieldPort, ResolvedRustUnit, RustUnit,
    RustUnitVariant, ValuePort,
};
pub use codegen::generate_rust_body;
pub use graph::{
    AccessMode, CompiledDescription, CompiledFieldUse, CompiledNode, CompiledValueInput,
    FieldBinding, FieldUse, Graph, GraphError, Node, NodeId, RustCall, ValueConnection,
    ValueInput, ValueTransfer,
};

#[cfg(test)]
mod tests {
    use super::{
        AccessMode, Catalog, CatalogError, FieldBinding, FieldUse, Graph, Node, RustUnit,
        RustUnitVariant, ValueConnection,
    };

    fn catalog() -> Catalog {
        Catalog::try_new([
            RustUnit::new("initialize", "example::initialize").field(
                "masses",
                "PointMasses",
                "SpatialScale",
                "example::PointMasses",
                AccessMode::Initialize,
            ),
            RustUnit::new("advance", "example::advance").field(
                "masses",
                "PointMasses",
                "SpatialScale",
                "example::PointMasses",
                AccessMode::ReadWrite,
            ),
            RustUnit::new("scalar_source", "example::scalar").output("value", "f64"),
            RustUnit::new("scalar_sink", "example::sink").input("value", "f64"),
            RustUnit::new("scalar_transform", "example::transform")
                .input("input", "f64")
                .output("output", "f64"),
            RustUnit::new("two_field_init_a", "example::init_a")
                .field(
                    "field-a",
                    "A",
                    "SpatialScale",
                    "example::KeyA",
                    AccessMode::Initialize,
                )
                .field(
                    "field-b",
                    "B",
                    "SpatialScale",
                    "example::KeyB",
                    AccessMode::ReadWrite,
                ),
            RustUnit::new("two_field_init_b", "example::init_b")
                .field(
                    "field-b",
                    "B",
                    "SpatialScale",
                    "example::KeyB",
                    AccessMode::Initialize,
                )
                .field(
                    "field-a",
                    "A",
                    "SpatialScale",
                    "example::KeyA",
                    AccessMode::ReadWrite,
                ),
            RustUnit::new("vector_sink", "example::vector_sink").input("value", "Vec3"),
        ])
        .unwrap()
    }

    fn gravity_catalog() -> Catalog {
        Catalog::from_toml(include_str!("../../usf-poc/graphs/rust-units.toml")).unwrap()
    }

    #[test]
    fn gravity_catalog_names_authored_rust_adapters_not_gravity_operations() {
        let catalog = gravity_catalog();
        let paths: Vec<_> = catalog
            .units()
            .map(|unit| unit.rust_path.as_str())
            .collect();

        assert_eq!(
            paths,
            [
                "crate::definition::gravity::advance_point_masses",
                "crate::definition::gravity::initialize_point_masses",
                "crate::definition::gravity::take_initial_masses",
            ]
        );
    }

    #[test]
    fn checked_in_gravity_graph_loads_and_validates() {
        let graph: Graph = toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml"))
            .expect("checked-in gravity graph should parse");

        assert_eq!(graph.validate(&gravity_catalog()), Ok(()));
        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(graph.fields.len(), 1);
        assert_eq!(
            graph.ordered_rust_paths(&gravity_catalog()),
            Ok(vec![
                "crate::definition::gravity::take_initial_masses".to_owned(),
                "crate::definition::gravity::initialize_point_masses".to_owned(),
                "crate::definition::gravity::advance_point_masses".to_owned(),
            ])
        );
    }

    #[test]
    fn graph_calls_pass_the_bound_rust_field_key_to_each_adapter() {
        let graph: Graph = toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml"))
            .expect("checked-in gravity graph should parse");

        assert_eq!(
            graph.ordered_rust_calls(&gravity_catalog()),
            Ok(vec![
                super::graph::RustCall {
                    node: "initial-masses".into(),
                    path: "crate::definition::gravity::take_initial_masses".into(),
                    field_key_types: vec![],
                    inputs: vec![],
                    outputs: vec!["masses".into()],
                },
                super::graph::RustCall {
                    node: "initialize-masses".into(),
                    path: "crate::definition::gravity::initialize_point_masses".into(),
                    field_key_types: vec!["crate::gravity::PointMasses".into()],
                    inputs: vec![super::graph::ValueInput {
                        port: "masses".into(),
                        source_node: "initial-masses".into(),
                        source_port: "masses".into(),
                        transfer: super::ValueTransfer::Move,
                    }],
                    outputs: vec![],
                },
                super::graph::RustCall {
                    node: "advance-masses".into(),
                    path: "crate::definition::gravity::advance_point_masses".into(),
                    field_key_types: vec!["crate::gravity::PointMasses".into()],
                    inputs: vec![],
                    outputs: vec![],
                },
            ])
        );
    }

    #[test]
    fn compiled_description_tracks_ordered_calls_connections_and_field_uses() {
        let graph: Graph = toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml"))
            .expect("checked-in gravity graph should parse");
        let description = graph.compiled_description(&gravity_catalog()).unwrap();

        assert_eq!(
            description
                .calls
                .iter()
                .map(|call| (call.node.0.as_str(), call.path.as_str()))
                .collect::<Vec<_>>(),
            [
                (
                    "initial-masses",
                    "crate::definition::gravity::take_initial_masses"
                ),
                (
                    "initialize-masses",
                    "crate::definition::gravity::initialize_point_masses"
                ),
                (
                    "advance-masses",
                    "crate::definition::gravity::advance_point_masses"
                ),
            ]
        );
        assert_eq!(
            description
                .nodes
                .iter()
                .map(|node| (node.id.0.as_str(), node.unit.as_str(), node.variant.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("initial-masses", "take-initial-masses", Some("scene")),
                ("initialize-masses", "initialize-point-masses", None),
                ("advance-masses", "advance-point-masses", None),
            ]
        );
        assert_eq!(
            description.nodes[1].inputs,
            [super::graph::CompiledValueInput {
                port: "masses".into(),
                value_type: "Vec<PointMass>".into(),
                source_node: "initial-masses".into(),
                source_port: "masses".into(),
                transfer: super::ValueTransfer::Move,
            }]
        );
        assert_eq!(description.nodes[1].fields[0].binding_id, "point-masses");
        assert_eq!(description.nodes[1].fields[0].access, AccessMode::Initialize);
        assert_eq!(description.nodes[2].fields[0].access, AccessMode::ReadWrite);
        assert_eq!(
            description.nodes[1].callable,
            "crate::definition::gravity::initialize_point_masses"
        );
    }

    fn valid_graph() -> Graph {
        Graph {
            nodes: vec![
                Node::new("init", "initialize"),
                Node::new("tick", "advance"),
            ],
            values: vec![],
            fields: vec![FieldBinding {
                id: "bodies".into(),
                value_type: "PointMasses".into(),
                address_type: "SpatialScale".into(),
                rust_key_type: "example::PointMasses".into(),
                uses: vec![
                    FieldUse::new("init", "masses"),
                    FieldUse::new("tick", "masses"),
                ],
            }],
        }
    }

    #[test]
    fn address_typed_graph_round_trips_and_builds_adapter_calls() {
        let source = r#"
[[nodes]]
id = "init"
unit = "initialize"
[[nodes]]
id = "tick"
unit = "advance"
[[fields]]
id = "bodies"
value_type = "PointMasses"
address_type = "SpatialScale"
rust_key_type = "example::PointMasses"
[[fields.uses]]
node = "init"
port = "masses"
[[fields.uses]]
node = "tick"
port = "masses"
"#;
        let graph: Graph = toml::from_str(source).expect("address-typed graph should parse");
        let reloaded: Graph = toml::from_str(&toml::to_string(&graph).unwrap()).unwrap();
        let calls = reloaded.ordered_rust_calls(&catalog()).unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].path, "example::initialize");
        assert_eq!(calls[1].path, "example::advance");
        assert_eq!(calls[0].field_key_types, ["example::PointMasses"]);
    }

    #[test]
    fn rejects_a_field_binding_with_a_different_address_type() {
        let mut graph = valid_graph();
        graph.fields[0].address_type = "OtherAddress".into();
        assert!(graph.validate(&catalog()).unwrap_err().iter().any(|error| {
            matches!(error, super::GraphError::FieldTypeMismatch { .. })
        }));
    }

    #[test]
    fn accepts_initializer_and_tick_bound_to_the_same_persistent_field() {
        assert_eq!(valid_graph().validate(&catalog()), Ok(()));
    }

    #[test]
    fn graph_binding_selects_the_key_instead_of_the_editor_suggestion() {
        let mut graph = valid_graph();
        graph.fields[0].rust_key_type = "example::AlternatePointMasses".into();

        assert_eq!(graph.validate(&catalog()), Ok(()));
        assert!(graph
            .ordered_rust_calls(&catalog())
            .unwrap()
            .iter()
            .all(|call| call.field_key_types == ["example::AlternatePointMasses"]));
    }

    #[test]
    fn rejects_distinct_persistent_bindings_with_the_same_rust_field_key() {
        let mut graph = valid_graph();
        graph.nodes.push(Node::new("other-init", "initialize"));
        graph.fields.push(FieldBinding {
            id: "second-binding".into(),
            value_type: "PointMasses".into(),
            address_type: "SpatialScale".into(),
            rust_key_type: "example::PointMasses".into(),
            uses: vec![FieldUse::new("other-init", "masses")],
        });

        assert!(graph.validate(&catalog()).unwrap_err().iter().any(|error| {
            matches!(error, super::GraphError::DuplicateFieldKeyType(key) if key == "example::PointMasses")
        }));
    }

    #[test]
    fn rejects_field_ports_that_are_bound_more_than_once() {
        let mut graph = valid_graph();
        graph.fields[0].uses.push(FieldUse::new("tick", "masses"));

        assert!(graph
            .validate(&catalog())
            .unwrap_err()
            .iter()
            .any(|error| { matches!(error, super::GraphError::DuplicateFieldUse { .. }) }));
    }

    #[test]
    fn rejects_declared_field_ports_without_a_persistent_binding() {
        let mut graph = valid_graph();
        graph.fields[0].uses.pop();

        assert!(graph
            .validate(&catalog())
            .unwrap_err()
            .iter()
            .any(|error| { matches!(error, super::GraphError::UnboundFieldPort { .. }) }));
    }

    #[test]
    fn rejects_a_value_edge_whose_declared_types_do_not_match() {
        let mut graph = valid_graph();
        graph.nodes.extend([
            Node::new("source", "scalar_source"),
            Node::new("sink", "vector_sink"),
        ]);
        graph
            .values
            .push(ValueConnection::new("source", "value", "sink", "value"));

        assert!(graph
            .validate(&catalog())
            .unwrap_err()
            .iter()
            .any(|error| { error.to_string().contains("type mismatch") }));
    }

    #[test]
    fn rejects_a_required_value_input_without_a_connection() {
        let graph = Graph {
            nodes: vec![Node::new("sink", "scalar_sink")],
            ..Graph::default()
        };

        assert!(graph.validate(&catalog()).unwrap_err().iter().any(|error| {
            matches!(error, super::GraphError::UnboundValueInput { node, port } if node.0 == "sink" && port == "value")
        }));
    }

    #[test]
    fn rejects_multiple_value_connections_to_one_input() {
        let graph = Graph {
            nodes: vec![
                Node::new("source", "scalar_source"),
                Node::new("sink", "scalar_sink"),
            ],
            values: vec![
                ValueConnection::new("source", "value", "sink", "value"),
                ValueConnection::new("source", "value", "sink", "value"),
            ],
            ..Graph::default()
        };

        assert!(graph.validate(&catalog()).unwrap_err().iter().any(|error| {
            matches!(error, super::GraphError::DuplicateValueInput { node, port } if node.0 == "sink" && port == "value")
        }));
    }

    #[test]
    fn rejects_cycles_in_rust_value_flow() {
        let graph = Graph {
            nodes: vec![
                Node::new("first", "scalar_transform"),
                Node::new("second", "scalar_transform"),
            ],
            values: vec![
                ValueConnection::new("first", "output", "second", "input"),
                ValueConnection::new("second", "output", "first", "input"),
            ],
            ..Graph::default()
        };

        assert!(graph
            .validate(&catalog())
            .unwrap_err()
            .iter()
            .any(|error| matches!(error, super::GraphError::CompositionCycle)));
    }

    #[test]
    fn rejects_a_cycle_created_by_field_initialization_dependencies() {
        let graph = Graph {
            nodes: vec![
                Node::new("init-a-read-b", "two_field_init_a"),
                Node::new("init-b-read-a", "two_field_init_b"),
            ],
            fields: vec![
                FieldBinding {
                    id: "field-a-binding".into(),
                    value_type: "A".into(),
                    address_type: "SpatialScale".into(),
                    rust_key_type: "example::KeyA".into(),
                    uses: vec![
                        FieldUse::new("init-a-read-b", "field-a"),
                        FieldUse::new("init-b-read-a", "field-a"),
                    ],
                },
                FieldBinding {
                    id: "field-b-binding".into(),
                    value_type: "B".into(),
                    address_type: "SpatialScale".into(),
                    rust_key_type: "example::KeyB".into(),
                    uses: vec![
                        FieldUse::new("init-b-read-a", "field-b"),
                        FieldUse::new("init-a-read-b", "field-b"),
                    ],
                },
            ],
            ..Graph::default()
        };

        assert!(graph
            .validate(&catalog())
            .unwrap_err()
            .iter()
            .any(|error| matches!(error, super::GraphError::CompositionCycle)));
    }

    #[test]
    fn orders_calls_after_value_sources_and_field_initializers() {
        let graph = Graph {
            nodes: vec![
                Node::new("tick", "advance"),
                Node::new("init", "initialize"),
                Node::new("sink", "scalar_sink"),
                Node::new("source", "scalar_source"),
            ],
            values: vec![ValueConnection::new("source", "value", "sink", "value")],
            fields: valid_graph().fields,
        };

        assert_eq!(
            graph.ordered_rust_paths(&catalog()),
            Ok(vec![
                "example::initialize".into(),
                "example::advance".into(),
                "example::scalar".into(),
                "example::sink".into(),
            ])
        );
    }

    #[test]
    fn generated_rust_wires_values_in_declared_port_order() {
        let calls = vec![
            super::RustCall {
                node: "source".into(),
                path: "example::source".into(),
                field_key_types: vec![],
                inputs: vec![],
                outputs: vec!["left".into(), "right".into()],
            },
            super::RustCall {
                node: "sink".into(),
                path: "example::sink".into(),
                field_key_types: vec!["example::Key".into()],
                inputs: vec![
                    super::ValueInput {
                        port: "first".into(),
                        source_node: "source".into(),
                        source_port: "right".into(),
                        transfer: super::ValueTransfer::Move,
                    },
                    super::ValueInput {
                        port: "second".into(),
                        source_node: "source".into(),
                        source_port: "left".into(),
                        transfer: super::ValueTransfer::Clone,
                    },
                ],
                outputs: vec![],
            },
            super::RustCall {
                node: "other-sink".into(),
                path: "example::other_sink".into(),
                field_key_types: vec![],
                inputs: vec![super::ValueInput {
                    port: "input".into(),
                    source_node: "source".into(),
                    source_port: "left".into(),
                    transfer: super::ValueTransfer::Clone,
                }],
                outputs: vec![],
            },
        ];

        assert_eq!(
            super::generate_rust_body(&calls),
            "    let (_node_0_output_0, _node_0_output_1) = example::source(context);\n    let () = example::sink::<example::Key>(context, _node_0_output_1, _node_0_output_0.clone());\n    let () = example::other_sink(context, _node_0_output_0.clone());\n"
        );
    }

    #[test]
    fn rejects_mixed_move_clone_fan_out_with_move_consumer_first() {
        let mut graph = valid_graph();
        graph.nodes.extend([
            Node::new("source", "scalar_source"),
            Node::new("move_sink", "scalar_sink"),
            Node::new("clone_sink", "scalar_sink"),
        ]);
        graph.values.extend([
            ValueConnection::new("source", "value", "move_sink", "value"),
            ValueConnection::new("source", "value", "clone_sink", "value").cloned(),
        ]);

        let errors = graph.validate(&catalog()).unwrap_err();
        assert!(errors.iter().any(|error| matches!(
            error,
            super::GraphError::ReusedMovedOutput { node, port }
                if node == &super::NodeId::from("source") && port == "value"
        )));
    }

    #[test]
    fn rejects_mixed_move_clone_fan_out_with_clone_consumer_first() {
        let graph = Graph {
            nodes: vec![
                Node::new("source", "scalar_source"),
                Node::new("clone_sink", "scalar_sink"),
                Node::new("move_sink", "scalar_sink"),
            ],
            values: vec![
                ValueConnection::new("source", "value", "clone_sink", "value").cloned(),
                ValueConnection::new("source", "value", "move_sink", "value"),
            ],
            ..Graph::default()
        };

        let errors = graph.validate(&catalog()).unwrap_err();
        assert!(errors.iter().any(|error| matches!(
            error,
            super::GraphError::ReusedMovedOutput { node, port }
                if node == &super::NodeId::from("source") && port == "value"
        )));
    }

    #[test]
    fn accepts_clone_only_fan_out_and_generates_a_clone_for_each_consumer() {
        let graph = Graph {
            nodes: vec![
                Node::new("source", "scalar_source"),
                Node::new("sink_a", "scalar_sink"),
                Node::new("sink_b", "scalar_sink"),
            ],
            values: vec![
                ValueConnection::new("source", "value", "sink_a", "value").cloned(),
                ValueConnection::new("source", "value", "sink_b", "value").cloned(),
            ],
            ..Graph::default()
        };

        assert_eq!(graph.validate(&catalog()), Ok(()));
        let calls = graph.ordered_rust_calls(&catalog()).unwrap();
        assert_eq!(
            super::generate_rust_body(&calls),
            "    let _node_0_output_0 = example::scalar(context);\n    let () = example::sink(context, _node_0_output_0.clone());\n    let () = example::sink(context, _node_0_output_0.clone());\n"
        );
    }

    #[test]
    fn rejects_moving_one_output_into_multiple_inputs() {
        let mut graph = valid_graph();
        graph.nodes.extend([
            Node::new("source", "scalar_source"),
            Node::new("sink_a", "scalar_sink"),
            Node::new("sink_b", "scalar_sink"),
        ]);
        graph.values.extend([
            ValueConnection::new("source", "value", "sink_a", "value"),
            ValueConnection::new("source", "value", "sink_b", "value"),
        ]);

        assert!(graph
            .validate(&catalog())
            .unwrap_err()
            .iter()
            .any(|error| { matches!(error, super::GraphError::ReusedMovedOutput { .. }) }));
    }

    #[test]
    fn configured_rust_unit_resolves_a_different_typed_socket_schema() {
        let catalog = Catalog::try_new([RustUnit::new("transform", "example::default")
            .default_variant("scalar")
            .variant(
                RustUnitVariant::new("scalar", "example::scalar")
                    .input("value", "f64")
                    .output("result", "f64"),
            )
            .variant(
                RustUnitVariant::new("vector", "example::vector")
                    .input("value", "Vec3")
                    .input("weight", "f64")
                    .output("result", "Vec3")
                    .output("magnitude", "f64"),
            )])
        .unwrap();

        let resolved = catalog.resolve("transform", Some("vector")).unwrap();

        assert_eq!(resolved.rust_path, "example::vector");
        assert_eq!(resolved.inputs[0].value_type, "Vec3");
        assert_eq!(resolved.inputs[1].id, "weight");
        assert_eq!(resolved.outputs[0].value_type, "Vec3");
        assert_eq!(resolved.outputs[1].id, "magnitude");
    }

    #[test]
    fn configured_node_selects_its_rust_adapter_and_output_contract() {
        let graph = Graph {
            nodes: vec![Node::new("provided", "take-initial-masses").with_variant("provided")],
            ..Graph::default()
        };

        let errors = graph.validate(&gravity_catalog()).unwrap_err();
        assert!(errors.iter().any(|error| matches!(
            error,
            super::GraphError::UnboundValueInput { node, port }
                if node.0 == "provided" && port == "masses"
        )));
        assert!(graph.ordered_rust_calls(&gravity_catalog()).is_err());

        let connected = Graph {
            nodes: vec![
                Node::new("source", "take-initial-masses"),
                Node::new("provided", "take-initial-masses").with_variant("provided"),
            ],
            values: vec![ValueConnection::new(
                "source", "masses", "provided", "masses",
            )],
            ..Graph::default()
        };
        let calls = connected.ordered_rust_calls(&gravity_catalog()).unwrap();
        assert_eq!(
            calls[1].path,
            "crate::definition::gravity::use_provided_masses"
        );
        assert_eq!(calls[1].outputs, ["masses", "count"]);
    }

    #[test]
    fn changing_a_signature_makes_old_connections_invalid_without_erasing_them() {
        let catalog = Catalog::try_new([
            RustUnit::new("source", "example::source")
                .default_variant("old")
                .variant(RustUnitVariant::new("old", "example::old").output("value", "f64"))
                .variant(RustUnitVariant::new("new", "example::new").output("replacement", "f64")),
            RustUnit::new("sink", "example::sink").input("value", "f64"),
        ])
        .unwrap();
        let mut graph = Graph {
            nodes: vec![
                Node::new("source", "source").with_variant("old"),
                Node::new("sink", "sink"),
            ],
            values: vec![ValueConnection::new("source", "value", "sink", "value")],
            ..Graph::default()
        };
        graph.nodes[0].variant = Some("new".into());

        let errors = graph.validate(&catalog).unwrap_err();
        assert!(graph
            .values
            .iter()
            .any(|edge| { edge.from_node.0 == "source" && edge.to_node.0 == "sink" }));
        assert!(errors.iter().any(|error| matches!(
            error,
            super::GraphError::UnknownValuePort { node, port }
                if node.0 == "source" && port == "value"
        )));
    }

    #[test]
    fn graph_rejects_an_unknown_configured_rust_unit_variant() {
        let catalog = Catalog::try_new([RustUnit::new("transform", "example::default")
            .default_variant("scalar")
            .variant(RustUnitVariant::new("scalar", "example::scalar").output("result", "f64"))])
        .unwrap();
        let mut node = Node::new("transform", "transform");
        node.variant = Some("missing".into());
        let graph = Graph {
            nodes: vec![node],
            ..Graph::default()
        };

        assert!(graph
            .validate(&catalog)
            .unwrap_err()
            .iter()
            .any(|error| { matches!(error, super::GraphError::UnknownNodeVariant { .. }) }));
    }

    #[test]
    fn rejects_unknown_units_and_duplicate_node_ids() {
        let mut graph = valid_graph();
        graph.nodes.push(Node::new("init", "unknown-unit"));
        let errors = graph.validate(&catalog()).unwrap_err();

        assert!(errors
            .iter()
            .any(|error| error.to_string().contains("duplicate node id")));
        assert!(errors
            .iter()
            .any(|error| error.to_string().contains("unknown Rust unit")));
    }

    #[test]
    fn unknown_connection_endpoint_does_not_add_a_cycle_error() {
        let graph = Graph {
            nodes: vec![Node::new("source", "scalar_source")],
            values: vec![ValueConnection::new("source", "value", "missing", "value")],
            ..Graph::default()
        };

        let errors = graph.validate(&catalog()).unwrap_err();
        assert!(errors
            .iter()
            .any(|error| matches!(error, super::GraphError::UnknownNode { .. })));
        assert!(!errors
            .iter()
            .any(|error| matches!(error, super::GraphError::CompositionCycle)));
    }

    #[test]
    fn rejects_a_persistent_field_without_exactly_one_initializer() {
        let mut graph = valid_graph();
        graph.fields[0].uses.remove(0);

        assert!(graph
            .validate(&catalog())
            .unwrap_err()
            .iter()
            .any(|error| { error.to_string().contains("exactly one initializer") }));
    }

    #[test]
    fn rejects_a_persistent_field_with_multiple_initializers() {
        let mut graph = valid_graph();
        graph.nodes.push(Node::new("init_again", "initialize"));
        graph.fields[0]
            .uses
            .push(FieldUse::new("init_again", "masses"));

        assert!(graph.validate(&catalog()).unwrap_err().iter().any(|error| {
            error
                .to_string()
                .contains("exactly one initializer, found 2")
        }));
    }

    #[test]
    fn rejects_catalog_unit_id_collisions_instead_of_overwriting_them() {
        let error = Catalog::try_new([
            RustUnit::new("same", "crate::first"),
            RustUnit::new("same", "crate::second"),
        ])
        .unwrap_err();

        assert_eq!(error, CatalogError::DuplicateUnitId("same".into()));
    }

    #[test]
    fn serializes_and_loads_the_editable_graph_artifact() {
        let source = toml::to_string(&valid_graph()).unwrap();
        let loaded: Graph = toml::from_str(&source).unwrap();

        assert_eq!(loaded, valid_graph());
    }
}
