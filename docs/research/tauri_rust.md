# tauri_rust: Tauri 2, typed IPC, frontend template, packaging, Rust crate versions (checked 2026-12-07)

## Q1-versions-msrv [verified]
Q: What are the latest stable versions of the tauri and tauri-build crates and the npm packages @tauri-apps/api and @tauri-apps/cli, and what is the Tauri 2 MSRV?
A: Current stable versions: crate `tauri` 2.13.0 (2026-11-28) and `tauri-build` 2.8.0 (2026-11-28). On npm, `@tauri-apps/api` 2.13.0 and `@tauri-apps/cli` 2.13.0 (dist-tag `latest`; `next` = 3.0.0-alpha.x). The Tauri 2 MSRV is Rust 1.92. Three sources agree: the tauri 2.13.0 changelog says 'Set MSRV to 1.92'; the workspace Cargo.toml at tag tauri-v2.13.0 has `rust-version = "1.92"` and `edition = "2024"`; crates.io lists rust_version 1.92 for tauri 2.13.0 and tauri-build 2.8.0 (the 2.12.x / 2.7.x lines were 1.90). A Tauri 3 prerelease line exists (tauri 3.0.0-alpha.6, 2026-11-06, rust_version 1.95) and is not stable. Related v2 crates: tauri-utils 2.11.0, tauri-plugin-shell 2.6.0, wry 0.58.2. npm @tauri-apps/plugin-opener 2.7.3.
Notes: The crates.io crate pages are a JS single-page app. The version data comes from the crates.io JSON API.
Sources: https://crates.io/api/v1/crates/tauri ; https://crates.io/api/v1/crates/tauri-build ; https://crates.io/crates/tauri ; https://crates.io/crates/tauri-build ; https://registry.npmjs.org/-/package/@tauri-apps%2fapi/dist-tags ; https://registry.npmjs.org/-/package/@tauri-apps%2fcli/dist-tags ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/Cargo.toml ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/CHANGELOG.md ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/packages/api/package.json

## Q1-commands-state [verified]
Q: Can a #[tauri::command] be async, take State<'_, T> and return Result<T, E> with E: serde::Serialize? How do Builder::manage and invoke_handler(generate_handler!) work?
A: Yes, confirmed in the v2 docs and the 2.13.0 source. Example: `#[tauri::command] async fn scan(state: tauri::State<'_, AppState>) -> Result<Vec<Device>, AppError>`.
- Async commands run via `async_runtime::spawn`. Non-async commands run on the main thread unless marked `#[tauri::command(async)]`.
- An async command with borrowed arguments (`&str`, `State<'_, T>`) must return a `Result`.
- Everything a command returns, errors included, must implement `serde::Serialize`. The docs pattern is a `#[derive(Debug, thiserror::Error)]` enum plus a manual `impl serde::Serialize`.
- `Builder::manage<T>(self, state: T) where T: Send + Sync + 'static`. Managing the same type twice panics. Using the wrong `State` type is not a compile error: the invoke is rejected at runtime with 'state not managed'.
- `.invoke_handler(tauri::generate_handler![a, b])`: only the last `invoke_handler` call takes effect.
Sources: https://v2.tauri.app/develop/calling-rust/ ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/develop/calling-rust.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/develop/state-management.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/src/app.rs

## Q1-channel-emit [verified]
Q: Can tauri::ipc::Channel<T> stream progress (JS: new Channel() from @tauri-apps/api/core), and how does AppHandle::emit work?
A: Confirmed. The docs call `tauri::ipc::Channel<T>` the recommended mechanism for streaming: fast and ordered, and used internally for download progress and child-process output.
- Rust: `fn download(app: AppHandle, url: String, on_event: Channel<DownloadEvent>)`, then `on_event.send(ev)` returns `tauri::Result<()>`. The docs use a `#[serde(tag = "event", content = "data")]` enum for the payload.
- JS: `import { invoke, Channel } from '@tauri-apps/api/core'; const onEvent = new Channel<DownloadEvent>(); onEvent.onmessage = (m) => {...}; await invoke('download', { url, onEvent });`. core.ts at 2.13.0 exports Channel and invoke.
- Global events: `use tauri::{AppHandle, Emitter}; app.emit("name", payload)`. Signature: `Emitter::emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<()>`. `emit_to` and `emit_filter` also exist.
- The docs say events are not type-safe, carry JSON only and work by evaluating JavaScript, so they do not suit large data.
Sources: https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/develop/calling-frontend.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/src/ipc/channel.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/src/lib.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/packages/api/src/core.ts ; https://v2.tauri.app/develop/calling-rust/

