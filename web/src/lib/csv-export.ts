/** Leading characters spreadsheet applications interpret as the start of a formula. */
const FORMULA_PREFIX = /^[=+\-@\t\r]/;

/**
 * Encodes one CSV field per RFC 4180 (always quoted, embedded quotes doubled) and neutralizes
 * spreadsheet formula injection by prefixing text that starts with `=`, `+`, `-`, `@`, TAB or CR
 * with a single quote so it is displayed as literal text.
 */
export function csvTextField(value: string): string {
  const safe = FORMULA_PREFIX.test(value) ? `'${value}` : value;
  return `"${safe.replace(/"/g, '""')}"`;
}

/** Encodes a numeric field; non-finite values become an empty field. */
export function csvNumberField(value: number, fractionDigits?: number): string {
  if (!Number.isFinite(value)) return "";
  return fractionDigits === undefined ? String(value) : value.toFixed(fractionDigits);
}

/** Joins rows with CRLF line endings as required by RFC 4180. */
export function csvDocument(rows: string[][]): string {
  return rows.map((r) => r.join(",")).join("\r\n") + "\r\n";
}
