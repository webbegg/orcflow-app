use std::collections::HashSet;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use super::checks::{self, NO_VERSION, Problem, check};
use super::serve::{self, new_password, serve_args, serve_env};
use super::testutil::{Tmp, env as pairs, script};
use super::version::{Version, parse_version};

#[test]
fn devflow_opencode_serve_args_bind_loopback_on_the_given_port() {
    assert_eq!(serve_args(40123), ["serve", "--hostname", "127.0.0.1", "--port", "40123"]);
}

#[test]
fn devflow_opencode_serve_env_holds_the_password_under_both_names() {
    let env = serve_env("s3cret", Path::new("/p/matt/skills"), Path::new("/p/matt/agents"));
    let get = |k: &str| env.iter().find(|(name, _)| name == k).map(|(_, v)| v.as_str());
    assert_eq!(get("OPENCODE_PASSWORD"), Some("s3cret"));
    assert_eq!(get("OPENCODE_SERVER_PASSWORD"), Some("s3cret"));
    assert_eq!(env.len(), 3);
}

#[test]
fn devflow_opencode_serve_env_allows_external_directory_for_skills_agents_and_scratch() {
    for (skills, agents, want_skills, want_agents) in [
        ("/p/matt/skills", "/p/matt/agents", "/p/matt/skills/**", "/p/matt/agents/**"),
        ("/p/matt/skills/", "/p/matt/agents/", "/p/matt/skills/**", "/p/matt/agents/**"),
    ] {
        let env = serve_env("pw", Path::new(skills), Path::new(agents));
        let (_, content) = env.iter().find(|(k, _)| k == "OPENCODE_CONFIG_CONTENT").unwrap();
        let config: serde_json::Value = serde_json::from_str(content).unwrap();
        let rules = config["permission"]["external_directory"].as_object().unwrap();
        let allowed: HashSet<&str> = rules.iter().filter(|(_, v)| *v == "allow").map(|(k, _)| k.as_str()).collect();
        assert_eq!(allowed, HashSet::from([want_skills, want_agents, "*/.scratch/*"]));
        assert_eq!(rules.len(), 3, "nothing else is decided here");
        assert_eq!(config.as_object().unwrap().len(), 1, "the rest stays at opencode's defaults");
        assert!(!content.contains("pw"), "the password is not in the config");
    }
}

#[test]
fn devflow_opencode_spec_clears_the_env_and_our_variables_win_over_inherited_ones() {
    let live = pairs(&[
        ("PATH", "/shell/bin"),
        ("OPENCODE_PASSWORD", "stale"),
        ("OPENCODE_SERVER_PASSWORD", "stale"),
        ("OPENCODE_CONFIG_CONTENT", "{}"),
        ("OPENCODE_SERVER_USERNAME", "someone"),
    ]);
    let ours = serve_env("fresh", Path::new("/s"), Path::new("/a"));
    let spec = serve::spec(Path::new("/opt/opencode"), 4242, &live, &ours);
    assert!(spec.clear_env);
    assert_eq!(spec.program, OsString::from("/opt/opencode"));
    assert_eq!(spec.args, serve_args(4242).into_iter().map(OsString::from).collect::<Vec<_>>());
    let count = |k: &str| spec.env.iter().filter(|(name, _)| name == k).count();
    for k in ["OPENCODE_PASSWORD", "OPENCODE_SERVER_PASSWORD", "OPENCODE_CONFIG_CONTENT"] {
        assert_eq!(count(k), 1, "{k}");
    }
    assert!(spec.env.iter().any(|(k, v)| k == "OPENCODE_PASSWORD" && v == "fresh"));
    assert!(spec.env.iter().any(|(k, v)| k == "PATH" && v == "/shell/bin"));
    assert_eq!(count("OPENCODE_SERVER_USERNAME"), 0);
}

#[test]
fn devflow_opencode_password_is_32_hex_chars_and_differs_between_calls() {
    let a = new_password().unwrap();
    let b = new_password().unwrap();
    for p in [&a, &b] {
        assert_eq!(p.len(), 32, "{p}");
        assert!(p.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)), "{p}");
    }
    assert_ne!(a, b);
}

