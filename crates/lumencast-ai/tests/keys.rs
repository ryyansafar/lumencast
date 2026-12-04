use std::collections::HashMap;

use lumencast_ai::config::default_config;
use lumencast_ai::keys::{delete_key, env_var_name, get_key, resolve_key_with_env, set_key, KeySource, KeyStore};
use lumencast_ai::{ApiKey, MemoryKeyStore, Registry};

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    move |name: &str| map.get(name).cloned()
}

#[test]
fn env_var_names() {
    assert_eq!(env_var_name("openai"), "OPENAI_API_KEY");
    assert_eq!(env_var_name("open-router"), "OPEN_ROUTER_API_KEY");
    assert_eq!(env_var_name("my_lab.2"), "MY_LAB_2_API_KEY");
}

#[test]
fn env_beats_store() {
    let store = MemoryKeyStore::new().with("openai", "from-store");
    let env = env_of(&[("OPENAI_API_KEY", "from-env")]);
    let (key, source) = resolve_key_with_env("openai", &store, &env).unwrap().unwrap();
    assert_eq!(key.expose(), "from-env");
    assert_eq!(source, KeySource::Env);

    let no_env = env_of(&[]);
    let (key, source) = resolve_key_with_env("openai", &store, &no_env).unwrap().unwrap();
    assert_eq!(key.expose(), "from-store");
    assert_eq!(source, KeySource::Store);

    // Empty / whitespace env vars do not shadow the store.
    let blank = env_of(&[("OPENAI_API_KEY", "  ")]);
    let (key, _) = resolve_key_with_env("openai", &store, &blank).unwrap().unwrap();
    assert_eq!(key.expose(), "from-store");

    assert!(resolve_key_with_env("gemini", &store, &no_env).unwrap().is_none());
}

#[test]
fn set_get_delete() {
    let store = MemoryKeyStore::new();
    set_key(&store, "fal", "  fal-key\n").unwrap();
    assert_eq!(get_key(&store, "fal").unwrap().unwrap().expose(), "fal-key");
    set_key(&store, "fal", "").unwrap();
    assert!(get_key(&store, "fal").unwrap().is_none(), "empty key deletes");
    store.set("fal", &ApiKey::new("again").unwrap()).unwrap();
    delete_key(&store, "fal").unwrap();
    delete_key(&store, "fal").unwrap();
    assert!(get_key(&store, "fal").unwrap().is_none());
}

#[test]
fn keys_are_redacted_in_debug_output() {
    let key = ApiKey::new("sk-very-secret").unwrap();
    assert_eq!(format!("{key:?}"), "ApiKey(***)");
    let store = MemoryKeyStore::new().with("openai", "sk-very-secret");
    assert!(!format!("{store:?}").contains("sk-very-secret"));
}

#[test]
fn registry_uses_keys_and_skips_keyless_cloud_providers() {
    let store = MemoryKeyStore::new().with("anthropic", "a-key");
    let env = env_of(&[("FAL_API_KEY", "f-key")]);
    let reg = Registry::build_with(&default_config(), &store, &env, reqwest::Client::new()).unwrap();
    let chat: Vec<&str> = reg.chat_providers().iter().map(|p| p.id()).collect();
    assert_eq!(chat, ["anthropic", "ollama", "lmstudio"]);
    let jobs: Vec<&str> = reg.job_providers().iter().map(|p| p.id()).collect();
    assert_eq!(jobs, ["fal"]);
    let skipped: Vec<&str> = reg.skipped().iter().map(|s| s.id.as_str()).collect();
    assert_eq!(skipped, ["openai", "gemini", "openrouter"]);
    assert!(reg.skipped()[0].reason.contains("OPENAI_API_KEY"));
    assert!(!format!("{reg:?}").contains("a-key"));
    assert_eq!(reg.chat("anthropic").unwrap().display_name(), "Anthropic");
    assert!(reg.job("fal").is_some());
}
