# lumencast-ai v0.1.0: implementation report

`lumencast-ai` is the bring-your-own AI provider layer for lumencast. It is a standalone library crate
(edition 2021, `GPL-3.0-or-later`, `publish = false`, MSRV 1.88 because keyring 4 requires it).
It has no app types, so it can move into the app workspace unchanged.

Status: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` and `cargo test` (57 tests) all pass. The tests make
no network calls.

## 1. Crate versions (from Cargo.lock)

| crate | version | notes |
|---|---|---|
| naga | **30.0.2** | features `glsl-in`, `wgsl-in`, `wgsl-out`. `cargo tree -i naga` confirms wgpu 30.0.2 resolves to this same naga. |
| reqwest | 0.12.28 | `default-features = false`, `json`, `stream`, `http2`, `rustls-tls-native-roots` (see deviations) |
| rustls / ring | 0.23.48 / 0.17.14 | TLS stack. No OpenSSL, no aws-lc. |
| tokio | 1.54.1 | `rt-multi-thread`, `macros`, `time`, `fs`, `io-util` |
| keyring | 4.2.0 | default `v1` feature. keyring-core 1.1.0. Stores: apple-native-keyring-store 1.0.3 (macOS Keychain), windows-native-keyring-store 1.1.0, zbus-secret-service-keyring-store 1.0.1 (Linux/BSD Secret Service) |
| serde / serde_json | 1.0.229 / 1.0.154 | |
| toml | 1.2.3+spec-1.1.0 | |
| thiserror | 2.0.21 | |
| async-trait | 0.1.92 | |
| futures | 0.3.34 | |
| dirs | 7.0.0 | |
| tracing | 0.1.44 | |
| base64 | 0.22.1 | decodes `data:` image URIs |
| *dev:* wiremock | 0.6.5 | mock HTTP server |
| *dev:* tempfile | 3.27.0 | |
| *dev:* wgpu | 30.0.2 | real-GPU contract test |

I checked the publish date of every direct dependency version on crates.io. The newest is toml 1.2.3,
published 2026-11-25. Transitive dependencies were left to Cargo's resolver. `genai` is **not** used. Each adapter is
about 150 lines of direct reqwest code, which gives exact control over headers and error mapping (the
mapping tests depend on that) and avoids another dependency tree. I did not test whether genai 0.7
compiles here.

### License audit

I checked every package in `cargo tree -e normal,build,dev --target all`, which covers macOS, Windows
and Linux. All licenses are GPL-3.0 compatible: MIT, Apache-2.0 (incl. LLVM exception), BSD-2/3,
ISC, Zlib, Unicode-3.0, Unlicense OR MIT, Apache-2.0 OR BSL-1.0 and MIT OR Apache OR LGPL-2.1+ (r-efi).
The less common ones:

- MPL-2.0: `option-ext`, pulled in by `dirs`. MPL 2.0 allows combination with the GPL.
- Apache-2.0 AND ISC: `ring`.
- BSD-3: `pp-rs` (naga's GLSL preprocessor) and `subtle`.

No package needed an exception.

## 2. Module overview

| module | contents |
|---|---|
| `capability` | `Capabilities`: a bitflags-style set (`TEXT, TOOLS, IMAGE, VIDEO, MODEL3D, DEPTH, SEGMENTATION`) with `|`, `contains` and `names()`. No `bitflags` dependency. |
| `provider` | Traits `Provider`, `ChatProvider` (async `chat`), `JobProvider` (`submit/poll/fetch/estimate_cost`). Types: `ChatRequest{model, system, messages, temperature, max_tokens}`, `ChatMessage{role, text}`, `ChatResponse{text, model, usage, finish_reason}`, `JobRequest{kind, model, prompt, width, height, extra}`, `JobKind::Image`, `JobHandle` (serializable, so polling can resume after a restart), `JobStatus::{Queued{position}, Running{progress}, Done, Failed}`, `CostEstimate`. An empty `model` means the provider's configured default. |
| `config` | `providers.toml` at `dirs::config_dir()/lumencast/providers.toml` (`default_path()`). Functions: `load`, `load_or_default`, `save` (atomic temp file + rename), `default_config()`, `default_config_toml()`. The starter file is commented and has entries for OpenAI, Anthropic, Gemini, OpenRouter, Ollama `localhost:11434`, LM Studio `localhost:1234` and fal. Entries use `deny_unknown_fields`, and ids are checked to be unique and limited to `[a-z0-9_-]`. **Any `key`/`api_key`/`token`/`secret`/`password` field is rejected on load**, with a message naming the env var to use instead. The struct has no field that could hold a key, so one can never be serialized. |
| `keys` | `KeyStore` trait with `KeyringStore` (service `"lumencast"`, account = provider id) and `MemoryKeyStore`. Resolution: env var `<ID>_API_KEY` (non-alphanumerics become `_`) wins over the store. Blank env vars are ignored and keys are trimmed. `get_key/set_key/delete_key` are provided; deleting a missing key is a no-op and setting an empty key deletes it. `ApiKey` prints `ApiKey(***)` in Debug. keyring errors that carry secret bytes (`BadEncoding`, `BadDataFormat`) are never formatted. |
| `http` | `AdapterConfig` (id, base URL, default models, key, shared `reqwest::Client`); its Debug output is redacted. `default_client()` sets a 15 s connect timeout and a 300 s total timeout. Key headers are marked `set_sensitive`. Shared send/decode code maps statuses to `AiError` and **removes the key from any provider error text**. |
| `chat::openai_compatible` | `POST {base}/chat/completions`, Bearer auth only when a key exists. Works for OpenAI, OpenRouter, Groq, Together, Mistral, DeepSeek, xAI, LM Studio, llama.cpp, vLLM and Ollama `/v1`. Accepts `content` as a string or as a list of parts. |
| `chat::anthropic` | `POST {base}/v1/messages` with `x-api-key` and `anthropic-version: 2023-06-01`. `max_tokens` defaults to 4096 because the API requires it. Only `text` blocks are returned; thinking blocks are skipped. The base URL may include `/v1` or not. |
| `chat::gemini` | `POST {base}/v1beta/models/{model}:generateContent` with `x-goog-api-key` (the key is never put in the URL). Sends `systemInstruction` and `generationConfig`, maps the assistant role to `model`, drops `thought` parts, and turns a blocked prompt (`promptFeedback.blockReason`) into an error. |
| `jobs::fal` | Generic fal queue adapter. Submit: `POST {base}/{model}` with `Authorization: Key <key>`. Poll: `GET .../{app}/requests/{id}/status`. Result: `GET .../{app}/requests/{id}`. Here `app` is the first two path segments of the model id: `fal-ai/flux/dev` is queued under `fal-ai/flux`. The adapter prefers the `status_url`/`response_url` returned at submit, **but only if they share the base URL's origin**, so the key is never sent to another host. The input is `{prompt, image_size:{width,height}}` merged with `extra`. `COMPLETED` with an `error` field becomes `Failed`. `estimate_cost` uses an approximate per-megapixel table for 3 FLUX models and returns `None` for any other model. |
| `jobs::download` | Downloads every output URL as soon as the job finishes. It also decodes `data:…;base64` URIs, streams to `*.part` and then renames, caps files at 512 MiB, refuses schemes other than http(s), **never sends the auth header to the CDN**, and sanitizes file names. |
| `jobs::run_job` | Runs submit, poll and fetch in one call, with a poll interval, an overall timeout (`AiError::Timeout`), an `AtomicBool` cancel flag (`AiError::Cancelled`) and a per-status callback for progress UI. |
| `registry` | `Registry::build(&Config, &dyn KeyStore)` and `build_with(.., env, client)`. Provides `chat_providers()`, `job_providers()`, `chat(id)`, `job(id)` and `skipped()`. A provider that needs a key but has none, a keychain failure, or `comfyui` is listed in `skipped()` with a reason for the UI instead of failing the whole build. Localhost providers never need a key. |
| `shader` | GLSL `mainImage` to WGSL with an LLM repair loop (section 3). Submodules: `source` (fence stripping, sanitizing, wrapping), `compile` (naga pipeline, error remapping, contract check), `generate` (prompt and loop). |
| `error` | `AiError::{Http{status,message}, Auth, RateLimited{retry_after}, InsufficientCredits, Provider, Config, Key, Io, Timeout, Cancelled}`, with Display text written for end users. Status mapping: 401/403 → `Auth`, 402 → `InsufficientCredits`, 429 → `RateLimited` (parses `Retry-After`), 408/504 → `Timeout`. Bodies saying the account is out of credit (OpenAI `insufficient_quota` on 429, Anthropic "credit balance" on 400, fal "Exhausted balance" on 403) also map to `InsufficientCredits`. Connection refused gives "could not connect to host:port. Is the server running…". `is_retryable()` helper. |

Examples:
- `cargo run --example shader_cli -- --provider <id> [--model m] [--attempts n] [--config path] [--out file] "prompt"` prints the WGSL and writes `./out.wgsl`.
- `cargo run --example validate -- [--full] [--wgsl] file.glsl` validates without any AI. By default the file is treated as `mainImage` code; `--full` treats it as a complete shader.

## 3. Host-app shader contract (exact)

These facts were checked with naga 30.0.2 and with an offscreen render on real wgpu 30.0.2 (Metal)
in `tests/gpu_pipeline.rs`.

**Shader module.** `GeneratedShader::wgsl` is one WGSL module with exactly one entry point:
`@fragment fn main(@builtin(position) gl_FragCoord: vec4<f32>) -> FragmentOutput`. The **entry
point name is `"main"`** (`lumencast_ai::shader::ENTRY_POINT`). naga renames the wrapper body to `main_1`.
The module has no vertex stage.

**Pipeline the host must create:**
1. `fragment: Some(FragmentState { module: &generated, entry_point: Some("main"), targets: &[Some(<format>.into())], .. })`.
   It has one color output at `@location(0)` (`vec4<f32>`), and alpha is always `1.0`.
2. A separate vertex module that the host owns, drawing a fullscreen triangle with `draw(0..3, 0..1)`
   and no vertex buffers:
   ```wgsl
   @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
       let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
       return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
   }
   ```
   The fragment stage reads only `@builtin(position)`. It has no varyings.
3. **Bind group 0, binding 0:** `BindingType::Buffer { ty: Uniform, has_dynamic_offset: false, min_binding_size: Some(32) }`,
   with `visibility: FRAGMENT`. There are no other bindings, no immediates/push constants, and no
   optional features (the module validates with `naga::valid::Capabilities::empty()`).

**Uniform buffer: 32 bytes, std140, which here is identical to the WGSL uniform layout:**

| offset | size | GLSL | WGSL | field |
|---:|---:|---|---|---|
| 0 | 4 | `float iTime` | `f32` | seconds |
| 4 | 4 | `float iFrame` | `f32` | frame counter, as a float |
| 8 | 8 | `vec2 iResolution` | `vec2<f32>` | **size of the render target** in px |
| 16 | 16 | `vec4 iMouse` | `vec4<f32>` | xy = pointer, zw = click (px, bottom-left origin) |

`lumencast_ai::ShaderUniforms` (`#[repr(C)]`, size asserted at compile time) and its `to_bytes() -> [u8; 32]`
produce this layout for `queue.write_buffer`. A unit test checks naga's own layouter gives the struct
`span == 32` with member offsets `[0, 4, 8, 16]`.

