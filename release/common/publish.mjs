// Assemble all verified targets, generate update-windows.json and SHA256SUMS, then publish the
// GitHub Release directly (no draft review step).
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, createReadStream, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { releaseAssets, releasePlatforms, requireFile } from "./collect-assets.mjs";
import { GITHUB_REPOSITORY, MANIFEST_FILE } from "./config.mjs";
import { writeReleaseManifest } from "./release-manifest.mjs";
import { serverAsset, serverSystems } from "./servers.mjs";
import { workspaceVersion } from "./version.mjs";

// SHA256SUMS uses the GNU coreutils format (`sha256sum -c SHA256SUMS`; on Windows compare with
// `Get-FileHash <file> -Algorithm SHA256`).
const CHECKSUMS_FILE = "SHA256SUMS";

function hashFile(path) {
  return new Promise((resolve, reject) => {
    const hash = createHash("sha256");
    createReadStream(path)
      .on("error", reject)
      .on("data", (chunk) => hash.update(chunk))
      .on("end", () => resolve(hash.digest("hex")));
  });
}

/** `<hex>  <name>` lines sorted by name; the checksums file never lists itself. */
function formatChecksums(entries) {
  const lines = entries
    .filter(({ name }) => name !== CHECKSUMS_FILE)
    .map(({ name, sha256 }) => {
      if (!/^[0-9a-f]{64}$/.test(sha256)) {
        throw new Error(`${name}: not a SHA-256 digest`);
      }
      if (/[\r\n\\]/.test(name)) {
        throw new Error(`${name}: unsupported character in asset name`);
      }
      return { name, line: `${sha256}  ${name}` };
    })
    .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  return lines.map(({ line }) => `${line}\n`).join("");
}

// Every platform's files and every remote server must be present, and nothing else.
function releaseFiles({ version, tag, directory }) {
  if (tag !== `v${version}`) throw new Error(`Tag ${tag} does not match the VERSION file ${version}`);
  const files = [
    ...releasePlatforms.flatMap((platform) =>
      releaseAssets(platform, version).map((spec) => spec.name)),
    ...serverSystems.map((system) => serverAsset(version, system)),
  ];
  for (const name of files) requireFile(join(directory, name));
  const allowed = new Set([...files, MANIFEST_FILE, CHECKSUMS_FILE]);
  for (const name of readdirSync(directory)) {
    if (!allowed.has(name)) throw new Error(`unexpected release asset: ${name}`);
  }
  return files.sort();
}

async function assembleRelease(options) {
  const files = releaseFiles(options);
  writeReleaseManifest({
    source: "github", version: options.version, tag: options.tag,
    assetsDir: options.directory, metaDir: options.metaDirectory,
    repository: options.repository,
    out: join(options.directory, MANIFEST_FILE),
  });
  const allFiles = [...files, MANIFEST_FILE].sort();
  const entries = await Promise.all(allFiles.map(async (name) => ({ name, sha256: await hashFile(join(options.directory, name)) })));
  writeFileSync(join(options.directory, CHECKSUMS_FILE), formatChecksums(entries));
  return [...allFiles, CHECKSUMS_FILE];
}

function existingRelease(releases, tag) {
  const matches = releases.filter((release) => release.tag_name === tag);
  if (matches.length > 1) throw new Error(`${tag} has multiple releases; remove the duplicates before retrying`);
  return matches[0];
}

