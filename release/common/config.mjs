// Release build inputs: update manifest locations and public key, signing thumbprint, MSI version,
// and telemetry endpoint.
import { appendFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { publicKey, signingKey } from "./update-signing.mjs";
import { workspaceVersion } from "./version.mjs";

export const version = () => workspaceVersion();

export const GITHUB_REPOSITORY = "9Vcc/Winc-Glass";
export const DEFAULT_CNB_REPOSITORY = "MR9vcc/WincGlass-Updater";
export const MANIFEST_FILE = "update-windows.json";
const DEFAULT_TELEMETRY_ENDPOINT = "https://api.winc.si/api/v1/telemetry";

export function msiVersion(version) {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(version);
  if (!match) throw new Error(`not a semantic version: ${version}`);
  const [major, minor, patch] = match.slice(1, 4).map(Number);
  if (major > 255 || minor > 255 || patch > 65535) throw new Error(`${version} exceeds the MSI limits (255.255.65535)`);
  const core = `${major}.${minor}.${patch}`;
  if (!match[4]) return core;
  const numbers = match[4].split(".").filter((part) => /^\d+$/.test(part));
  const revision = numbers.length ? Number(numbers.at(-1)) : 0;
  if (revision > 65535) throw new Error(`${version}: prerelease number exceeds 65535`);
  return `${core}.${revision}`;
}

export const githubManifestUrl = (repository = GITHUB_REPOSITORY) =>
  `https://github.com/${repository}/releases/latest/download/${MANIFEST_FILE}`;

export function cnbRepository(env = process.env) {
  const value = (env.CNB_REPO ?? "").trim();
  return value || DEFAULT_CNB_REPOSITORY;
}

export const cnbManifestUrl = (repo) =>
  `https://cnb.cool/${repo}/-/git/raw/main/${MANIFEST_FILE}`;

function releaseConfig({ version, thumbprint, key, cnbRepo, telemetryEndpoint }) {
  if (!/^[^/]+\/[^/]+$/.test(cnbRepo)) throw new Error("CNB_REPO must be in group/repo form");
  if (thumbprint && !/^[0-9A-Fa-f]{40}$/.test(thumbprint)) throw new Error("--thumbprint must be a 40-digit SHA-1 certificate thumbprint");
  const rawEndpoint = telemetryEndpoint?.trim();
  const lower = rawEndpoint?.toLowerCase();
  const endpoint = lower === "off" || lower === "none"
    ? ""
    : (rawEndpoint || DEFAULT_TELEMETRY_ENDPOINT);
  if (endpoint && !/^https:\/\/[^\s"'\\@]+$/.test(endpoint)) {
    throw new Error(`invalid WINC_TELEMETRY_ENDPOINT: ${endpoint}`);
  }
  return {
    version, productName: "winc", identifier: "com.deeix.winc",
    msiVersion: msiVersion(version), certificateThumbprint: thumbprint?.toUpperCase() ?? "",
    updateGithubManifest: githubManifestUrl(), updateCnbRepo: cnbRepo,
    updateCnbManifest: cnbManifestUrl(cnbRepo), updatePublicKey: publicKey(key),
    telemetryEndpoint: endpoint,
  };
}

function main() {
  const args = process.argv.slice(2);
  const value = (flag) => args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined;
  const config = releaseConfig({
    version: version(), thumbprint: value("--thumbprint"), key: signingKey(),
    cnbRepo: value("--cnb-repo") ?? cnbRepository(),
    telemetryEndpoint: process.env.WINC_TELEMETRY_ENDPOINT,
  });
  if (value("--output")) writeFileSync(value("--output"), `${JSON.stringify(config)}\n`);
  else process.stdout.write(`${JSON.stringify(config)}\n`);
  if (process.env.GITHUB_ENV) {
    let envLines = [
      `WINC_UPDATE_GITHUB_MANIFEST=${config.updateGithubManifest}`,
      `WINC_UPDATE_CNB_REPO=${config.updateCnbRepo}`,
      `WINC_UPDATE_CNB_MANIFEST=${config.updateCnbManifest}`,
      `WINC_UPDATE_PUBLIC_KEY=${config.updatePublicKey}`,
    ].join("\n") + "\n";
    if (config.telemetryEndpoint) {
      envLines += `WINC_TELEMETRY_ENDPOINT=${config.telemetryEndpoint}\n`;
    }
    appendFileSync(process.env.GITHUB_ENV, envLines);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try { main(); } catch (error) { console.error(error.message); process.exitCode = 1; }
}
