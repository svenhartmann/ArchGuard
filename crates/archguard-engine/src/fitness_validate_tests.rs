use archguard_core::{
    Config, CustomRule, FitnessRuleKind, FitnessSeverity, MetricLevel, OnUnmeasured, StringOrList,
    TableRuleMode, builtin_packs, resolve_pack,
};

use crate::config::validate_config;
use crate::fitness_validate::{
    MAX_CUSTOM_RULES, MAX_PATTERN_BYTES, MAX_PATTERNS_PER_LIST, validate_fitness_rules,
};

fn parse_and_validate(toml_body: &str) -> Result<Config, String> {
    let config: Config = toml::from_str(toml_body).map_err(|e| e.to_string())?;
    validate_config(&config).map_err(|e| e.to_string())?;
    Ok(config)
}

#[test]
fn default_config_toml_omits_all_new_fitness_fields() {
    let text = toml::to_string(&Config::default()).expect("serialize default config");
    for forbidden in ["packs", "pack_mapping", "pack_overrides", "custom"] {
        assert!(
            !text.contains(forbidden),
            "unexpected {forbidden} in:\n{text}"
        );
    }
}

#[test]
fn all_five_builtin_packs_resolve_pinned_and_unpinned() {
    assert_eq!(builtin_packs().len(), 5);
    for name in [
        "clean-architecture",
        "hexagonal",
        "modular-monolith",
        "microservice-autonomy",
        "ddd-boundaries",
    ] {
        let unpinned = resolve_pack(name).expect("unpinned");
        let pinned = resolve_pack(&format!("{name}@1")).expect("pinned");
        assert_eq!(unpinned.name, name);
        assert_eq!(unpinned, pinned);
        assert!(!unpinned.slots.is_empty());
        assert!(!unpinned.rules.is_empty());
    }
}

#[test]
fn valid_packs_mappings_overrides_and_all_nine_rule_kinds_parse_and_validate() {
    let toml_body = r#"
[rules]
packs = ["clean-architecture@1", "modular-monolith"]

[rules.pack_mapping]
domain = "src/core/domain/**"
adapters = ["src/infra/**"]

[rules.pack_mapping.modular-monolith]
public_api = ["index.ts", "api/**"]

[rules.pack_overrides]
disabled = ["clean-architecture/domain-cohesion"]
warn = ["modular-monolith/public-api-only"]
error = ["clean-architecture/ui-no-adapters"]

[[rules.custom]]
id = "r1-forbid"
kind = "forbid_dependency"
from = "layer:domain"
to = ["layer:infra", "service:payments"]
unless = ["domain/legacy/** -> **"]
severity = "warning"

[[rules.custom]]
id = "r2-pure-core"
kind = "allow_only_dependencies"
from = ["domain/**"]
to = []

[[rules.custom]]
id = "r3-metrics"
kind = "metric"
scope = "domain/**"
level = "file"
max_lcom4 = 2
max_cbo = 12
max_wmc = 30
max_fan_in = 10
max_fan_out = 5
max_file_lines = 400
on_unmeasured = "fail"
severity = "warn"

[[rules.custom]]
id = "r4-shared-table"
kind = "forbid_shared_table"
access_mode = "write"
unless_contracted = true
unless = ["table:audit_*", "reporting -> table:orders"]

[[rules.custom]]
id = "r5-direct-sql"
kind = "forbid_direct_table_access"
scope = ["ui/**"]
access_mode = "any"
unless = ["ui/admin/**"]

[[rules.custom]]
id = "r6-sync-event"
kind = "forbid_sync_call_from_event_handler"
unless = ["billing -> service:notifications"]

[[rules.custom]]
id = "r7-owner"
kind = "require_owner"
scope = ["services/**"]
on_unmeasured = "report"

[[rules.custom]]
id = "r8-public-api"
kind = "only_depend_on_public_api"
modules = ["modules/*"]
public_api = ["index.ts", "api/**"]
unless = ["modules/a/** -> modules/b/internal/**"]

[[rules.custom]]
id = "r9-naming"
kind = "naming_convention"
scope = ["controllers/**"]
must_match = ["**/*Controller.ts"]
must_not_match = ["**/legacy_*"]
"#;
    let cfg = parse_and_validate(toml_body).expect("valid config");
    assert_eq!(cfg.rules.packs.len(), 2);
    assert_eq!(cfg.rules.custom.len(), 9);
    assert_eq!(cfg.rules.custom[0].severity, FitnessSeverity::Warn);
    assert_eq!(cfg.rules.custom[1].to, Some(StringOrList(vec![])));
    assert_eq!(cfg.rules.custom[2].level, Some(MetricLevel::File));
    assert_eq!(cfg.rules.custom[2].on_unmeasured, Some(OnUnmeasured::Fail));
    assert_eq!(cfg.rules.custom[3].access_mode, Some(TableRuleMode::Write));
    // PackMappingConfig round-trips through TOML serialization without table ordering errors.
    let serialized = toml::to_string(&cfg).expect("serialize");
    let round_tripped: Config = toml::from_str(&serialized).expect("deserialize");
    assert_eq!(cfg, round_tripped);
}