## Q2-capabilities-acl [verified]
Q: Where do Tauri 2 capability files live, and how are app-defined commands allowed or restricted (default-allowed? build.rs AppManifest::commands?)
A: - **Location:** capability files are JSON, JSON5 or TOML in `src-tauri/capabilities/`. All of them are enabled automatically unless `app.security.capabilities` lists identifiers or inline capabilities; then only the listed ones apply. App-defined permissions are TOML only, in `src-tauri/permissions/`.
- **Default:** every command registered via `invoke_handler` is allowed for all windows and webviews.
- **To restrict:** in build.rs, `tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&["scan_devices"]))).unwrap();`. This autogenerates `allow-scan-devices` and `deny-scan-devices` (underscores become hyphens) under `permissions/autogenerated/`.
- Once an app manifest exists, the runtime rejects any app command the calling window's capability does not grant.
- Remote origins can never reach app commands without a `remote` capability.
- App permissions are referenced without a prefix. Plugin permissions use a prefix, e.g. `core:default`, `opener:default`.
Notes: The deny-unlisted behaviour comes from reading the webview/mod.rs IPC check: it rejects when `has_app_manifest()` is true and no ACL resolves. That file is crates/tauri/src/webview/mod.rs at tag tauri-v2.13.0, also opened.
Sources: https://v2.tauri.app/security/capabilities/ ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/security/capabilities.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/security/permissions.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-build/src/acl.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-utils/src/acl/build.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-build/src/lib.rs

## Q2-csp-freeze-isolation [verified]
Q: How are CSP (app.security.csp), freezePrototype and the isolation pattern configured?
A: - **CSP:** `app.security.csp` takes a string or an object (directive -> source list). Default is `null`, and the create-tauri-app template ships `"csp": null`, so no CSP is applied. At compile time Tauri adds nonces and hashes for bundled scripts and styles. `devCsp` covers dev mode. `dangerousDisableAssetCspModification` (default false) turns that injection off. The docs example uses `connect-src: ipc: http://ipc.localhost`.
- **freezePrototype:** `app.security.freezePrototype` (default false) runs `Object.freeze(Object.prototype)` before any frontend code. Polyfills that extend built-in prototypes break.
- **Isolation:** `"pattern": {"use": "isolation", "options": {"dir": "../dist-isolation"}}`; the default is `brownfield`. Every IPC message passes through a sandboxed iframe app (`window.__TAURI_ISOLATION_HOOK__`) and is AES-GCM encrypted. ES modules do not load in the isolation app. It needs the tauri Cargo feature `isolation`, which the CLI adds automatically based on the config.
Sources: https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-schema-generator/schemas/config.schema.json ; https://v2.tauri.app/reference/config/ ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/security/csp.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/concept/Inter-Process%20Communication/isolation.md ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-utils/src/config.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-cli/src/interface/rust/manifest.rs ; https://raw.githubusercontent.com/tauri-apps/create-tauri-app/dev/templates/_base_/src-tauri/%25(v2)%25tauri.conf.json.lte

## Q3-msi-wix [verified]
Q: Does bundle.targets ["msi"] use WiX v3, is it downloaded automatically, and what bundle.windows.wix options exist?
A: Confirmed. `bundle.targets` accepts `msi` (also nsis, deb, rpm, appimage, app, dmg, or `all`), and MSI uses WiX Toolset v3.
- **Auto-download:** if the `WixTools-3.14.1` folder in Tauri's tools directory is missing or incomplete, tauri-bundler 2.13.0 downloads `https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip`, checks SHA-256 `6ac824e1642d6f7277d0ed7ea09411a508f6116ba6fae0aa5f2c7daa2ff43d31` and extracts it there.
- MSI builds only on Windows and need the VBSCRIPT optional feature (light.exe). main.wxs uses `InstallScope="perMachine"`.
- **`bundle.windows.wix` keys:** version (major/minor up to 255, patch/build up to 65535), upgradeCode, language (default en-US), template, fragmentPaths, componentGroupRefs, componentRefs, featureGroupRefs, featureRefs, mergeRefs, enableElevatedUpdateTask, bannerPath (493x58), dialogImagePath (493x312), fipsCompliant.
- The default upgradeCode is a UUIDv5 of `<productName>.exe.app.x64`. The docs recommend setting it explicitly.
Notes: The prerequisites page says VBSCRIPT is being deprecated by Microsoft and may be disabled in future Windows versions.
Sources: https://v2.tauri.app/distribute/windows-installer/ ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/distribute/windows-installer.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-bundler/src/bundle/windows/msi/mod.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-bundler/src/bundle/windows/msi/main.wxs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-schema-generator/schemas/config.schema.json ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/start/prerequisites.mdx

## Q3-webview-signing [verified]
Q: What are the bundle.windows.webviewInstallMode options and the code-signing options (certificateThumbprint, signCommand)?
A: - **webviewInstallMode** (default `{"type":"downloadBootstrapper","silent":true}`): downloadBootstrapper (needs internet, +0 MB), embedBootstrapper (needs internet, ~1.8 MB), offlineInstaller (offline, ~127 MB), fixedRuntime (takes `path`, ~180 MB), skip.
- **Other windows keys:** allowDowngrades (default true), minimumWebview2Version, bundleVCRuntime (default false), nsis.installMode (`currentUser` by default; also `perMachine`, `both`).
- **Signing with signtool:** `certificateThumbprint` (SHA-1 of the cert), `digestAlgorithm` (`sha256`), `timestampUrl`, `tsp` (RFC 3161, default false).
- **Custom signing:** `signCommand` as a string (e.g. `relic sign --file %1 --key azure --config relic.conf`) or as `{cmd, args}`, where `%1` is the file path.
- Signing runs when signCommand or certificateThumbprint is set. The bundler also signs externalBin sidecars unless they are already signed or `TAURI_SKIP_SIDECAR_SIGNATURE_CHECK=true`.
- The docs note that since 2024 EV certificates no longer give instant SmartScreen reputation.
Notes: The docs table calls the fixed-runtime mode `fixedVersion`, but the JSON `type` value is `fixedRuntime`.
Sources: https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-schema-generator/schemas/config.schema.json ; https://v2.tauri.app/distribute/windows-installer/ ; https://v2.tauri.app/distribute/sign/windows/ ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/distribute/Sign/windows.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-bundler/src/bundle.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-bundler/src/bundle/settings.rs

