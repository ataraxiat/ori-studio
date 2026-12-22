use oristudio_fold::{ImportKind, ImportSpace};
use oristudio_sequence::fold_input::{AssignmentCounts, FoldReadError, read_fold};

mod support;

fn square(assignments: &[&str], extra_edges: &[[usize; 2]]) -> String {
    let mut edges = vec![[0, 1], [1, 2], [2, 3], [3, 0]];
    edges.extend_from_slice(extra_edges);
    let letters: Vec<&str> = ["B", "B", "B", "B"]
        .into_iter()
        .chain(assignments.iter().copied())
        .collect();
    serde_json::json!({
        "vertices_coords": [[0, 0], [1, 0], [1, 1], [0, 1]],
        "edges_vertices": edges,
        "edges_assignment": letters,
    })
    .to_string()
}

#[test]
fn each_letter_gets_its_meaning_and_is_counted() {
    let text = square(
        &["M", "V", "F", "C", "J"],
        &[[0, 2], [1, 3], [0, 2], [1, 3], [0, 2]],
    );
    let pattern = read_fold(&text).expect("a readable pattern");
    assert_eq!(
        pattern.counts,
        AssignmentCounts {
            border: 4,
            mountain: 1,
            valley: 1,
            flat: 1,
            cut: 1,
            join: 1,
            unassigned: 0,
        }
    );
    assert_eq!(pattern.counts.edges(), 9);
    assert_eq!(pattern.counts.folded(), 2);
    assert_eq!(pattern.counts.auxiliary(), 3);
    assert_eq!(pattern.input.space, ImportSpace::Sheet);
    let kinds: Vec<ImportKind> = pattern.input.segments.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        vec![
            ImportKind::Border,
            ImportKind::Border,
            ImportKind::Border,
            ImportKind::Border,
            ImportKind::Mountain,
            ImportKind::Valley,
            ImportKind::Aux,
            ImportKind::Aux,
            ImportKind::Aux,
        ]
    );
}

#[test]
fn an_unassigned_crease_is_a_typed_refusal_with_the_counts() {
    let text = square(&["M", "U", "U"], &[[0, 2], [1, 3], [0, 2]]);
    let error = read_fold(&text).expect_err("U must be refused");
    assert_eq!(error.code(), "fold_unassigned_crease");
    let counts = error.counts().expect("a refusal that carries the counts");
    assert_eq!((counts.mountain, counts.unassigned), (1, 2));
    assert!(matches!(error, FoldReadError::Unassigned { .. }));
}

#[test]
fn a_letter_that_is_not_fold_is_refused_by_edge() {
    let text = square(&["X"], &[[0, 2]]);
    assert_eq!(
        read_fold(&text),
        Err(FoldReadError::UnknownAssignment {
            edge: 4,
            found: "X".to_string()
        })
    );
}

#[test]
fn a_malformed_file_names_the_field() {
    assert_eq!(read_fold("[]").unwrap_err().code(), "fold_missing_field");
    assert_eq!(read_fold("nope").unwrap_err().code(), "fold_not_json");
    let missing_vertex = serde_json::json!({
        "vertices_coords": [[0, 0], [1, 0]],
        "edges_vertices": [[0, 5]],
        "edges_assignment": ["B"],
    })
    .to_string();
    assert_eq!(
        read_fold(&missing_vertex).unwrap_err().code(),
        "fold_malformed"
    );
    let short = serde_json::json!({
        "vertices_coords": [[0, 0], [1, 0]],
        "edges_vertices": [[0, 1]],
        "edges_assignment": [],
    })
    .to_string();
    assert_eq!(read_fold(&short).unwrap_err().code(), "fold_malformed");
}

#[test]
fn the_hash_follows_the_pattern_and_not_the_file() {
    let a = read_fold(&square(&["M"], &[[0, 2]])).expect("read");
    let with_title = {
        let mut value: serde_json::Value =
            serde_json::from_str(&square(&["M"], &[[0, 2]])).expect("json");
        value["file_title"] = "a different title".into();
        value.to_string()
    };
    let b = read_fold(&with_title).expect("read");
    let c = read_fold(&square(&["V"], &[[0, 2]])).expect("read");
    assert_eq!(a.hash, b.hash);
    assert_ne!(a.hash, c.hash);
}

#[test]
fn the_committed_kabuto_reads_with_its_letters() {
    let pattern = read_fold(&support::kabuto_fixture()).expect("kabuto");
    let c = pattern.counts;
    assert_eq!((c.border, c.mountain, c.valley), (16, 11, 9));
    assert_eq!(c.folded(), 20);
}
