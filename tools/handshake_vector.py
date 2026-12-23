#!/usr/bin/env python3
"""The test vector of the join handshake (crates/protocol/src/secure.rs), worked out from its
description alone, with other libraries. Needs `cryptography`. Prints the lines of `VECTOR`."""

import hashlib
import hmac

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey


def h(label, *parts):
    m = hashlib.sha256(label.encode())
    for p in parts:
        m.update(len(p).to_bytes(8, "little") + p)
    return m.digest()


def tag(key, n, payload):
    return hmac.new(key, n.to_bytes(8, "little") + payload, hashlib.sha256).digest()[:16]


def oath(secret, who, t):
    key = Ed25519PrivateKey.from_private_bytes(bytes([secret] * 32))
    return key.sign(h(f"lanterns/prove/{who}", t))[:32]


xc = X25519PrivateKey.from_private_bytes(bytes([0x11] * 32))
xs = X25519PrivateKey.from_private_bytes(bytes([0x22] * 32))
z = xc.exchange(xs.public_key())
t = h("lanterns/session/transcript", b"hello frame", b"prove frame")
to_server = h("lanterns/session/to-server", z, t)
to_client = h("lanterns/session/to-client", z, t)
for line in [
    t,
    tag(to_server, 0, b"payload"),
    tag(to_server, 1, b"payload"),
    tag(to_client, 0, b"payload"),
    oath(0x33, "server", t),
    oath(0x44, "world", t),
    oath(0x55, "player", t),
    h("lanterns/host/world-key", bytes([0x66] * 32), (7).to_bytes(8, "little")),
    h("lanterns/host/server-key", bytes([0x66] * 32)),
]:
    print(line.hex())
