use lumencast_ai::config::{self, default_config, default_config_toml, Config};
use lumencast_ai::{AiError, ProviderEntry, ProviderKind};

/// Every table in a TOML document, recursively.
fn tables(v: &toml::Value) -> Vec<&toml::value::Table> {
    let mut out = Vec::new();
    match v {
        toml::Value::Table(t) => {
            out.push(t);
            t.values().for_each(|c| out.extend(tables(c)));
        }
        toml::Value::Array(a) => a.iter().for_each(|c| out.extend(tables(c))),
        _ => {}
    }
    out
}

fn assert_no_key_fields(text: &str) {
    let v: toml::Value = toml::from_str(text).unwrap();
    for t in tables(&v) {
        for k in t.keys() {
            let k = k.to_ascii_lowercase();
            assert!(
                !(k == "key" || k.contains("api_key") || k == "token" || k == "secret"),
                "found secret-like field `{k}` in:\n{text}"
            );
        }
    }
}

#[test]
fn defaults_parse_and_cover_examples() {
    let cfg = default_config();
    let ids: Vec<&str> = cfg.providers.iter().map(|p| p.id.as_str()).collect();
    for id in ["openai", "anthropic", "gemini", "openrouter", "ollama", "lmstudio", "fal"] {
        assert!(ids.contains(&id), "missing {id}");
    }
    assert_eq!(cfg.get("ollama").unwrap().base_url(), "http://localhost:11434/v1");
    assert_eq!(cfg.get("lmstudio").unwrap().base_url(), "http://localhost:1234/v1");
    assert!(!cfg.get("ollama").unwrap().requires_key());
    assert!(!cfg.get("lmstudio").unwrap().requires_key());
    assert!(cfg.get("openai").unwrap().requires_key());
    assert_eq!(cfg.get("fal").unwrap().models.image.as_deref(), Some("fal-ai/flux/schnell"));
    assert!(default_config_toml().contains("# OpenRouter"));
    assert_no_key_fields(default_config_toml());
}

#[test]
fn round_trip_through_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("providers.toml");
    let mut cfg = default_config();
    let mut groq = ProviderEntry::new("groq", ProviderKind::OpenaiCompatible);
    groq.base_url = Some("https://api.groq.com/openai/v1/".into());
    groq.models.chat = Some("llama-3.3-70b-versatile".into());
    cfg.upsert(groq);
    config::save(&path, &cfg).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# lumencast AI providers"));
    assert_no_key_fields(&text);
    let loaded = config::load(&path).unwrap();
    assert_eq!(loaded, cfg);
    assert_eq!(loaded.get("groq").unwrap().base_url(), "https://api.groq.com/openai/v1");
}

#[test]
fn serialized_config_never_has_key_field() {
    let mut cfg = Config::default();
    for kind in [
        ProviderKind::OpenaiCompatible,
        ProviderKind::Anthropic,
        ProviderKind::Gemini,
        ProviderKind::Ollama,
        ProviderKind::Fal,
        ProviderKind::Comfyui,
    ] {
        let mut e = ProviderEntry::new(format!("p{}", cfg.providers.len()), kind);
        e.display_name = Some("Name".into());
        e.base_url = Some("http://example.test".into());
        e.models.chat = Some("c".into());
        e.models.image = Some("i".into());
        cfg.upsert(e);
    }
    let text = cfg.to_toml().unwrap();
    assert_no_key_fields(&text);
    assert_eq!(Config::from_toml(&text).unwrap(), cfg);
}

#[test]
fn keys_in_file_are_rejected() {
    let text = "[[provider]]\nid = \"openai\"\nkind = \"openai_compatible\"\napi_key = \"sk-123\"\n";
    let err = Config::from_toml(text).unwrap_err();
    let msg = err.to_string();
    assert!(matches!(err, AiError::Config(_)));
    assert!(msg.contains("OPENAI_API_KEY"), "{msg}");
    assert!(!msg.contains("sk-123"), "error must not echo the key: {msg}");
}

#[test]
fn invalid_files_are_config_errors() {
    let dup = "[[provider]]\nid = \"a\"\nkind = \"gemini\"\n[[provider]]\nid = \"a\"\nkind = \"fal\"\n";
    assert!(Config::from_toml(dup).unwrap_err().to_string().contains("duplicate"));
    let bad_kind = "[[provider]]\nid = \"a\"\nkind = \"skynet\"\n";
    assert!(matches!(Config::from_toml(bad_kind), Err(AiError::Config(_))));
    let bad_id = "[[provider]]\nid = \"My Provider\"\nkind = \"gemini\"\n";
    assert!(Config::from_toml(bad_id).is_err());
    let typo = "[[provider]]\nid = \"a\"\nkind = \"gemini\"\nbase_ulr = \"x\"\n";
    assert!(Config::from_toml(typo).is_err());
}

#[test]
fn missing_file_falls_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config::load_or_default(&dir.path().join("none.toml")).unwrap();
    assert_eq!(cfg, default_config());
    assert!(config::load(&dir.path().join("none.toml")).is_err());
}

#[test]
fn default_path_is_under_lumencast() {
    if let Some(p) = config::default_path() {
        assert!(p.ends_with("lumencast/providers.toml"));
    }
}

#[test]
fn local_url_detection() {
    for url in ["http://localhost:1234/v1", "http://127.0.0.1:8080", "http://[::1]:11434/v1"] {
        assert!(config::is_local_url(url), "{url}");
    }
    for url in ["https://api.openai.com/v1", "https://localhost.evil.com/v1"] {
        assert!(!config::is_local_url(url), "{url}");
    }
}
