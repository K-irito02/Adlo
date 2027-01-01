use super::*;

#[test]
fn address_query_routing_distinguishes_urls_from_searches() {
    let engines = builtin_search_engines();
    let google = engines.iter().find(|engine| engine.id == "google").unwrap();
    let bing = engines.iter().find(|engine| engine.id == "bing").unwrap();
    assert!(is_search_query("rust async"));
    assert!(is_search_query("学习"));
    assert!(is_search_query("opencode"));
    assert!(is_search_query(""));
    assert!(!is_search_query("https://example.test/path"));
    assert!(!is_search_query("http://localhost:3000/"));
    assert!(!is_search_query("localhost:3000"));
    assert!(!is_search_query("127.0.0.1"));
    assert!(!is_search_query("about:blank"));
    assert!(!is_search_query("example.com/path"));

    assert_eq!(
        resolve_address_query("rust lang", Some(bing)),
        "https://www.bing.com/search?q=rust%20lang"
    );
    assert_eq!(
        resolve_address_query("rust lang", Some(google)),
        "https://www.google.com/search?q=rust%20lang"
    );
    assert_eq!(
        resolve_address_query("example.com/a?b=1", Some(google)),
        "https://example.com/a?b=1"
    );
    assert_eq!(
        resolve_address_query("https://example.test/path", Some(google)),
        "https://example.test/path"
    );
    assert_eq!(
        resolve_address_query("about:blank", Some(google)),
        "about:blank"
    );
    assert_eq!(
        resolve_address_query("rust", None),
        "https://www.google.com/search?q=rust"
    );
    assert_eq!(
        extract_search_query_from_url("https://www.google.com/search?q=rust%20lang", &engines),
        "rust lang"
    );
    assert_eq!(
        extract_search_query_from_url("https://www.bing.com/search?q=abc&form=QBLH", &engines),
        "abc"
    );
    assert_eq!(
        extract_search_query_from_url("https://example.test/page?q=abc", &engines),
        ""
    );
}

#[test]
fn url_identity_helpers_strip_token_and_normalize_tracking() {
    assert_eq!(
        strip_token_param("https://dsh.test/app?token=abc&tab=1"),
        "https://dsh.test/app?tab=1"
    );
    assert_eq!(
        strip_token_param("https://dsh.test/app?token=abc"),
        "https://dsh.test/app"
    );
    assert_eq!(
        strip_token_param("https://dsh.test/app?tab=1"),
        "https://dsh.test/app?tab=1"
    );
    assert_eq!(
        normalize_url_for_compare("https://www.a.test/video?id=1&modal_id=9#frag"),
        "https://www.a.test/video?id=1"
    );
    assert_eq!(history_dedup_key("https://www.a.test/path/"), "a.test/path");
    assert_eq!(
        history_dedup_key("https://a.test/path?utm_source=x&b=2&a=1"),
        history_dedup_key("https://a.test/path?a=1&b=2&token=secret")
    );
    assert_eq!(
        history_document_key("https://a.test/watch?v=AAA&from_nav=1"),
        history_document_key("https://a.test/watch?v=AAA&showTab=1")
    );
    assert_ne!(
        history_document_key("https://a.test/watch?v=AAA"),
        history_document_key("https://a.test/watch?v=BBB")
    );
    assert!(is_placeholder_title("a.test", "https://a.test/x"));
    assert!(is_placeholder_title("https://a.test/x", "https://a.test/x"));
    assert!(!is_placeholder_title("Real Title", "https://a.test/x"));
    assert_eq!(history_day_key(0), "1970-01-01");
    assert_eq!(history_month_key(0), "1970-01");
    assert_eq!(history_year_key(0), "1970");
    assert_eq!(
        hostname_from_url("https://www.example.com/a"),
        "example.com"
    );
}

#[test]
fn netscape_html_parser_handles_nested_folders_and_invalid_links() {
    let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<TITLE>Root</TITLE>
<H1>Root</H1>
<DL><p>
<DT><H3 FOLDED>Work</H3>
<DL><p>
<DT><A HREF="https://one.test/" ADD_DATE="1700000000" LAST_MODIFIED="1700000010">One</A>
<DT><H3>Deep</H3>
<DL><p>
    <DT><A HREF="https://two.test/x" ADD_DATE="1700000020">Two &amp; More</A>
</DL><p>
</DL><p>
<DT><A HREF="ftp://bad.test/">Bad</A>
<DT><A HREF="https://top.test/">Top</A>
</DL><p>"#;
    let (root, nodes, invalid) = parse_bookmark_html(html, 1_700_000_000_000);
    assert_eq!(root, "Root");
    assert_eq!(invalid, 1);
    assert_eq!(nodes.len(), 2);
    match &nodes[0] {
        BrowserBookmarkTransferNode::Folder { name, children } => {
            assert_eq!(name, "Work");
            assert_eq!(children.len(), 2);
            match &children[0] {
                BrowserBookmarkTransferNode::Bookmark {
                    url,
                    title,
                    added_at,
                    last_modified_at,
                    ..
                } => {
                    assert_eq!(url, "https://one.test/");
                    assert_eq!(title, "One");
                    assert_eq!(*added_at, 1_700_000_000_000);
                    assert_eq!(*last_modified_at, 1_700_000_010_000);
                }
                other => panic!("unexpected node: {other:?}"),
            }
            match &children[1] {
                BrowserBookmarkTransferNode::Folder { name, children } => {
                    assert_eq!(name, "Deep");
                    assert!(matches!(
                        &children[0],
                        BrowserBookmarkTransferNode::Bookmark { title, .. }
                            if title == "Two & More"
                    ));
                }
                other => panic!("unexpected node: {other:?}"),
            }
        }
        other => panic!("unexpected node: {other:?}"),
    }
    match &nodes[1] {
        BrowserBookmarkTransferNode::Bookmark { url, .. } => {
            assert_eq!(url, "https://top.test/")
        }
        other => panic!("unexpected node: {other:?}"),
    }

    let encoded = serialize_bookmark_html("Root", &nodes);
    assert!(encoded.contains("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
    assert!(encoded.contains("HREF=\"https://one.test/\""));
    assert!(encoded.contains("<H3>Work</H3>"));
    let (root2, nodes2, invalid2) = parse_bookmark_html(&encoded, 0);
    assert_eq!(root2, "Root");
    assert_eq!(invalid2, 0);
    assert_eq!(nodes2.len(), 2);
    // Empty folders are skipped by the encoder.
    let empty = vec![BrowserBookmarkTransferNode::Folder {
        name: "Empty".into(),
        children: Vec::new(),
    }];
    let encoded_empty = serialize_bookmark_html("", &empty);
    assert!(!encoded_empty.contains("Empty"));
}

#[test]
fn search_engine_template_validation_and_default_lookup() {
    assert!(validate_search_engine_template("https://s.test/?q=%s").is_ok());
    assert!(validate_search_engine_template("https://s.test/?q=x").is_err());
    assert!(validate_search_engine_template("javascript:%s").is_err());
    let engines = builtin_search_engines();
    assert_eq!(engines.len(), 7);
    let default = default_search_engine(&engines).unwrap();
    assert_eq!(default.id, "google");
    assert_eq!(DEFAULT_SEARCH_ENGINE_ID, "google");
    assert_eq!(
        encode_query_component("a b&c=学习"),
        "a%20b%26c%3D%E5%AD%A6%E4%B9%A0"
    );
}
