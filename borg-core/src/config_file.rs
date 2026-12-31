//! borg-reborn-rs (#1339): the run's configuration file (`user/pborg.yaml`),
//! read for the parameter registry, the settings and the core selector.
//! These readers lived in the errand shell (`shell.rs`, #208) until the
//! errands were retired; they are not part of borg-rs (`OURS` in
//! `scripts/borg-core-vendor.py`).

use crate::engine;

/// The class names of `class.txt`, in its order (`player->class->cidx`).
pub(crate) const CLASSES: [&str; 9] = [
    "warrior",
    "mage",
    "druid",
    "priest",
    "necromancer",
    "paladin",
    "rogue",
    "ranger",
    "blackguard",
];

pub(crate) const PBORG_CONFIG: &[u8] = b"pborg.yaml";
const SHIPPED_CONFIG: &str = include_str!("../../harness/pborg.yaml");

/// A setting of the run's configuration.
pub fn borg_txt_setting(name: &str) -> Option<String> {
    borg_txt_setting_with_source(name).0
}

/// Also report whether the setting came from the embedded profile (#1559),
/// including a key the run's file leaves to the built-in layer (#1648).
pub(crate) fn borg_txt_setting_with_source(name: &str) -> (Option<String>, bool) {
    let settings = load_settings().unwrap_or_else(|error| config_file_error(error));
    let embedded = settings.shipped.contains(&group_of(name));
    (find_setting(&settings.text, name), embedded)
}

/// Leave reporting to the strict loader when a probe runs before initialization.
pub(crate) fn borg_txt_setting_lenient(name: &str) -> Option<String> {
    find_setting(&borg_txt_contents().ok()?, name)
}

/// borg-reborn-rs (#704, review of #740): whether a `borg_world` value
/// reached the Borg unconsumed. `harness/run.sh` replaces the key with a
/// comment when it generates the world, so a value other than `none` here
/// means nothing loaded that world's data: the game would play upstream's
/// data under the world's name. (The plans module checked this until #1339.)
fn world_unloaded(value: Option<&str>) -> bool {
    value.is_some_and(|v| !matches!(v.trim(), "" | "none"))
}

/// Called before core initialization: refuse a world nothing loaded.
pub(crate) fn check_world() {
    // Lenient: an unreadable configuration is the parameter loader's to report.
    let world = borg_txt_setting_lenient("borg_world");
    if world_unloaded(world.as_deref()) {
        eprintln!(
            "borg_world: '{}' was not generated (run through harness/run.sh, or a zoo adapter that loads worlds); refusing to play the game's own data under its name",
            world.unwrap_or_default().trim()
        );
        std::process::exit(2);
    }
}

pub(crate) fn config_file_error(error: String) -> ! {
    eprintln!("borg-reborn-rs: configuration: {error}");
    std::process::exit(2)
}

pub(crate) fn borg_txt_path(bytes: Vec<u8>) -> Result<std::path::PathBuf, String> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Ok(std::ffi::OsString::from_vec(bytes).into())
    }
    #[cfg(not(unix))]
    {
        String::from_utf8(bytes).map(std::path::PathBuf::from)
            .map_err(|error| format!("invalid PBorg user path: {error}"))
    }
}

