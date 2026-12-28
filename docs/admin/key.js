// Makes the key that signs NOTPlayer for Android. It happens in this browser and
// nothing is sent anywhere. The result is one line of text for a GitHub secret:
// the private key and its certificate, both in base64, with a dot between them.
'use strict';

/** One value in the format that certificates are written in. */
function der(tag, ...parts) {
  const body = parts.flatMap((p) => [...p]);
  const size = [];
  for (let n = body.length; n; n >>= 8) size.unshift(n & 255);
  return [tag, ...(body.length < 128 ? [body.length] : [128 + size.length, ...size]), ...body];
}

async function makeAndroidKey() {
  const pair = await crypto.subtle.generateKey({ name: 'RSASSA-PKCS1-v1_5', modulusLength: 3072, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign', 'verify']);
  const [secret, open] = await Promise.all([crypto.subtle.exportKey('pkcs8', pair.privateKey), crypto.subtle.exportKey('spki', pair.publicKey)]);
  const ascii = (t) => new TextEncoder().encode(t);
  const algorithm = der(0x30, der(6, [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 11]), [5, 0]); // SHA-256 with RSA
  const name = der(0x30, der(0x31, der(0x30, der(6, [0x55, 4, 3]), der(12, ascii('NOTPlayer')))));
  const serial = crypto.getRandomValues(new Uint8Array(12));
  serial[0] = (serial[0] & 127) | 1; // Has to be a positive number.
  const year = new Date().getUTCFullYear();
  // An app keeps its key for life, so it lasts 50 years.
  const time = der(0x30, der(0x18, ascii(`${year - 1}0101000000Z`)), der(0x18, ascii(`${year + 50}0101000000Z`)));
  const content = der(0x30, der(0xa0, der(2, [2])), der(2, serial), algorithm, name, time, name, new Uint8Array(open));
  const signature = await crypto.subtle.sign('RSASSA-PKCS1-v1_5', pair.privateKey, new Uint8Array(content));
  const certificate = der(0x30, content, algorithm, der(3, [0], new Uint8Array(signature)));
  const text = (bytes) => btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(''));
  return text(new Uint8Array(secret)) + '.' + text(certificate);
}