#[test]
fn devflow_opencode_free_port_is_a_loopback_port_that_can_be_bound_again() {
    let port = serve::free_port().unwrap();
    assert!(port > 0);
    assert!(std::net::TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn devflow_opencode_version_range_is_2_4_x() {
    for (printed, ok) in [
        ("2.4.0", true),
        ("2.4.3", true),
        ("v2.4.10", true),
        ("2.4.3\n", true),
        ("opencode 2.4.3", true),
        ("opencode/2.4.7-beta.1", true),
        ("2.3.9", false),
        ("2.5.0", false),
        ("3.0.0", false),
        ("1.4.3", false),
        ("2.40.1", false),
        ("garbage", false),
        ("", false),
        ("2.4", false),
        ("a.b.c", false),
    ] {
        assert_eq!(parse_version(printed).is_some_and(Version::supported), ok, "{printed:?}");
    }
    assert_eq!(parse_version("v2.4.10"), Some(Version { major: 2, minor: 4, patch: 10 }));
    assert_eq!(parse_version("v2.4.10").unwrap().to_string(), "2.4.10");
}

#[test]
fn devflow_opencode_checks_name_what_was_found() {
    let bin = Path::new("/bin/opencode");
    let skills = Path::new("/s/skills");
    for (name, binary, version, skills_exist, want) in [
        ("all well", Some(bin), Some("2.4.3"), true, Ok(())),
        ("no binary", None, None, true, Err(Problem::NoBinary { looked_for: "opencode".into() })),
        ("no binary beats the rest", None, Some("9.9.9"), false, Err(Problem::NoBinary { looked_for: "opencode".into() })),
        ("too old", Some(bin), Some("2.3.9"), true, Err(Problem::UnsupportedVersion { found: "2.3.9".into() })),
        ("too new", Some(bin), Some("2.5.0\nextra line"), true, Err(Problem::UnsupportedVersion { found: "2.5.0".into() })),
        ("garbage", Some(bin), Some("hello"), true, Err(Problem::UnsupportedVersion { found: "hello".into() })),
        ("printed nothing", Some(bin), None, true, Err(Problem::UnsupportedVersion { found: NO_VERSION.into() })),
        ("version beats skills", Some(bin), Some("3.0.0"), false, Err(Problem::UnsupportedVersion { found: "3.0.0".into() })),
        ("no skills", Some(bin), Some("2.4.3"), false, Err(Problem::MissingSkills { path: skills.to_owned() })),
    ] {
        assert_eq!(check("opencode", binary, version, skills, skills_exist), want, "{name}");
    }
}

fn run_checks(program: &str, path: &Path, skills: &Path) -> Result<checks::Ready, Problem> {
    checks::run(program, &pairs(&[("PATH", path.to_str().unwrap())]), skills, Duration::from_secs(5))
}

#[test]
fn devflow_opencode_checks_run_finds_the_binary_on_the_given_path_and_runs_it() {
    let tmp = Tmp::new();
    let skills = tmp.path().join("skills");
    std::fs::create_dir_all(&skills).unwrap();
    let bin = tmp.path().join("bin");
    let fake = script(&bin, "opencode", "echo 2.4.3");

    let ready = run_checks("opencode", &bin, &skills).unwrap();
    assert_eq!(ready.binary, fake);
    assert_eq!(ready.version, Version { major: 2, minor: 4, patch: 3 });
    // The absolute path in the setting works the same.
    assert_eq!(run_checks(fake.to_str().unwrap(), Path::new("/nonexistent"), &skills).unwrap().binary, fake);

    assert_eq!(run_checks("opencode", Path::new("/nonexistent"), &skills), Err(Problem::NoBinary { looked_for: "opencode".into() }));
    assert_eq!(run_checks("opencode", &bin, &tmp.path().join("nope")), Err(Problem::MissingSkills { path: tmp.path().join("nope") }));
    script(&bin, "opencode", "echo 2.5.1");
    assert_eq!(run_checks("opencode", &bin, &skills), Err(Problem::UnsupportedVersion { found: "2.5.1".into() }));
    script(&bin, "opencode", "exit 1");
    assert_eq!(run_checks("opencode", &bin, &skills), Err(Problem::UnsupportedVersion { found: NO_VERSION.into() }));
}