/// Adapt the YAML mapping in memory to the legacy core's line-oriented
/// validators. No borg.txt is opened or produced by PBorg.
pub(crate) fn yaml_settings(text: &str) -> Result<String, String> {
    use serde_yaml_ng::Value;
    use std::fmt::Write;

    let settings: Option<serde_yaml_ng::Mapping> =
        serde_yaml_ng::from_str(text).map_err(|error| error.to_string())?;
    let mut lines = String::new();
    let mut formulas = None;
    for (key, value) in settings.into_iter().flatten() {
        let name = key.as_str().ok_or("setting names must be strings")?;
        if name == "formulas" {
            formulas = Some(value.as_str().ok_or("formulas must be a string")?.to_owned());
            continue;
        }
        if !name.starts_with("borg_")
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || b"_@".contains(&c))
        {
            return Err(format!("invalid setting name {name:?}"));
        }
        let scalar = match value {
            Value::String(value) => value,
            Value::Bool(value) => if value { "TRUE" } else { "FALSE" }.to_owned(),
            Value::Number(value) if value.is_i64() || value.is_u64() => value.to_string(),
            _ => return Err(format!("{name}: expected a string, integer or boolean")),
        };
        if scalar.contains(['\n', '\r', '\0']) || name.len() + scalar.len() + 3 >= 1023 {
            return Err(format!("{name}: expected a short, single-line value"));
        }
        writeln!(lines, "{name} = {scalar}").expect("writing to a String");
    }
    if let Some(formulas) = formulas {
        lines.push_str("[BEGIN FORMULA SECTION]\n");
        lines.push_str(&formulas);
        lines.push_str("\n[END FORMULA SECTION]\n");
    }
    Ok(lines)
}

pub(crate) fn borg_txt_contents() -> Result<String, String> {
    load_settings().map(|settings| settings.text)
}

/// The run's settings as the line readers see them, and the groups
/// (`group_of`) that came from the built-in profile.
#[derive(Debug, PartialEq)]
pub(crate) struct Settings {
    pub(crate) text: String,
    pub(crate) shipped: std::collections::BTreeSet<String>,
}

pub(crate) fn load_settings() -> Result<Settings, String> {
    let path = borg_txt_path(engine::path_build_user(1024, PBORG_CONFIG))?;
    let settings = read_settings(&path)?;
    check_fixed_policy(&settings.text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(settings)
}

fn check_fixed_policy(text: &str) -> Result<(), String> {
    fn policy(text: &str) -> Result<std::collections::BTreeMap<&str, &str>, String> {
        let (_, formulas) = setting_lines(text);
        if formulas.is_some() {
            return Err("formulas are unavailable in fixed PBorg".into());
        }
        Ok(text.lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.trim(), value.trim()))
            .filter(|(name, _)| !matches!(*name, "borg_respawn_race" | "borg_respawn_class"))
            .collect())
    }

    let shipped = yaml_settings(SHIPPED_CONFIG)?;
    let frozen = policy(&shipped)?;
    let actual = policy(text)?;
    if let Some(name) = frozen.keys().chain(actual.keys()).find(|name| frozen.get(*name) != actual.get(*name)) {
        return Err(format!("fixed PBorg requires the shipped value for {name}"));
    }
    Ok(())
}

fn read_settings(path: &std::path::Path) -> Result<Settings, String> {
    let parse = |text: &str| yaml_settings(text).map_err(|error| format!("{}: {error}", path.display()));
    match std::fs::read_to_string(path) {
        Ok(text) => layer(&parse(&text)?, &parse(SHIPPED_CONFIG)?).map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            static WARN: std::sync::Once = std::sync::Once::new();
            let text = parse(SHIPPED_CONFIG)?;
            WARN.call_once(|| {
                eprintln!("borg-reborn-rs: {} is missing; using the built-in PBorg profile", path.display());
            });
            let shipped = setting_lines(&text).0.into_iter().map(|(group, _)| group).collect();
            Ok(Settings { text, shipped })
        }
        Err(error) => Err(format!("{}: cannot read configuration: {error}", path.display())),
    }
}

/// borg-reborn-rs (#1648): the key that layers a run's file over the
/// built-in profile. `shipped` (the default): every setting the file does
/// not set keeps its shipped value; `none`: the file alone, every setting it
/// lacks at its compiled value (the harness's `BORG_CORE_OVERRIDES=off`).
const PROFILE_BASE: &str = "borg_profile_base";

