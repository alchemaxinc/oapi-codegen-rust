//! Compile-checks every *supported* generated output and exercises a few
//! representative types at runtime.
//!
//! Each module reads a generated file with `#[path]` so the test crate fails to
//! build if any emitted code stops compiling against its real dependencies
//! (serde, jiff, uuid, serde_json, axum). The module set is kept in lock-step
//! with the coverage matrix by `generated_outputs_are_compile_checked` in
//! `tests/coverage.rs`.
//!
//! `#[path]` and not `include!`, because each generated file opens with an inner
//! attribute that turns off every lint that is about first-party source, and
//! `include!` cannot carry one. So this file needs no lint exceptions of its own.

#[test]
fn all_of_maps_preserve_entries_and_closed_objects_reject_them() {
    use generated::allof_merge::*;

    fn roundtrip<T: serde::de::DeserializeOwned + serde::Serialize>(input: &str) {
        let value: T = serde_json::from_str(input).expect("accepted payload");
        assert_eq!(
            serde_json::to_value(value).expect("serialized payload"),
            serde_json::from_str::<serde_json::Value>(input).expect("input JSON"),
        );
    }

    roundtrip::<StringMap>(r#"{"first":"hello","second":"world"}"#);
    roundtrip::<ObjectMap>(r#"{"first":{"label":"hello"},"second":{"label":"world"}}"#);
    roundtrip::<EnumMap>(r#"{"first":"red","second":"blue"}"#);
    roundtrip::<NestedMap>(r#"{"outer":{"inner":{"label":"hello"}}}"#);
    roundtrip::<ReferencedMap>(r#"{"first":{"id":"hello"}}"#);
    let _: ObjectMapValue = serde_json::from_str(r#"{"label":"hello"}"#).expect("object value type");
    let _: EnumMapValue = serde_json::from_str(r#""red""#).expect("enum value type");
    for input in [r#"{"key":{}}"#, r#"{"key":{"label":42}}"#, r#"{"key":null}"#] {
        assert!(serde_json::from_str::<ObjectMap>(input).is_err(), "{input}");
    }
    for input in [r#"{"key":"green"}"#, r#"{"key":42}"#, r#"{"key":null}"#] {
        assert!(serde_json::from_str::<EnumMap>(input).is_err(), "{input}");
    }
    assert!(serde_json::from_str::<NestedMap>(r#"{"outer":{"inner":{}}}"#).is_err());
    roundtrip::<AnyMap>(r#"{"number":7,"nested":{"list":[true,null,"text"]}}"#);
    roundtrip::<ExplicitAnyMap>(r#"{"number":7,"nested":{"list":[true,null,"text"]}}"#);
    roundtrip::<NullableMap>("null");
    roundtrip::<NullableMap>(r#"{"key":"value"}"#);
    roundtrip::<EmptyClosed>("{}");
    roundtrip::<ClosedAlias>("{}");
    let input = r#"{"typed":{"a":"b"},"arbitrary":{"n":3,"list":[false,null]},"nullable":null,"closed":{},"named":{"c":"d"},"nested":{"value":{"e":"f"}},"objects":{"a":{"label":"hello"}},"enums":{"a":"blue"}}"#;
    roundtrip::<InlineMaps>(input);
    for input in [r#"{"key":42}"#, r#"{"key":null}"#, "[]", "null"] {
        assert!(serde_json::from_str::<StringMap>(input).is_err(), "{input}");
    }
    assert!(serde_json::from_str::<EmptyClosed>(r#"{"extra":true}"#).is_err());
    assert!(serde_json::from_str::<ClosedAlias>(r#"{"extra":true}"#).is_err());
    for (field, invalid) in [
        ("typed", serde_json::json!({"a": 42_i64})),
        ("named", serde_json::json!({"a": false})),
        ("nullable", serde_json::json!({"a": 42_i64})),
        ("closed", serde_json::json!({"extra": true})),
        ("nested", serde_json::json!({"value": {"a": 42_i64}})),
        ("optional", serde_json::json!({"a": 42_i64})),
        ("objects", serde_json::json!({"a": {}})),
        ("enums", serde_json::json!({"a": "green"})),
    ] {
        let mut value: serde_json::Value = serde_json::from_str(input).expect("base payload");
        value[field] = invalid;
        assert!(serde_json::from_value::<InlineMaps>(value).is_err(), "{field}");
    }
    for required in ["typed", "arbitrary", "nullable", "closed", "named"] {
        let mut value: serde_json::Value = serde_json::from_str(input).expect("base payload");
        value.as_object_mut().expect("object").remove(required);
        assert!(serde_json::from_value::<InlineMaps>(value).is_err(), "{required}");
    }
}

#[test]
fn all_of_aliased_composites_preserve_constraints() {
    use generated::allof_merge::AliasedComposites;
    use generated::allof_merge::AliasedCompositesReversed;
    use generated::allof_merge::InlineRefComposites;
    use generated::allof_merge::WrappedComposites;
    use generated::allof_merge::WrappedCompositesReversed;

    for (input, accepted) in [
        (r#"{"value":{"count":6,"label":"valid","color":"blue"}}"#, true),
        (r#"{"value":{"count":5,"label":"valid","color":"blue"}}"#, false),
        (r#"{"value":{"count":10,"label":"valid","color":"blue"}}"#, false),
        (r#"{"value":{"count":6,"label":"no","color":"blue"}}"#, false),
        (r#"{"value":{"count":6,"label":"UPPER","color":"blue"}}"#, false),
        (r#"{"value":{"count":6,"label":"valid","color":"red"}}"#, false),
        (
            r#"{"value":{"count":6,"label":"valid","color":"blue","extra":0}}"#,
            false,
        ),
        (r#"{"value":{"count":null,"label":"valid","color":"blue"}}"#, false),
        (r#"{"value":{"count":6,"color":"blue"}}"#, false),
        (r#"{}"#, false),
    ] {
        assert_eq!(
            serde_json::from_str::<AliasedComposites>(input).is_ok(),
            accepted,
            "{input}"
        );
        assert_eq!(
            serde_json::from_str::<AliasedCompositesReversed>(input).is_ok(),
            accepted,
            "{input}"
        );
        assert_eq!(
            serde_json::from_str::<InlineRefComposites>(input).is_ok(),
            accepted,
            "{input}"
        );
        assert_eq!(
            serde_json::from_str::<WrappedComposites>(input).is_ok(),
            accepted,
            "{input}"
        );
        assert_eq!(
            serde_json::from_str::<WrappedCompositesReversed>(input).is_ok(),
            accepted,
            "{input}"
        );
    }
}

#[test]
fn all_of_enum_intersections_have_stable_variants() {
    use generated::allof_merge::EnumIntersection;
    use generated::allof_merge::EnumReversed;

    for label in ["a-b", "a_b"] {
        for count in [2_i32, 3_i32] {
            let input = serde_json::json!({"label": label, "count": count});
            let forward: EnumIntersection = serde_json::from_value(input.clone()).expect("forward enum");
            let reverse: EnumReversed = serde_json::from_value(input.clone()).expect("reverse enum");
            assert_eq!(format!("{:?}", forward.label), format!("{:?}", reverse.label));
            assert_eq!(format!("{:?}", forward.count), format!("{:?}", reverse.count));
            assert_eq!(serde_json::to_value(forward).expect("forward wire values"), input);
            assert_eq!(serde_json::to_value(reverse).expect("reverse wire values"), input);
        }
    }
    for input in [
        serde_json::json!({"label":"other","count":2_i32}),
        serde_json::json!({"label":"a-b","count":1_i32}),
        serde_json::json!({"label":"a-b","count":2_147_483_648_i64}),
    ] {
        assert!(serde_json::from_value::<EnumIntersection>(input.clone()).is_err());
        assert!(serde_json::from_value::<EnumReversed>(input).is_err());
    }
}

#[test]
fn all_of_intersections_accept_only_common_payloads() {
    use generated::allof_merge::IdenticalComposites;
    use generated::allof_merge::Inline;
    use generated::allof_merge::Intersection;
    use generated::allof_merge::NullableIntersection;
    use generated::allof_merge::Reversed;
    use generated::allof_merge::SingleClosed;

    for input in [
        r#"{"count":4,"label":"abc","color":"green"}"#,
        r#"{"count":8,"label":"abcdef","color":"blue"}"#,
    ] {
        assert!(serde_json::from_str::<Intersection>(input).is_ok(), "{input}");
        assert!(serde_json::from_str::<Reversed>(input).is_ok(), "{input}");
        assert!(serde_json::from_str::<Inline>(&format!(r#"{{"value":{input}}}"#)).is_ok());
        assert!(serde_json::from_str::<IdenticalComposites>(&format!(r#"{{"value":{input}}}"#)).is_ok());
    }
    for input in [
        r#"{"count":2,"label":"abc","color":"green"}"#,
        r#"{"count":3,"label":"abc","color":"green"}"#,
        r#"{"count":10,"label":"abc","color":"green"}"#,
        r#"{"count":null,"label":"abc","color":"green"}"#,
        r#"{"count":4,"label":"ab","color":"green"}"#,
        r#"{"count":4,"label":"abcdefg","color":"green"}"#,
        r#"{"count":4,"label":"ABC","color":"green"}"#,
        r#"{"count":4,"label":"abc","color":"red"}"#,
        r#"{"count":4,"label":"abc","color":"green","extra":1}"#,
        r#"{"label":"abc","color":"green"}"#,
        r#"{"count":4,"color":"green"}"#,
        r#"{"count":4,"label":"abc"}"#,
    ] {
        assert!(serde_json::from_str::<Intersection>(input).is_err(), "{input}");
        assert!(serde_json::from_str::<Reversed>(input).is_err(), "{input}");
        assert!(serde_json::from_str::<Inline>(&format!(r#"{{"value":{input}}}"#)).is_err());
        assert!(serde_json::from_str::<IdenticalComposites>(&format!(r#"{{"value":{input}}}"#)).is_err());
    }
    assert!(serde_json::from_str::<SingleClosed>(r#"{"value":{"flag":true}}"#).is_ok());
    assert!(serde_json::from_str::<SingleClosed>(r#"{"value":{"extra":true}}"#).is_err());
    for input in [r#"{"ratio":null}"#, r#"{"ratio":3.0}"#, r#"{"ratio":4.5}"#] {
        assert!(serde_json::from_str::<NullableIntersection>(input).is_ok(), "{input}");
    }
    for input in [r#"{"ratio":2.5}"#, r#"{"ratio":3.25}"#, r#"{"ratio":5.0}"#, "{}"] {
        assert!(serde_json::from_str::<NullableIntersection>(input).is_err(), "{input}");
    }
}

#[test]
fn nullable_form_values_preserve_scalar_conversion() {
    use generated::nullable::Nullable;

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Values {
        count: Nullable<i64>,
        enabled: Nullable<bool>,
        ratio: Nullable<f64>,
    }

    let form = "count=3&enabled=true&ratio=1.5";
    let expected = Values {
        count: Nullable::Value(3),
        enabled: Nullable::Value(true),
        ratio: Nullable::Value(1.5_f64),
    };
    let parsed: Values = serde_urlencoded::from_str(form).expect("nullable form scalars");
    assert_eq!(parsed, expected);
    assert_eq!(serde_urlencoded::to_string(&parsed).expect("serialize form"), form);
    let wrapped: Nullable<Values> = serde_urlencoded::from_str(form).expect("nullable form object");
    assert_eq!(wrapped, Nullable::Value(expected));
    assert_eq!(serde_urlencoded::to_string(&wrapped).expect("serialize object"), form);
    for input in ["enabled=true&ratio=1.5", "count=bad&enabled=true&ratio=1.5"] {
        assert!(serde_urlencoded::from_str::<Values>(input).is_err());
    }
    assert!(serde_json::from_str::<Values>(r#"{"enabled":true,"ratio":1.5}"#).is_err());
}

#[test]
fn nullable_custom_types_skip_inherited_constraints_and_serde() {
    use generated::nullable::Account;

    for value in [serde_json::Value::Null, serde_json::json!(1_i64)] {
        let input = serde_json::json!({
            "id": "a",
            "deactivated_at": null,
            "custom_allof": value,
            "custom_chain": value,
            "local": {"ignored": true}
        });
        let account: Account = serde_json::from_value(input).expect("custom integer or null");
        assert!(account.local.is_none());
        assert!(account.skipped_default.is_empty());
        let output = serde_json::to_value(account).expect("serialize custom fields");
        assert_eq!(output["custom_allof"], value);
        assert_eq!(output["custom_chain"], value);
        assert!(output.get("local").is_none());
        assert!(output.get("skipped_default").is_none());
    }
    for field in ["custom_allof", "custom_chain"] {
        let mut input = serde_json::json!({"id": "a", "deactivated_at": null});
        input[field] = serde_json::json!("not an integer");
        assert!(serde_json::from_value::<Account>(input).is_err());
    }
}

macro_rules! inline_nullable_runtime_tests {
    ($name:ident, $module:ident) => {
        #[test]
        fn $name() {
            use generated::$module::*;

            #[derive(Clone)]
            struct Service;

            impl Api for Service {
                async fn array(&self, body: Nullable<Vec<Nullable<String>>>) -> ArrayResponse {
                    return ArrayResponse::Ok(body);
                }

                async fn scalar(&self, body: Nullable<i64>) -> ScalarResponse {
                    return ScalarResponse::Ok(body);
                }

                async fn map(
                    &self,
                    body: Nullable<std::collections::HashMap<String, Nullable<bool>>>,
                ) -> MapResponse {
                    return MapResponse::Ok(body);
                }

                async fn alias(&self, body: Nullable<String>) -> AliasResponse {
                    return AliasResponse::Ok(body);
                }
            }

            let _router: axum::Router = router(Service);
            for input in [serde_json::json!(null), serde_json::json!([null, "value"])] {
                let body = serde_json::from_value::<Nullable<Vec<Nullable<String>>>>(input.clone())
                    .expect("nullable array");
                let ArrayResponse::Ok(body) = ArrayResponse::Ok(body);
                assert_eq!(serde_json::to_value(body).expect("serialize array response"), input);
            }
            for input in [serde_json::json!(null), serde_json::json!(4_i64)] {
                let body = serde_json::from_value::<Nullable<i64>>(input.clone()).expect("nullable integer");
                let ScalarResponse::Ok(body) = ScalarResponse::Ok(body);
                assert_eq!(serde_json::to_value(body).expect("serialize scalar response"), input);
            }
            for input in [serde_json::json!(null), serde_json::json!({"a": null, "b": true})] {
                let body = serde_json::from_value::<Nullable<std::collections::HashMap<String, Nullable<bool>>>>(
                    input.clone(),
                )
                .expect("nullable map");
                let MapResponse::Ok(body) = MapResponse::Ok(body);
                assert_eq!(serde_json::to_value(body).expect("serialize map response"), input);
            }
            for input in [serde_json::json!([1_i64]), serde_json::json!({}), serde_json::json!("bad")] {
                assert!(serde_json::from_value::<Nullable<Vec<Nullable<String>>>>(input).is_err());
            }
            assert!(serde_json::from_value::<Nullable<i64>>(serde_json::json!("bad")).is_err());
            assert!(
                serde_json::from_value::<Nullable<std::collections::HashMap<String, Nullable<bool>>>>(
                    serde_json::json!({"a": "bad"})
                )
                .is_err()
            );
        }
    };
}

inline_nullable_runtime_tests!(inline_nullable_flat_json_round_trips, combined_inline_nullable);
inline_nullable_runtime_tests!(
    inline_nullable_package_json_round_trips,
    package_combined_inline_nullable
);

#[test]
fn nullable_inline_and_referenced_bodies_have_the_same_json_type() {
    use generated::package_nullable::Nullable;
    use generated::package_nullable::NullableArray;
    use generated::package_nullable::ParityResponse;
    use generated::package_nullable::Plain;
    use generated::package_nullable::WrappedResponse;

    for input in [serde_json::json!(null), serde_json::json!([null, "value"])] {
        let inline: Nullable<Vec<Nullable<String>>> = serde_json::from_value(input.clone()).expect("inline array");
        let referenced: NullableArray = inline;
        let ParityResponse::Ok(body) = ParityResponse::Ok(referenced);
        assert_eq!(serde_json::to_value(body).expect("referenced response"), input);
    }
    for input in [serde_json::json!(null), serde_json::json!({"name": "value"})] {
        let body: Nullable<Plain> = serde_json::from_value(input.clone()).expect("nullable reference");
        let WrappedResponse::Ok(body) = WrappedResponse::Ok(body);
        assert_eq!(serde_json::to_value(body).expect("wrapped response"), input);
    }
    assert!(serde_json::from_value::<Nullable<Plain>>(serde_json::json!({})).is_err());
}

#[test]
fn nullable_presence_round_trips() {
    use generated::nullable::Account;
    use generated::nullable::Nullable;

    let base = serde_json::json!({"id": "a", "deactivated_at": null});
    let account: Account = serde_json::from_value(base.clone()).expect("required nullable null");
    assert!(matches!(account.deactivated_at, Nullable::Null));
    assert_eq!(account.skipped_on.to_string(), "1970-01-01");
    assert!(account.nickname.is_none());
    assert!(account.patch.is_none());
    assert!(matches!(account.fallback, Nullable::Value(ref value) if value == "fallback"));
    assert!(matches!(
        account.enum_default,
        Nullable::Value(generated::nullable::AccountEnumDefault::Active)
    ));
    assert!(account.null_default.is_none());
    assert!(account.ignored_default.is_none());
    assert!(matches!(account.empty_list, Nullable::Value(ref value) if value.is_empty()));
    for (wire, values) in [
        ("nickname", vec![serde_json::json!("name")]),
        ("plain", vec![serde_json::json!({"name": "n"})]),
        ("plain_state", vec![serde_json::json!("active")]),
        ("patch", vec![serde_json::Value::Null, serde_json::json!("name")]),
        ("bounded", vec![serde_json::Value::Null, serde_json::json!(2_i32)]),
        ("only_null", vec![serde_json::Value::Null]),
        ("out_of_range", vec![serde_json::Value::Null]),
        ("labels", vec![serde_json::json!([null, "name"])]),
        ("values", vec![serde_json::json!({"a": null, "b": "name"})]),
        (
            "nullable_list",
            vec![serde_json::Value::Null, serde_json::json!(["name"])],
        ),
        (
            "nullable_map",
            vec![serde_json::Value::Null, serde_json::json!({"key": "name"})],
        ),
        (
            "child",
            vec![serde_json::Value::Null, serde_json::json!({"name": "n", "child": null})],
        ),
        ("state", vec![serde_json::Value::Null, serde_json::json!("active")]),
        ("text", vec![serde_json::Value::Null, serde_json::json!("name")]),
        ("direct_text", vec![serde_json::Value::Null, serde_json::json!("name")]),
        ("wrapped_text", vec![serde_json::Value::Null, serde_json::json!("name")]),
        ("nested_text", vec![serde_json::Value::Null, serde_json::json!("name")]),
        (
            "nested_plain_text",
            vec![serde_json::Value::Null, serde_json::json!("name")],
        ),
        (
            "inline_wrapped_text",
            vec![serde_json::Value::Null, serde_json::json!("name")],
        ),
        (
            "reference",
            vec![serde_json::Value::Null, serde_json::json!({"name": "n"})],
        ),
        (
            "inline",
            vec![serde_json::Value::Null, serde_json::json!({"name": "n"})],
        ),
        ("custom", vec![serde_json::Value::Null, serde_json::json!("name")]),
        ("fallback", vec![serde_json::Value::Null, serde_json::json!("custom")]),
    ] {
        for value in values {
            let mut input = base.clone();
            input[wire] = value.clone();
            let parsed: Account = serde_json::from_value(input).expect(wire);
            let output = serde_json::to_value(parsed).expect("serialize");
            assert_eq!(output.get(wire), Some(&value), "{wire}");
        }
    }
    let output = serde_json::to_value(account).expect("serialize absent fields");
    assert!(output.get("patch").is_none());
    assert!(output.get("nickname").is_none());
    for (wire, value) in [
        ("nickname", serde_json::Value::Null),
        ("plain", serde_json::Value::Null),
        ("plain_state", serde_json::Value::Null),
        ("patch", serde_json::json!("x")),
        ("bounded", serde_json::json!(0_i32)),
        ("only_null", serde_json::json!(1_i32)),
        ("out_of_range", serde_json::json!(i32::MIN)),
        ("id", serde_json::Value::Null),
        ("direct_text", serde_json::json!("x")),
        ("wrapped_text", serde_json::json!("x")),
        ("inline_wrapped_text", serde_json::json!("x")),
        ("nested_text", serde_json::json!("x")),
        ("nested_plain_text", serde_json::json!("x")),
        ("labels", serde_json::json!([null, null])),
        ("nullable_list", serde_json::json!([])),
        ("nullable_list", serde_json::json!([null])),
        ("nullable_map", serde_json::json!({})),
        ("nullable_map", serde_json::json!({"key": null})),
    ] {
        let mut input = base.clone();
        input[wire] = value;
        assert!(serde_json::from_value::<Account>(input).is_err(), "{wire}");
    }
    for wire in ["id", "deactivated_at"] {
        let mut input = base.clone();
        input.as_object_mut().expect("object").remove(wire);
        assert!(serde_json::from_value::<Account>(input).is_err(), "{wire}");
    }
}

#[test]
fn nullable_aliases_have_one_typed_null_state() {
    use generated::nullable::*;

    let text: WrappedText = Nullable::Value("value".to_owned());
    let _: Nullable<String> = text;
    let custom: CustomChain = Nullable::Value(3_i64);
    let _: Nullable<i64> = custom;
    let directional: DirectionalAliasRequest = Nullable::Value(DirectionalValueRequest {
        secret: "secret".to_owned(),
        value: Nullable::Null,
        next: None,
    });
    let _: DirectionalRequest = directional;

    let mut account: Account =
        serde_json::from_value(serde_json::json!({"id": "a", "deactivated_at": null})).expect("account");
    for field in [
        &mut account.wrapped_text,
        &mut account.inline_wrapped_text,
        &mut account.nested_text,
        &mut account.nested_plain_text,
    ] {
        assert_eq!(*field, None);
        *field = Some(Nullable::Null);
        assert_eq!(*field, Some(Nullable::<String>::Null));
        *field = Some(Nullable::Value("value".to_owned()));
    }
    let output = serde_json::to_value(account).expect("serialize values");
    assert_eq!(output["wrapped_text"], "value");

    let account: Account = serde_json::from_value(serde_json::json!({
        "id": "a",
        "deactivated_at": null,
        "wrapped_text": null,
        "inline_wrapped_text": null,
        "nested_text": null,
        "nested_plain_text": null
    }))
    .expect("explicit nulls");
    for field in [
        account.wrapped_text,
        account.inline_wrapped_text,
        account.nested_text,
        account.nested_plain_text,
    ] {
        assert_eq!(field, Some(Nullable::<String>::Null));
    }
}

#[test]
fn required_nullable_references_and_constraints_require_presence() {
    use generated::nullable::RequiredValues;

    let base = serde_json::json!({
        "plain": "value", "text": null, "state": null, "node": null,
        "bounded": null, "defaulted": null
    });
    let parsed: RequiredValues = serde_json::from_value(base.clone()).expect("present nulls");
    assert_eq!(serde_json::to_value(parsed).expect("serialize"), base);
    for wire in ["plain", "text", "state", "node", "bounded", "defaulted"] {
        let mut input = base.clone();
        input.as_object_mut().expect("object").remove(wire);
        assert!(serde_json::from_value::<RequiredValues>(input).is_err(), "{wire}");
    }
    for (wire, value) in [("text", serde_json::json!("x")), ("bounded", serde_json::json!(0_i32))] {
        let mut input = base.clone();
        input[wire] = value;
        assert!(serde_json::from_value::<RequiredValues>(input).is_err(), "{wire}");
    }
}

#[test]
fn nullable_named_types_accept_null_outside_properties() {
    use generated::nullable::Node;
    use generated::nullable::NullableCode;
    use generated::nullable::NullableState;
    use generated::nullable::NullableText;
    use generated::nullable::NullableUnion;
    use generated::nullable::TextAlias;

    assert!(serde_json::from_str::<Node>("null").is_ok());
    assert!(serde_json::from_str::<NullableState>("null").is_ok());
    assert!(serde_json::from_str::<NullableText>("null").is_ok());
    assert!(serde_json::from_str::<TextAlias>("null").is_ok());
    assert!(serde_json::from_str::<NullableUnion>("null").is_ok());
    assert!(serde_json::from_str::<NullableUnion>("1").is_ok());
    assert!(serde_json::from_str::<NullableUnion>("\"value\"").is_ok());
    assert!(serde_json::from_str::<NullableState>("\"unknown\"").is_err());
    assert!(serde_json::from_str::<NullableCode>("null").is_ok());
    assert!(serde_json::from_str::<NullableCode>("1").is_ok());
    assert!(serde_json::from_str::<NullableCode>("3").is_err());
}

#[test]
fn nullable_directional_models_retain_presence_and_recursion() {
    use generated::nullable::DirectionalRequest;
    use generated::nullable::DirectionalResponse;

    for value in [
        serde_json::Value::Null,
        serde_json::json!({"secret": "s", "value": null, "next": null}),
    ] {
        let parsed: DirectionalRequest = serde_json::from_value(value.clone()).expect("request");
        assert_eq!(serde_json::to_value(parsed).expect("serialize"), value);
    }
    for value in [
        serde_json::Value::Null,
        serde_json::json!({"id": "i", "value": null, "next": null}),
    ] {
        let parsed: DirectionalResponse = serde_json::from_value(value.clone()).expect("response");
        assert_eq!(serde_json::to_value(parsed).expect("serialize"), value);
    }
    assert!(serde_json::from_value::<DirectionalRequest>(serde_json::json!({"secret": "s"})).is_err());
    assert!(serde_json::from_value::<DirectionalResponse>(serde_json::json!({"id": "i"})).is_err());
}

mod generated {
    #[path = "allof_merge.rs"]
    pub mod allof_merge;
    #[path = "anyof_untagged.rs"]
    pub mod anyof_untagged;
    #[path = "array_types.rs"]
    pub mod array_types;
    #[path = "client_auth.rs"]
    pub mod client_auth;
    #[path = "client_form_response.rs"]
    pub mod client_form_response;
    #[path = "client_multipart_request.rs"]
    pub mod client_multipart_request;
    #[path = "client_negotiated_request.rs"]
    pub mod client_negotiated_request;
    #[path = "client_negotiated_response.rs"]
    pub mod client_negotiated_response;
    #[path = "client_union_traits.rs"]
    pub mod client_union_traits;
    #[path = "client_widgets.rs"]
    pub mod client_widgets;
    #[path = "combined_inline_nullable.rs"]
    pub mod combined_inline_nullable;
    #[path = "combined_keyword_operations.rs"]
    pub mod combined_keyword_operations;
    #[path = "combined_prelude_value_names.rs"]
    pub mod combined_prelude_value_names;
    #[path = "combined_read_write_only.rs"]
    pub mod combined_read_write_only;
    #[path = "combined_response_name_collision.rs"]
    pub mod combined_response_name_collision;
    #[path = "combined_server_client.rs"]
    pub mod combined_server_client;
    #[path = "combined_x_rust_derive.rs"]
    pub mod combined_x_rust_derive;
    #[path = "ext_vendor_extensions.rs"]
    pub mod ext_vendor_extensions;
    #[path = "ext_x_rust_derive.rs"]
    pub mod ext_x_rust_derive;
    #[path = "ext_x_rust_type.rs"]
    pub mod ext_x_rust_type;
    #[path = "freeform_any.rs"]
    pub mod freeform_any;
    #[path = "integer_formats.rs"]
    pub mod integer_formats;
    #[path = "map_alias.rs"]
    pub mod map_alias;
    #[path = "metadata_docs.rs"]
    pub mod metadata_docs;
    #[path = "nullable.rs"]
    pub mod nullable;
    #[path = "number_formats.rs"]
    pub mod number_formats;
    #[path = "object_additional_properties.rs"]
    pub mod object_additional_properties;
    #[path = "object_deny_unknown_fields.rs"]
    pub mod object_deny_unknown_fields;
    #[path = "package_combined_inline_nullable.rs"]
    pub mod package_combined_inline_nullable;
    #[path = "package_nullable.rs"]
    pub mod package_nullable;
    #[path = "server_union_traits.rs"]
    pub mod server_union_traits;
    #[path = "union_duplicate.rs"]
    pub mod union_duplicate;
    #[path = "union_prelude_names.rs"]
    pub mod union_prelude_names;
    #[path = "union_semantics.rs"]
    pub mod union_semantics;

    #[path = "compose_shared.rs"]
    pub mod compose_shared;
    #[path = "object_nested_inline.rs"]
    pub mod object_nested_inline;
    #[path = "object_optional_required.rs"]
    pub mod object_optional_required;
    #[path = "oneof_discriminator.rs"]
    pub mod oneof_discriminator;
    #[path = "oneof_untagged.rs"]
    pub mod oneof_untagged;
    #[path = "oneof_variant_naming.rs"]
    pub mod oneof_variant_naming;
    #[path = "prelude_result_name.rs"]
    pub mod prelude_result_name;
    #[path = "prelude_value_names.rs"]
    pub mod prelude_value_names;
    #[path = "primitive_scalars.rs"]
    pub mod primitive_scalars;
    #[path = "read_write_only.rs"]
    pub mod read_write_only;
    #[path = "recursive_schema.rs"]
    pub mod recursive_schema;
    #[path = "ref_local.rs"]
    pub mod ref_local;
    #[path = "schema_defaults.rs"]
    pub mod schema_defaults;
    #[path = "server_component_body_ref.rs"]
    pub mod server_component_body_ref;
    #[path = "server_component_param_ref.rs"]
    pub mod server_component_param_ref;
    #[path = "server_component_param_ref_pet.rs"]
    pub mod server_component_param_ref_pet;
    #[path = "server_cookie_params.rs"]
    pub mod server_cookie_params;
    #[path = "server_default_range_responses.rs"]
    pub mod server_default_range_responses;
    #[path = "server_filtering.rs"]
    pub mod server_filtering;
    #[path = "server_form_body.rs"]
    pub mod server_form_body;
    #[path = "server_header_params.rs"]
    pub mod server_header_params;
    #[path = "server_json_charset.rs"]
    pub mod server_json_charset;
    #[path = "server_multi_content_request.rs"]
    pub mod server_multi_content_request;
    #[path = "server_multi_content_response.rs"]
    pub mod server_multi_content_response;
    #[path = "server_multipart_body.rs"]
    pub mod server_multipart_body;
    #[path = "server_petstore.rs"]
    pub mod server_petstore;
    #[path = "server_prune.rs"]
    pub mod server_prune;
    #[path = "server_query_params.rs"]
    pub mod server_query_params;
    #[path = "server_refs.rs"]
    pub mod server_refs;
    #[path = "server_response_headers.rs"]
    pub mod server_response_headers;
    #[path = "server_text_body.rs"]
    pub mod server_text_body;
    #[path = "server_urls.rs"]
    pub mod server_urls;

    #[path = "integer_enum.rs"]
    pub mod integer_enum;
    #[path = "multi_spec_compose.rs"]
    pub mod multi_spec_compose;
    #[path = "oas31_schema_keywords.rs"]
    pub mod oas31_schema_keywords;
    #[path = "server_auth.rs"]
    pub mod server_auth;
    #[path = "server_xfile_refs.rs"]
    pub mod server_xfile_refs;
    #[path = "string_enum.rs"]
    pub mod string_enum;
    #[path = "string_formats.rs"]
    pub mod string_formats;
    #[path = "type_name_collisions.rs"]
    pub mod type_name_collisions;
    #[path = "value_constraints.rs"]
    pub mod value_constraints;

    // The same fixtures emitted as a module tree. Mounting the root file pulls
    // in every child, which is what proves the split output resolves: the
    // `#[path]` declarations find their files, each module imports the names it
    // uses, and every name a sibling module needs is visible enough to reach it.
    // The flat modules above cannot show any of that.
    #[path = "package_combined_keyword_operations.rs"]
    pub mod package_combined_keyword_operations;
    #[path = "package_combined_prelude_value_names.rs"]
    pub mod package_combined_prelude_value_names;
    #[path = "package_combined_response_name_collision.rs"]
    pub mod package_combined_response_name_collision;
    #[path = "package_combined_server_client.rs"]
    pub mod package_combined_server_client;
    #[path = "package_combined_x_rust_derive.rs"]
    pub mod package_combined_x_rust_derive;
}

#[test]
fn date_formats_round_trip_as_rfc_3339() {
    use generated::oneof_variant_naming::Formats;
    use generated::string_formats::FullDate;
    use generated::string_formats::StringFormats;

    let formats = |date: &str, date_time: &str| {
        return serde_json::json!({
            "plain": "text",
            "date": date,
            "date_time": date_time,
            "byte": "",
            "binary": [],
            "password": "secret",
            "uuid": "00000000-0000-0000-0000-000000000000",
            "email": "a@example.com",
        });
    };
    let model: StringFormats =
        serde_json::from_value(formats("2024-02-29", "2024-02-29T23:30:00.5+02:00")).expect("accepted payload");
    let output = serde_json::to_value(&model).expect("serialized payload");
    assert_eq!(output["date"], "2024-02-29");
    assert_eq!(output["date_time"], "2024-02-29T21:30:00.5Z");
    assert!(serde_json::from_value::<StringFormats>(formats("2024-02-29", "9999-12-31T23:59:59Z")).is_err());
    for date in [
        "2024-02-29T21:30:00",
        "2024-02-29T10:00:00Z",
        "2024-02-29T21:30:00+02:00",
        "20240229",
        "2024-02-30",
    ] {
        let input = formats(date, "2024-02-29T21:30:00Z");
        assert!(serde_json::from_value::<StringFormats>(input).is_err(), "{date}");
    }

    let mut shapes = formats("2024-02-29", "2024-02-29T21:30:00Z");
    shapes["optional_date"] = serde_json::json!("2024-03-01");
    shapes["date_list"] = serde_json::json!(["2024-03-02"]);
    shapes["date_map"] = serde_json::json!({"due": "2024-03-03"});
    let model: StringFormats = serde_json::from_value(shapes.clone()).expect("date shapes");
    assert_eq!(serde_json::to_value(&model).expect("serialized shapes"), shapes);
    for (key, value) in [
        ("optional_date", serde_json::json!("2024-03-01T00:00:00")),
        ("date_list", serde_json::json!(["2024-03-02T00:00:00"])),
        ("date_map", serde_json::json!({"due": "2024-03-03T00:00:00+02:00"})),
    ] {
        let mut input = shapes.clone();
        input[key] = value;
        assert!(serde_json::from_value::<StringFormats>(input).is_err(), "{key}");
    }

    let day: FullDate = "2024-02-29".parse().expect("full date");
    let civil: jiff::civil::Date = day.into();
    assert_eq!(civil, jiff::civil::date(2024, 2, 29));
    assert_eq!(FullDate::try_from(civil).expect("in range"), day);
    assert!(FullDate::try_from(jiff::civil::date(-1, 1, 1)).is_err());
    assert_eq!(day.year(), 2024);
    assert_eq!(day.to_string(), "2024-02-29");
    assert!(" 2024-02-29".parse::<FullDate>().is_err());

    let date: Formats = serde_json::from_str(r#""2024-02-29""#).expect("date");
    assert!(matches!(date, Formats::Date(_)), "{date:?}");
    for input in [r#""2024-02-29T21:30:00Z""#, r#""2024-02-29T21:30:00+02:00""#] {
        let date_time: Formats = serde_json::from_str(input).expect(input);
        assert!(matches!(date_time, Formats::DateTime(_)), "{input}");
    }
    for input in [
        r#""2024-02-30""#,
        r#""2024-02-29T25:00:00Z""#,
        r#""2024-02-29T21:30:00""#,
    ] {
        assert!(serde_json::from_str::<Formats>(input).is_err(), "{input}");
    }
}

#[test]
fn byte_strings_round_trip_as_base64() {
    use generated::string_formats::Base64Bytes;
    use generated::string_formats::StringFormats;

    let formats = |byte: serde_json::Value| {
        return serde_json::from_value::<StringFormats>(serde_json::json!({
            "plain": "text",
            "date": "2024-02-29",
            "date_time": "2024-02-29T21:30:00Z",
            "byte": byte,
            "binary": [],
            "password": "secret",
            "uuid": "00000000-0000-0000-0000-000000000000",
            "email": "a@example.com",
        }));
    };
    for input in ["aGVsbG8=", "aGVsbG8"] {
        let model = formats(serde_json::json!(input)).expect(input);
        assert_eq!(model.byte.as_slice(), b"hello", "{input}");
        let output = serde_json::to_value(&model).expect("serialized payload");
        assert_eq!(output["byte"], "aGVsbG8=", "{input}");
    }
    for input in [serde_json::json!("aGVsbG8*"), serde_json::json!([104_u8, 105_u8])] {
        assert!(formats(input.clone()).is_err(), "{input}");
    }

    let bytes = Base64Bytes::from(b"hi".to_vec());
    assert_eq!(bytes.to_string(), "aGk=");
    assert_eq!("aGk=".parse::<Base64Bytes>().expect("base64"), bytes);
    assert_eq!(bytes.len(), 2);
    assert_eq!(Vec::<u8>::from(bytes), b"hi".to_vec());
}

#[test]
fn nullable_dates_and_date_parameters_are_strict() {
    use generated::combined_server_client::ListOrdersByDayQuery;
    use generated::nullable::Account;
    use generated::nullable::Nullable;

    let account = |renewed_on: serde_json::Value| {
        return serde_json::from_value::<Account>(serde_json::json!({
            "id": "a",
            "deactivated_at": null,
            "renewed_on": renewed_on,
        }));
    };
    assert!(matches!(
        account(serde_json::json!(null)).expect("null").renewed_on,
        Some(Nullable::Null)
    ));
    let renewed = account(serde_json::json!("2024-02-29")).expect("date").renewed_on;
    assert!(matches!(renewed, Some(Nullable::Value(day)) if day.to_string() == "2024-02-29"));
    assert!(account(serde_json::json!("2024-02-29T00:00:00")).is_err());

    let query: ListOrdersByDayQuery = serde_urlencoded::from_str("until=2024-02-29").expect("query");
    assert_eq!(query.until.expect("until").to_string(), "2024-02-29");
    assert!(serde_urlencoded::from_str::<ListOrdersByDayQuery>("until=2024-02-29T00:00:00").is_err());
}

#[test]
fn union_models_do_not_shadow_prelude_traits_or_types() {
    use generated::union_prelude_names::PreludeAny;
    use generated::union_prelude_names::PreludeOne;
    use generated::union_prelude_names::Result;
    use generated::union_prelude_names::TryFrom;

    let text: TryFrom = "text".to_owned();
    let other: Result = text.clone();
    assert!(serde_json::from_value::<PreludeOne>(serde_json::json!(text)).is_ok());
    assert!(serde_json::from_value::<PreludeOne>(serde_json::json!(true)).is_ok());
    let model = PreludeAny::try_from(serde_json::json!(other)).expect("string alternative matches");
    assert_eq!(model.as_result().expect("decode string"), "text");
    assert!(serde_json::from_str::<PreludeAny>("false").is_ok());
    assert!(PreludeAny::try_from(serde_json::json!(42_i32)).is_err());
}

#[test]
fn oneof_counts_successful_rust_deserializations() {
    use generated::union_semantics::Numeric;

    for json in ["null", "true", "\"text\"", "1"] {
        assert!(serde_json::from_str::<Numeric>(json).is_err(), "{json}");
    }
    for json in ["1.0", "1.5"] {
        assert!(matches!(
            serde_json::from_str::<Numeric>(json).expect("only f64 decodes"),
            Numeric::F64(_)
        ));
    }
}

#[test]
fn oneof_disjoint_schema_bounds_remain_ambiguous_rust_aliases() {
    use generated::union_semantics::High;
    use generated::union_semantics::Low;
    use generated::union_semantics::Ranges;

    for value in [0_u64, 10, 11, 20, 21] {
        let json = serde_json::json!(value);
        assert!(serde_json::from_value::<Low>(json.clone()).is_ok());
        assert!(serde_json::from_value::<High>(json.clone()).is_ok());
        assert!(serde_json::from_value::<Ranges>(json).is_err(), "{value}");
    }
}

#[test]
fn oneof_checks_required_properties_and_closed_objects() {
    use generated::union_semantics::ClosedChoice;
    use generated::union_semantics::Objects;

    for json in [r#"{}"#, r#"{"left":"a","right":"b"}"#, r#"{"left":null}"#] {
        assert!(serde_json::from_str::<Objects>(json).is_err(), "{json}");
    }
    assert!(serde_json::from_str::<Objects>(r#"{"left":"a","extra":42}"#).is_ok());
    assert!(serde_json::from_str::<ClosedChoice>(r#"{"left":"a","extra":42}"#).is_err());
    assert!(serde_json::from_str::<ClosedChoice>(r#"{"left":"a","right":"b"}"#).is_ok());
}

#[test]
fn union_decoding_checks_nested_unions_enums_and_merged_objects() {
    use generated::union_semantics::Colors;
    use generated::union_semantics::Composed;
    use generated::union_semantics::Nested;
    use generated::union_semantics::NestedAny;

    for json in [r#""blue""#, r#""unknown""#, "42"] {
        assert!(serde_json::from_str::<Colors>(json).is_err(), "{json}");
        assert!(serde_json::from_str::<Nested>(json).is_err(), "{json}");
    }
    for json in [r#""red""#, r#""green""#] {
        assert!(serde_json::from_str::<Colors>(json).is_ok(), "{json}");
        assert!(serde_json::from_str::<Nested>(json).is_ok(), "{json}");
    }
    assert!(serde_json::from_str::<Nested>("true").is_ok());
    assert!(serde_json::from_str::<NestedAny>(r#"{"left":"a","right":"b"}"#).is_ok());
    assert!(serde_json::from_str::<Composed>(r#"{"left":"a","tag":"tagged"}"#).is_ok());
    for json in [r#"{"left":"a"}"#, r#"{"left":"a","tag":"wrong"}"#] {
        assert!(serde_json::from_str::<Composed>(json).is_err(), "{json}");
    }
}

#[test]
fn discriminator_and_duplicate_alternatives_do_not_hide_overlap() {
    use generated::union_duplicate::Pet;
    use generated::union_semantics::Discriminated;
    use generated::union_semantics::DuplicateAny;

    assert!(serde_json::from_str::<Pet>(r#"{"meow":"yes"}"#).is_err());
    assert!(serde_json::from_str::<Pet>("{}").is_err());
    assert!(serde_json::from_str::<DuplicateAny>(r#"{"left":"a","extra":1}"#).is_ok());
    assert!(serde_json::from_str::<Discriminated>(r#"{"kind":"chosen","left":"a","right":"b"}"#).is_err());
    assert!(serde_json::from_str::<Discriminated>(r#"{"right":"b"}"#).is_ok());
    let chosen: Discriminated =
        serde_json::from_str(r#"{"left":"a"}"#).expect("mapping does not require a discriminator");
    assert!(matches!(&chosen, Discriminated::Chosen(_)));
    assert_eq!(
        serde_json::to_value(chosen).expect("serialize without added discriminator"),
        serde_json::json!({"left":"a"})
    );
}

#[test]
fn anyof_preserves_the_entire_json_value_and_exposes_all_matching_views() {
    use generated::union_semantics::RawObjects;

    let value = serde_json::json!({"left":"a","right":"b","extra":{"array":[null,true,1.5_f64]}});
    let model = RawObjects::try_from(value.clone()).expect("both alternatives match");
    assert_eq!(model.as_value(), &value);
    assert_eq!(model.as_left().expect("left view").left, "a");
    assert_eq!(model.as_right().expect("right view").right, "b");
    assert_eq!(serde_json::to_value(&model).expect("serialize"), value);
    let back: RawObjects = serde_json::from_value(value.clone()).expect("deserialize");
    assert_eq!(back.into_value(), value);
    let only_left = RawObjects::try_from(serde_json::json!({"left":"a"})).expect("left matches");
    let missing_right: Result<generated::union_semantics::Right, serde_json::Error> = only_left.as_right();
    assert!(missing_right.is_err());
    let no_match: Result<RawObjects, serde_json::Error> = RawObjects::try_from(serde_json::json!({}));
    assert!(no_match.is_err());
    assert!(serde_json::from_str::<RawObjects>("null").is_err());
}

#[test]
fn union_recursion_through_properties_consumes_input() {
    use generated::recursive_schema::Expression;

    for input in [
        serde_json::json!("leaf"),
        serde_json::json!({"nested": "leaf"}),
        serde_json::json!({"nested": {"nested": "leaf"}}),
    ] {
        let value: Expression = serde_json::from_value(input.clone()).expect("recursive expression");
        assert_eq!(serde_json::to_value(value).expect("serialize expression"), input);
    }
    assert!(serde_json::from_value::<Expression>(serde_json::json!({"nested": true})).is_err());
}

#[test]
fn inline_and_recursive_unions_decode_without_losing_json() {
    use generated::union_semantics::Containers;
    use generated::union_semantics::Recursive;

    let input = serde_json::json!({"choice":true,"raw":{"left":"a","right":"b","extra":1_i32}});
    let model: Containers = serde_json::from_value(input.clone()).expect("inline unions");
    assert_eq!(serde_json::to_value(model).expect("serialize"), input);
    for input in [serde_json::json!("leaf"), serde_json::json!(["leaf", ["nested"], []])] {
        let model: Recursive = serde_json::from_value(input.clone()).expect("recursive union");
        assert_eq!(model.into_value(), input);
    }

    assert!(serde_json::from_str::<Recursive>(r#"["leaf",42]"#).is_err());
}

#[test]
fn union_matching_uses_the_projected_request_and_response_types() {
    use generated::combined_read_write_only::UnionEnvelopeRequest;
    use generated::combined_read_write_only::UnionEnvelopeResponse;

    let request = serde_json::json!({"email":"a@example.test","password":"secret"});
    let response = serde_json::json!({"email":"a@example.test","id":"42"});
    let request = serde_json::json!({"exclusive":request,"inclusive":request});
    let response = serde_json::json!({"exclusive":response,"inclusive":response});
    let parsed: UnionEnvelopeRequest = serde_json::from_value(request.clone()).expect("request projection");
    assert_eq!(parsed.inclusive.as_value(), &request["inclusive"]);
    let parsed: UnionEnvelopeResponse = serde_json::from_value(response.clone()).expect("response projection");
    assert_eq!(parsed.inclusive.as_value(), &response["inclusive"]);
    assert!(serde_json::from_value::<UnionEnvelopeRequest>(response).is_err());
    assert!(serde_json::from_value::<UnionEnvelopeResponse>(request).is_err());
}

#[test]
fn union_matching_does_not_add_traits_to_foreign_payloads() {
    use generated::server_union_traits::InputExclusive;
    use generated::server_union_traits::InputInclusive;
    use generated::server_union_traits::OutputInclusive;

    let exclusive: InputExclusive = serde_json::from_str(r#""incoming""#).expect("non-Clone payload");
    match exclusive {
        InputExclusive::Incoming(payload) => assert_eq!(payload.0, "incoming"),
        InputExclusive::Bool(_) => panic!("expected the decoded foreign payload"),
    }
    let input: InputInclusive = serde_json::from_str(r#""incoming""#).expect("deserialize-only payload");
    let payload = input.as_incoming().expect("typed conversion");
    assert_eq!(payload.0, "incoming");
    for value in [serde_json::json!("outgoing"), serde_json::json!({"unvalidated":42_i32})] {
        let output = OutputInclusive::from(value.clone());
        assert_eq!(output.as_value(), &value);
        assert_eq!(serde_json::to_value(&output).expect("serialize-only payload"), value);
        assert_eq!(output.into_value(), value);
    }
}

#[test]
fn client_union_matching_keeps_foreign_traits_directional() {
    use generated::client_union_traits::InputInclusive;
    use generated::client_union_traits::OutputExclusive;
    use generated::client_union_traits::OutputInclusive;

    let exclusive: OutputExclusive = serde_json::from_str(r#""outgoing""#).expect("non-Clone response payload");
    match exclusive {
        OutputExclusive::Outgoing(payload) => assert_eq!(payload.0, "outgoing"),
        OutputExclusive::Bool(_) => panic!("expected the decoded foreign payload"),
    }
    let output: OutputInclusive = serde_json::from_str(r#""outgoing""#).expect("deserialize-only response");
    assert_eq!(output.as_outgoing().expect("typed conversion").0, "outgoing");
    let value = serde_json::json!({"unvalidated":true});
    let input = InputInclusive::from(value.clone());
    assert_eq!(serde_json::to_value(input).expect("serialize-only request"), value);
}

/// Stand-in for the foreign types the `ext_x_rust_derive` fixture points its
/// `x-rust-type` targets at (`crate::restricted`).
///
/// Each type here really does lack the traits its `x-rust-derive` key leaves out.
/// That makes the fixture a proof and not a snapshot: if the generator emits a
/// derive a target cannot satisfy, this test crate stops building.
#[allow(
    dead_code,
    reason = "test-only stand-in for the x-rust-derive fixture's foreign targets; nothing here is constructed"
)]
mod restricted {
    #[derive(serde::Serialize)]
    pub struct SerializeOnly(pub String);

    #[derive(serde::Deserialize)]
    pub struct DeserializeOnly(pub String);

    /// Declares `Debug` alone.
    #[derive(serde::Serialize, serde::Deserialize, Debug)]
    pub struct Opaque(pub String);

    /// Declares `Debug` and `Clone`.
    #[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
    pub struct Handle(pub String);

    /// Declares nothing. Serde only.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub struct Nothing(pub String);
}

/// Stand-in for the models crate the `server_refs` fixture's `import-mapping`
/// points its cross-file `$ref` bodies at (`crate::apimodel`). Real projects
/// generate this module from the referenced schema file; here a minimal struct
/// proves the emitted `crate::apimodel::CreateWidget` path resolves and that the
/// generated handler can decode it as a JSON body.
#[allow(
    dead_code,
    reason = "test-only stand-in for the models crate the server_refs fixture's import-mapping targets; only CreateWidget is constructed here"
)]
mod apimodel {
    #[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
    pub struct CreateWidget {
        pub name: String,
    }

    #[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
    pub struct NewThing {
        pub name: String,
    }
}

#[test]
fn untagged_enum_round_trips_through_serde() {
    use generated::oneof_discriminator;

    let payment = oneof_discriminator::Payment::Card(oneof_discriminator::Card {
        number: "4111".to_owned(),
    });
    let json = serde_json::to_string(&payment).expect("serialize");
    let back: oneof_discriminator::Payment = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(payment, back);
}

#[test]
fn a_constant_union_member_keeps_its_wire_value() {
    // A `oneOf` of constants is how a document writes a Rust enum whose
    // variants carry no data. The variant holds a hoisted single-value enum, so
    // the untagged enum writes the constant itself and not `null`.
    use generated::oneof_variant_naming;

    let red = oneof_variant_naming::Signal::Red(oneof_variant_naming::SignalRed::Red);
    let json = serde_json::to_string(&red).expect("serialize");
    assert_eq!(json, r#""red""#);

    // The member that carries data keeps the shape serde gives an externally
    // tagged variant, so a reader sees no difference from a hand-written enum.
    let other = oneof_variant_naming::Signal::Other(oneof_variant_naming::SignalOther {
        other: "flashing".to_owned(),
    });
    let json = serde_json::to_string(&other).expect("serialize");
    assert_eq!(json, r#"{"other":"flashing"}"#);
}

#[test]
fn optional_field_is_skipped_when_none() {
    use generated::object_optional_required;

    let profile = object_optional_required::Profile {
        id: "u1".to_owned(),
        nickname: None,
    };
    let json = serde_json::to_string(&profile).expect("serialize");
    assert_eq!(json, r#"{"id":"u1"}"#);
}

#[test]
fn a_direction_mark_splits_a_model_into_two_shapes() {
    use generated::read_write_only;

    // The request shape drops what only a response carries, so a payload the
    // client builds cannot state a server-assigned value.
    let request = read_write_only::AccountRequest {
        email: "a@example.com".to_owned(),
        password: "hunter2".to_owned(),
        nickname: "ann".to_owned(),
    };
    let json = serde_json::to_string(&request).expect("serialize");
    assert_eq!(
        json,
        r#"{"email":"a@example.com","password":"hunter2","nickname":"ann"}"#
    );

    // The response shape drops what only a request carries, and reading a
    // response that still holds it ignores the extra key.
    let response: read_write_only::AccountResponse = serde_json::from_str(
        r#"{"id":"3a1f9b0e-1c1a-4d0f-8b6f-2f9a4c5d6e70","email":"a@example.com","nickname":"ann","password":"hunter2"}"#,
    )
    .expect("deserialize");
    assert_eq!(response.email, "a@example.com");
    let json = serde_json::to_string(&response).expect("serialize");
    assert!(
        !json.contains("password"),
        "response shape wrote a write-only property: {json}"
    );
}

#[test]
fn a_holder_of_a_split_model_names_the_shape_of_its_direction() {
    use generated::read_write_only;

    let envelope = read_write_only::EnvelopeRequest {
        account: read_write_only::AccountRequest {
            email: "a@example.com".to_owned(),
            password: "hunter2".to_owned(),
            nickname: "ann".to_owned(),
        },
        accounts: None,
    };
    let json = serde_json::to_string(&envelope).expect("serialize");
    assert!(
        !json.contains("\"id\""),
        "request shape wrote a read-only property: {json}"
    );

    let list: read_write_only::AccountListResponse = serde_json::from_str(
        r#"[{"id":"3a1f9b0e-1c1a-4d0f-8b6f-2f9a4c5d6e70","email":"a@example.com","nickname":"ann"}]"#,
    )
    .expect("deserialize");
    assert_eq!(list.len(), 1);
}

#[test]
fn a_model_that_one_direction_reaches_keeps_its_name() {
    use generated::combined_read_write_only;

    // `AccountPage` is response-only, so it keeps its name and only its field
    // type follows the split of `Account`.
    let page = combined_read_write_only::AccountPage {
        items: vec![combined_read_write_only::AccountResponse {
            id: "3a1f9b0e-1c1a-4d0f-8b6f-2f9a4c5d6e70".to_owned(),
            email: "a@example.com".to_owned(),
        }],
    };
    assert_eq!(page.items.len(), 1);

    // `AuditEntry` is response-only and marks `token` `writeOnly`, so it keeps
    // its name and drops that property.
    let entry: combined_read_write_only::AuditEntry =
        serde_json::from_str(r#"{"action":"login","token":"t"}"#).expect("deserialize");
    let json = serde_json::to_string(&entry).expect("serialize");
    assert_eq!(json, r#"{"action":"login"}"#);

    // `AccountFilter` is request-only and marks `matched` `readOnly`, so it
    // keeps its name and drops that property.
    let filter = combined_read_write_only::AccountFilter {
        email: "a@example.com".to_owned(),
    };
    let json = serde_json::to_string(&filter).expect("serialize");
    assert_eq!(json, r#"{"email":"a@example.com"}"#);
}

#[test]
fn a_read_only_multipart_part_is_left_out_of_the_extractor() {
    use generated::combined_read_write_only;

    // `Avatar.checksum` is `readOnly`, and a multipart body only travels in a
    // request, so the extractor never reads that part.
    let body = combined_read_write_only::UploadAvatarMultipart { image: vec![1, 2, 3] };
    assert_eq!(body.image, vec![1, 2, 3]);
}

#[test]
fn generated_server_trait_implements_and_routes() {
    use generated::server_petstore;
    use server_petstore::Api;
    use server_petstore::CreatePetResponse;
    use server_petstore::DeletePetResponse;
    use server_petstore::Error;
    use server_petstore::GetPetResponse;
    use server_petstore::ListPetsResponse;
    use server_petstore::NewPet;
    use server_petstore::Pet;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn list_pets(&self) -> ListPetsResponse {
            return ListPetsResponse::Ok(Vec::new());
        }

        async fn create_pet(&self, body: NewPet) -> CreatePetResponse {
            return CreatePetResponse::Created(Pet {
                id: 1,
                name: body.name,
                tag: body.tag,
            });
        }

        async fn get_pet(&self, id: i64) -> GetPetResponse {
            return GetPetResponse::NotFound(Error {
                message: format!("no pet {id}"),
            });
        }

        async fn delete_pet(&self, _id: i64) -> DeletePetResponse {
            return DeletePetResponse::NoContent;
        }
    }

    // Building the router proves the native `async fn` trait, the response
    // enums' `IntoResponse`, and the handler wiring all type-check together.
    let _router: axum::Router = server_petstore::router(Service);
}

#[test]
fn generated_server_resolves_refs_and_import_mapping() {
    use generated::server_refs;
    use server_refs::Api;
    use server_refs::CreateWidgetResponse;
    use server_refs::ErrorBody;
    use server_refs::GetWidgetRawResponse;
    use server_refs::Widget;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn create_widget(&self, body: apimodel::CreateWidget) -> CreateWidgetResponse {
            if body.name.is_empty() {
                return CreateWidgetResponse::Unauthorized(ErrorBody {
                    message: "anonymous widgets are not allowed".to_owned(),
                });
            }
            return CreateWidgetResponse::Created(Widget {
                id: "w1".to_owned(),
                name: body.name,
            });
        }

        async fn get_widget_raw(&self, id: String) -> GetWidgetRawResponse {
            return GetWidgetRawResponse::Ok(serde_json::json!({ "id": id }));
        }
    }

    // The router builds only if the component-`$ref` response (`Unauthorized`),
    // the import-mapped body type (`crate::apimodel::CreateWidget`), and the
    // free-form `serde_json::Value` response all resolve and type-check.
    let _router: axum::Router = server_refs::router(Service);
}

#[test]
fn generated_server_accepts_query_params() {
    use generated::server_query_params;
    use server_query_params::Api;
    use server_query_params::Book;
    use server_query_params::ListBooksQuery;
    use server_query_params::ListBooksResponse;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn list_books(&self, query: ListBooksQuery) -> ListBooksResponse {
            let mut books = Vec::new();
            if query.available {
                let title = match query.author {
                    Some(author) => author,
                    None => "anon".to_owned(),
                };
                books.push(Book {
                    id: "b1".to_owned(),
                    title,
                });
            }
            return ListBooksResponse::Ok(books);
        }
    }

    // The query struct is read field-by-field above (required `available`,
    // optional `author`), and the router builds only if the generated
    // `axum_extra::extract::Query<ListBooksQuery>` extractor type-checks.
    let _router: axum::Router = server_query_params::router(Service);
}

#[test]
fn generated_server_accepts_header_params() {
    use generated::server_header_params;
    use server_header_params::Api;
    use server_header_params::GetWidgetsHeaders;
    use server_header_params::GetWidgetsResponse;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn get_widgets(&self, headers: GetWidgetsHeaders) -> GetWidgetsResponse {
            // Required headers are bare; optional ones are `Option<..>`. The
            // reserved `Authorization` header is absent from the struct.
            let _tenant: String = headers.x_tenant;
            let _request_id: String = headers.x_request_id;
            let _max_items: Option<i32> = headers.x_max_items;
            let _debug: Option<bool> = headers.x_debug;
            let _locale: Option<String> = headers.x_locale;
            return GetWidgetsResponse::Ok;
        }
    }

    // Building the router only type-checks if the generated `GetWidgetsHeaders`
    // satisfies axum's `FromRequestParts`, which is how the handler consumes it.
    let _router: axum::Router = server_header_params::router(Service);
}

#[test]
fn generated_server_supplies_status_for_default_and_range_responses() {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use generated::server_default_range_responses;
    use server_default_range_responses::Api;
    use server_default_range_responses::DeletePetResponse;
    use server_default_range_responses::Error;
    use server_default_range_responses::ListPetsResponse;
    use server_default_range_responses::Pet;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn list_pets(&self) -> ListPetsResponse {
            // Fixed `200` carries only the body; `5XX`/`default` carry the
            // concrete status the handler chooses.
            return ListPetsResponse::Status5xx(
                StatusCode::SERVICE_UNAVAILABLE,
                Error {
                    message: "down".to_owned(),
                },
            );
        }

        async fn delete_pet(&self, _id: i64) -> DeletePetResponse {
            return DeletePetResponse::Default(StatusCode::IM_A_TEAPOT);
        }
    }

    // The handler-supplied status code is the one the response actually renders.
    let ok = ListPetsResponse::Ok(Pet { id: 1 }).into_response();
    assert_eq!(ok.status(), StatusCode::OK);

    let range = ListPetsResponse::Status5xx(
        StatusCode::SERVICE_UNAVAILABLE,
        Error {
            message: "down".to_owned(),
        },
    )
    .into_response();
    assert_eq!(range.status(), StatusCode::SERVICE_UNAVAILABLE);

    let default = DeletePetResponse::Default(StatusCode::IM_A_TEAPOT).into_response();
    assert_eq!(default.status(), StatusCode::IM_A_TEAPOT);

    let _router: axum::Router = server_default_range_responses::router(Service);
}

#[test]
fn generated_server_accepts_cookie_params() {
    use generated::server_cookie_params;
    use server_cookie_params::Api;
    use server_cookie_params::GetWidgetsCookies;
    use server_cookie_params::GetWidgetsResponse;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn get_widgets(&self, cookies: GetWidgetsCookies) -> GetWidgetsResponse {
            // Required cookie is bare; optional is `Option<..>`.
            let _session: String = cookies.session;
            let _page_size: Option<i32> = cookies.page_size;
            return GetWidgetsResponse::Ok;
        }
    }

    // Building the router only type-checks if the generated `GetWidgetsCookies`
    // satisfies axum's `FromRequestParts`, which is how the handler consumes it.
    let _router: axum::Router = server_cookie_params::router(Service);
}

#[test]
fn generated_server_resolves_component_param_refs() {
    use generated::server_component_param_ref;
    use server_component_param_ref::Api;
    use server_component_param_ref::GetWidgetCookies;
    use server_component_param_ref::GetWidgetHeaders;
    use server_component_param_ref::GetWidgetQuery;
    use server_component_param_ref::GetWidgetResponse;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn get_widget(
            &self,
            id: String,
            query: GetWidgetQuery,
            headers: GetWidgetHeaders,
            cookies: GetWidgetCookies,
        ) -> GetWidgetResponse {
            // All four parameter locations resolved from component `$ref`s.
            let _id: String = id;
            let _verbose: Option<bool> = query.verbose;
            let _request_id: String = headers.x_request_id;
            let _session: Option<String> = cookies.session;
            return GetWidgetResponse::Ok;
        }
    }

    let _router: axum::Router = server_component_param_ref::router(Service);
}

#[test]
fn generated_server_resolves_component_body_ref() {
    use generated::server_component_body_ref;
    use server_component_body_ref::Api;
    use server_component_body_ref::CreateWidgetResponse;
    use server_component_body_ref::NewWidget;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn create_widget(&self, body: NewWidget) -> CreateWidgetResponse {
            let _name: String = body.name;
            return CreateWidgetResponse::Created;
        }
    }

    let _router: axum::Router = server_component_body_ref::router(Service);
}

#[test]
fn generated_server_resolves_cross_file_param_ref() {
    use generated::server_xfile_refs;
    use server_xfile_refs::Api;
    use server_xfile_refs::CreateThingResponse;
    use server_xfile_refs::ListThingsQuery;
    use server_xfile_refs::ListThingsResponse;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn list_things(&self, query: ListThingsQuery) -> ListThingsResponse {
            // The `pageSize` query param was resolved from `schemas/shared.yaml`
            // and lowered to its scalar type (`i32`).
            let _page_size: Option<i32> = query.page_size;
            return ListThingsResponse::Ok;
        }

        async fn create_thing(&self, body: apimodel::NewThing) -> CreateThingResponse {
            // The request body `$ref` targets `schemas/shared.yaml`, whose inner
            // `$ref` to `NewThing` is rewritten to the import-mapped module
            // (`crate::apimodel::NewThing`). The cross-file `404` response ref
            // resolves to a `NotFound` variant.
            let _name: String = body.name;
            return CreateThingResponse::NotFound;
        }
    }

    let _router: axum::Router = server_xfile_refs::router(Service);
}

/// Two runs of the generator compose one crate: `compose_shared.yaml` gives the
/// models, and `multi_spec_compose.yaml` gives the operations that carry them.
///
/// No stand-in stands between the two. Both sides are generated, so the test
/// fails to compile if the runs disagree on a name. `Parcel` carries an
/// `x-rust-name` for that reason: the models run emits `Shipment`, and the
/// operations run must reach the same name through the `import-mapping`.
#[test]
fn two_generator_runs_compose_one_crate() {
    use generated::compose_shared;
    use generated::multi_spec_compose;
    use multi_spec_compose::AcceptParcelResponse;
    use multi_spec_compose::Api;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn accept_parcel(&self, body: compose_shared::Shipment) -> AcceptParcelResponse {
            return AcceptParcelResponse::Created(compose_shared::ParcelReceipt {
                id: body.id,
                accepted: true,
            });
        }
    }

    let _router: axum::Router = multi_spec_compose::router(Service);

    // The body the handler takes is the type the other run wrote, so a payload
    // the models crate reads is a payload the operations crate accepts.
    let json = r#"{"id":"p-1","weight_kg":2.5}"#;
    let parcel: compose_shared::Shipment = serde_json::from_str(json).expect("read a parcel");
    assert_eq!(parcel.id, "p-1");
    assert_eq!(parcel.weight_kg, 2.5_f64);
}

#[test]
fn generated_server_writes_response_headers() {
    use axum::response::IntoResponse;
    use generated::server_response_headers;
    use server_response_headers::Api;
    use server_response_headers::GetWidgetsResponse;

    const SAMPLE_RATE_LIMIT_REMAINING: i32 = 42;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn get_widgets(&self) -> GetWidgetsResponse {
            return GetWidgetsResponse::Ok {
                body: vec!["w1".to_owned()],
                x_request_id: "abc-123".to_owned(),
                x_rate_limit_remaining: Some(SAMPLE_RATE_LIMIT_REMAINING),
            };
        }
    }

    // The `Ok` variant renders its headers into the response.
    let response = GetWidgetsResponse::Ok {
        body: vec!["w1".to_owned()],
        x_request_id: "abc-123".to_owned(),
        x_rate_limit_remaining: Some(SAMPLE_RATE_LIMIT_REMAINING),
    }
    .into_response();
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("x-request-id")
            .expect("missing x-request-id header"),
        "abc-123"
    );
    assert_eq!(
        response
            .headers()
            .get("x-ratelimit-remaining")
            .expect("missing x-ratelimit-remaining header")
            .to_str()
            .expect("header value is valid UTF-8"),
        SAMPLE_RATE_LIMIT_REMAINING.to_string()
    );

    // An unset optional header is absent.
    let response = GetWidgetsResponse::Ok {
        body: Vec::new(),
        x_request_id: "abc-123".to_owned(),
        x_rate_limit_remaining: None,
    }
    .into_response();
    assert!(response.headers().get("x-ratelimit-remaining").is_none());

    // The dynamic `Default` variant uses the handler-supplied status.
    let response = GetWidgetsResponse::Default {
        status: axum::http::StatusCode::BAD_GATEWAY,
        body: "boom".to_owned(),
        x_request_id: "abc-123".to_owned(),
    }
    .into_response();
    assert_eq!(response.status(), axum::http::StatusCode::BAD_GATEWAY);
    assert_eq!(
        response
            .headers()
            .get("x-request-id")
            .expect("missing x-request-id header"),
        "abc-123"
    );

    // Building the router proves the trait + handler wiring type-check.
    let _router: axum::Router = server_response_headers::router(Service);
}

#[test]
fn generated_server_handles_text_body() {
    use axum::response::IntoResponse;
    use generated::server_text_body;
    use server_text_body::Api;
    use server_text_body::EchoResponse;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn echo(&self, body: String) -> EchoResponse {
            return EchoResponse::Ok(body);
        }
    }

    // The `text/plain` request body extracts as a bare `String` (no `axum::Json`)
    // and the response renders the `String` directly.
    let response = EchoResponse::Ok("hi".to_owned()).into_response();
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    let _router: axum::Router = server_text_body::router(Service);
}

#[test]
fn generated_server_handles_form_body() {
    use axum::response::IntoResponse;
    use generated::server_form_body;
    use server_form_body::Api;
    use server_form_body::Credentials;
    use server_form_body::LoginResponse;
    use server_form_body::Session;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn login(&self, body: Credentials) -> LoginResponse {
            let _u: String = body.username;
            let _p: String = body.password;
            return LoginResponse::Ok(Session { token: "t".to_owned() });
        }
    }

    // The response renders the `Session` struct as an `axum::Form` body; the
    // router builds only if both the `axum::Form<Credentials>` request extractor
    // and the form response wrapper type-check (both derive Serialize/Deserialize).
    let response = LoginResponse::Ok(Session { token: "t".to_owned() }).into_response();
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    let _router: axum::Router = server_form_body::router(Service);
}

#[test]
fn generated_server_handles_multipart_body() {
    use generated::server_multipart_body;
    use server_multipart_body::Api;
    use server_multipart_body::UploadMultipart;
    use server_multipart_body::UploadResponse;

    #[derive(Clone)]
    struct Service;

    impl Api for Service {
        async fn upload(&self, body: UploadMultipart) -> UploadResponse {
            // File fields decode to `Vec<u8>`, scalars are parsed from the part
            // text (required ones bare, optional ones `Option<..>`).
            let _file: Vec<u8> = body.file;
            let _description: String = body.description;
            let _note: Option<String> = body.note;
            let _checksum: Option<server_multipart_body::Base64Bytes> = body.checksum;
            let _attempts: i64 = body.attempts;
            let _priority: Option<String> = body.priority;
            return UploadResponse::NoContent;
        }
    }

    // Building the router only type-checks if the generated `UploadMultipart`
    // struct satisfies axum's `FromRequest` (driving `axum::extract::Multipart`),
    // which is how the handler consumes the `multipart/form-data` body.
    let _router: axum::Router = server_multipart_body::router(Service);
}

/// Read a full HTTP/1.1 request (head and body) from a mock-server connection,
/// returning it as a lossy UTF-8 string so tests can assert on the request line,
/// headers, and body. Handles both `Content-Length` and `Transfer-Encoding:
/// chunked` framing, since `reqwest` can stream some bodies (for example, multipart)
/// without declaring a length up front.
#[allow(
    clippy::expect_used,
    reason = "test-support helper: panicking is the correct failure mode when a mock request can't be read"
)]
fn read_request(stream: &mut std::net::TcpStream) -> String {
    use std::io::BufRead;
    use std::io::Read;

    let mut reader = std::io::BufReader::new(stream);
    let mut head = String::new();
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).expect("read request line");
        if read == 0 {
            break;
        }
        let blank = line == "\r\n";
        head.push_str(&line);
        if blank {
            break;
        }
    }
    let transfer_encoding = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name.trim().eq_ignore_ascii_case("transfer-encoding") {
            return Some(value.trim().to_ascii_lowercase());
        }
        return None;
    });
    let mut body = Vec::new();
    if matches!(transfer_encoding.as_deref(), Some(encoding) if encoding.contains("chunked")) {
        loop {
            let mut size_line = String::new();
            reader.read_line(&mut size_line).expect("read chunk size");
            let size_str = size_line.trim_end_matches("\r\n").split(';').next().unwrap_or("");
            let size = usize::from_str_radix(size_str.trim(), 16).expect("parse chunk size");
            if size == 0 {
                let mut crlf = [0_u8; 2];
                reader.read_exact(&mut crlf).expect("read final chunk crlf");
                break;
            }
            let mut chunk = vec![0_u8; size];
            reader.read_exact(&mut chunk).expect("read chunk body");
            body.extend_from_slice(&chunk);
            let mut crlf = [0_u8; 2];
            reader.read_exact(&mut crlf).expect("read chunk crlf");
        }
    } else {
        let content_length = head
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.trim().eq_ignore_ascii_case("content-length") {
                    return value.trim().parse::<usize>().ok();
                }
                return None;
            })
            .unwrap_or(0);
        body.resize(content_length, 0_u8);
        if content_length > 0 {
            reader.read_exact(&mut body).expect("read request body");
        }
    }
    return format!("{head}{}", String::from_utf8_lossy(&body));
}

/// Build a canned HTTP/1.1 response with `Connection: close` (so the blocking
/// client opens a fresh socket per call), an optional `Content-Type`, any extra
/// headers, and a body whose length sets `Content-Length`.
fn response(status: &str, content_type: Option<&str>, extra: &[(&str, &str)], body: &str) -> String {
    let mut out = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {len}\r\n",
        len = body.len(),
    );
    if let Some(content_type) = content_type {
        out.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    for (name, value) in extra {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str("\r\n");
    out.push_str(body);
    return out;
}

/// Drive the generated blocking client against a tiny canned HTTP server to
/// prove its request building and response decoding behave at runtime (not just
/// compile). Each response sets `Connection: close` so the blocking client opens
/// a fresh socket per call, letting the mock accept them in order; the mock also
/// captures each raw request so the generated request-building can be asserted.
///
/// Coverage: query building, JSON request bodies + request headers, JSON
/// responses, a bodyless `404`, a `5XX` range dispatch carrying the status and a
/// decoded body, form request bodies, cookie headers, and a `text/plain` request
/// whose response carries a decoded body plus a parsed response header.
#[test]
fn generated_client_drives_requests_and_decodes_responses() {
    use std::net::TcpListener;

    use client_widgets::AddNoteResponse;
    use client_widgets::Client;
    use client_widgets::CreateWidgetHeaders;
    use client_widgets::CreateWidgetResponse;
    use client_widgets::DeleteWidgetCookies;
    use client_widgets::DeleteWidgetResponse;
    use client_widgets::GetWidgetResponse;
    use client_widgets::ListWidgetsQuery;
    use client_widgets::ListWidgetsResponse;
    use client_widgets::NewWidget;
    use client_widgets::ReplaceWidgetResponse;
    use generated::client_widgets;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let addr = listener.local_addr().expect("mock server addr");
    let base_url = format!("http://{addr}");

    let responses = vec![
        response(
            "200 OK",
            Some("application/json"),
            &[],
            r#"[{"id":"w9","name":"Chair"}]"#,
        ),
        response(
            "201 Created",
            Some("application/json"),
            &[("Location", "/widgets/w10")],
            r#"{"id":"w10","name":"Gizmo"}"#,
        ),
        response(
            "200 OK",
            Some("application/json"),
            &[],
            r#"{"id":"w1","name":"Widget One"}"#,
        ),
        response("404 Not Found", None, &[], ""),
        response(
            "503 Service Unavailable",
            Some("application/json"),
            &[],
            r#"{"code":"upstream","message":"down"}"#,
        ),
        response(
            "200 OK",
            Some("application/json"),
            &[],
            r#"{"id":"w1","name":"Renamed"}"#,
        ),
        response("204 No Content", None, &[], ""),
        response("201 Created", Some("text/plain"), &[("X-Note-Id", "note-7")], "stored"),
    ];

    let server = std::thread::spawn(move || {
        use std::io::Write;

        let mut received = Vec::with_capacity(responses.len());
        for response in &responses {
            let (mut stream, _) = listener.accept().expect("accept mock connection");
            received.push(read_request(&mut stream));
            stream.write_all(response.as_bytes()).expect("write mock response");
            stream.flush().expect("flush mock response");
        }
        return received;
    });

    let client = Client::new(base_url).expect("build client");

    let query = ListWidgetsQuery {
        q: Some("chair".to_owned()),
        tags: Some(vec!["a".to_owned(), "b".to_owned()]),
        limit: 10,
        region: "eu".to_owned(),
    };
    match client.list_widgets(query).expect("list call succeeds") {
        ListWidgetsResponse::Ok(widgets) => {
            assert_eq!(widgets.len(), 1);
            assert_eq!(widgets[0].id, "w9");
        }
    }

    let headers = CreateWidgetHeaders {
        idempotency_key: "key-1".to_owned(),
        x_trace_id: Some("trace-1".to_owned()),
    };
    let new_widget = NewWidget {
        name: "Gizmo".to_owned(),
        tags: Some(vec!["red".to_owned()]),
    };
    match client.create_widget(headers, new_widget).expect("create call succeeds") {
        CreateWidgetResponse::Created { body, location } => {
            assert_eq!(body.id, "w10");
            assert_eq!(location.as_deref(), Some("/widgets/w10"));
        }
        _ => panic!("expected CreateWidgetResponse::Created for a 201 response"),
    }

    match client.get_widget("w1".to_owned()).expect("200 call succeeds") {
        GetWidgetResponse::Ok(widget) => {
            assert_eq!(widget.id, "w1");
            assert_eq!(widget.name, "Widget One");
        }
        _ => panic!("expected GetWidgetResponse::Ok for a 200 response"),
    }

    match client.get_widget("missing".to_owned()).expect("404 call succeeds") {
        GetWidgetResponse::NotFound => {}
        _ => panic!("expected GetWidgetResponse::NotFound for a 404 response"),
    }

    match client.get_widget("boom".to_owned()).expect("503 call succeeds") {
        GetWidgetResponse::Status5xx(status, error) => {
            assert_eq!(status.as_u16(), 503);
            assert_eq!(error.code, "upstream");
        }
        _ => panic!("expected GetWidgetResponse::Status5xx for a 503 response"),
    }

    let replacement = NewWidget {
        name: "Renamed".to_owned(),
        tags: None,
    };
    match client
        .replace_widget("w1".to_owned(), replacement)
        .expect("replace call succeeds")
    {
        ReplaceWidgetResponse::Ok(widget) => assert_eq!(widget.name, "Renamed"),
    }

    let cookies = DeleteWidgetCookies {
        session: "abc123".to_owned(),
    };
    match client
        .delete_widget("w1".to_owned(), cookies)
        .expect("delete call succeeds")
    {
        DeleteWidgetResponse::NoContent => {}
    }

    match client
        .add_note("w1".to_owned(), "hello note".to_owned())
        .expect("note call succeeds")
    {
        AddNoteResponse::Created { body, x_note_id } => {
            assert_eq!(body, "stored");
            assert_eq!(x_note_id, "note-7");
        }
    }

    let received = server.join().expect("mock server thread");

    let list_request = &received[0];
    assert!(list_request.starts_with("GET /widgets?"), "list path: {list_request}");
    for pair in ["q=chair", "tags=a", "tags=b", "limit=10", "region=eu"] {
        assert!(
            list_request.contains(pair),
            "list query missing `{pair}`: {list_request}"
        );
    }

    let create_request = &received[1];
    let create_lower = create_request.to_lowercase();
    assert!(
        create_request.starts_with("POST /widgets "),
        "create path: {create_request}"
    );
    assert!(create_lower.contains("idempotency-key: key-1"));
    assert!(create_lower.contains("x-trace-id: trace-1"));
    assert!(create_lower.contains("content-type: application/json"));
    assert!(
        create_request.contains(r#""name":"Gizmo""#),
        "create body: {create_request}"
    );

    let replace_request = &received[5];
    assert!(
        replace_request.starts_with("PUT /widgets/w1 "),
        "replace path: {replace_request}"
    );
    assert!(
        replace_request
            .to_lowercase()
            .contains("content-type: application/x-www-form-urlencoded")
    );
    assert!(
        replace_request.contains("name=Renamed"),
        "replace body: {replace_request}"
    );

    let delete_request = &received[6];
    assert!(
        delete_request.starts_with("DELETE /widgets/w1 "),
        "delete path: {delete_request}"
    );
    assert!(delete_request.to_lowercase().contains("cookie: session=abc123"));

    let note_request = &received[7];
    assert!(
        note_request.starts_with("POST /widgets/w1/notes "),
        "note path: {note_request}"
    );
    assert!(note_request.to_lowercase().contains("content-type: text/plain"));
    assert!(note_request.contains("hello note"), "note body: {note_request}");
}

/// Drive the generated clients for the multi-content body shapes against a canned
/// HTTP server, proving the request encoders and response decoders added for
/// multipart requests, negotiated request/response bodies, and form responses
/// work on the wire.
///
/// Coverage: a multipart request (file + optional text + scalar parts), a
/// negotiated request sent as JSON and as form, a negotiated response decoded by
/// `Content-Type` (JSON and text), and a form-urlencoded response body.
#[test]
fn generated_client_encodes_and_decodes_body_shapes() {
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let addr = listener.local_addr().expect("mock server addr");
    let base_url = format!("http://{addr}");

    let responses = vec![
        response("204 No Content", None, &[], ""),
        response("204 No Content", None, &[], ""),
        response("204 No Content", None, &[], ""),
        response("200 OK", Some("application/json"), &[], r#"{"id":"r1"}"#),
        response("200 OK", Some("text/plain"), &[], "plain report"),
        response("200 OK", Some("application/x-www-form-urlencoded"), &[], "name=Ada"),
    ];

    let server = std::thread::spawn(move || {
        use std::io::Write;

        let mut received = Vec::with_capacity(responses.len());
        for response in &responses {
            let (mut stream, _) = listener.accept().expect("accept mock connection");
            received.push(read_request(&mut stream));
            stream.write_all(response.as_bytes()).expect("write mock response");
            stream.flush().expect("flush mock response");
        }
        return received;
    });

    {
        use generated::client_multipart_request::Base64Bytes;
        use generated::client_multipart_request::Client;
        use generated::client_multipart_request::UploadMultipart;
        use generated::client_multipart_request::UploadResponse;

        let client = Client::new(&base_url).expect("build multipart client");
        let body = UploadMultipart {
            image: b"\x89PNG".to_vec(),
            caption: Some("a cat".to_owned()),
            checksum: Some(Base64Bytes::from(b"hi".to_vec())),
            attempts: 3,
        };
        match client.upload(body).expect("multipart upload succeeds") {
            UploadResponse::NoContent => {}
        }
    }

    {
        use generated::client_negotiated_request::Client;
        use generated::client_negotiated_request::CreateThingRequestBody;
        use generated::client_negotiated_request::CreateThingResponse;
        use generated::client_negotiated_request::Thing;

        let client = Client::new(&base_url).expect("build negotiated-request client");
        let json_body = CreateThingRequestBody::Json(Thing {
            name: "as-json".to_owned(),
        });
        match client.create_thing(json_body).expect("json create succeeds") {
            CreateThingResponse::NoContent => {}
        }
        let form_body = CreateThingRequestBody::Form(Thing {
            name: "as-form".to_owned(),
        });
        match client.create_thing(form_body).expect("form create succeeds") {
            CreateThingResponse::NoContent => {}
        }
    }

    {
        use generated::client_negotiated_response::Client;
        use generated::client_negotiated_response::GetReportOkBody;
        use generated::client_negotiated_response::GetReportResponse;

        let client = Client::new(&base_url).expect("build negotiated-response client");
        match client.get_report().expect("json report succeeds") {
            GetReportResponse::Ok(GetReportOkBody::Json(report)) => {
                assert_eq!(report.id, "r1");
            }
            _ => panic!("expected a JSON-decoded report for an application/json response"),
        }
        match client.get_report().expect("text report succeeds") {
            GetReportResponse::Ok(GetReportOkBody::Text(text)) => {
                assert_eq!(text, "plain report");
            }
            _ => panic!("expected a text-decoded report for a text/plain response"),
        }
    }

    {
        use generated::client_form_response::Client;
        use generated::client_form_response::GetFormResponse;

        let client = Client::new(&base_url).expect("build form-response client");
        match client.get_form().expect("form response succeeds") {
            GetFormResponse::Ok(form) => {
                assert_eq!(form.name, "Ada");
            }
        }
    }

    let received = server.join().expect("mock server thread");

    let upload_request = &received[0];
    assert!(
        upload_request.starts_with("POST /upload "),
        "upload path: {upload_request}"
    );
    assert!(
        upload_request
            .to_lowercase()
            .contains("content-type: multipart/form-data"),
        "upload content type: {upload_request}"
    );
    assert!(
        upload_request.contains("name=\"image\""),
        "upload parts: {upload_request}"
    );
    assert!(
        upload_request.contains("name=\"caption\""),
        "upload parts: {upload_request}"
    );
    assert!(
        upload_request.contains("name=\"attempts\""),
        "upload parts: {upload_request}"
    );
    // A `format: byte` part is base64 text, not a file part with a filename.
    assert!(
        upload_request.contains("name=\"checksum\"\r\n\r\naGk=\r\n"),
        "upload parts: {upload_request}"
    );

    let json_request = &received[1];
    assert!(json_request.to_lowercase().contains("content-type: application/json"));
    assert!(
        json_request.contains(r#""name":"as-json""#),
        "json body: {json_request}"
    );

    let form_request = &received[2];
    assert!(
        form_request
            .to_lowercase()
            .contains("content-type: application/x-www-form-urlencoded")
    );
    assert!(form_request.contains("name=as-form"), "form body: {form_request}");
}

/// Drive the generated auth client against a canned HTTP server to prove each
/// security scheme places its credential on the wire, that an operation with
/// `security: []` sends none, and that an unset credential is simply omitted.
///
/// Coverage: global bearer auth, an unauthenticated operation, a per-operation
/// HTTP basic override, and API-key credentials carried in a header, a query
/// parameter, and a cookie.
#[test]
fn generated_client_applies_security_credentials() {
    use std::net::TcpListener;

    use client_auth::Client;
    use client_auth::GetAdminResponse;
    use client_auth::GetProfileResponse;
    use client_auth::GetPublicResponse;
    use client_auth::GetReportsResponse;
    use client_auth::GetSessionResponse;
    use client_auth::SearchQuery;
    use client_auth::SearchResponse;
    use generated::client_auth;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let addr = listener.local_addr().expect("mock server addr");
    let base_url = format!("http://{addr}");

    let server = std::thread::spawn(move || {
        use std::io::Write;

        /// One request per security scheme this test exercises: global bearer,
        /// unauthenticated, per-operation basic override, and header/query/cookie
        /// API keys.
        const REQUEST_COUNT: usize = 6;

        let mut received = Vec::with_capacity(REQUEST_COUNT);
        for _ in 0..REQUEST_COUNT {
            let (mut stream, _) = listener.accept().expect("accept mock connection");
            received.push(read_request(&mut stream));
            let body = r#"{"text":"ok"}"#;
            stream
                .write_all(response("200 OK", Some("application/json"), &[], body).as_bytes())
                .expect("write mock response");
            stream.flush().expect("flush mock response");
        }
        return received;
    });

    let client = Client::new(base_url)
        .expect("build client")
        .with_bearer_auth("tok-123")
        .with_basic_auth("user", "pass")
        .with_api_key_header("header-key")
        .with_api_key_query("query-key")
        .with_api_key_cookie("cookie-key");

    match client.get_profile().expect("profile call succeeds") {
        GetProfileResponse::Ok(message) => assert_eq!(message.text, "ok"),
    }
    match client.get_public().expect("public call succeeds") {
        GetPublicResponse::Ok(message) => assert_eq!(message.text, "ok"),
    }
    match client.get_admin().expect("admin call succeeds") {
        GetAdminResponse::Ok(message) => assert_eq!(message.text, "ok"),
    }
    match client.get_reports().expect("reports call succeeds") {
        GetReportsResponse::Ok(message) => assert_eq!(message.text, "ok"),
    }
    let query = SearchQuery { q: "chair".to_owned() };
    match client.search(query).expect("search call succeeds") {
        SearchResponse::Ok(message) => assert_eq!(message.text, "ok"),
    }
    match client.get_session().expect("session call succeeds") {
        GetSessionResponse::Ok(message) => assert_eq!(message.text, "ok"),
    }

    let received = server.join().expect("mock server thread");

    let profile_request = received[0].to_lowercase();
    assert!(
        received[0].starts_with("GET /profile "),
        "profile path: {}",
        received[0]
    );
    assert!(
        profile_request.contains("authorization: bearer tok-123"),
        "profile auth: {}",
        received[0]
    );

    let public_request = received[1].to_lowercase();
    assert!(received[1].starts_with("GET /public "), "public path: {}", received[1]);
    assert!(
        !public_request.contains("authorization:"),
        "public request must carry no auth: {}",
        received[1]
    );

    let admin_request = received[2].to_lowercase();
    assert!(
        admin_request.contains("authorization: basic ") && received[2].contains("Basic dXNlcjpwYXNz"),
        "admin basic auth: {}",
        received[2]
    );

    let reports_request = received[3].to_lowercase();
    assert!(
        reports_request.contains("x-api-key: header-key"),
        "reports header key: {}",
        received[3]
    );

    assert!(received[4].starts_with("GET /search?"), "search path: {}", received[4]);
    assert!(
        received[4].contains("q=chair") && received[4].contains("api_key=query-key"),
        "search query key: {}",
        received[4]
    );

    let session_request = received[5].to_lowercase();
    assert!(
        session_request.contains("cookie: session=cookie-key"),
        "session cookie key: {}",
        received[5]
    );
}
