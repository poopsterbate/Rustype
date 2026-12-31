use super::input::*;

fn type_text(input: &mut Input, s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let event = input.key(ch as u32, 0);
        if let Some(commit) = event.commit {
            out.push_str(&commit.text);
        }
        if !event.handled {
            out.push(ch);
        }
        assert!(!input.key(ch as u32, RELEASE).handled);
    }
    out
}

#[test]
fn compose_select_cancel_and_navigate() {
    let mut input = Input::default();
    assert_eq!(type_text(&mut input, "nih"), "");
    assert_eq!(input.view().unwrap().items[0], "你好");
    assert_eq!(type_text(&mut input, "ao "), "你好");
    assert!(input.view().is_none());
    type_text(&mut input, "shi");
    let first = input.view().unwrap();
    assert_eq!(first.items[0], "是");
    assert!(input.busy());
    assert!(input.key(NEXT, 0).redraw);
    assert_eq!(input.view().unwrap().page, 1);
    input.key(PREVIOUS, 0);
    assert_eq!(input.view().unwrap(), first);
    input.key(RIGHT, 0);
    assert_eq!(input.key(32, 0).commit.unwrap().text, first.items[1]);
    assert_eq!(type_text(&mut input, "nihao1!"), "你好！");
    type_text(&mut input, "sjb");
    assert!(input.view().unwrap().items.contains(&"神经病".to_owned()));
    input.key(0xff1b, 0);
    assert!(input.view().is_none());
    type_text(&mut input, "nihao");
    assert_eq!(input.key(0xff0d, 0).commit.unwrap().text, "nihao");
}

#[test]
fn shift_shortcuts_and_english() {
    let mut input = Input::default();
    assert_eq!(type_text(&mut input, "hello nihao "), "hello 你好");
    type_text(&mut input, "hello");
    input.key(0xffe1, 0);
    assert_eq!(input.key(0xffe1, RELEASE).commit.unwrap().text, "hello");
    assert!(!input.manual);
    input.key(0xffe1, 0);
    assert!(!input.key(0x41, 1 | 4).handled);
    assert!(!input.key(0xffe1, RELEASE).mode_changed);
    assert!(!input.manual);
    input.key(0xffe2, 0);
    assert!(input.key(0xffe2, RELEASE).mode_changed);
    assert!(input.manual);
    type_text(&mut input, "numbar");
    assert_eq!(input.key(0xff09, 0).commit.unwrap().text, "number");
    type_text(&mut input, "icon");
    assert!(input.view().unwrap().items.is_empty());
    assert_eq!(input.flush_latin().commit.unwrap().text, "icon");
    assert_eq!(type_text(&mut input, "nihao."), "nihao.");
}

#[test]
fn no_composition_in_private_fields() {
    for (purpose, hints) in [(8, 0), (9, 0), (0, 1 << 11)] {
        let mut input = Input::default();
        type_text(&mut input, "nihao");
        input.content_type(purpose, hints);
        assert!(input.view().is_none());
        assert_eq!(
            type_text(&mut input, "hello nihao 123."),
            "hello nihao 123."
        );
        assert!(!input.key(0xffe1, 0).handled);
        assert!(!input.key(0xffe1, RELEASE).handled);
        assert!(!input.choose(0).handled);
        input.content_type(0, 0);
        assert!(input.view().is_none());
        assert_eq!(type_text(&mut input, "nihao "), "你好");
    }
}
