//! The only test touching the real process environment. It lives in its
//! own test binary (and is its only test) so no other thread reads the
//! environment while it is modified.

use lumencast_ai::keys::resolve_key;
use lumencast_ai::MemoryKeyStore;

#[test]
fn process_env_overrides_store() {
    let store = MemoryKeyStore::new().with("lumencast-ai-env-test", "from-store");
    std::env::remove_var("LUMENCAST_AI_ENV_TEST_API_KEY");
    assert_eq!(resolve_key("lumencast-ai-env-test", &store).unwrap().unwrap().expose(), "from-store");
    std::env::set_var("LUMENCAST_AI_ENV_TEST_API_KEY", "from-env");
    assert_eq!(resolve_key("lumencast-ai-env-test", &store).unwrap().unwrap().expose(), "from-env");
    std::env::remove_var("LUMENCAST_AI_ENV_TEST_API_KEY");
}