**Coordinates.** The wrapper calls `mainImage(c, vec2(gl_FragCoord.x, iResolution.y - gl_FragCoord.y))`,
so `fragCoord` has a Shadertoy-style bottom-left origin even though the wgpu framebuffer is top-left.
That only works if `iResolution` equals the attachment size. The GPU test confirms the top-left texel
gets `fragCoord.y ≈ 63.5` at 64×64.

**The wrapped GLSL** (`wrap_glsl`), with the user code between the prelude and `main`:
```glsl
#version 450
layout(set = 0, binding = 0, std140) uniform U { float iTime; float iFrame; vec2 iResolution; vec4 iMouse; };
layout(location = 0) out vec4 outColor;
<user mainImage code>
void main() {
    vec4 c = vec4(0.0);
    mainImage(c, vec2(gl_FragCoord.x, iResolution.y - gl_FragCoord.y));
    outColor = vec4(c.rgb, 1.0);
}
```

### Pipeline details
- **Sanitizing** (`sanitize_user_glsl`):
  - Takes the code from the markdown fence: the first block that mentions `mainImage`, else the longest block. An unterminated fence runs to the end of the reply.
  - Blanks out `#version`, `precision` lines, global `out` declarations, and redeclarations of the 4 uniforms (single-line or block form). Removed lines become empty lines, so **line numbers still match the model's code block**.
  - Rejects code that declares its own `main` (any spacing; comments are ignored), code with no `mainImage`, uniforms outside the contract (the message suggests `const` instead), and `iChannel*` use.
