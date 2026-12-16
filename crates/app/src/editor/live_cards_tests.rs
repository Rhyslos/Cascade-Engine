use super::*;

#[test]
fn values_are_shown_short_and_as_cas_writes_them() {
    assert_eq!(shown(&Value::Nothing), "nothing");
    assert_eq!(shown(&Value::Float(2.5)), "2.5");
    assert_eq!(shown(&Value::Float(3.0)), "3");
    assert_eq!(shown(&Value::Vector2([1.0, -0.25])), "[1, -0.25]");
    assert_eq!(shown(&Value::Text("Hi".into())), "\"Hi\"");
    assert_eq!(
        shown(&Value::Option {
            state: "Mood".into(),
            option: "Calm".into()
        }),
        "Mood.Calm"
    );
    assert_eq!(shown(&Value::Array(Vec::new())), "0 items");
    assert_eq!(
        shown(&Value::Array(vec![(Value::Int(0), Value::Int(4))])),
        "1 item"
    );
}
