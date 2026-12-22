//! T2382: the server asks the client to refresh inlay hints only when the
//! client said in `initialize` that it takes `workspace/inlayHint/refresh`.

use ravl_lsp::Server;

fn caps(refresh: Option<bool>) -> lsp_types::ClientCapabilities {
    serde_json::from_value(serde_json::json!({
        "workspace": {"inlayHint": refresh.map_or(serde_json::json!({}), |r| serde_json::json!({"refreshSupport": r}))}
    }))
    .unwrap()
}

#[test]
fn refresh_goes_out_only_when_the_client_takes_it() {
    let mut s = Server::new();
    // No capabilities given: nothing goes out.
    s.refresh_inlay_hints();
    assert!(s.take_requests().is_empty());
    for (given, sent) in [(None, false), (Some(false), false), (Some(true), true)] {
        let mut s = Server::new();
        s.set_client_capabilities(&caps(given));
        s.refresh_inlay_hints();
        let got = s.take_requests();
        assert_eq!(got.len(), usize::from(sent), "{given:?}");
        if sent {
            assert_eq!(got[0].method, "workspace/inlayHint/refresh");
            assert_eq!(got[0].params, serde_json::Value::Null);
        }
        // Taken once.
        assert!(s.take_requests().is_empty());
    }
    let mut s = Server::new();
    s.set_client_capabilities(&lsp_types::ClientCapabilities::default());
    s.refresh_inlay_hints();
    assert!(s.take_requests().is_empty(), "no workspace capabilities");
    // Each request gets its own id.
    let mut s = Server::new();
    s.set_client_capabilities(&caps(Some(true)));
    s.refresh_inlay_hints();
    s.refresh_inlay_hints();
    let got = s.take_requests();
    assert_eq!(got.len(), 2);
    assert_ne!(got[0].id, got[1].id);
}
