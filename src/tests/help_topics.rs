use crate::help::{TOPICS, find_topic, render_topic, render_topic_list};

#[test]
fn topic_list_is_grouped_and_contains_core_topics() {
    let list = render_topic_list();
    let models = list.find("Models:").expect("models group");
    let sources = list.find("Sources:").expect("sources group");
    let commands = list.find("Commands:").expect("commands group");
    assert!(models < sources && sources < commands);
    assert!(list.contains("diode"));
    assert!(list.contains("bjt"));
    assert!(list.contains("mosfet"));
    assert!(list.contains("resistor"));
    assert!(list.contains("vsource"));
    assert!(list.contains("vpulse"));
    assert!(list.contains("op"));
    assert!(list.contains("tran"));
    assert!(list.contains("models"));
}

#[test]
fn topic_lookup_is_case_insensitive_and_uses_aliases() {
    let diode = find_topic("D").expect("diode alias");
    assert_eq!(diode.name, "diode");
    let bjt = find_topic("nPn").expect("bjt alias");
    assert_eq!(bjt.name, "bjt");
    let tran = find_topic(".TRAN").expect("tran alias");
    assert_eq!(tran.name, "tran");
    assert!(find_topic("nope").is_none());
}

#[test]
fn unknown_topic_error_lists_topics() {
    let err = render_topic("nope").unwrap_err();
    assert!(err.contains("Unknown topic: nope"));
    assert!(err.contains("Supported topics"));
    assert!(err.contains("diode"));
}

#[test]
fn aliases_are_unique_case_insensitively() {
    let mut seen = std::collections::BTreeSet::new();
    let duplicate = TOPICS.iter().find_map(|topic| {
        let name = topic.name.to_ascii_lowercase();
        let name_ok = seen.insert(name.clone());
        let alias_dup = topic.aliases.iter().find_map(|alias| {
            let a = alias.to_ascii_lowercase();
            (!seen.insert(a.clone())).then_some(a)
        });
        (!name_ok).then_some(name).or(alias_dup)
    });
    assert!(duplicate.is_none(), "duplicate topic/alias: {duplicate:?}");
}

#[test]
fn key_defaults_match_code_smoke() {
    let diode = render_topic("diode").unwrap();
    assert!(diode.contains("CJO=0"));
    assert!(diode.contains("TT=0"));
    let bjt = render_topic("bjt").unwrap();
    assert!(bjt.contains("IS=1e-16"));
    assert!(bjt.contains("BF=100"));
    let mos = render_topic("mosfet").unwrap();
    assert!(mos.contains("LEVEL=1"));
    assert!(mos.contains("KP=2e-5"));
}
