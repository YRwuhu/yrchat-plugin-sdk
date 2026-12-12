# YRChat Plugin SDK

Browser-side host bridge for YRChat plugin UIs.

```ts
import { createPluginClient } from '@yrchat/plugin-sdk';

const host = createPluginClient('dev.example.my-plugin');
const result = await host.invoke<{ value: string }>('start', { difficulty: 'easy' });
await host.publishMessage('轮到你出牌了。', '正常');
await host.close();
```

Plugins should use this package instead of importing Tauri APIs directly. A `fallback`
adapter can provide mock behavior when the UI runs in a regular browser during development.
`publishMessage` sends a character line to YRChat's main dialog and speaks it through the
configured voice provider. The plugin manifest must grant `permissions.dialog_message`.

## Typed operation maps

```ts
import { createPluginClient } from '@yrchat/plugin-sdk';

type Operations = {
  start: { payload: { difficulty: 'easy' | 'hard' }; result: { value: string } };
  stop: { payload: { reason?: string }; result: void };
};

const host = createPluginClient<Operations>('dev.example.my-plugin');
const result = await host.invoke('start', { difficulty: 'easy' });
```

`invoke` infers the payload and result from the map, so unknown operations and wrong payloads
are compile errors. A client created without an operation map keeps the untyped
`invoke<T>('operation', payload)` form.

## Errors

Client failures throw `PluginError`, which extends `Error` and carries a `code` and the failing
`operation`:

| Code | Meaning |
| --- | --- |
| `invalid_request` | The plugin ID, operation name or dialog message is invalid. |
| `host_unavailable` | The UI runs outside YRChat and no `fallback` adapter was provided. |
| `transport` | Available to adapters that fail to reach the host. |
| `host_error` | Available to adapters that receive an error from the host. |

```ts
import { isPluginError } from '@yrchat/plugin-sdk';

try {
  await host.publishMessage('轮到你出牌了。');
} catch (error) {
  if (isPluginError(error) && error.code === 'host_unavailable') showOfflineNotice();
}
```

## Theme

`@yrchat/plugin-sdk/theme.css` is the shared game theme: the `--yr-*` design tokens plus the
`yr-*` shell, button, panel and modal classes used by the chess, draw-guess and landlord
plugins.

```ts
import '@yrchat/plugin-sdk/theme.css';
import './styles.css';
```
