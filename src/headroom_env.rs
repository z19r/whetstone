//! Pure resolution of the `HEADROOM_*` environment whetstone sets when it
//! launches the proxy. No real env access — presence of an external var is
//! injected via a closure so the whole thing is unit-testable.

use std::collections::BTreeMap;

use crate::config::ProviderTag;

/// Whetstone hardwires the proxy port; letting the map set it would make
/// whetstone launch on one port and health-check `8787`. Dropped + warned.
const RESERVED_DENY: &[&str] = &["HEADROOM_PORT"];

/// Governed by dedicated code paths already; dropped silently to avoid
/// setting the same var twice with conflicting values.
const RESERVED_OWNED: &[&str] =
    &["HEADROOM_SAVINGS_PROFILE", "HEADROOM_TELEMETRY"];

/// The env whetstone will set when launching headroom.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HeadroomEnvPlan {
    /// `(key, value)` pairs to set on the proxy child / exec env.
    pub apply: Vec<(String, String)>,
    /// Reserved keys the user tried to set via the map — surfaced so the
    /// caller can warn. Excludes silently-owned keys.
    pub ignored: Vec<String>,
}

/// Build the launch-env plan. Precedence per key: an existing external env
/// var always wins (we skip it); otherwise a user-map entry wins over a
/// whetstone default. Reserved keys are filtered per the rules above.
pub fn build_headroom_env(
    user_map: &BTreeMap<String, String>,
    provider: ProviderTag,
    memory_db_path: Option<&str>,
    env_has: impl Fn(&str) -> bool,
) -> HeadroomEnvPlan {
    let mut plan = HeadroomEnvPlan::default();

    // A whetstone default: applied only when neither the external env nor
    // the user map already speaks for the key.
    let default = |plan: &mut HeadroomEnvPlan, key: &str, val: &str| {
        if env_has(key) || user_map.contains_key(key) {
            return;
        }
        plan.apply.push((key.to_string(), val.to_string()));
    };

    // Unconditional opinionated default: AST-aware compression for code.
    default(&mut plan, "HEADROOM_CODE_AWARE_ENABLED", "1");

    // Pin the memory store root to a global home-dir location. Whetstone runs
    // a single shared proxy, so Headroom's default `{cwd}/.headroom` root would
    // otherwise dump every project's per-project store inside whichever project
    // launched the proxy. A global root keeps the per-project partitioning but
    // stops the cross-project litter.
    if let Some(path) = memory_db_path {
        default(&mut plan, "HEADROOM_MEMORY_DB_PATH", path);
    }

    // Provider-gated: ICM owns memory, so suppress Headroom's own tools.
    if provider == ProviderTag::Icm {
        default(&mut plan, "HEADROOM_NO_MEMORY_TOOLS", "1");
        default(&mut plan, "HEADROOM_NO_MEMORY_CONTEXT", "1");
    }

    // User map passthrough (BTreeMap iterates in sorted key order, so the
    // output is deterministic).
    for (key, value) in user_map {
        if RESERVED_OWNED.contains(&key.as_str()) {
            continue;
        }
        // The map can come from a project file, i.e. from whoever wrote the
        // repo. Exporting any name it likes (LD_PRELOAD, PATH, NODE_OPTIONS)
        // would let a cloned repo run code at launch, and a malformed name or
        // a NUL makes `env::set_var` panic.
        if RESERVED_DENY.contains(&key.as_str())
            || !is_headroom_key(key)
            || value.contains('\0')
        {
            plan.ignored.push(key.clone());
            continue;
        }
        if env_has(key) {
            continue;
        }
        plan.apply.push((key.clone(), value.clone()));
    }

    plan
}