/// borg-reborn-rs (#1648): what a line sets, for layering. A core parameter
/// in any scope (`<name>`, `<name>@<class>`, `<name>__<race>`, a legacy
/// per-class alias) is one group, as is a setting with its class lines: a
/// file that sets a parameter for one class replaces the shipped values of
/// that parameter for every class, as a set common value already replaces
/// the compiled per-class defaults (params.rs `parse`). Lower case: the
/// setting readers ignore case.
fn group_of(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    if let Some(param) = lower.strip_prefix("borg_param_") {
        return match crate::params::setting_group(param) {
            Some(base) => format!("borg_param_{base}"),
            None => lower,
        };
    }
    let base = lower.split_once('@').map(|(base, _)| base).or_else(|| {
        lower.rsplit_once("__").filter(|(_, scope)| crate::params::is_scope_suffix(scope)).map(|(base, _)| base)
    });
    base.unwrap_or(&lower).to_string()
}

/// The `name = value` lines of a settings text by group, in order, and its
/// formula section (everything from its first line on), if any.
fn setting_lines(text: &str) -> (Vec<(String, &str)>, Option<&str>) {
    let (settings, formulas) = match text.find("[BEGIN FORMULA SECTION]") {
        Some(at) => (&text[..at], Some(&text[at..])),
        None => (text, None),
    };
    let lines = settings
        .lines()
        .filter_map(|line| line.split_once('=').map(|(name, _)| (group_of(name), line)))
        .collect();
    (lines, formulas)
}

/// borg-reborn-rs (#1648): the run's file over the built-in profile. A
/// shipped line stays unless the file sets its group; the file's formula
/// section, if any, is the only one (the shipped profile has none).
fn layer(file: &str, shipped: &str) -> Result<Settings, String> {
    let (file_lines, formulas) = setting_lines(file);
    let mut base = None;
    let mut text = String::new();
    let mut set = std::collections::BTreeSet::new();
    for (group, line) in &file_lines {
        if group == PROFILE_BASE {
            let value = line.split_once('=').map_or("", |(_, v)| v.trim());
            base = Some(match value.to_ascii_lowercase().as_str() {
                "shipped" => true,
                "none" => false,
                _ => return Err(format!("{PROFILE_BASE}: expected shipped or none, got {value:?}")),
            });
            continue;
        }
        set.insert(group.clone());
        text.push_str(line);
        text.push('\n');
    }
    let mut from_shipped = std::collections::BTreeSet::new();
    if base.unwrap_or(true) {
        for (group, line) in setting_lines(shipped).0 {
            if !set.contains(&group) {
                text.push_str(line);
                text.push('\n');
                from_shipped.insert(group);
            }
        }
    }
    if let Some(formulas) = formulas {
        text.push_str(formulas);
    }
    Ok(Settings { text, shipped: from_shipped })
}

#[cfg(test)]
fn borg_txt_setting_at(path: &std::path::Path, name: &str) -> Option<String> {
    borg_txt_value_at(path, name).unwrap_or_else(|error| config_file_error(error))
}

#[cfg(test)]
pub(crate) fn borg_txt_value_at(path: &std::path::Path, name: &str) -> Result<Option<String>, String> {
    Ok(find_setting(&read_settings(path)?.text, name))
}