## Q3-sidecar-elevation [partially_verified]
Q: How must bundle.externalBin sidecars be named (name-<target-triple>.exe), and can a sidecar carry a requireAdministrator manifest and be launched via ShellExecuteExW runas?
A: - **Naming:** `externalBin: ["binaries/driver-helper"]` requires `src-tauri/binaries/driver-helper-x86_64-pc-windows-msvc.exe`. Get the triple from `rustc --print host-tuple`.
- **Location:** the bundler places sidecars next to the main exe with the triple stripped. tauri 2.13.0 added `app.path().resolve_external_bin("driver-helper")`, which returns `<exe_dir>\driver-helper.exe`.
- **Manifest:** Tauri ships the file as built. The bundler only signs it if unsigned, so a manifest embedded when the helper is compiled should survive.
- **Launching:** plugin-shell's `sidecar()` spawns via `std::process::Command` (CreateProcess). Microsoft states that CreateProcess* fails with error 740 for apps whose manifest requires elevation and says to use ShellExecute(Ex) instead.
- **runas:** `SHELLEXECUTEINFOW.lpVerb = "runas"` makes UAC prompt for consent or credentials. `SEE_MASK_NOCLOSEPROCESS` (0x00000040) returns `hProcess` so the caller can wait. `SEE_MASK_NOASYNC` is 0x00000100.
- Tauri does not document elevated sidecars.
Notes: Each piece is verified separately in Tauri source and Microsoft docs, but no official source covers the combination. The 740 statement comes from an archived Microsoft blog post. Microsoft's current secbp page recommends an asInvoker main app plus an elevated helper launched with ShellExecute runas. windows-rs signature: `pub unsafe fn ShellExecuteExW(pexecinfo: *mut SHELLEXECUTEINFOW) -> Result<()>`.
Sources: https://v2.tauri.app/develop/sidecar/ ; https://raw.githubusercontent.com/tauri-apps/tauri-docs/v2/src/content/docs/develop/sidecar.mdx ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/src/path/mod.rs ; https://raw.githubusercontent.com/tauri-apps/plugins-workspace/v2/plugins/shell/src/process/mod.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-bundler/src/bundle.rs ; https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-shellexecuteinfow ; https://learn.microsoft.com/en-us/archive/blogs/winsdk/why-am-i-receiving-the-error-code-740-the-requested-operation-requires-elevation-when-launchingstarting-an-application ; https://learn.microsoft.com/en-us/windows/win32/secbp/running-with-administrator-privileges ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Shell/fn.ShellExecuteExW.html

## Q4-specta-status [verified]
Q: What are the latest versions of tauri-specta, specta and ts-rs? Are tauri-specta and specta still 2.0.0-rc.x?
A: Yes, still RC: tauri-specta 2.0.0-rc.29 (2026-11-13), specta 2.0.0-rc.28 (2026-11-05), specta-typescript 0.0.15 (2026-11-05). crates.io's max_stable_version is still the v1 line (tauri-specta 1.0.2 from 2023, specta 1.0.5), which the README marks as Tauri v1 only, so always pin exact versions. rc.29's published dependencies: specta `=2.0.0-rc.28` with [derive, function], specta-typescript ^0.0.15 (optional), and tauri ^2 with feature `specta`. The crate docs say v2 is 'still in beta' and that it is 'really important you use `=`' on the Specta version. The RC series dates back at least to rc.19 (2024-09-09). GitHub marks rc.28 and rc.29 as regular, non-prerelease releases. ts-rs latest stable is 12.0.1 (2026-01-31).
Notes: The crate docs' own example still says `cargo add tauri-specta@=2.0.0-rc.28`, while the published crate is rc.29.
Sources: https://crates.io/api/v1/crates/tauri-specta ; https://crates.io/api/v1/crates/specta ; https://crates.io/api/v1/crates/specta-typescript ; https://crates.io/api/v1/crates/ts-rs ; https://crates.io/api/v1/crates/tauri-specta/2.0.0-rc.29/dependencies ; https://raw.githubusercontent.com/specta-rs/tauri-specta/v2.0.0-rc.29/README.md ; https://raw.githubusercontent.com/specta-rs/tauri-specta/v2.0.0-rc.29/src/lib.rs ; https://api.github.com/repos/specta-rs/tauri-specta/releases?per_page=4 ; https://crates.io/crates/tauri-specta ; https://crates.io/crates/specta ; https://crates.io/crates/ts-rs

