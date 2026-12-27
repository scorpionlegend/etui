use etui_markup::{Bindings, Registry, lower_with_bindings, parse};

#[test]
fn reusable_component_with_props_and_slot() {
    let src = r#"
    <component name="Card">
      <panel>
        <label text="@title" />
        <slot />
      </panel>
    </component>
    <column>
      <Card title="Hello"><label text="Body" /></Card>
    </column>
    "#;
    let doc = parse(src).document;
    let lowered = lower_with_bindings(&doc, &Registry::builtin(), &Bindings::new());
    assert!(lowered.errors.is_empty(), "{:?}", lowered.errors);
    assert_eq!(lowered.roots.len(), 1);
    let col = &lowered.roots[0];
    assert_eq!(col.children().len(), 1);
    let panel = &col.children()[0];
    assert_eq!(panel.children().len(), 2);
}