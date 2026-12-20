use super::*;

#[test]
fn messages_have_their_wire_shape() {
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"run","seq":4,"run":["toggle","arrow 1"]}"#).unwrap();
    assert_eq!(
        m,
        ClientMsg::Run {
            seq: 4,
            run: vec!["toggle".into(), "arrow 1".into()]
        }
    );
    let m: ClientMsg = serde_json::from_str(r#"{"type":"hello","client":"shell"}"#).unwrap();
    assert!(matches!(m, ClientMsg::Hello { session: None, .. }));
    let l = line(&ServerMsg::Clipboard { text: "/x".into() });
    assert_eq!(l, "{\"type\":\"clipboard\",\"text\":\"/x\"}\n");
    let l = line(&ServerMsg::Ask(Ask::Confirm {
        id: 1,
        title: "Trash 1 selected file?".into(),
        body: String::new(),
        lines: vec!["a".into()],
        danger: false,
        icon: String::new(),
        accept: String::new(),
        cancel: String::new(),
    }));
    assert!(l.contains("\"type\":\"ask\",\"kind\":\"confirm\""), "{l}");
}

#[test]
fn rows_use_short_keys() {
    let r = crate::model::Row {
        name: "a.txt".into(),
        size: 3,
        kind: "text".into(),
        ..Default::default()
    };
    let j = serde_json::to_string(&r).unwrap();
    assert_eq!(j, r#"{"n":"a.txt","s":3,"m":0,"b":0,"p":0,"k":"text"}"#);
}