## Q4-tauri-specta-usage [verified]
Q: What is the minimal tauri-specta usage (derives, export path, command wrapper generation)?
A: - **Cargo.toml:** `tauri-specta = { version = "=2.0.0-rc.29", features = ["derive", "typescript"] }`, `specta = "=2.0.0-rc.28"`, `specta-typescript = "0.0.15"`.
- **Commands:** annotate with `#[tauri::command] #[specta::specta]`. DTOs and errors derive `#[derive(serde::Serialize, specta::Type)]`.
- **Setup:** `let builder = tauri_specta::Builder::<tauri::Wry>::new().commands(tauri_specta::collect_commands![scan_devices]);` then `#[cfg(debug_assertions)] builder.export(specta_typescript::Typescript::default(), "../src/bindings.ts")`, `tauri::Builder::default().invoke_handler(builder.invoke_handler())`, and `builder.mount_events(app)` in setup.
- **Frontend:** `import { commands, events } from "./bindings"`. Channel arguments are typed as `Channel<T>`, but only as top-level arguments or return values.
- **Errors:** `ErrorHandlingMode` is Throw (default), Result, ResultUnknown or DataError.
- **64-bit integers:** specta-typescript refuses usize, isize, i64, u64, i128 and u128 ('BigInt Forbidden'). Use u32, f64, String or `#[specta(type = String)]` instead.
Notes: Tauri 2.13.0 added `specta::Type` impls for ipc::Request and ipc::Response behind the tauri `specta` feature ('matching how tauri::ipc::Channel is handled'). It also added `tauri::command_metadata!`.
Sources: https://raw.githubusercontent.com/specta-rs/tauri-specta/v2.0.0-rc.29/src/lib.rs ; https://raw.githubusercontent.com/specta-rs/tauri-specta/v2.0.0-rc.29/Cargo.toml ; https://raw.githubusercontent.com/specta-rs/specta/v2.0.0-rc.28/specta-typescript/src/error.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/CHANGELOG.md

## Q4-ts-rs-usage [verified]
Q: What is the minimal ts-rs usage (derives, export path, command wrappers)?
A: ts-rs 12.0.1, semver-stable, crates.io rust_version 1.78.
- **Derive:** `ts-rs = "12"`; `#[derive(serde::Serialize, ts_rs::TS)] #[ts(export)] struct Device {..}`.
- **Export:** bindings are written by generated tests when you run `cargo test` (or `cargo test export_bindings`). They go to `TS_RS_EXPORT_DIR` (default `./bindings`); the README suggests setting it in `.cargo/config.toml [env]` with `relative = true`.
- `#[ts(export_to = "..")]` is relative to that directory; a trailing `/` means a directory.
- Programmatic export: `TS::export_all`, `TS::export`, `TS::export_to_string`.
- **serde-compat** (default feature) honours rename, rename-all, tag, content, untagged, skip, flatten and default.
- **Large integers:** v12 added `TS_RS_LARGE_INT`, default `bigint`, for i64, u64, i128 and u128. Set it to `number` or avoid 64-bit ints, since serde_json sends numbers.
- **Wrappers:** ts-rs generates types only. You hand-write the `invoke<T>()` wrappers.
Notes: The README on main says MSRV 1.88.0, while the crates.io metadata for 12.0.1 says 1.78.0. The difference may reflect unreleased changes on main.
Sources: https://raw.githubusercontent.com/Aleph-Alpha/ts-rs/main/README.md ; https://raw.githubusercontent.com/Aleph-Alpha/ts-rs/main/CHANGELOG.md ; https://raw.githubusercontent.com/Aleph-Alpha/ts-rs/v12.0.0/ts-rs/src/lib.rs ; https://crates.io/api/v1/crates/ts-rs

## Q4-verdict [partially_verified]
Q: Which is more stable for Tauri 2 now, tauri-specta + specta or ts-rs?
A: My conclusion from the primary data:
- **ts-rs is the more stable dependency:** semver 12.x, no RC, limited to types.
- **tauri-specta is still RC:** at least since rc.19 in 2024. Upgrading between RCs means exact-pin bumps of specta and specta-typescript together; the rc.24 notes point to the Specta release notes for breaking changes.
- **But tauri-specta is better integrated:** it is actively maintained (rc.28 and rc.29 in Nov 2026), it gives end-to-end typing of commands, events and channels, and Tauri 2.13.0 added first-party hooks (the `specta` feature and `command_metadata!`). The specta README rates its TypeScript exporter 'Stable'.
- **Choice:** tauri-specta with exact pins and a CI check that regenerated bindings match the committed file, if full command typing matters. ts-rs with handwritten invoke wrappers if minimizing RC risk matters more.
Notes: 'More stable' is a judgement drawn from release status and changelogs, not something a source states directly.
Sources: https://crates.io/api/v1/crates/tauri-specta ; https://crates.io/api/v1/crates/ts-rs ; https://api.github.com/repos/specta-rs/tauri-specta/releases?per_page=4 ; https://raw.githubusercontent.com/specta-rs/specta/main/README.md ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/CHANGELOG.md

