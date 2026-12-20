// Synthetic ID tokens for the loopback issuer only. Use Node's existing crypto
// provider so the Python test harness needs no third-party packages.
import { generateKeyPairSync, sign } from "node:crypto";
import { readFileSync } from "node:fs";
const input = JSON.parse(readFileSync(0, "utf8"));
if (!input) {
  const { privateKey, publicKey } = generateKeyPairSync("rsa", {
    modulusLength: 2048,
  });
  console.log(
    JSON.stringify({
      private: privateKey.export({ format: "jwk" }),
      public: publicKey.export({ format: "jwk" }),
    }),
  );
} else {
  const encode = (value) =>
    Buffer.from(JSON.stringify(value)).toString("base64url");
  const message = [
    encode({ alg: "RS256", kid: input.kid, typ: "JWT" }),
    encode(input.claims),
  ].join(".");
  const signature = sign("RSA-SHA256", Buffer.from(message), {
    key: input.key,
    format: "jwk",
  });
  console.log(JSON.stringify(message + "." + signature.toString("base64url")));
}
