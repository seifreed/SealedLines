use super::*;

#[test]
fn diag_action_name_matches_serde_tag_for_every_variant() {
    let mut names = BTreeSet::new();
    for (index, (tag, json)) in ACTIONS.iter().enumerate() {
        let action: Action = serde_json::from_str(json).unwrap();
        assert_eq!(action.name(), *tag);
        assert_eq!(action_index(&action), index, "{tag}");
        assert!(names.insert(action.name()));
    }
    assert_eq!(names.len(), ACTIONS.len());
}