- **Compiling** (`compile_main_image` / `glsl_to_wgsl`):
  - Steps: naga GLSL frontend (fragment stage), then `Validator(ValidationFlags::all(), Capabilities::empty())`, then a contract check (fragment entry `main`; the only binding is the 32-byte uniform at 0/0), then the WGSL backend.
  - **The WGSL output is then parsed and validated again with naga's WGSL frontend**, the same path wgpu uses, so a translation bug fails here and not in the app.
  - Errors come from naga's `emit_to_string_with_path`. For `mainImage` code, spans are moved into the user's code, so messages read like `mainImage.glsl:4:34` with the source line and carets underneath. If an error falls in the wrapper (e.g. the wrong `mainImage` signature), the full shader is shown with a note explaining the likely cause.
- **Generating** (`generate_shader(chat, model, prompt, max_attempts)`, where 0 means the default of 3):
  - The system prompt (`SYSTEM_PROMPT`) states the contract and the projection guidance: black means no light, high contrast, no full-white frames, smooth seamless loops, no strobing, and no loops over 64 iterations.
  - On a compile failure, the model's reply and `repair_message(error)` are appended to the conversation and the model is asked again.
  - Provider errors (auth, rate limit, …) stop the loop at once (`ShaderError::Ai`). Running out of attempts returns `ShaderError::Exhausted{attempts, last_error, last_source}`.