## Q5-react-ts-template [verified]
Q: Which Vite, React and TypeScript versions does the create-tauri-app react-ts template use, and what is the invoke import path in @tauri-apps/api v2?
A: create-tauri-app 4.8.1 is on GitHub and crates.io (2026-12-03); npm's `latest` tag still points at 4.7.5.
- **react-ts template (same at tags 4.8.0 and 4.8.1):** react and react-dom ^19.1.0, @types/react ^19.1.8, @vitejs/plugin-react ^6.0.2, vite ^8.0.16, typescript ~6.0.3, @tauri-apps/api ^2, @tauri-apps/plugin-opener ^2, @tauri-apps/cli ^2.
- Build script is `tsc && vite build`. The dev server uses port 1420 with strictPort, and HMR port 1421 when TAURI_DEV_HOST is set.
- **Rust side:** edition 2024, `tauri = "2"`, tauri-plugin-opener, a default capability with `core:default` and `opener:default`, and `csp: null`.
- **Import:** `import { invoke } from "@tauri-apps/api/core"` (v1 used `@tauri-apps/api/tauri`).
- **npm latest today:** vite 8.4.1, react 19.3.1, typescript 7.0.2.
Notes: I did not inspect the template embedded in the npm 4.7.5 package. It was published the same day as crate 4.8.0, which has identical react-ts dependencies.
Sources: https://raw.githubusercontent.com/tauri-apps/create-tauri-app/dev/templates/template-react-ts/package.json.lte ; https://raw.githubusercontent.com/tauri-apps/create-tauri-app/create-tauri-app-v4.8.1/templates/template-react-ts/package.json.lte ; https://raw.githubusercontent.com/tauri-apps/create-tauri-app/dev/templates/template-react-ts/src/App.tsx.lte ; https://raw.githubusercontent.com/tauri-apps/create-tauri-app/dev/templates/template-react-ts/vite.config.ts.lte ; https://raw.githubusercontent.com/tauri-apps/create-tauri-app/dev/templates/_base_/src-tauri/Cargo.toml.lte ; https://raw.githubusercontent.com/tauri-apps/create-tauri-app/dev/templates/_base_/src-tauri/capabilities/%25(v2)%25default.json.lte ; https://raw.githubusercontent.com/tauri-apps/create-tauri-app/dev/CHANGELOG.md ; https://api.github.com/repos/tauri-apps/create-tauri-app/releases?per_page=5 ; https://registry.npmjs.org/create-tauri-app ; https://registry.npmjs.org/-/package/vite/dist-tags ; https://registry.npmjs.org/-/package/react/dist-tags ; https://registry.npmjs.org/-/package/typescript/dist-tags

