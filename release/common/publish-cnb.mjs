// Publish a Windows release to the CNB updater repository: the release assets become CNB Release
// attachments, and the CNB update-windows.json goes to the repository's main branch.
//
// Old releases and tags are never pruned. An installed version downloads its own
// winc-server-<version>-<system> from the release with its tag, so every past version must stay
// available on both GitHub and CNB.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { resolveVerifyUrl } from "./cnb-release-utils.mjs";
import { releaseAssets, releasePlatforms, requireFile } from "./collect-assets.mjs";
import { DEFAULT_CNB_REPOSITORY, MANIFEST_FILE, version as currentVersion } from "./config.mjs";
import { writeReleaseManifest } from "./release-manifest.mjs";
import { releaseNotesSection, releaseNotesSource } from "./release-notes.mjs";
import { serverAsset, serverSystems } from "./servers.mjs";

const API = "https://api.cnb.cool";
const CHECKSUMS_FILE = "SHA256SUMS";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function hashFile(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

function expectedAssetNames(version) {
  return [
    ...releasePlatforms.flatMap((platform) =>
      releaseAssets(platform, version).map((spec) => spec.name)),
    ...serverSystems.map((system) => serverAsset(version, system)),
  ].sort();
}

// Check the assets produced by publish.mjs, verify SHA256SUMS, and build the CNB manifest.
function prepareCnbRelease({ version, tag, repository, directory, metaDirectory }) {
  if (!existsSync(directory)) throw new Error(`missing release assets directory: ${directory}`);
  const expected = expectedAssetNames(version);
  for (const name of [...expected, MANIFEST_FILE, CHECKSUMS_FILE]) requireFile(join(directory, name));
  const allowed = new Set([...expected, MANIFEST_FILE, CHECKSUMS_FILE]);
  for (const name of readdirSync(directory)) {
    if (!allowed.has(name)) throw new Error(`unexpected release asset: ${name}`);
  }
  const sums = new Map();
  for (const line of readFileSync(join(directory, CHECKSUMS_FILE), "utf8").split(/\r?\n/).filter(Boolean)) {
    const match = /^([0-9a-f]{64})  (.+)$/.exec(line);
    if (!match) throw new Error(`${CHECKSUMS_FILE}: malformed line: ${line}`);
    sums.set(match[2], match[1]);
  }
  for (const name of [...expected, MANIFEST_FILE]) {
    if (!sums.has(name)) throw new Error(`${CHECKSUMS_FILE}: missing ${name}`);
    if (sums.get(name) !== hashFile(join(directory, name))) {
      throw new Error(`${name}: checksum does not match ${CHECKSUMS_FILE}`);
    }
  }
  const { text } = writeReleaseManifest({
    source: "cnb", version, tag, assetsDir: directory, metaDir: metaDirectory,
    cnbRepo: repository,
  });
  return { manifest: text, uploads: [...expected, CHECKSUMS_FILE] };
}

function maybePermissionHint(status, bodyText) {
  if (status === 401) return "\n  CNB_TOKEN is invalid or expired.";
  if (status === 403) {
    return "\n  CNB_TOKEN needs the repo-release:rw and repo-code:rw permissions." +
      (/10023/.test(bodyText) ? " (the token is missing that scope)" : "");
  }
  return "";
}

function netErrorDetail(error) {
  const cause = error?.cause;
  if (cause?.code) return ` (${cause.code})`;
  if (typeof cause === "string") return ` (${cause})`;
  if (cause?.message) return ` (${String(cause.message).slice(0, 120)})`;
  return "";
}

async function cnbApi(pathname, { token, method = "GET", body, retry = 2, allowNotFound = false } = {}) {
  let lastError;
  for (let attempt = 0; attempt <= retry; attempt++) {
    const url = /^https?:\/\//i.test(pathname) ? pathname : `${API}${pathname}`;
    let response;
    let text;
    try {
      response = await fetch(url, {
        method,
        headers: {
          Accept: "application/vnd.cnb.api+json",
          ...(body ? { "Content-Type": "application/json" } : {}),
          ...(token ? { Authorization: `Bearer ${token}` } : {}),
        },
        body: body ? JSON.stringify(body) : undefined,
      });
      text = await response.text();
    } catch (error) {
      lastError = error;
      if (attempt < retry) {
        const wait = 5000 * (attempt + 1);
        console.warn(`CNB API ${method} ${pathname} network error (attempt ${attempt + 1}/${retry + 1}): ${error.message}${netErrorDetail(error)}; retrying in ${wait / 1000}s`);
        await sleep(wait);
        continue;
      }
      break;
    }
    if (response.ok) return text ? JSON.parse(text) : null;
    if (allowNotFound && response.status === 404) return null;
    if (response.status >= 500 && attempt < retry) {
      lastError = new Error(`HTTP ${response.status}: ${text.slice(0, 300)}`);
      const wait = 5000 * (attempt + 1);
      console.warn(`CNB API ${method} ${pathname} failed (attempt ${attempt + 1}/${retry + 1}): ${lastError.message}; retrying in ${wait / 1000}s`);
      await sleep(wait);
      continue;
    }
    throw new Error(`CNB API ${method} ${pathname} failed (HTTP ${response.status}): ${text.slice(0, 500)}${maybePermissionHint(response.status, text)}`);
  }
  throw new Error(`CNB API ${method} ${pathname} failed after retries: ${lastError?.message}${netErrorDetail(lastError)}`);
}

async function uploadAsset({ repository, releaseId, token, filePath, assetName, size }) {
  const upload = await cnbApi(`/${repository}/-/releases/${releaseId}/asset-upload-url`, {
    token, method: "POST", body: { asset_name: assetName, size, overwrite: true },
  });
  const uploadUrl = upload?.upload_url;
  const verifyUrl = upload?.verify_url;
  if (!uploadUrl || !verifyUrl) {
    throw new Error(`asset-upload-url for ${assetName} is missing upload_url/verify_url: ${JSON.stringify(upload).slice(0, 400)}`);
  }
  const content = readFileSync(filePath);
  for (let attempt = 1; ; attempt++) {
    let failure;
    try {
      const response = await fetch(uploadUrl, {
        method: "PUT",
        headers: { "Content-Type": "application/octet-stream" },
        body: content,
      });
      if (response.ok) break;
      failure = `HTTP ${response.status}: ${(await response.text()).slice(0, 300)}`;
    } catch (error) {
      failure = error.message;
    }
    if (attempt >= 3) throw new Error(`uploading ${assetName} failed after 3 attempts: ${failure}`);
    console.warn(`Uploading ${assetName} failed (${failure}); retry ${attempt}/3`);
    await sleep(3000 * attempt);
  }
  const confirmUrl = resolveVerifyUrl(verifyUrl, API);
  if (!confirmUrl) throw new Error(`cannot resolve verify_url: ${JSON.stringify(verifyUrl).slice(0, 200)}`);
  await cnbApi(confirmUrl, { token, method: "POST" });
  console.log(`Uploaded ${assetName} (${(size / 1024 / 1024).toFixed(1)} MB)`);
}

async function createRelease({ repository, tag, version, token }) {
  const release = await cnbApi(`/${repository}/-/releases`, {
    token,
    method: "POST",
    body: {
      tag_name: tag,
      name: `Winc ${tag}`,
      body: releaseNotesSection(version, "zh-cn"),
      target_commitish: "main",
      prerelease: version.includes("-"),
      draft: false,
      make_latest: "true",
    },
  });
  if (release?.id == null) {
    throw new Error(`creating CNB release ${tag} returned no id: ${JSON.stringify(release).slice(0, 400)}`);
  }
  return release;
}

async function updateManifestBranch({ repository, token, manifest, tag }) {
  const encodedToken = encodeURIComponent(token);
  const redact = (text) => String(text).replaceAll(token, "***").replaceAll(encodedToken, "***");
  const authUrl = `https://cnb:${encodedToken}@cnb.cool/${repository}.git`;
  const workDir = mkdtempSync(join(tmpdir(), "winc-updater-"));
  const repoDir = join(workDir, "repo");
  const git = (args) => {
    const result = spawnSync("git", args, { cwd: repoDir, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    if (result.status !== 0) {
      const detail = redact(`${result.stderr ?? ""}${result.stdout ?? ""}`.trim());
      throw new Error(`git ${args[0]} failed (exit ${result.status}): ${detail.slice(0, 800)}`);
    }
    return result;
  };
  try {
    let cloned = false;
    let cloneFailure = "";
    for (let attempt = 1; attempt <= 3 && !cloned; attempt++) {
      const result = spawnSync("git", ["clone", "--depth", "1", authUrl, repoDir], { encoding: "utf8" });
      if (result.status === 0) {
        cloned = true;
      } else {
        cloneFailure = redact(`${result.stderr ?? ""}${result.stdout ?? ""}`.trim()).slice(0, 600);
        if (attempt < 3) {
          const wait = 5000 * attempt;
          console.warn(`Cloning updater repository failed (attempt ${attempt}/3): ${cloneFailure.slice(0, 300)}; retrying in ${wait / 1000}s`);
          await sleep(wait);
        }
      }
    }
    if (!cloned) {
      // The updater repository may still be empty. Initialize main locally and let the push
      // create the branch; if this was really an auth error, the push reports it below.
      console.warn("Cloning the updater repository failed; initializing an empty main branch");
      rmSync(repoDir, { recursive: true, force: true });
      mkdirSync(repoDir, { recursive: true });
      git(["init", "-q"]);
      git(["remote", "add", "origin", authUrl]);
      git(["symbolic-ref", "HEAD", "refs/heads/main"]);
    } else {
      // Prefer the existing main branch even if the repository's default branch is named
      // differently, so the push fast-forwards main instead of starting a new history.
      const remoteMain = spawnSync("git", ["rev-parse", "--verify", "refs/remotes/origin/main"], { cwd: repoDir, encoding: "utf8" });
      const head = spawnSync("git", ["rev-parse", "--verify", "HEAD"], { cwd: repoDir, encoding: "utf8" });
      if (remoteMain.status === 0) git(["checkout", "-B", "main", "origin/main"]);
      else if (head.status === 0) git(["checkout", "-B", "main"]);
      else git(["symbolic-ref", "HEAD", "refs/heads/main"]);
    }
    git(["config", "user.name", "winc-updater-bot"]);
    git(["config", "user.email", "winc-updater-bot@users.noreply.cnb.cool"]);
    writeFileSync(join(repoDir, MANIFEST_FILE), manifest, "utf8");
    const notesDir = join(repoDir, "release", "notes");
    mkdirSync(notesDir, { recursive: true });
    writeFileSync(join(notesDir, "en.md"), releaseNotesSource("en"), "utf8");
    writeFileSync(join(notesDir, "zh-cn.md"), releaseNotesSource("zh-cn"), "utf8");
    git(["add", "-A"]);
    const status = spawnSync("git", ["diff", "--cached", "--quiet"], { cwd: repoDir });
    if (status.status === 0) {
      console.log("update-windows.json and release notes are unchanged; skipping the CNB git push");
      return;
    }
    if (status.status !== 1) throw new Error(`git diff --cached --quiet failed with exit ${status.status}`);
    git(["commit", "-q", "-m", `chore(updater): publish ${tag}`]);
    try {
      git(["push", "origin", "HEAD:main"]);
    } catch (error) {
      throw new Error(`${error.message}${cloneFailure ? `\nThe initial clone also failed: ${cloneFailure}` : ""}`);
    }
    console.log("Pushed update-windows.json and release notes to the CNB repository main branch");
  } finally {
    rmSync(workDir, { recursive: true, force: true });
  }
}

async function main() {
  const args = process.argv.slice(2);
  const value = (flag) => args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined;
  for (const flag of ["--tag", "--dir", "--meta"]) {
    if (!value(flag)) throw new Error(`missing ${flag}`);
  }
  const tag = value("--tag");
  const directory = value("--dir");
  const metaDirectory = value("--meta");
  const dryRun = args.includes("--dry-run") || process.env.DRY_RUN === "1";
  const token = (process.env.CNB_TOKEN ?? "").trim();
  if (!token && !dryRun) throw new Error("CNB_TOKEN is required");
  const repository = (process.env.CNB_REPO ?? "").trim() || DEFAULT_CNB_REPOSITORY;
  if (!/^[^/]+\/[^/]+$/.test(repository)) {
    throw new Error(`CNB_REPO must be in group/repo form, not ${repository}`);
  }
  const version = currentVersion();
  if (tag !== `v${version}`) throw new Error(`Tag ${tag} does not match the VERSION file ${version}`);

  const { manifest, uploads } = prepareCnbRelease({ version, tag, repository, directory, metaDirectory });
  if (dryRun) {
    console.log(`DRY_RUN: CNB release ${tag} in ${repository} would upload:`);
    for (const name of uploads) console.log(`  ${name}`);
    console.log(`DRY_RUN: ${MANIFEST_FILE} and release/notes/*.md written to main:`);
    process.stdout.write(manifest);
    return;
  }

  // Recreate only the same tag's Release (idempotent retry). Never delete older releases or tags.
  const existing = await cnbApi(`/${repository}/-/releases/tags/${encodeURIComponent(tag)}`, {
    token, retry: 1, allowNotFound: true,
  });
  if (existing?.id != null) {
    console.log(`Deleting the existing CNB release ${tag} (id=${existing.id}) before recreating it`);
    await cnbApi(`/${repository}/-/releases/${existing.id}`, { token, method: "DELETE" });
  }
  const release = await createRelease({ repository, tag, version, token });
  for (const name of uploads) {
    const filePath = join(directory, name);
    await uploadAsset({
      repository, releaseId: release.id, token, filePath,
      assetName: name, size: statSync(filePath).size,
    });
  }
  await updateManifestBranch({ repository, token, manifest, tag });

  const summary = [
    `CNB release page: https://cnb.cool/${repository}/-/releases`,
    `CNB manifest: https://cnb.cool/${repository}/-/git/raw/main/${MANIFEST_FILE}`,
    `CNB release notes: https://cnb.cool/${repository}/-/git/raw/main/release/notes/zh-cn.md`,
    `Uploaded ${uploads.length} assets; older CNB releases and tags were kept.`,
  ].join("\n");
  console.log(summary);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${summary}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