## 4. What was tested and how (57 tests, `cargo test`, no network)

| file | what it covers |
|---|---|
| `tests/config.rs` (8) | default config parses and includes all 7 examples; default URLs and `requires_key`; save → load round trip through a temp file (adds the header, creates parent dirs, normalizes trailing slashes); **no key-like field anywhere** in serialized output (checked recursively over TOML tables) or in the starter file; `api_key` in a file is rejected and the error names `OPENAI_API_KEY` without echoing the key; duplicate, invalid or unknown ids, kinds and fields; missing-file fallback; localhost detection (including `localhost.evil.com`, which must not count as local). |
| `tests/keys.rs` (5) + `tests/keys_env.rs` (1) | env var naming; **env beats store** (injected env and in-memory store); blank env is ignored; trimming; set, get, delete and empty-set-deletes; redacted Debug output; Registry builds the right chat and job sets and lists keyless cloud providers in `skipped()` with the env var hint, without leaking keys in Debug. `keys_env.rs` is the only test that touches the real process env, and it runs in its own test binary. |
| `tests/shader.rs` (11) | wrap + `glsl_to_wgsl` succeeds for **gradient, rings (iTime), plasma**. Also passes: an "LLM idioms" shader (`#define`, mutable globals, `mat2` helper, float loops, `%`, ternary, `fwidth`, int literals in vec constructors) and a 64-step raymarcher. Broken shaders fail with readable messages: `Unknown variable: radius` at `mainImage.glsl:4:34` with the source line, a type mismatch error, and a wrong signature, which points at the wrapper. Full-source line numbers are checked for `glsl_to_wgsl`. Fence stripping: prose around the block, no fences, an unterminated fence, and choosing between several blocks. Stripping of `#version`, precision, uniforms and `out`, with line counts preserved. Rejection of `main`, of a missing `mainImage`, of `iChannel` and of foreign uniforms. |
| `tests/generate.rs` (4) | `MockChatProvider` returns a broken shader, then a valid one. The call **succeeds with `attempts == 2`**, and the **second request contains the exact compiler error text** (`Unknown variable: radius`, `mainImage.glsl:4:`) plus the broken reply as an assistant turn. Also covers: running out of attempts, provider errors stopping the loop at once, and `max_attempts = 0` meaning 3. |
| `tests/http_chat.rs` (8) | wiremock checks the exact JSON body and headers for **OpenAI-compatible** (Bearer, system message first, temperature and max_tokens), **Anthropic** (`x-api-key`, `anthropic-version`, `system`, `max_tokens`, no `Authorization`) and **Gemini** (path, `x-goog-api-key`, roles `user`/`model`, `systemInstruction`, `generationConfig`, no key in the query). Response parsing covers usage, finish reason, model, content-part arrays, and skipping thinking/thought blocks. Errors: **401 → Auth (with the key scrubbed from the message)**, **429 → RateLimited with Retry-After = 12 s**, 402 and Anthropic's "credit balance" → InsufficientCredits, 403 → Auth, non-JSON 200 → Provider, connection refused → friendly Http error, a keyless provider sends no auth header, default model fallback. |
| `tests/http_fal.rs` (5) | Full `run_job` flow: submit (checks `Authorization: Key …` and the merged JSON input), poll statuses IN_QUEUE(3) → IN_PROGRESS → COMPLETED, fetch, then download one http image and one `data:` image. Asserts the file bytes, the `.png` extension and that **no auth header reaches the media URL**. Also: status URLs on another origin are ignored and a tampered handle is refused; 401 → Auth, 429 → RateLimited, 403 "Exhausted balance" → InsufficientCredits; `COMPLETED` + `error` → Failed; a keyless provider fails with Auth; the cost estimate arithmetic; cancellation. |
| `tests/gpu_pipeline.rs` (1) | **Real wgpu 30.0.2**, following section 3: the generated WGSL with entry `"main"`, a separate vertex shader, a bind group layout of 0/0 uniform with `min_binding_size 32`, `ShaderUniforms::to_bytes()`, rendered offscreen at 64×64 and read back. A probe shader feeds iTime (offset 0), iFrame (4), iResolution (8) and iMouse.w (28) into the pixel colors. Checks no wgpu validation errors, exact colors, the y-flip and alpha = 1. A quick mutation check (changing `iFrame`) made it fail as expected. **Passes without running when no GPU adapter exists** (headless CI). |
| unit tests (12) + doctests (2) | status mapping and message extraction, Retry-After parsing, scrubbing, capability set operations, fal origin handling and media-URL discovery, MIME and extension helpers, the uniform byte layout, and naga's layouter matching the documented offsets. |

