// Helpers for the CNB updater release (no side effects).

/**
 * Resolve the verify_url returned by CNB's asset-upload-url endpoint to a requestable absolute URL.
 * CNB may prefix it with an internal routing marker like "@share-html#<namespace>:https://...";
 * the real endpoint starts at the last "https://". A missing ttl parameter is set to ttl=0
 * (permanent retention), and relative paths are resolved against the API base.
 */
export function resolveVerifyUrl(raw, apiBase = "https://api.cnb.cool") {
  if (typeof raw !== "string" || !raw.trim()) return null;
  const index = raw.lastIndexOf("https://");
  const candidate = (index > 0 ? raw.slice(index) : raw).trim();
  const withTtl = /([?&])ttl=/.test(candidate)
    ? candidate
    : `${candidate}${candidate.includes("?") ? "&" : "?"}ttl=0`;
  if (/^https?:\/\//i.test(withTtl)) return withTtl;
  const base = apiBase.replace(/\/+$/, "");
  return `${base}${withTtl.startsWith("/") ? withTtl : `/${withTtl}`}`;
}
