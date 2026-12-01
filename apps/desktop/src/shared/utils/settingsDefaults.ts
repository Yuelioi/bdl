// Fill missing JSON object fields recursively. Arrays are user choices, not
// positional defaults; false, zero, null and an empty array remain explicit values.
export const fillMissingDefaults = <T>(defaults: T, saved: unknown): T => {
  if (saved === undefined) return JSON.parse(JSON.stringify(defaults)) as T
  if (isObject(defaults) && isObject(saved)) {
    return Object.fromEntries(Object.entries(defaults).map(([key, value]) => [
      key, fillMissingDefaults(value, Object.hasOwn(saved, key) ? saved[key] : undefined),
    ])) as T
  }
  return JSON.parse(JSON.stringify(saved)) as T
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === 'object' && !Array.isArray(value)

// Compare nested preferences field by field. A preset list is replaced as a unit.
export function changedSettings(before: object, after: object): Record<string, unknown> {
  const changes: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(after)) {
    const previous: unknown = Reflect.get(before, key)
    if (isObject(previous) && isObject(value)) {
      const nested = changedSettings(previous, value)
      if (Object.keys(nested).length) changes[key] = nested
    } else if (JSON.stringify(previous) !== JSON.stringify(value)) {
      changes[key] = value
    }
  }
  return changes
}