I also ran `shader_cli` by hand. Against a stopped Ollama it prints
`Network error: could not connect to localhost:11434. Is the server running…`, and an unknown
provider id lists the available ones.

## 5. Not tested against real APIs

No adapter has made a live call. I did not spend cloud credits, and no Ollama or LM Studio server was
running on this machine. Still unverified:
- The real response shapes and error bodies from OpenAI, OpenRouter, Groq, Mistral, DeepSeek, xAI,
  Together, LM Studio, llama.cpp, vLLM and Ollama. The tests use documented shapes.
- Anthropic and Gemini live behavior. The Gemini `thought` flag handling and the block-reason path
  are based on the documented schema.
- The live fal queue. This includes the `{app}` derivation for deeper model paths, whether
  `image_size {width,height}` is accepted by models other than FLUX (`extra` can override it), real
  CDN downloads, and current prices.
- The OS keychains. `KeyringStore` was compiled but never exercised against the macOS Keychain,
  Windows Credential Manager or Linux Secret Service; the tests use `MemoryKeyStore`.
- Model ids in the starter config (`gpt-4.1-mini`, `claude-sonnet-4-5`, `gemini-2.5-flash`,
  `anthropic/claude-sonnet-4.5`, `qwen2.5-coder:7b`, `fal-ai/flux/schnell`) are examples. Users should
  replace them with what their account offers.
