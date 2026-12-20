mod catalog;
mod graph;

pub use catalog::{Catalog, CatalogError, FieldPort, RustUnit, ValuePort};
pub use graph::{
    AccessMode, FieldBinding, FieldUse, Graph, GraphError, Node, NodeId, ValueConnection,
};

#[cfg(test)]
mod tests {
    use super::{
        AccessMode, Catalog, CatalogError, FieldBinding, FieldUse, Graph, Node, RustUnit,
        ValueConnection,
    };

    fn catalog() -> Catalog {
        Catalog::try_new([
            RustUnit::new("initialize", "example::initialize").field(
                "masses",
                "PointMasses",
                "PerScale",
                "example::PointMasses",
                AccessMode::Initialize,
            ),
            RustUnit::new("advance", "example::advance").field(
                "masses",
                "PointMasses",
                "PerScale",
                "example::PointMasses",
                AccessMode::ReadWrite,
            ),
            RustUnit::new("scalar_source", "example::scalar").output("value", "f64"),
            RustUnit::new("scalar_sink", "example::sink").input("value", "f64"),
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
            ]
        );
    }

    #[test]
    fn checked_in_gravity_graph_loads_and_validates() {
        let graph: Graph = toml::from_str(include_str!("../../usf-poc/graphs/gravity.toml"))
            .expect("checked-in gravity graph should parse");

        assert_eq!(graph.validate(&gravity_catalog()), Ok(()));
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.fields.len(), 1);
        assert_eq!(
            graph.ordered_rust_paths(&gravity_catalog()),
            Ok(vec![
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
                    path: "crate::definition::gravity::initialize_point_masses".into(),
                    field_key_types: vec!["crate::gravity::PointMasses".into()],
                },
                super::graph::RustCall {
                    path: "crate::definition::gravity::advance_point_masses".into(),
                    field_key_types: vec!["crate::gravity::PointMasses".into()],
                },
            ])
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
                domain: "PerScale".into(),
                rust_key_type: "example::PointMasses".into(),
                uses: vec![
                    FieldUse::new("init", "masses"),
                    FieldUse::new("tick", "masses"),
                ],
            }],
        }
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
            domain: "PerScale".into(),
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
