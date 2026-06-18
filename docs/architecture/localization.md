# Localization

Localization keeps UI language selection separate from API collection, storage,
and metric calculations. It is intentionally lightweight while the product UI is
still changing.

## Responsibilities

- Store the selected UI locale in SettingsStore.
- Normalize unsupported locales to the default locale.
- Provide frontend translation keys and a `t()` lookup helper.
- Let UI surfaces migrate text gradually without changing backend contracts.

## Non-Responsibilities

- Translating upstream API field names.
- Translating raw JSON payloads.
- Localizing stored historical data.
- Fetching remote translation bundles.
- Formatting currency or date rules beyond browser locale formatting helpers.

## Supported Locales

Current locales:

```text
zh-CN
en-US
```

Default locale:

```text
zh-CN
```

## Settings Integration

SettingsStore persists:

```text
locale
```

Unsupported values are normalized to `zh-CN`.

## Current Frontend Coverage

The first localized surface is the top-level navigation registered by
`VIEW_DEFINITIONS`.

Most existing page copy remains Chinese for now. Future UI work should move text
into translation keys when the touched surface is changed, rather than doing a
large one-time copy migration.

## Current Implementation

Current backend normalization lives in [settings.rs](../../src-tauri/src/settings.rs).
Current frontend translation registry lives in [main.ts](../../src/main.ts).
