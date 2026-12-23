import { setTimeout as sleep } from "node:timers/promises";

/**
 * Calls `observe` until `accept` takes its value, and returns that value.
 * On a timeout, the error says what was seen last.
 */
export async function until(what, milliseconds, observe, accept) {
  const deadline = Date.now() + milliseconds;
  for (;;) {
    const value = await observe();
    if (accept(value)) return value;
    if (Date.now() > deadline) {
      throw new Error(`timed out after ${milliseconds / 1000} s waiting until ${what}; last seen: ${value || "nothing"}`);
    }
    await sleep(100);
  }
}
