use super::*;

#[test]
fn extracts_single_and_multiple_stamps() {
    let re = build_stamp_regex();
    assert_eq!(
        extract_stamp_names(&re, "hello :thonk: world"),
        vec!["thonk"]
    );
    assert_eq!(
        extract_stamp_names(&re, ":blob_bongo::party_parrot:"),
        vec!["blob_bongo", "party_parrot"]
    );
}

#[test]
fn extracts_stamps_with_effects_and_symbols() {
    let re = build_stamp_regex();
    assert_eq!(
        extract_stamp_names(&re, ":thonk.large.rotate: :+1: :-1.ex-large:"),
        vec!["thonk", "+1", "-1"]
    );
}

#[test]
fn deduplicates_preserving_order() {
    let re = build_stamp_regex();
    assert_eq!(
        extract_stamp_names(&re, ":a: :b: :a.large: :c: :b:"),
        vec!["a", "b", "c"]
    );
}

#[test]
fn ignores_urls_and_plain_text() {
    let re = build_stamp_regex();
    assert!(extract_stamp_names(&re, "https://q.trap.jp/channels/general").is_empty());
    assert!(extract_stamp_names(&re, "普通のテキストです").is_empty());
}
