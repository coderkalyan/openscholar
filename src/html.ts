const RAW = Symbol("raw");

interface Raw {
  [RAW]: string;
}

/** Marks a string as pre-escaped markup so `html` interpolates it verbatim. */
export function raw(value: string): Raw {
  return { [RAW]: value };
}

function escape(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function resolve(value: unknown): string {
  if (value === null || value === undefined || value === false) return "";
  if (Array.isArray(value)) return value.map(resolve).join("");
  if (typeof value === "object" && RAW in (value as Raw)) return (value as Raw)[RAW];
  return escape(String(value));
}

/** Tagged template that escapes every interpolation unless wrapped in `raw`. */
export function html(strings: TemplateStringsArray, ...values: unknown[]): string {
  return strings.reduce(
    (out, chunk, i) => out + resolve(values[i - 1]) + chunk,
  );
}