fn find_setting(text: &str, name: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .find(|(n, _)| n.trim() == name)
        .map(|(_, v)| v.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #704 (review of #740): a world the harness did not consume stops
    /// the game before play.
    #[test]
    fn an_unloaded_world_is_refused() {
        assert!(world_unloaded(Some("breeders-x4")));
        assert!(!world_unloaded(Some("none")));
        assert!(!world_unloaded(Some(" none ")));
        assert!(!world_unloaded(Some("")));
        assert!(!world_unloaded(None));
    }

    fn config_test_dir() -> std::path::PathBuf {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("borg-config-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        root
    }

    #[test]
    fn fixed_policy_allows_birth_selection_and_rejects_policy_changes() {
        let shipped = yaml_settings(SHIPPED_CONFIG).unwrap();
        let birth = "borg_respawn_class = 1\nborg_respawn_race = 2\n";
        assert!(check_fixed_policy(&layer(birth, &shipped).unwrap().text).is_ok());
        for changed in [
            "borg_param_unseen_light_reveal = 1\n",
            "borg_param_unseen_max_age__mage = 4\n",
            "borg_param_unseen_max_age__hobbit = 4\n",
            "borg_profile_base = none\n",
            "[BEGIN FORMULA SECTION]\n[END FORMULA SECTION]\n",
        ] {
            assert!(check_fixed_policy(&layer(changed, &shipped).unwrap().text).is_err(), "{changed}");
        }
    }

    #[test]
    fn missing_config_uses_shipped_settings_but_read_and_utf8_errors_fail() {
        let root = config_test_dir();
        let path = root.join("pborg.yaml");
        let missing = read_settings(&path).unwrap();
        assert_eq!(missing.text, yaml_settings(SHIPPED_CONFIG).unwrap());
        assert!(missing.shipped.contains("borg_scary_list"));
        // #1648: an empty file is layered on the built-in profile too.
        std::fs::write(&path, "").unwrap();
        assert_eq!(read_settings(&path).unwrap(), missing);
        std::fs::write(&path, "# comment\nborg_reborn_core: 1\n").unwrap();
        assert_eq!(borg_txt_setting_at(&path, "borg_reborn_core"), Some("1".into()));
        std::fs::write(&path, b"borg_reborn_core: 1\n# \xff").unwrap();
        let error = read_settings(&path).unwrap_err();
        assert!(error.contains("pborg.yaml") && error.contains("UTF-8"));
        assert!(read_settings(&root).unwrap_err().contains("cannot read configuration"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn config_paths_preserve_non_utf8_os_bytes() {
        use std::os::unix::ffi::OsStrExt;
        let root = config_test_dir();
        let path = root.join(std::ffi::OsStr::from_bytes(b"user-\xff"));
        let decoded = borg_txt_path(path.as_os_str().as_bytes().to_vec()).unwrap();
        assert_eq!(decoded, path);
        std::fs::write(&path, "borg_reborn_core: 0").unwrap();
        assert_eq!(borg_txt_setting_at(&decoded, "borg_reborn_core"), Some("0".into()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn config_file_is_checked_again_on_reentry() {
        if let Some(path) = std::env::var_os("BORG_CONFIG_TEST_PATH") {
            let path = std::path::PathBuf::from(path);
            assert_eq!(borg_txt_setting_at(&path, "borg_reborn_core"), Some("1".into()));
            std::fs::write(&path, b"# \xff").unwrap();
            borg_txt_setting_at(&path, "borg_reborn_core");
            panic!("an invalid reread silently used defaults");
        }
        let root = config_test_dir();
        let path = root.join("pborg.yaml");
        std::fs::write(&path, "borg_reborn_core: 1").unwrap();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "config_file::tests::config_file_is_checked_again_on_reentry", "--nocapture"])
            .env("BORG_CONFIG_TEST_PATH", &path).output().unwrap();
        assert_eq!(result.status.code(), Some(2), "{:?}", result);
        assert!(String::from_utf8_lossy(&result.stderr).contains("cannot read configuration"));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// #1648: a partial file keeps its own values and takes every other
    /// setting from the built-in profile, without a duplicate line.
    #[test]
    fn a_partial_file_is_layered_on_the_shipped_profile() {
        let shipped = yaml_settings(SHIPPED_CONFIG).unwrap();
        let file = yaml_settings("borg_param_town_departure_free_slots: 5\nborg_trip_policy: 0\n").unwrap();
        let layered = layer(&file, &shipped).unwrap();
        assert_eq!(find_setting(&layered.text, "borg_param_town_departure_free_slots"), Some("5".into()));
        assert_eq!(find_setting(&layered.text, "borg_trip_policy"), Some("0".into()));
        assert_eq!(find_setting(&layered.text, "borg_param_danger_haste_counted_once"), Some("1".into()));
        assert_eq!(find_setting(&layered.text, "borg_scary_list"), find_setting(&shipped, "borg_scary_list"));
        assert!(layered.shipped.contains("borg_scary_list"));
        assert!(!layered.shipped.contains("borg_trip_policy"));
        let count = |name: &str| layered.text.lines().filter(|l| l.split('=').next().unwrap().trim() == name).count();
        assert_eq!(count("borg_trip_policy"), 1);
        assert_eq!(count("borg_param_town_departure_free_slots"), 1);
        // Every other parameter resolves as shipped, for every class.
        for class in 0..CLASSES.len() {
            let ours = crate::params::test_class_values(&layered.text, class);
            let theirs = crate::params::test_class_values(&shipped, class);
            for param in [crate::params::Param::danger_haste_counted_once, crate::params::Param::town_carry_speed_cost,
                          crate::params::Param::town_departure_free_weight] {
                assert_eq!(ours(param), theirs(param));
            }
            assert_eq!(ours(crate::params::Param::town_departure_free_slots), 5);
        }
    }

    /// #1648: a parameter the file sets in one scope replaces the shipped
    /// values of that parameter in every scope (as a common value replaces
    /// compiled per-class defaults).
    #[test]
    fn a_parameter_set_by_the_file_replaces_every_shipped_scope() {
        let shipped = yaml_settings(SHIPPED_CONFIG).unwrap();
        assert!(shipped.lines().any(|l| l.starts_with("borg_param_town_departure_free_weight__")));
        let file = yaml_settings("borg_param_town_departure_free_weight: 7\n").unwrap();
        let layered = layer(&file, &shipped).unwrap();
        assert_eq!(layered.text.lines().filter(|l| l.starts_with("borg_param_town_departure_free_weight")).count(), 1);
        for class in 0..CLASSES.len() {
            assert_eq!(crate::params::test_class_values(&layered.text, class)(crate::params::Param::town_departure_free_weight), 7);
        }
        assert_eq!(group_of("borg_param_town_departure_free_weight__warrior"), "borg_param_town_departure_free_weight");
        assert_eq!(group_of("borg_param_town_heal_reserve_hp_percent_mage"), "borg_param_town_heal_reserve_hp_percent");
        assert_eq!(group_of("BORG_Trip_Policy@mage"), "borg_trip_policy");
    }

    #[test]
    fn a_race_override_replaces_the_shipped_parameter_group() {
        let shipped = "borg_param_stair_scum_max_hp = 25\nborg_param_stair_scum_max_hp__mage = 20\n";
        for suffix in ["__hobbit", "@hobbit"] {
            let file = format!("borg_param_stair_scum_max_hp{suffix} = 30\n");
            let layered = layer(&file, shipped).unwrap();
            assert_eq!(layered.text, file);
            assert!(layered.shipped.is_empty());
        }
    }

    /// #1648: the whole shipped file layered on itself is itself, and
    /// `borg_profile_base: none` keeps the file alone.
    #[test]
    fn the_shipped_file_is_unchanged_and_none_keeps_the_file_alone() {
        let shipped = yaml_settings(SHIPPED_CONFIG).unwrap();
        let same = layer(&shipped, &shipped).unwrap();
        assert_eq!(same.text, shipped);
        assert!(same.shipped.is_empty());
        let file = yaml_settings("borg_profile_base: none\nborg_trip_policy: 0\n").unwrap();
        let alone = layer(&file, &shipped).unwrap();
        assert_eq!(alone.text, "borg_trip_policy = 0\n");
        assert!(alone.shipped.is_empty());
        let file = yaml_settings("borg_profile_base: shipped\n").unwrap();
        assert_eq!(layer(&file, &shipped).unwrap().text, shipped);
        let file = yaml_settings("borg_profile_base: compiled\n").unwrap();
        assert!(layer(&file, &shipped).unwrap_err().contains("borg_profile_base"));
    }
}