#[test]
fn invalid_pack_specs_mappings_and_overrides_are_rejected_with_field_path() {
    let cases = [
        (
            r#"[rules]
packs = ["nonexistent"]"#,
            "rules.packs[0]",
        ),
        (
            r#"[rules]
packs = ["clean-architecture@99"]"#,
            "rules.packs[0]",
        ),
        (
            r#"[rules]
packs = ["clean-architecture", "clean-architecture@1"]"#,
            "rules.packs[1]",
        ),
        (
            r#"[rules]
packs = ["clean-architecture"]
[rules.pack_mapping]
unknown_slot = ["x/**"]"#,
            "rules.pack_mapping.unknown_slot",
        ),
        (
            r#"[rules]
packs = ["clean-architecture"]
[rules.pack_mapping.unknown-pack]
domain = ["x/**"]"#,
            "rules.pack_mapping.unknown-pack",
        ),
        (
            r#"[rules]
packs = ["clean-architecture"]
[rules.pack_mapping.clean-architecture]
contexts = ["x/**"]"#,
            "rules.pack_mapping.clean-architecture.contexts",
        ),
        (
            r#"[rules]
packs = ["clean-architecture"]
[rules.pack_overrides]
disabled = ["clean-architecture/no-such-rule"]"#,
            "rules.pack_overrides.disabled[0]",
        ),
        (
            r#"[rules]
packs = ["clean-architecture"]
[rules.pack_overrides]
warn = ["hexagonal/core-no-adapters"]"#,
            "rules.pack_overrides.warn[0]",
        ),
        (
            r#"[rules]
packs = ["clean-architecture"]
[rules.pack_overrides]
disabled = ["clean-architecture/domain-cohesion"]
error = ["clean-architecture/domain-cohesion"]"#,
            "rules.pack_overrides.error[0]",
        ),
    ];
    for (body, expected_field) in cases {
        let err = parse_and_validate(body).expect_err(body);
        assert!(err.contains(expected_field), "case {body}\ngot: {err}");
    }
}

#[test]
fn invalid_custom_rule_ids_selectors_and_globs_are_rejected() {
    let cases = [
        (
            "[[rules.custom]]\nid = \"\"\nkind = \"require_owner\"\n",
            "rules.custom[0].id",
        ),
        (
            "[[rules.custom]]\nid = \"bad:colon\"\nkind = \"require_owner\"\n",
            "rules.custom[0].id",
        ),
        (
            "[[rules.custom]]\nid = \"UpperCase\"\nkind = \"require_owner\"\n",
            "rules.custom[0].id",
        ),
        (
            "[[rules.custom]]\nid = \"dup\"\nkind = \"require_owner\"\n\
             [[rules.custom]]\nid = \"dup\"\nkind = \"require_owner\"\n",
            "rules.custom[1].id",
        ),
        (
            "[[rules.custom]]\nid = \"missing-kind\"\n",
            "rules.custom[0].kind",
        ),
        (
            "[[rules.custom]]\nid = \"bad-glob\"\nkind = \"forbid_dependency\"\nfrom = \"[unclosed\"\nto = \"b/**\"\n",
            "rules.custom[0].from[0]",
        ),
        (
            "[[rules.custom]]\nid = \"bad-prefix\"\nkind = \"forbid_dependency\"\nfrom = \"tag:foo\"\nto = \"b/**\"\n",
            "rules.custom[0].from[0]",
        ),
        (
            "[[rules.custom]]\nid = \"slot-in-custom\"\nkind = \"forbid_dependency\"\nfrom = \"slot:domain\"\nto = \"b/**\"\n",
            "rules.custom[0].from[0]",
        ),
        (
            "[[rules.custom]]\nid = \"edge-unless-no-arrow\"\nkind = \"forbid_dependency\"\nfrom = \"a/**\"\nto = \"b/**\"\nunless = \"a/legacy/**\"\n",
            "rules.custom[0].unless[0]",
        ),
    ];
    for (body, expected_field) in cases {
        let err = parse_and_validate(body).expect_err(body);
        assert!(err.contains(expected_field), "case {body}\ngot: {err}");
    }
}

