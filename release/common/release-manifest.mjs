// Build the signed update-windows.json manifests for GitHub Releases and the CNB mirror.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

import { releaseAssets, releasePlatforms, requireFile } from "./collect-assets.mjs";
import { DEFAULT_CNB_REPOSITORY, GITHUB_REPOSITORY } from "./config.mjs";
import { workspaceVersion } from "./version.mjs";

const INSTALLER_KINDS = ["nsis", "msi"];
const SIGNATURE = /^[A-Za-z0-9+/]{86}==$/;

export function releaseBaseUrl(source, { tag, repository = GITHUB_REPOSITORY, cnbRepo = DEFAULT_CNB_REPOSITORY }) {
  if (!/^[^/]+\/[^/]+$/.test(repository)) throw new Error(`invalid GitHub repository: ${repository}`);
  if (!/^[^/]+\/[^/]+$/.test(cnbRepo)) throw new Error(`invalid CNB repository: ${cnbRepo}`);
  if (source === "github") return `https://github.com/${repository}/releases/download/${encodeURIComponent(tag)}/`;
  if (source === "cnb") return `https://cnb.cool/${cnbRepo}/-/releases/download/${encodeURIComponent(tag)}/`;
  throw new Error(`unknown update source: ${source}`);
}

function releasePageUrl(source, { tag, repository = GITHUB_REPOSITORY, cnbRepo = DEFAULT_CNB_REPOSITORY }) {
  if (source === "github") return `https://github.com/${repository}/releases/tag/${encodeURIComponent(tag)}`;
  return `https://cnb.cool/${cnbRepo}/-/releases/tag/${encodeURIComponent(tag)}`;
}

function readMetadata(metaDir, version, platform) {
  const path = join(metaDir, `update-meta-${platform}.json`);
  if (!existsSync(path)) throw new Error(`missing update metadata: ${path}`);
  let meta;
  try {
    meta = JSON.parse(readFileSync(path, "utf8"));
  } catch (error) {
    throw new Error(`invalid update metadata ${path}: ${error.message}`);
  }
  if (meta.version !== version) throw new Error(`${path}: version ${meta.version} does not match ${version}`);
  if (meta.platform !== platform) throw new Error(`${path}: platform ${meta.platform} does not match ${platform}`);
  return meta;
}

export function buildReleaseManifest({
  source, version, tag, assetsDir, metaDir,
  repository = GITHUB_REPOSITORY, cnbRepo = DEFAULT_CNB_REPOSITORY,
  pubDate = new Date().toISOString(),
}) {
  if (tag !== `v${version}`) throw new Error(`Tag ${tag} does not match the VERSION file ${version}`);
  const base = releaseBaseUrl(source, { tag, repository, cnbRepo });
  if (!existsSync(metaDir)) throw new Error(`missing update metadata directory: ${metaDir}`);
  const expectedMeta = new Set(releasePlatforms.map((platform) => `update-meta-${platform}.json`));
  for (const name of readdirSync(metaDir)) {
    if (name.endsWith(".json") && !expectedMeta.has(name)) throw new Error(`unexpected update metadata: ${name}`);
  }
  const platforms = {};
  for (const platform of releasePlatforms) {
    const meta = readMetadata(metaDir, version, platform);
    const packages = {};
    for (const kind of INSTALLER_KINDS) {
      const spec = releaseAssets(platform, version).find((asset) => asset.directory === kind);
      if (!spec) throw new Error(`no ${kind} installer is defined for ${platform}`);
      const entry = meta.installers?.[kind];
      if (!entry || typeof entry !== "object") throw new Error(`missing ${kind} metadata for ${platform}`);
      const path = join(assetsDir, spec.name);
      requireFile(path);
      if (entry.name !== spec.name) throw new Error(`${spec.name}: metadata names ${entry.name}`);
      const bytes = readFileSync(path);
      if (!Number.isSafeInteger(entry.length) || entry.length !== bytes.length) {
        throw new Error(`${spec.name}: metadata length ${entry.length} does not match ${bytes.length}`);
      }
      const sha256 = createHash("sha256").update(bytes).digest("hex");
      if (entry.sha256 !== sha256) throw new Error(`${spec.name}: metadata SHA-256 does not match the file`);
      const signature = typeof entry.signature === "string" ? entry.signature.trim() : "";
      if (!SIGNATURE.test(signature)) throw new Error(`${spec.name}: invalid Ed25519 signature`);
      packages[kind] = {
        url: `${base}${encodeURIComponent(spec.name)}`,
        length: bytes.length,
        sha256,
        signature,
      };
    }
    platforms[platform] = packages;
  }
  return {
    version,
    page: releasePageUrl(source, { tag, repository, cnbRepo }),
    pub_date: pubDate,
    platforms,
  };
}

export function manifestText(manifest) {
  return `${JSON.stringify(manifest, null, 2)}\n`;
}

export function writeReleaseManifest(options) {
  const manifest = buildReleaseManifest(options);
  const text = manifestText(manifest);
  if (options.out) {
    mkdirSync(dirname(options.out), { recursive: true });
    writeFileSync(options.out, text);
  }
  return { manifest, text };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const args = process.argv.slice(2);
    const value = (flag) => args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined;
    for (const flag of ["--tag", "--assets", "--meta", "--source"]) {
      if (!value(flag)) throw new Error(`missing ${flag}`);
    }
    const { text } = writeReleaseManifest({
      source: value("--source"), version: workspaceVersion(), tag: value("--tag"),
      assetsDir: value("--assets"), metaDir: value("--meta"),
      repository: value("--repository") ?? GITHUB_REPOSITORY,
      cnbRepo: value("--cnb-repo") ?? DEFAULT_CNB_REPOSITORY,
      out: value("--out"),
    });
    if (value("--out")) console.log(value("--out"));
    else process.stdout.write(text);
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