- How well real LLMs follow the shader contract and how many repair attempts they need. Only the loop
  mechanics are tested, with a mock.

Quickest live check: `OPENAI_API_KEY=… cargo run --example shader_cli -- --provider openai "slow neon rings"`,
or start Ollama and use `--provider ollama`.

## 6. Deviations from the brief

1. **reqwest `rustls-tls-native-roots` instead of `rustls-tls`.** In reqwest 0.12, `rustls-tls` pulls in
   `webpki-roots`, which is licensed CDLA-Permissive-2.0 and is not on the MIT/Apache/BSD/MPL/ISC/Zlib
   allowlist. Native roots uses the same rustls + ring stack but takes certificates from the OS trust
   store (`rustls-native-certs`, Apache/ISC/MIT), which also suits a desktop app behind a corporate
   proxy. I stayed on reqwest 0.12.28 because 0.13 dropped the `rustls-tls` feature and defaults to
   aws-lc-rs, which needs a C/CMake build.
2. **naga also enables `wgsl-in`**, so the generated WGSL can be validated again. wgpu turns this
   feature on anyway through its default `wgsl` feature, so it costs nothing inside the app workspace.
3. The wrapper uses `vec4 c = vec4(0.0);` instead of `vec4 c;`, so a `mainImage` that never writes its
   output gives black instead of undefined values. `std140` is spelled out in the layout qualifier.
4. `AiError` gained an `Io` variant for download and file failures. `Http` carries an optional status.
5. Added `compile_main_image`, `sanitize_user_glsl`, `ShaderUniforms`, `jobs::run_job`, `Registry::skipped()`
   and a wgpu dev-dependency for the GPU test.

## 7. Known gaps / follow-ups

- **Newer OpenAI reasoning models** (o-series, gpt-5 family) reject `max_tokens` (they want
  `max_completion_tokens`) and may reject `temperature`. `generate_shader` sends `temperature 0.7` and
  `max_tokens 4096`, so those models will return HTTP 400. A per-provider setting or a fallback on
  that 400 is needed.
- No streaming, no tool calling (the `TOOLS` capability is never advertised), no image input, and no
  automatic retry or backoff. `AiError::is_retryable` exists for the app to use. Chat requests are
  cancelled by dropping the future.
- ComfyUI is not implemented; the registry reports it as skipped. Image generation exists only through
  fal. OpenAI and Gemini image endpoints are not wired up, although `models.image` is accepted in the
  config.
- fal: `Running.progress` is always `None`, there is no cancel endpoint call, and the cost table covers
  3 models with approximate prices.
- Shader contract limits: `iResolution` is `vec2`, while Shadertoy's is `vec3`, so `iResolution.z`
  fails and goes through the repair loop. There are no `iTimeDelta`, `iDate` or textures. A user
  struct or function named `U` would clash with the uniform block. Only line-by-line uniform stripping
  is done, which can miss unusual multi-statement lines.
- `Registry::build` reads the keychain once per configured provider. On macOS an unsigned dev binary
  may get an access prompt for items written by a different build. Key lookup could be made lazy.
- On Linux, `keyring` needs a running Secret Service such as GNOME Keyring or KWallet. Without one,
  `<ID>_API_KEY` env vars still work and the provider shows in `skipped()` with the keychain error.
- No `README.md` / `CONTRIBUTING.md` was added. The crate is meant to be folded into the app
  workspace, whose docs should cover it.
