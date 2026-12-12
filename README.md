# YRChat Plugin SDK

This repository contains `@yrchat/plugin-vite`, the browser-side `@yrchat/plugin-sdk`, and the `yrchat-plugin-sdk` Rust crate. They share the `wit/yrchat-plugin.wit` contract used by YRChat 0.5.x: plugin components exchange CBOR values through WIT, while host effects use typed WIT requests and results.

Plugin UIs use the separate `@yrchat/plugin-sdk` package instead of depending on Tauri APIs directly:

```ts
import { createPluginClient } from '@yrchat/plugin-sdk';

const host = createPluginClient('dev.example.my-plugin');
const result = await host.invoke<{ value: string }>('start', { difficulty: 'easy' });
await host.close();
```

Pass a `fallback` adapter to `createPluginClient` when the UI needs mock behavior in a
regular browser during development. The adapter is ignored when the UI runs in YRChat.

`createPluginClient` also accepts an operation map, so `invoke` infers the payload and result:

```ts
type Operations = {
  start: { payload: { difficulty: 'easy' | 'hard' }; result: { value: string } };
};

const host = createPluginClient<Operations>('dev.example.my-plugin');
const result = await host.invoke('start', { difficulty: 'easy' });
```

Unknown operations and wrong payloads are compile errors on a typed client. Clients created
without an operation map keep the untyped `invoke<T>('operation', payload)` form.

Client failures throw `PluginError`, which extends `Error` and carries a `code`
(`invalid_request`, `host_unavailable`, `transport`, `host_error`) and the failing `operation`.
`isPluginError` narrows an unknown catch value.

```ts
import { defineConfig } from 'vite';
import yrchatPlugin from '@yrchat/plugin-vite';

export default defineConfig({
  plugins: [yrchatPlugin({ manifest: 'manifest.json', crate: 'src-plugin/Cargo.toml' })],
});
```

```rust
use yrchat_plugin_sdk::{export_plugin, Plugin};

#[derive(Default)]
struct MyPlugin;

impl Plugin for MyPlugin {
    // Implement handle and resume.
}

export_plugin!(MyPlugin);
```

`PluginResponse` has a constructor for every host effect: `ai_chat`, `ai_vision`,
`character_profile`, `character_emotion`, `network`, `private_storage_get`,
`private_storage_set` and `provider`. Each takes the request (or the storage key and value)
plus the continuation to resume with. Host results reach `resume` as `PluginHostResult`, which
can also be built with `PluginHostResult::ok` and `PluginHostResult::failed`.

`vite build` builds the UI, compiles the Rust crate as a WIT Component for `wasm32-wasip2`, validates the plugin manifest, and creates a reproducible `.yrplugin` archive.

## Theme

`@yrchat/plugin-sdk/theme.css` is the shared game theme used by the chess, draw-guess and
landlord plugins: the `--yr-*` design tokens plus the `yr-*` shell, button, panel and modal
classes. Import it once in the plugin UI and layer game-specific styles on top.

```ts
import '@yrchat/plugin-sdk/theme.css';
```
