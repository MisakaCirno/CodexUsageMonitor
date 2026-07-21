import { ref, watch, type Ref } from "vue";

export function usePersistentBoolean(key: string, defaultValue: boolean): Ref<boolean> {
  return usePersistentUiState(key, defaultValue, (candidate): candidate is boolean => (
    typeof candidate === "boolean"
  ));
}

export function usePersistentUiState<T>(
  key: string,
  defaultValue: T,
  isValid: (value: unknown) => value is T
): Ref<T> {
  const value = ref(readStoredValue(key, defaultValue, isValid)) as Ref<T>;

  watch(value, (nextValue) => {
    writeStoredValue(key, nextValue);
  }, { deep: true });

  return value;
}

export function oneOf<T extends string>(values: readonly T[]): (value: unknown) => value is T {
  return (value: unknown): value is T => (
    typeof value === "string" && values.includes(value as T)
  );
}

export function arrayOf<T>(isValidItem: (value: unknown) => value is T): (value: unknown) => value is T[] {
  return (value: unknown): value is T[] => (
    Array.isArray(value) && value.every(isValidItem)
  );
}

function readStoredValue<T>(
  key: string,
  defaultValue: T,
  isValid: (value: unknown) => value is T
): T {
  try {
    const stored = window.localStorage.getItem(key);
    if (stored === null) return defaultValue;
    const parsed: unknown = JSON.parse(stored);
    return isValid(parsed) ? parsed : defaultValue;
  } catch {
    return defaultValue;
  }
}

function writeStoredValue<T>(key: string, value: T): void {
  try {
    window.localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // UI preferences are best-effort; failing to persist should not affect the app.
  }
}
