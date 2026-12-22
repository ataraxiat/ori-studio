use std::path::{Path, PathBuf};
use std::process::Command;

use oristudio_sequence::corpus::{
    Benchmark, DecisionRun, HELD_OUT_NUMBERS, SetRequest, is_held_out, parse_published,
};
use oristudio_sequence::corpus_fs::{Corpus, CorpusError};

mod support;

/// A corpus directory shaped like Flat-Folder's `examples`, with one empty
/// `.fold` per number, removed when dropped.
struct FakeCorpus(PathBuf);

impl FakeCorpus {
    fn new(tag: &str, numbers: &[&str]) -> FakeCorpus {
        let root =
            std::env::temp_dir().join(format!("oristudio-sequence-{tag}-{}", std::process::id()));
        let instagram = root.join("instagram");
        std::fs::create_dir_all(&instagram).expect("create fake corpus");
        for number in numbers {
            std::fs::write(instagram.join(format!("{number}_x_Design.fold")), "{}")
                .expect("write fake design");
        }
        std::fs::create_dir_all(root.join("grids")).expect("create grids");
        std::fs::write(root.join("grids/000_grid.fold"), "{}").expect("write grid");
        FakeCorpus(root)
    }

    fn corpus(&self) -> Corpus {
        Corpus::new(Some(self.0.clone()), support::repo_root())
    }
}

impl Drop for FakeCorpus {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(corpus: &Corpus, request: &SetRequest, decision: Option<DecisionRun>) -> Vec<String> {
    corpus
        .resolve(request, decision)
        .expect("resolve")
        .sources
        .into_iter()
        .map(|s| s.name)
        .collect()
}

#[test]
fn held_out_files_are_recognised_by_folder_and_number() {
    let at = |p: &str| is_held_out(Path::new(p));
    assert!(at("/c/examples/instagram/001_traditional_Sailboat.fold"));
    assert!(at("instagram/113_komatsu_Fox.fold"));
    assert!(!at("/c/examples/instagram/002_traditional_Kabuto.fold"));
    assert!(!at("/c/examples/grids/001_brown_2x2_C1.fold"));
    assert_eq!(HELD_OUT_NUMBERS.len(), 6);
}

#[test]
fn the_held_out_set_needs_a_decision_run() {
    let fake = FakeCorpus::new("held", &HELD_OUT_NUMBERS);
    let corpus = fake.corpus();
    assert!(matches!(
        corpus.resolve(&SetRequest::HeldOut, None),
        Err(CorpusError::HeldOutGuarded)
    ));
    let six = names(&corpus, &SetRequest::HeldOut, Some(DecisionRun::declare()));
    assert_eq!(six.len(), 6);
}

#[test]
fn a_held_out_file_named_by_path_is_guarded_too() {
    let fake = FakeCorpus::new("path", &["001", "002"]);
    let corpus = fake.corpus();
    let held = fake.0.join("instagram/001_x_Design.fold");
    let other = fake.0.join("instagram/002_x_Design.fold");
    assert!(matches!(
        corpus.resolve(&SetRequest::Files(vec![other.clone(), held.clone()]), None),
        Err(CorpusError::HeldOutGuarded)
    ));
    assert_eq!(
        names(
            &corpus,
            &SetRequest::Files(vec![held]),
            Some(DecisionRun::declare())
        )
        .len(),
        1
    );
    assert_eq!(
        names(&corpus, &SetRequest::Files(vec![other]), None).len(),
        1
    );
}

#[test]
fn the_broad_set_leaves_out_the_held_out_files_until_a_decision_run() {
    let mut numbers = vec!["002", "004"];
    numbers.extend(HELD_OUT_NUMBERS);
    let fake = FakeCorpus::new("broad", &numbers);
    let corpus = fake.corpus();
    let before = names(&corpus, &SetRequest::Broad, None);
    assert_eq!(
        before,
        vec![
            "grids/000_grid",
            "instagram/002_x_Design",
            "instagram/004_x_Design"
        ]
    );
    let after = names(&corpus, &SetRequest::Broad, Some(DecisionRun::declare()));
    assert_eq!(after.len(), 9);
}

#[test]
fn the_command_line_refuses_the_held_out_set_without_the_flag() {
    let fake = FakeCorpus::new("cli", &HELD_OUT_NUMBERS);
    let out =
        std::env::temp_dir().join(format!("oristudio-sequence-cli-out-{}", std::process::id()));
    let output = Command::new(env!("CARGO_BIN_EXE_cp-instructions-report"))
        .args(["--set", "held-out", "--corpus"])
        .arg(&fake.0)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("run the report");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "ran the held-out set: {stderr}");
    assert!(stderr.contains("--decision-run"), "{stderr}");
    assert!(!out.exists(), "wrote a report for the held-out set");
}

#[test]
fn kabuto_falls_back_to_the_committed_copy_and_a_missing_fixture_is_reported() {
    let corpus = Corpus::new(None, support::repo_root());
    let resolved = corpus
        .resolve(&SetRequest::Benchmarks, None)
        .expect("resolve");
    let found: Vec<&str> = resolved.sources.iter().map(|s| s.name.as_str()).collect();
    let missing: Vec<&str> = resolved.missing.iter().map(|m| m.name.as_str()).collect();
    assert!(found.contains(&"kabuto"), "{found:?}");
    assert!(
        missing.contains(&"crane"),
        "the crane needs the corpus: {missing:?}"
    );
    assert!(missing.contains(&"modern"));
    let frog = support::repo_root().join("tests/fixtures/cp-instructions/frog-lily.fold");
    assert_eq!(found.contains(&"frog-lily"), frog.is_file());
}

#[test]
fn the_benchmarks_have_the_numbers_the_spec_names() {
    use oristudio_sequence::corpus::BenchmarkSource;
    let number = |b: Benchmark| match b.source() {
        BenchmarkSource::Corpus { number, .. } => number,
        BenchmarkSource::Fixture(_) => "fixture",
    };
    assert_eq!(number(Benchmark::Kabuto), "002");
    assert_eq!(number(Benchmark::Crane), "004");
    // 227 until spec 8.3 replaced it (plan row 39).
    assert_eq!(number(Benchmark::Modern), "232");
    assert_eq!(number(Benchmark::FrogLily), "fixture");
}

#[test]
fn the_published_table_reads_by_column_name() {
    let csv = "number,author,title,vertices,edges,faces,eps,variables,taco-taco,taco-tortilla,tortilla-tortilla,transitivity,reduced_trans,components,limited,states,component_assignments,setup_sec,solve_sec\n\
002,Traditional,Kabuto,19,36,18,8,117,21,88,0,420,214,3,no limit,9,|1|3|3|,0.0072,0.0004\n";
    let rows = parse_published(csv).expect("parse");
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            rows[0].number.as_str(),
            rows[0].title.as_str(),
            rows[0].edges,
            rows[0].states
        ),
        ("002", "Kabuto", 36, Some(9))
    );
    assert!(parse_published("number,title\n1,x\n").is_err());
}
