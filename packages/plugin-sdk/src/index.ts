import { invoke as tauriInvoke } from '@tauri-apps/api/core';

export type PluginPayload = Record<string, unknown>;

export interface PluginHostAdapter {
  invoke<T>(operation: string, payload: PluginPayload): Promise<T>;
  close(): Promise<void>;
}

export interface PluginClientOptions {
  /** Used outside YRChat, for example by a Vite development preview. */
  fallback?: PluginHostAdapter;
}

export type PluginErrorCode = 'invalid_request' | 'host_unavailable' | 'transport' | 'host_error';

/** Error thrown by the host bridge, tagged with a machine-readable code. */
export class PluginError extends Error {
  readonly code: PluginErrorCode;
  readonly operation?: string;

  constructor(code: PluginErrorCode, message: string, operation?: string) {
    super(message);
    this.name = 'PluginError';
    this.code = code;
    if (operation !== undefined) this.operation = operation;
  }
}

export function isPluginError(value: unknown): value is PluginError {
  return value instanceof PluginError;
}

export interface OperationDefinition<TPayload = PluginPayload, TResult = unknown> {
  payload: TPayload;
  result: TResult;
}

export type OperationMap = Record<string, OperationDefinition<any, any>>;

export interface PluginClient<TOperations extends OperationMap = OperationMap> {
  invoke<K extends keyof TOperations & string>(
    operation: K,
    payload?: TOperations[K]['payload'],
  ): Promise<TOperations[K]['result']>;
  /** Untyped escape hatch; only available on clients without a concrete operation map. */
  invoke<T>(
    operation: string extends keyof TOperations ? string : never,
    payload?: PluginPayload,
  ): Promise<T>;
  publishMessage(text: string, emotion?: string): Promise<void>;
  close(): Promise<void>;
}

interface TauriWindow extends Window {
  __TAURI_INTERNALS__?: unknown;
}

function hasTauriHost(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in (window as TauriWindow);
}

function validatePluginId(pluginId: string): void {
  if (!/^[A-Za-z0-9._-]{1,128}$/.test(pluginId)) {
    throw new PluginError('invalid_request', `Invalid YRChat plugin ID: ${pluginId}`);
  }
}

function unavailable(operation?: string): never {
  throw new PluginError('host_unavailable', 'YRChat plugin host is unavailable', operation);
}

/** Creates the host bridge used by a plugin UI. */
export function createPluginClient<TOperations extends OperationMap = OperationMap>(
  pluginId: string,
  options: PluginClientOptions = {},
): PluginClient<TOperations> {
  validatePluginId(pluginId);

  const invoke = async <T>(operation: string, payload: PluginPayload = {}): Promise<T> => {
    if (!operation.trim()) {
      throw new PluginError('invalid_request', 'Plugin operation must not be empty', operation);
    }
    if (hasTauriHost()) {
      return tauriInvoke<T>('invoke_plugin', { pluginId, operation, payload });
    }
    return options.fallback?.invoke<T>(operation, payload) ?? unavailable(operation);
  };

  return {
    invoke,

    async publishMessage(text: string, emotion = '正常'): Promise<void> {
      const message = text.trim();
      if (!message) {
        throw new PluginError(
          'invalid_request',
          'Dialog message must not be empty',
          'publish_dialog_message',
        );
      }
      if (message.length > 500) {
        throw new PluginError(
          'invalid_request',
          'Dialog message must be 500 characters or fewer',
          'publish_dialog_message',
        );
      }
      await invoke<void>('publish_dialog_message', { text: message, emotion });
    },

    async close(): Promise<void> {
      if (hasTauriHost()) {
        await tauriInvoke<void>('close_plugin');
        return;
      }
      if (options.fallback) {
        await options.fallback.close();
        return;
      }
      unavailable();
    },
  };
}
