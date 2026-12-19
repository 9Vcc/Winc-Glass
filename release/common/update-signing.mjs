// Sparkle's current exported key is a base64-encoded 32-byte Ed25519 seed.
// Node's crypto implementation keeps signing portable across all build runners.
import { createPrivateKey, createPublicKey, sign, verify } from "node:crypto";

export function signingKey(env = process.env) {
  const encoded = (env.WINC_UPDATE_PRIVATE_KEY ?? "").trim();
  if (!/^[A-Za-z0-9+/]{43}=$/.test(encoded)) {
    throw new Error("WINC_UPDATE_PRIVATE_KEY must be a base64-encoded 32-byte Sparkle seed");
  }
  const seed = Buffer.from(encoded, "base64");
  if (seed.length !== 32 || seed.toString("base64") !== encoded) throw new Error("Invalid Sparkle seed");
  return createPrivateKey({
    key: Buffer.concat([Buffer.from("302e020100300506032b657004220420", "hex"), seed]),
    format: "der", type: "pkcs8",
  });
}

export function publicKey(key) {
  return createPublicKey(key).export({ format: "der", type: "spki" }).subarray(-32).toString("base64");
}

export function signBytes(bytes, key) {
  const signature = sign(null, bytes, key);
  if (!verify(null, bytes, createPublicKey(key), signature)) throw new Error("Update signature verification failed");
  return signature.toString("base64");
}
