use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
use etui_markup::{Bindings, BindingValue, Registry, lower_with_bindings, parse};

#[test]
fn resolves_property_bindings() {
    let src = r#"<column spacing="@gap"><label text="@title" size="@size" /><label text="ok" visible="@show" /></column>"#;
    let doc = parse(src).document;
    let bindings = Bindings::new()
        .with("gap", 12.0f32)
        .with("title", "Hello")
        .with("size", 20.0f32)
        .with("show", false);
    let lowered = lower_with_bindings(&doc, &Registry::builtin(), &bindings);
    assert!(lowered.errors.is_empty(), "{:?}", lowered.errors);
    assert_eq!(lowered.roots.len(), 1);
    assert_eq!(lowered.roots[0].children().len(), 1);
}

#[test]
fn callback_binding_wires_button() {
    let src = r#"<button label="Go" on-press="@go" />"#;
    let doc = parse(src).document;
    let hits = Arc::new(AtomicUsize::new(0));
    let hits2 = hits.clone();
    let bindings = Bindings::new().with_callback("go", move || { hits2.fetch_add(1, Ordering::SeqCst); });
    let lowered = lower_with_bindings(&doc, &Registry::builtin(), &bindings);
    assert!(lowered.errors.is_empty(), "{:?}", lowered.errors);
    assert_eq!(lowered.roots.len(), 1);
}

#[test]
fn if_when_and_else() {
    let src = r#"
    <column>
      <if when="@logged_in"><label text="Welcome" /></if>
      <if when="@missing">
        <label text="nope" />
        <else><label text="fallback" /></else>
      </if>
    </column>"#;
    let doc = parse(src).document;
    let bindings = Bindings::new().with("logged_in", true).with("missing", false);
    let lowered = lower_with_bindings(&doc, &Registry::builtin(), &bindings);
    assert!(lowered.errors.is_empty(), "{:?}", lowered.errors);
    let col = &lowered.roots[0];
    assert_eq!(col.children().len(), 2);
}

#[test]
fn for_each_expands_list() {
    let src = r#"<column><for each="item" in="@items"><label text="@item.name" /></for></column>"#;
    let doc = parse(src).document;
    let items = vec![
        Bindings::new().with("name", "A"),
        Bindings::new().with("name", "B"),
        Bindings::new().with("name", "C"),
    ];
    let bindings = Bindings::new().with("items", BindingValue::List(items));
    let lowered = lower_with_bindings(&doc, &Registry::builtin(), &bindings);
    assert!(lowered.errors.is_empty(), "{:?}", lowered.errors);
    assert_eq!(lowered.roots[0].children().len(), 3);
}

#[test]
fn for_each_index_binding() {
    let src = r#"<column><for each="item" index="i" in="@items"><label text="@i" /></for></column>"#;
    let doc = parse(src).document;
    let items = vec![Bindings::new().with("name", "x"), Bindings::new().with("name", "y")];
    let bindings = Bindings::new().with("items", BindingValue::List(items));
    let lowered = lower_with_bindings(&doc, &Registry::builtin(), &bindings);
    assert!(lowered.errors.is_empty(), "{:?}", lowered.errors);
    assert_eq!(lowered.roots[0].children().len(), 2);
}