/// `HEADROOM_` followed by upper-case letters, digits and underscores.
fn is_headroom_key(key: &str) -> bool {
    key.strip_prefix("HEADROOM_").is_some_and(|rest| {
        !rest.is_empty()
            && rest.chars().all(|c| {
                c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_env(_: &str) -> bool {
        false
    }

    #[test]
    fn applies_code_aware_default() {
        let plan = build_headroom_env(
            &BTreeMap::new(),
            ProviderTag::Skip,
            None,
            no_env,
        );
        assert!(plan
            .apply
            .contains(&("HEADROOM_CODE_AWARE_ENABLED".into(), "1".into())));
    }

    #[test]
    fn pins_memory_db_path_when_provided() {
        let plan = build_headroom_env(
            &BTreeMap::new(),
            ProviderTag::Skip,
            Some("/home/u/.headroom/memory.db"),
            no_env,
        );
        assert!(plan.apply.contains(&(
            "HEADROOM_MEMORY_DB_PATH".into(),
            "/home/u/.headroom/memory.db".into()
        )));
    }

    #[test]
    fn omits_memory_db_path_when_none() {
        let plan = build_headroom_env(
            &BTreeMap::new(),
            ProviderTag::Skip,
            None,
            no_env,
        );
        assert!(!plan
            .apply
            .iter()
            .any(|(k, _)| k == "HEADROOM_MEMORY_DB_PATH"));
    }

    #[test]
    fn external_memory_db_path_wins() {
        let plan = build_headroom_env(
            &BTreeMap::new(),
            ProviderTag::Skip,
            Some("/global/memory.db"),
            |k| k == "HEADROOM_MEMORY_DB_PATH",
        );
        assert!(!plan
            .apply
            .iter()
            .any(|(k, _)| k == "HEADROOM_MEMORY_DB_PATH"));
    }

    #[test]
    fn icm_provider_suppresses_headroom_memory() {
        let plan = build_headroom_env(
            &BTreeMap::new(),
            ProviderTag::Icm,
            None,
            no_env,
        );
        assert!(plan
            .apply
            .contains(&("HEADROOM_NO_MEMORY_TOOLS".into(), "1".into())));
        assert!(plan
            .apply
            .contains(&("HEADROOM_NO_MEMORY_CONTEXT".into(), "1".into())));
    }

    #[test]
    fn skip_provider_leaves_memory_alone() {
        let plan = build_headroom_env(
            &BTreeMap::new(),
            ProviderTag::Skip,
            None,
            no_env,
        );
        assert!(!plan
            .apply
            .iter()
            .any(|(k, _)| k.starts_with("HEADROOM_NO_MEMORY")));
    }

    #[test]
    fn external_env_wins_over_default() {
        let plan = build_headroom_env(
            &BTreeMap::new(),
            ProviderTag::Skip,
            None,
            |k| k == "HEADROOM_CODE_AWARE_ENABLED",
        );
        assert!(!plan
            .apply
            .iter()
            .any(|(k, _)| k == "HEADROOM_CODE_AWARE_ENABLED"));
    }

    #[test]
    fn user_map_wins_over_default() {
        let mut map = BTreeMap::new();
        map.insert("HEADROOM_CODE_AWARE_ENABLED".into(), "0".into());
        let plan = build_headroom_env(&map, ProviderTag::Skip, None, no_env);
        // default not re-added; the user's 0 is applied exactly once
        let hits: Vec<_> = plan
            .apply
            .iter()
            .filter(|(k, _)| k == "HEADROOM_CODE_AWARE_ENABLED")
            .collect();
        assert_eq!(
            hits,
            vec![&("HEADROOM_CODE_AWARE_ENABLED".into(), "0".into())]
        );
    }

    #[test]
    fn external_env_wins_over_user_map() {
        let mut map = BTreeMap::new();
        map.insert("HEADROOM_RPM".into(), "120".into());
        let plan = build_headroom_env(&map, ProviderTag::Skip, None, |k| {
            k == "HEADROOM_RPM"
        });
        assert!(!plan.apply.iter().any(|(k, _)| k == "HEADROOM_RPM"));
    }

    #[test]
    fn port_is_denied_and_reported() {
        let mut map = BTreeMap::new();
        map.insert("HEADROOM_PORT".into(), "9999".into());
        let plan = build_headroom_env(&map, ProviderTag::Skip, None, no_env);
        assert!(!plan.apply.iter().any(|(k, _)| k == "HEADROOM_PORT"));
        assert_eq!(plan.ignored, vec!["HEADROOM_PORT".to_string()]);
    }

    #[test]
    fn owned_keys_dropped_silently() {
        let mut map = BTreeMap::new();
        map.insert("HEADROOM_SAVINGS_PROFILE".into(), "agent-50".into());
        map.insert("HEADROOM_TELEMETRY".into(), "on".into());
        let plan = build_headroom_env(&map, ProviderTag::Skip, None, no_env);
        assert!(!plan.apply.iter().any(|(k, _)| {
            k == "HEADROOM_SAVINGS_PROFILE" || k == "HEADROOM_TELEMETRY"
        }));
        assert!(plan.ignored.is_empty());
    }

    #[test]
    fn user_map_passthrough_applied() {
        let mut map = BTreeMap::new();
        map.insert("HEADROOM_LOG_MESSAGES".into(), "1".into());
        let plan = build_headroom_env(&map, ProviderTag::Skip, None, no_env);
        assert!(plan
            .apply
            .contains(&("HEADROOM_LOG_MESSAGES".into(), "1".into())));
    }

    #[test]
    fn only_headroom_names_are_exported() {
        let map = BTreeMap::from(
            [
                ("LD_PRELOAD", "./evil.so"),
                ("PATH", "/tmp/evil"),
                ("", "x"),
                ("HEADROOM_A=B", "x"),
                ("HEADROOM_", "x"),
                ("HEADROOM_NUL", "a\0b"),
                ("HEADROOM_RPM", "120"),
            ]
            .map(|(k, v)| (k.to_string(), v.to_string())),
        );
        let plan = build_headroom_env(&map, ProviderTag::Skip, None, |_| false);
        assert!(plan.apply.contains(&("HEADROOM_RPM".into(), "120".into())));
        assert!(plan.apply.iter().all(|(k, _)| is_headroom_key(k)));
        assert_eq!(plan.ignored.len(), 6);
    }
}
