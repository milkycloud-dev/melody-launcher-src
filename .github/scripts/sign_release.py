import base64
import hashlib
import json
import os
import pathlib
import sys

from cryptography.hazmat.primitives import serialization

key_pem = os.environ.get("RELEASE_ED25519_KEY", "").encode()
kid = os.environ.get("RELEASE_KEY_ID", "release-2026-09")
if not key_pem.strip():
    sys.exit("RELEASE_ED25519_KEY is empty: release assets cannot be signed")

key = serialization.load_pem_private_key(key_pem, password=None)
for name in sys.argv[1:]:
    path = pathlib.Path(name)
    data = path.read_bytes()
    message = f"nb-release-v1\n{path.name}\n{hashlib.sha256(data).hexdigest()}".encode()
    signature = key.sign(message)
    key.public_key().verify(signature, message)
    envelope = {"v": 1, "alg": "ed25519", "kid": kid, "file": path.name,
                "sig": base64.b64encode(signature).decode()}
    sig_path = path.with_name(path.name + ".sig")
    sig_path.write_text(json.dumps(envelope), encoding="utf-8")
    print(f"signed {path.name} with {kid}")