function releaseNotes(version) {
  const stem = `Winc-${version}`;
  return `### What's changed

- First Windows-only Winc Glass release, based on upstream Winc 0.3.798.
- Added the transparent glass theme with Windows system backdrop support.
- Switched in-app updates to signed JSON manifests with selectable GitHub or CNB sources.
- Removed macOS, Linux and WSL support; remote SSH hosts remain supported.
- Refreshed the default open-with document icon.

### ⏬ Download

| Platform | Download |
| --- | --- |
| Windows · x86_64 | \`${stem}-windows-x64-setup.exe\` |
| Windows · x86_64 · MSI | \`${stem}-windows-x64.msi\` |
| Windows · x86_64 · Portable | \`${stem}-windows-x64-portable.zip\` |
| Windows · ARM64 | \`${stem}-windows-arm64-setup.exe\` |
| Windows · ARM64 · MSI | \`${stem}-windows-arm64.msi\` |
| Windows · ARM64 · Portable | \`${stem}-windows-arm64-portable.zip\` |

Checksums are in \`SHA256SUMS\`. \`update-windows.json\` is the signed in-app update manifest (mirrored to the CNB updater repository), and the \`winc-server-*\` files are the remote servers Winc downloads for SSH hosts.
`;
}

async function main() {
  const args = process.argv.slice(2);
  const value = (flag) => args[args.indexOf(flag) + 1];
  for (const flag of ["--tag", "--sha", "--dir", "--meta"]) {
    if (!args.includes(flag) || !value(flag)) throw new Error(`missing ${flag}`);
  }
  const tag = value("--tag");
  const sha = value("--sha");
  if (!/^[0-9a-f]{40}$/.test(sha)) throw new Error("--sha must be an immutable Git commit");
  const repository = process.env.GH_REPO || GITHUB_REPOSITORY;
  if (!/^[^/]+\/[^/]+$/.test(repository)) throw new Error(`GH_REPO must be owner/repository, not ${repository}`);
  const directory = value("--dir");
  const metaDirectory = value("--meta");
  const version = workspaceVersion(process.cwd());
  const files = await assembleRelease({ version, tag, directory, metaDirectory, repository });
  // A dry run exercises manifest/checksum generation without a GitHub write.
  if (args.includes("--dry-run")) {
    console.log(files.join("\n"));
    return;
  }
  const gh = (args, input) => execFileSync("gh", args, { encoding: "utf8", input, maxBuffer: 16 * 1024 * 1024 });
  // Resolve the actual tag, including annotated tags, never a same-named branch.
  const commit = JSON.parse(gh(["api", `repos/${repository}/commits/${encodeURIComponent(`refs/tags/${tag}`)}`]));
  if (commit.sha !== sha) throw new Error(`${tag} moved since the build started (${sha} -> ${commit.sha})`);
  const pages = JSON.parse(gh(["api", `repos/${repository}/releases?per_page=100`, "--paginate", "--slurp"]));
  const existing = existingRelease(pages.flat(), tag);
  let release = existing;
  if (!release) {
    // The tag already exists and was verified above. An explicit target_commitish
    // can require workflow-write permission, which GITHUB_TOKEN cannot grant.
    release = JSON.parse(gh(["api", "--method", "POST", `repos/${repository}/releases`, "--input", "-"], JSON.stringify({
      tag_name: tag, name: tag, draft: false,
      prerelease: version.includes("-"), body: releaseNotes(version),
    })));
  } else {
    const unexpected = (release.assets ?? []).filter(({ name }) => !files.includes(name));
    for (const asset of unexpected) {
      gh(["api", "--method", "DELETE", `repos/${repository}/releases/assets/${asset.id}`]);
    }
  }
  gh(["release", "upload", tag, ...files.map((name) => join(directory, name)), "--repo", repository, "--clobber"]);
  if (existing) {
    release = JSON.parse(gh(["api", "--method", "PATCH", `repos/${repository}/releases/${release.id}`, "--input", "-"], JSON.stringify({
      name: tag, draft: false, prerelease: version.includes("-"), body: releaseNotes(version),
    })));
  }
  const message = existing ? `Release updated: ${release.html_url}` : `Release published: ${release.html_url}`;
  console.log(message);
  if (process.env.GITHUB_STEP_SUMMARY) {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${message}\n\nBuilt from ${sha}; uploaded ${files.length} files.\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