## Q6-crate-versions [verified]
Q: What are the latest stable versions of the supporting crates, with crates.io links?
A: Latest stable on crates.io: tokio 1.54.1, reqwest 0.13.5, serde 1.0.229, serde_json 1.0.157, thiserror 2.0.21 (yes, 2.x), anyhow 1.0.105, tracing 0.1.44, tracing-subscriber 0.3.23, tracing-appender 0.2.5, sha2 0.11.3 (0.11.2 was yanked), hex 0.4.3, quick-xml 0.42.0, roxmltree 0.21.2, scraper 0.29.0, uuid 1.29.3, time 0.3.55, url 2.5.9, cab 0.6.0 (last release 2024-04-05), embed-resource 3.0.12, tauri-winres 0.3.7 (tauri-build 2.8.0 itself depends on it). The highest declared rust_version among them is uuid 1.89, then sha2 and time 1.88 and quick-xml 1.86, all at or below Tauri's 1.92. Links follow the pattern https://crates.io/crates/<name>, e.g. https://crates.io/crates/reqwest and https://crates.io/crates/tracing-subscriber.
Notes: I queried the crates.io API for every crate listed (https://crates.io/api/v1/crates/<name>); only a sample of those URLs is listed in sources.
Sources: https://crates.io/api/v1/crates/tokio ; https://crates.io/api/v1/crates/reqwest ; https://crates.io/api/v1/crates/sha2 ; https://crates.io/api/v1/crates/tauri-winres ; https://crates.io/crates/tokio ; https://crates.io/crates/reqwest ; https://crates.io/crates/serde ; https://crates.io/crates/serde_json ; https://crates.io/crates/thiserror ; https://crates.io/crates/anyhow ; https://crates.io/crates/tracing ; https://crates.io/crates/tracing-subscriber ; https://crates.io/crates/tracing-appender ; https://crates.io/crates/sha2 ; https://crates.io/crates/hex ; https://crates.io/crates/quick-xml ; https://crates.io/crates/roxmltree ; https://crates.io/crates/scraper ; https://crates.io/crates/uuid ; https://crates.io/crates/time ; https://crates.io/crates/url ; https://crates.io/crates/cab ; https://crates.io/crates/embed-resource ; https://crates.io/crates/tauri-winres ; https://raw.githubusercontent.com/RustCrypto/hashes/master/sha2/CHANGELOG.md ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-build/Cargo.toml

## Q6-reqwest [verified]
Q: What is the rustls feature name in the latest reqwest line, and does ClientBuilder::https_only exist?
A: reqwest 0.13.0 made these breaking changes:
- rustls is now the default TLS backend: `default = ["default-tls","charset","http2","system-proxy"]` with `default-tls = ["rustls"]`.
- The default crypto provider is aws-lc-rs; `rustls-no-provider` lets you choose another.
- `rustls-tls` was renamed to `rustls`.
- The rustls root-store features were removed; rustls-platform-verifier is used by default.
- `native-tls` now includes ALPN (`native-tls-no-alpn` turns it off).
- `query` and `form` became opt-in features.
Other features: json, stream, blocking, gzip, brotli, zstd, deflate, cookies, multipart, hickory-dns, socks, http3.

`ClientBuilder::https_only(bool)` exists in 0.13.5 (default false) and redirects are checked against it too. The changelog prefers `tls_backend_rustls()` over `use_rustls_tls()`. 0.13.4 fixed stripping of sensitive headers on scheme-changing redirects.
Notes: Building aws-lc-rs on x86_64-pc-windows-msvc needs a C compiler and NASM. Prebuilt NASM objects are used only with `AWS_LC_SYS_PREBUILT_NASM=1` or the `prebuilt-nasm` feature (per the aws-lc-rs docs).
Sources: https://raw.githubusercontent.com/seanmonstar/reqwest/v0.13.5/Cargo.toml ; https://raw.githubusercontent.com/seanmonstar/reqwest/v0.13.5/CHANGELOG.md ; https://raw.githubusercontent.com/seanmonstar/reqwest/v0.13.5/src/async_impl/client.rs ; https://raw.githubusercontent.com/seanmonstar/reqwest/v0.13.5/src/redirect.rs ; https://crates.io/api/v1/crates/reqwest/0.13.5 ; https://aws.github.io/aws-lc-rs/requirements/windows.html

## Q6-feature-names [verified]
Q: What are the key feature names (tracing-subscriber json/env-filter, tracing-appender, tokio, uuid, time, url, quick-xml, roxmltree, scraper, sha2, serde)?
A: From crates.io metadata and docs.rs:
- **tracing-subscriber 0.3.23:** `env-filter` (EnvFilter), `json` (requires fmt and std), `local-time`. Defaults: fmt, ansi, registry, std, smallvec, tracing-log.
- **tracing-appender 0.2.5:** no features. `rolling::{minutely, hourly, daily, weekly, never}`, `RollingFileAppender::builder()`, and `non_blocking(w)` returning `(NonBlocking, WorkerGuard)`.
- **tokio:** no defaults; full, rt-multi-thread, macros, fs, process, sync, time, io-util, signal.
- **uuid:** v4, v7, serde. **time:** formatting, parsing, macros, serde, local-offset. **url:** serde.
- **quick-xml:** serialize, encoding (no defaults).
- **roxmltree:** default std, positions. **scraper:** default main, errors; optional serde.
- **sha2:** default alloc, oid; optional zeroize.
- **serde:** derive. **serde_json:** raw_value, preserve_order. **anyhow:** backtrace. **thiserror:** std.
Sources: https://crates.io/api/v1/crates/tracing-subscriber/0.3.23 ; https://crates.io/api/v1/crates/tokio/1.54.1 ; https://crates.io/api/v1/crates/uuid/1.29.3 ; https://crates.io/api/v1/crates/time/0.3.55 ; https://crates.io/api/v1/crates/quick-xml/0.42.0 ; https://docs.rs/tracing-subscriber/0.3.23/tracing_subscriber/ ; https://docs.rs/tracing-appender/0.2.5/tracing_appender/ ; https://raw.githubusercontent.com/tokio-rs/tracing/tracing-appender-0.2.5/tracing-appender/src/rolling.rs ; https://raw.githubusercontent.com/RustCrypto/hashes/master/sha2/README.md

## Q6-helper-manifest-embedding [verified]
Q: Should embed-resource or tauri-winres embed the requireAdministrator manifest in the helper exe?
A: Either works.
- **embed-resource 3.0.12:** build.rs `embed_resource::compile("helper-manifest.rc", embed_resource::NONE).manifest_required().unwrap();`. The .rc file contains `#define RT_MANIFEST 24` and `1 RT_MANIFEST "helper.exe.manifest"`; the manifest has `<requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>`. In 3.x `CompilationResult` is `#[must_use]`, and the README says to use `.manifest_required()` when the manifest matters for security.
- **tauri-winres 0.3.7** (builds on embed-resource 3): `let mut res = tauri_winres::WindowsResource::new(); res.set_manifest(xml); res.compile()?;`. `set_manifest_file` and `compile_for(&[..])` also exist.
- **Caution:** tauri-build calls `compile_for_everything()`, which links its resource and manifest into every target of the src-tauri package. It also offers `WindowsAttributes::app_manifest(String)` for the main app's manifest.
Notes: The tauri-winres README still shows `tauri-winres = "0.1"`, but the crate is 0.3.7. The default Tauri manifest only declares Common-Controls v6 and sets no requestedExecutionLevel.
Sources: https://raw.githubusercontent.com/nabijaczleweli/rust-embed-resource/master/README.md ; https://raw.githubusercontent.com/tauri-apps/winres/main/src/lib.rs ; https://raw.githubusercontent.com/tauri-apps/winres/main/Cargo.toml ; https://raw.githubusercontent.com/tauri-apps/winres/main/README.md ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-build/src/lib.rs ; https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri-build/src/windows-app-manifest.xml

## Q6-windows-crate-alignment [verified]
Q: Which windows crate version does Tauri use, and what is the latest windows crate (feature names for ShellExecuteExW)?
A: - **Tauri's version:** tauri 2.13.0 depends on `windows = "0.62"` and webview2-com 0.39 on Windows targets.
- **Latest:** crates.io's newest `windows` release is 0.101.0 (2026-11-30). The previous one was 0.62.2 (2025-10-06).
- **Features:** `Win32_UI_Shell` (ShellExecuteExW lives in `windows::Win32::UI::Shell`), `Win32_System_Threading`, `Win32_Foundation`, `Win32_Security`, `Win32_System_Registry`, `Win32_System_Restore` and `Win32_Devices_DeviceAndDriverInstallation` all exist in both 0.62.2 and 0.101.0.
- **Docs lag:** microsoft.github.io/windows-docs-rs currently renders 0.62.2 docs.
- **Duplication:** using 0.101 in app code alongside Tauri's 0.62 would compile two copies of the windows crate.
Notes: I did not review the API or behaviour changes between windows 0.62 and 0.101.
Sources: https://raw.githubusercontent.com/tauri-apps/tauri/tauri-v2.13.0/crates/tauri/Cargo.toml ; https://crates.io/api/v1/crates/windows ; https://crates.io/api/v1/crates/windows/0.62.2 ; https://crates.io/api/v1/crates/windows/0.101.0 ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Shell/fn.ShellExecuteExW.html

## DESIGN IMPLICATIONS
- Toolchain baseline: Rust 1.92 or newer, pinned in rust-toolchain.toml, edition 2024. Dependencies: tauri = "2.13", tauri-build = "2.8", @tauri-apps/api and @tauri-apps/cli at ^2.13.0. Stay on the v2 line and ignore the 3.0.0-alpha releases (they need Rust 1.95).
- IPC contract: every long-running command (scan, catalog lookup, download, verify, install) is `async` and returns `Result<T, AppError>`. AppError is a thiserror 2 enum with an explicit serde::Serialize impl that produces stable `{ code, message }` objects. Sync commands run on the main thread and would freeze the UI.
- Progress streaming: each long operation takes a `tauri::ipc::Channel<ProgressEvent>` argument. ProgressEvent is a `#[serde(tag = "event", content = "data")]` enum. `Emitter::emit` is used only for small global notifications such as device-change.
- App state: one `Builder::manage(AppState)` with interior Mutex or RwLock. Use tokio::sync::Mutex only where a guard is held across .await. Use a type alias to avoid wrapping the state in a Mutex twice, which would cause runtime 'state not managed' errors.
- Deny-by-default IPC: build.rs calls `tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[...all commands...]))`. `src-tauri/capabilities/main.json` grants window `main` only explicit `allow-<kebab-command>` entries plus the minimal `core:*` permissions. Remove the template's `opener` plugin and `opener:default` unless needed. Never add `remote` capabilities.
- Frontend hardening: replace the template's `"csp": null` with a strict object CSP (e.g. default-src 'self'; connect-src ipc: http://ipc.localhost; img-src 'self' data:; object-src 'none'; no remote origins). Set `freezePrototype: true` and test the React dependencies with it. Consider the isolation pattern: a small dependency-free classic-script isolation app that allow-lists command names and argument shapes. The CLI adds the `isolation` Cargo feature automatically.
- Do not confuse `tauri_build::Attributes::app_manifest(AppManifest)`, which is the IPC permission manifest, with `tauri_build::WindowsAttributes::app_manifest(String)`, which is the PE manifest XML. The main GUI exe keeps the default (asInvoker plus Common-Controls) manifest.
- Elevated installer helper: build it as its own Cargo package in the workspace, not as a second [[bin]] of src-tauri. tauri-build links its resource and manifest into every target of the src-tauri package. The helper's build.rs embeds a `requireAdministrator` manifest via embed-resource 3 `.manifest_required()` or tauri-winres `set_manifest`.
- Ship the helper via `bundle.externalBin: ["binaries/driver-helper"]` as `driver-helper-x86_64-pc-windows-msvc.exe`. Resolve it at runtime with `app.path().resolve_external_bin("driver-helper")` (tauri 2.13.0 or newer). Launch it with ShellExecuteExW: lpVerb "runas", fMask SEE_MASK_NOCLOSEPROCESS (0x40) and SEE_MASK_NOASYNC (0x100), then wait on hProcess and read the exit code. Never use plugin-shell `sidecar()` for it, since CreateProcess fails with error 740, so plugin-shell may not be needed at all.
- Helper channel: ShellExecuteEx with runas gives no stdio redirection. Pass a job file path or a named-pipe name as arguments and return results via exit code plus a JSON result file or pipe in a location with an admin-only or explicit DACL. The helper must re-validate inputs itself and re-verify hashes and Authenticode signatures on its own copy of the package before installing (TOCTOU), since it is the elevation boundary.
- Install location: use the MSI target (WiX template InstallScope=perMachine, Program Files) or NSIS `installMode: "perMachine"`. The elevated helper then lives in a directory only admins can write. The NSIS default `currentUser` puts it in a user-writable location, which is a privilege-escalation risk.
- Packaging: `bundle.targets: ["msi"]` (optionally also nsis), built on Windows CI with VBSCRIPT enabled. Pre-provision or cache WiX 3.14.1 for offline or reproducible builds, otherwise the bundler downloads it from GitHub with SHA-256 pinning. Set a fixed `bundle.windows.wix.upgradeCode` and an explicit MSI-compatible version. Choose webviewInstallMode deliberately: downloadBootstrapper is the default; use embedBootstrapper or offlineInstaller for offline or locked-down machines.
- Code signing: configure `signCommand` (e.g. Azure Artifact Signing or relic with `%1`) or `certificateThumbprint` + `digestAlgorithm: "sha256"` + `timestampUrl`. The bundler will also sign the helper sidecar unless it is already signed. Optionally, the main app verifies the helper's signature before elevating. Expect SmartScreen warnings until reputation builds, even with an EV certificate.
- Typed IPC: preferred is tauri-specta `=2.0.0-rc.29` + specta `=2.0.0-rc.28` + specta-typescript `0.0.15`. Export `src/bindings.ts` in debug builds, commit it, and have CI regenerate it and fail on a diff. DTOs avoid usize, isize, i64 and u64: driver versions and dates become String, sizes u32/f64 or String. The fallback is ts-rs 12 with `TS_RS_LARGE_INT=number` and a thin handwritten `invoke` wrapper layer. Keep the wrappers behind one module so the generator can be swapped.
- Frontend scaffold: create-tauri-app react-ts gives React 19, Vite 8, TypeScript ~6.0, @vitejs/plugin-react 6 and dev port 1420. All IPC imports come from `@tauri-apps/api/core` (invoke, Channel).
- HTTP client for trusted sources: reqwest 0.13 with `default-features = false, features = ["rustls", "http2", "charset", "json", "stream"]` (add `system-proxy` for corporate proxies, `query` if `.query()` is used). Configure `ClientBuilder::https_only(true)`, a restrictive redirect policy, timeouts, and a host allow-list check on the final URL. Windows CI needs NASM or `AWS_LC_SYS_PREBUILT_NASM=1`. Alternatives are `rustls-no-provider` with ring, or `native-tls` (SChannel).
- Integrity: hash downloads in a streaming fashion with sha2 0.11 (`Sha256::new`/`update`/`finalize`) and compare lowercase hex via `hex::encode`. Parse catalogs with roxmltree (read-only DOM) or quick-xml with the `serialize` feature. Use scraper only as a last resort for vendor pages. Use cab 0.6 for .cab extraction, but treat it as a low-activity dependency.
- Logging: tracing + tracing-subscriber (features `env-filter`, `json`) + tracing-appender `rolling::daily` with `non_blocking`. Store the WorkerGuard in managed state so logs flush on exit. The helper writes its own log file that the main app can collect.
- windows crate: use windows 0.62.x in the app crate to match tauri 2.13.0 and avoid duplicate builds. The standalone helper crate can pin 0.62 as well. Features needed include Win32_UI_Shell, Win32_System_Threading and Win32_Foundation (plus device-install and restore features as other topics determine).

## RISKS/UNKNOWNS
- tauri-specta and specta remain release candidates. Breaking changes between RCs require coordinated exact-pin upgrades. crates.io's `max_stable_version` for both is the v1 (Tauri v1-only) line, so an unpinned `cargo add` picks the wrong major version.
- Tauri 2.13.0 introduced `command_metadata!` and first-party `specta` hooks. Whether Tauri (v2.x or v3) will ship official typed bindings that supersede tauri-specta is unknown.
- Launching an elevated sidecar is not documented by Tauri. The approach is assembled from Tauri source (externalBin placement, `resolve_external_bin`, plugin-shell using std::process::Command) and Microsoft docs (error 740 from an archived 2013 blog; runas semantics from the SHELLEXECUTEINFOW reference). The exact error code ShellExecuteExW returns when the user declines UAC was not verified here.
- `PathResolver::resolve_external_bin` exists only from tauri 2.13.0. The fallback of `current_exe()`'s parent directory was not checked against Tauri documentation.
- WiX v3 (3.14.1) remains the MSI toolchain. MSI builds depend on the VBSCRIPT optional feature, which Microsoft is deprecating, so future Windows build agents could break MSI creation. No Tauri announcement of a WiX v4+ migration was found (not searched exhaustively).
- npm `create-tauri-app` dist-tag `latest` is 4.7.5, while GitHub and crates.io have 4.8.1. Template contents were verified only from the GitHub tags (4.8.0 and 4.8.1 have identical react-ts dependencies).
- The template pins TypeScript ~6.0.3 while npm `latest` is 7.0.2. Compatibility of TS 7 with Vite 8, the React types and the bindings generators was not verified.
- reqwest 0.13's default rustls uses aws-lc-rs, which has extra Windows build requirements (NASM unless prebuilt objects are enabled). The behaviour of rustls-platform-verifier for revocation checks on Windows was not investigated.
- windows crate jumped from 0.62.2 to 0.101.0 (2026-11-30). API and feature changes in 0.101 were not reviewed, and the windows-docs-rs site still shows 0.62.2.
- ts-rs metadata is inconsistent: the README on main says MSRV 1.88, crates.io 12.0.1 says 1.78. The default `TS_RS_LARGE_INT=bigint` silently mismatches the JSON numbers serde_json produces.
- The isolation pattern adds encryption overhead and forbids ES modules inside the isolation app. Interaction with tauri-specta-generated bindings and with Channels under isolation was not tested.
- `freezePrototype: true` may break React-ecosystem libraries or polyfills that extend prototypes. This needs runtime testing.
- sha2 0.11 moved to the new digest/hybrid-array output types (0.11.2 was yanked). Older code samples using GenericArray or `{:x}` formatting may not compile. The exact API differences were not verified.
- cab 0.6.0 was last released in 2024-04-05. Its maintenance and robustness against malformed or hostile cabinets are unknown. HTML scraping (scraper) of vendor sites is inherently brittle and is a supply-chain trust question.
- The Tauri 3 alpha line (MSRV 1.95) signals an upcoming major version. How long Tauri 2 will be maintained is unknown.
