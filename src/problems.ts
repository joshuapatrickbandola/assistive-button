/**
 * Telling the user, and the log, that something did not work. Nothing here may
 * be given what the user typed or copied: it ends up in a file.
 */
import { invoke } from "@tauri-apps/api/core";
import { describeError } from "./problem-text";

export { describeError };

/** Reporting must never become a problem of its own. */
const quietly = (sent: Promise<unknown>) => void sent.catch((error) => console.error(error));

/** Something the user asked for did not work: shows a notice and logs it. */
export function reportProblem(what: string, error: unknown) {
  console.error(what, error);
  quietly(invoke("report_problem", { what, error: describeError(error) }));
}

/** Logs without a notice, for what the user is already being shown. */
export function logProblem(message: string) {
  console.error(message);
  quietly(invoke("log_problem", { message }));
}

/** Logs a page's unexpected errors, which would otherwise go unseen. */
export function watchForErrors(page: string) {
  window.addEventListener("error", (event) => {
    logProblem(`${page} page: ${event.message} (line ${event.lineno})`);
  });
  window.addEventListener("unhandledrejection", (event) => {
    logProblem(`${page} page: ${describeError(event.reason)}`);
  });
}
