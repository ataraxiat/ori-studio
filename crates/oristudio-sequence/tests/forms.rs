use oristudio_fold::CompletionLimits;
use oristudio_sequence::corpus::Benchmark;
use oristudio_sequence::digest::StateRef;
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::{DEFAULT_ORDERS, FormSet, RefusalStage};
use oristudio_sequence::paint;

mod support;

fn kabuto() -> oristudio_sequence::fold_input::FoldPattern {
    read_fold(&support::kabuto_fixture()).expect("kabuto")
}

#[test]
fn kabuto_has_the_nine_orders_flat_folder_published() {
    let set =
        FormSet::enumerate(&kabuto(), DEFAULT_ORDERS, &CompletionLimits::default()).expect("forms");
    let count = set.count();
    assert_eq!((count.orders, count.exact), (9, true));
    assert_eq!(set.len(), 9);
    assert!(!set.more());
}

#[test]
fn enumerating_twice_gives_the_same_orders_in_the_same_order() {
    let pattern = kabuto();
    let limits = CompletionLimits::default();
    let first = FormSet::enumerate(&pattern, DEFAULT_ORDERS, &limits).expect("first");
    let second = FormSet::enumerate(&pattern, DEFAULT_ORDERS, &limits).expect("second");
    assert_eq!(first.choices(), second.choices());
    let states = |set: &FormSet| -> Vec<StateRef> {
        (0..set.len())
            .map(|i| StateRef::of(&set.form(i).expect("form").state))
            .collect()
    };
    assert_eq!(states(&first), states(&second));
}

#[test]
fn the_orders_are_nine_different_states() {
    let set =
        FormSet::enumerate(&kabuto(), DEFAULT_ORDERS, &CompletionLimits::default()).expect("forms");
    let mut digests: Vec<String> = (0..set.len())
        .map(|i| StateRef::of(&set.form(i).expect("form").state).digest)
        .collect();
    digests.sort();
    digests.dedup();
    assert_eq!(digests.len(), 9);
}

#[test]
fn the_cap_limits_the_orders_tried_and_says_there_are_more() {
    let set = FormSet::enumerate(&kabuto(), 4, &CompletionLimits::default()).expect("forms");
    assert_eq!(set.len(), 4);
    assert!(set.more());
    assert_eq!(set.count().orders, 9);
}

#[test]
fn a_pattern_with_no_layer_order_is_refused_with_the_engines_code() {
    let path = support::repo_root().join("tests/fixtures/flat-folder/bad_twist.fold");
    let text = std::fs::read_to_string(&path).expect("fixture");
    let pattern = read_fold(&text).expect("a readable pattern");
    let refusal = FormSet::enumerate(&pattern, DEFAULT_ORDERS, &CompletionLimits::default())
        .expect_err("a twist that does not fold");
    assert!(
        matches!(
            refusal.stage,
            RefusalStage::Import | RefusalStage::Completion
        ),
        "{refusal:?}"
    );
    assert!(refusal.code.starts_with("import_"), "{refusal:?}");
}

#[test]
fn front_and_back_pictures_paint_every_cell() {
    let set =
        FormSet::enumerate(&kabuto(), DEFAULT_ORDERS, &CompletionLimits::default()).expect("forms");
    let form = set.form(0).expect("form");
    let front = paint::front_svg(&form.state);
    let back = paint::back_svg(&form.state);
    let cells = form.state.scene().subfaces.len();
    assert!(front.starts_with("<svg") && front.trim_end().ends_with("</svg>"));
    assert_eq!(front.matches("<polygon").count(), cells);
    assert_eq!(
        back.matches("<polygon").count(),
        form.state.turn_over().scene().subfaces.len()
    );
    assert_ne!(front, back);
    assert!(front.contains("<line"), "folded edges are drawn");
}

#[test]
fn published_order_counts_match_when_the_corpus_is_present() {
    let Some(_) = support::corpus_dir() else {
        return;
    };
    let corpus = support::corpus();
    let published = corpus.published().expect("instagram_data.csv");
    for (benchmark, number) in [
        (Benchmark::Kabuto, "002"),
        (Benchmark::Crane, "004"),
        (Benchmark::Modern, "232"),
    ] {
        let row = published
            .iter()
            .find(|row| row.number == number)
            .unwrap_or_else(|| panic!("no row {number} in instagram_data.csv"));
        assert_eq!(row.states, benchmark.published_orders());
        let resolved = corpus
            .resolve(
                &oristudio_sequence::corpus::SetRequest::Named(vec![benchmark]),
                None,
            )
            .expect("resolve");
        let source = resolved.sources.first().expect("benchmark file");
        let text = std::fs::read_to_string(&source.path).expect("read");
        let pattern = read_fold(&text).expect("pattern");
        let set = FormSet::enumerate(&pattern, DEFAULT_ORDERS, &CompletionLimits::default())
            .expect("forms");
        let count = set.count();
        assert_eq!(
            (benchmark.name(), Some(count.orders), count.exact),
            (benchmark.name(), row.states, true)
        );
        assert_eq!(
            Some(set.len() as u64),
            row.states.map(|n| n.min(DEFAULT_ORDERS as u64))
        );
    }
}

#[test]
fn a_form_by_its_choice_is_the_listed_form() {
    let set =
        FormSet::enumerate(&kabuto(), DEFAULT_ORDERS, &CompletionLimits::default()).expect("forms");
    for (index, choice) in set.choices().iter().enumerate() {
        let listed = set.form(index).expect("listed form");
        let chosen = set.form_of_choice(choice).expect("form of its choice");
        assert_eq!(chosen.index, Some(index));
        assert_eq!(&chosen.choice, choice);
        assert_eq!(StateRef::of(&chosen.state), StateRef::of(&listed.state));
    }
}

#[test]
fn a_form_past_the_listed_orders_has_no_list_index() {
    let all =
        FormSet::enumerate(&kabuto(), DEFAULT_ORDERS, &CompletionLimits::default()).expect("forms");
    let capped = FormSet::enumerate(&kabuto(), 4, &CompletionLimits::default()).expect("forms");
    let last = all.choices().last().expect("an order");
    let chosen = capped.form_of_choice(last).expect("an order past the cap");
    assert_eq!(chosen.index, None);
    assert_eq!(
        StateRef::of(&chosen.state),
        StateRef::of(&all.form(all.len() - 1).expect("form").state)
    );
    assert!(capped.form_of_choice(&[99, 99, 99]).is_err());
}