#[test]
fn kind_specific_required_disallowed_and_threshold_checks_enforced() {
    let cases = [
        // allow_only_dependencies: omitted `to` is error (while `to = []` is valid above)
        (
            "[[rules.custom]]\nid = \"missing-to\"\nkind = \"allow_only_dependencies\"\nfrom = \"domain/**\"\n",
            "rules.custom[0].to",
        ),
        // metric without thresholds
        (
            "[[rules.custom]]\nid = \"no-limit\"\nkind = \"metric\"\nscope = \"domain/**\"\n",
            "rules.custom[0]",
        ),
        // metric threshold = 0
        (
            "[[rules.custom]]\nid = \"zero-lcom\"\nkind = \"metric\"\nscope = \"domain/**\"\nmax_lcom4 = 0\n",
            "rules.custom[0].max_lcom4",
        ),
        (
            "[[rules.custom]]\nid = \"zero-lines\"\nkind = \"metric\"\nscope = \"domain/**\"\nmax_file_lines = 0\n",
            "rules.custom[0].max_file_lines",
        ),
        // disallowed field for kind
        (
            "[[rules.custom]]\nid = \"bad-field\"\nkind = \"metric\"\nscope = \"domain/**\"\nmax_cbo = 5\nfrom = \"a/**\"\n",
            "rules.custom[0].from",
        ),
        (
            "[[rules.custom]]\nid = \"bad-contracted\"\nkind = \"forbid_direct_table_access\"\nscope = \"ui/**\"\nunless_contracted = true\n",
            "rules.custom[0].unless_contracted",
        ),
        // naming_convention needs must_match or must_not_match
        (
            "[[rules.custom]]\nid = \"empty-naming\"\nkind = \"naming_convention\"\nscope = \"a/**\"\n",
            "rules.custom[0]",
        ),
        // forbid_shared_table unless requires table:
        (
            "[[rules.custom]]\nid = \"bad-shared-unless\"\nkind = \"forbid_shared_table\"\nunless = \"orders\"\n",
            "rules.custom[0].unless[0]",
        ),
    ];
    for (body, expected_field) in cases {
        let err = parse_and_validate(body).expect_err(body);
        assert!(err.contains(expected_field), "case {body}\ngot: {err}");
    }
}

#[test]
fn safety_ceilings_reject_excessive_rules_lists_and_patterns() {
    let mut cfg = Config::default();
    cfg.rules.custom = (0..=MAX_CUSTOM_RULES)
        .map(|i| CustomRule {
            id: format!("rule-{i}"),
            kind: Some(FitnessRuleKind::RequireOwner),
            ..CustomRule::default()
        })
        .collect();
    let err = validate_fitness_rules(&cfg.rules).expect_err("501 rules");
    assert!(err.to_string().contains("rules.custom"), "{err}");

    let mut cfg = Config::default();
    cfg.rules.custom = vec![CustomRule {
        id: "many-patterns".into(),
        kind: Some(FitnessRuleKind::RequireOwner),
        scope: Some(StringOrList(
            (0..=MAX_PATTERNS_PER_LIST)
                .map(|i| format!("dir{i}/**"))
                .collect(),
        )),
        ..CustomRule::default()
    }];
    let err = validate_fitness_rules(&cfg.rules).expect_err("101 patterns");
    assert!(err.to_string().contains("rules.custom[0].scope"), "{err}");

    let mut cfg = Config::default();
    cfg.rules.custom = vec![CustomRule {
        id: "huge-pattern".into(),
        kind: Some(FitnessRuleKind::RequireOwner),
        scope: Some(StringOrList(vec!["a".repeat(MAX_PATTERN_BYTES + 1)])),
        ..CustomRule::default()
    }];
    let err = validate_fitness_rules(&cfg.rules).expect_err("1025 bytes");
    assert!(
        err.to_string().contains("rules.custom[0].scope[0]"),
        "{err}"
    );
}
