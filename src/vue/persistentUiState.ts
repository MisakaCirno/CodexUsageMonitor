import { ref, watch, type Ref } from "vue";

export function usePersistentBoolean(key: string, defaultValue: boolean): Ref<boolean> {
  const value = ref(readStoredBoolean(key, defaultValue));

  watch(value, (nextValue) => {
    writeStoredBoolean(key, nextValue);
  });

  return value;
}

function readStoredBoolean(key: string, defaultValue: boolean): boolean {
  try {
    const stored = window.localStorage.getItem(key);
    if (stored === "true") return true;
    if (stored === "false") return false;
  } catch {
    return defaultValue;
  }
  return defaultValue;
}

function writeStoredBoolean(key: string, value: boolean): void {
  try {
    window.localStorage.setItem(key, String(value));
  } catch {
    // UI preferences are best-effort; failing to persist should not affect the app.
  }
}
