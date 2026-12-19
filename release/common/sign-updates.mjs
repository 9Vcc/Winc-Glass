// Sign the native installers and write the metadata each platform contributes to update-windows.json.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { releaseAssets, requireFile } from "./collect-assets.mjs";
import { version as currentVersion } from "./config.mjs";
import { signBytes, signingKey } from "./update-signing.mjs";

function signUpdates({ platform, version, bundle, out, key }) {
  const specs = releaseAssets(platform, version);
  const packages = specs.filter((spec) => spec.update);
  for (const spec of packages) requireFile(join(bundle, spec.directory, spec.name));
  const installers = {};
  for (const spec of packages) {
    const bytes = readFileSync(join(bundle, spec.directory, spec.name));
    installers[spec.directory] = {
      name: spec.name,
      length: bytes.length,
      sha256: createHash("sha256").update(bytes).digest("hex"),
      signature: signBytes(bytes, key),
    };
  }
  const meta = { version, platform, installers };
  mkdirSync(out, { recursive: true });
  const target = join(out, `update-meta-${platform}.json`);
  writeFileSync(target, `${JSON.stringify(meta, null, 2)}\n`);
  return target;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const args = process.argv.slice(2);
    const value = (flag) => args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined;
    if (!value("--platform") || !value("--bundle") || !value("--out")) throw new Error("--platform, --bundle and --out are required");
    console.log(signUpdates({ platform: value("--platform"), version: currentVersion(), bundle: value("--bundle"), out: value("--out"), key: signingKey() }));
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
