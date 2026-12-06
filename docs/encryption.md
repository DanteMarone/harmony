# How Harmony's encryption works

Harmony encrypts messages on the sender's device and decrypts them on the
recipients' devices. The server stores and forwards ciphertext it cannot read.

This page describes what is built today, what the server can and cannot see,
and what is not done yet. It is meant to be honest rather than reassuring.

## Building blocks

- **MLS** ([RFC 9420](https://www.rfc-editor.org/rfc/rfc9420)), the IETF
  standard for end-to-end encrypted group messaging, through the
  [OpenMLS](https://github.com/openmls/openmls) library.
- Two MLS ciphersuites. New chats use the **post-quantum hybrid** suite
  `MLS_128_MLKEM768X25519_AES256GCM_SHA384_Ed25519`; chats from before it
  existed used the classic `MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519` and
  move over automatically. See [Post-quantum encryption](#post-quantum-encryption).
- Harmony contains no cryptography of its own. `crypto/` is a thin wrapper
  around OpenMLS, compiled to WebAssembly for the browser. The same code runs
  natively in the test suites.

## Concepts

- A **device** is one browser (later, one app install). Each device creates
  its own keys on first use. Private keys never leave the device.
- A **chat** (DM or group) is one MLS group. Its group id is the chat id.
- A device's MLS identity is `u<user id>:d<device id>`. When a device adds
  another to a chat, it checks that the key package it was handed really
  carries the identity the server claimed, so a key package cannot be passed
  off under another device's name.
- **Key packages** are public, single-use tokens a device uploads so that
  others can add it to a chat while it is offline. A reusable "last resort"
  package covers the case where the single-use ones run out.

## Life of a chat

1. Someone creates a chat. Their device starts the MLS group alone.
2. The server keeps the member list. Any member's device that notices a
   device missing from the key group (a new member, or a member's new device)
   claims a key package for it and posts a **commit** adding it, plus a
   **welcome** that only the added device can open.
3. Devices that should no longer have the keys (a removed member) are removed
   by a commit the same way. From that point they cannot read new messages,
   even with everything they previously held.
4. Every event carries the **epoch** (key generation) it was made in. The
   server refuses events made in an old epoch, so all devices apply key
   changes in the same order. A refused device catches up and retries.
5. If a device loses track of a chat's keys, it asks to be let back in;
   another member's device removes its old entry and adds it fresh.

## What the server stores

| Data | Readable by the server? |
| --- | --- |
| Message text | No |
| Key changes (commits, welcomes) | No, beyond their size |
| Usernames and display names | Yes |
| Who is in which chat, and group names | Yes |
| Which device sent an event, when, and how large it was | Yes |
| Each person's public identity key and device signatures | Yes (they are public) |
| History backup | No: encrypted on the device with a key from the recovery code |
| Recovery code | Never sent to the server |
| Which messages a person has backed up, and their size | Yes |
| Password | No: only an Argon2id hash |
| Invite codes and session tokens | No: only SHA-256 hashes |

## What the device stores

A device keeps its private keys and its decrypted messages in the browser's
own storage (IndexedDB). MLS destroys message keys after use, which protects
old messages if a key leaks later, and also means the server's copy can never
be decrypted a second time. The local copy is the only readable one.

## Properties you get

- **Confidentiality:** only devices in the chat's key group can read messages.
- **Authenticity:** the sender shown for a message comes from its signature,
  not from the server's say-so.
- **Forward secrecy:** keys for past messages are deleted after use.
- **Removal works:** a removed member's devices cannot read later messages.
- **New members cannot read earlier messages.**

## Recovery code, verification and backup

Each person gets a **recovery code** the first time they sign in: 160 random
bits, shown once as 32 letters and digits. It never leaves their devices.
Two keys are derived from it (HKDF-SHA256):

- An **identity key** (Ed25519, in a versioned format; see
  [Versioned identity keys](#versioned-identity-keys)). Its public half is published. When a person
  types their code on a device, the device's key is signed with it. Other
  people's devices read the device list from the chat's own key group, not
  from the server, and check each device against its owner's identity key.
  A device the owner never confirmed, including one slipped in by the
  server, shows a warning in the chat.
- A **backup key** (AES-256-GCM). Each device uploads an encrypted copy of
  every message it could read. A new device with the code downloads and
  decrypts them. Each record is bound to its owner, chat and position, so
  the server cannot move or swap records unnoticed.

A device remembers the first identity key it sees for each person. If that
key later changes, the chat shows a warning until the person looks at it.
Two people can compare a **safety number** (sixty digits derived from both
identity keys) in person or on a call; once they match, the contact is marked
verified, and only an identity change can undo that.

The code is random instead of a chosen passphrase on purpose: the server
holds the encrypted backup, so a guessable passphrase could be attacked by
anyone who copies the server's disk.

Limits to know about:

- Lose the code and every device, and the history is gone. A new code can be
  made, which is a new identity that friends must verify again.
- Before two people compare safety numbers, the first identity key seen is
  taken on trust.
- Backed-up history is protected by the code alone, not by forward secrecy.
- Which contacts are verified is remembered per device, not shared between
  a person's devices.
- A warning does not stop an unconfirmed device from receiving messages.

## Signing a device out

Each person can see their signed-in devices (with a name they choose and when
each was last active, to the minute) and sign any of them out. A signed-out
device's login session ends, its key packages and pending invitations are
deleted, the server refuses it from then on, and the other members' devices
remove it from every chat's key group, so it cannot read anything sent
afterwards. If it is online it is told, and it erases its own keys and
messages. A device can also sign itself out and erase itself.

What it already decrypted and stored cannot be taken back from a device that
is offline or tampered with: signing out protects the future, not the past.

## Post-quantum encryption

A large enough quantum computer would break X25519 and Ed25519. Nobody has
one yet, but someone could record encrypted traffic today and decrypt it
once they do ("harvest now, decrypt later"). Key exchange is the part that
matters for that, so that is what Harmony protects first.

### What each algorithm is for, and where it stands

| Algorithm | Used for | Quantum-safe? | Status |
| --- | --- | --- | --- |
| ML-KEM-768 + X25519 (hybrid) | Chat key exchange (MLS) | Yes | New chats; existing chats are upgraded |
| X25519 | Chat key exchange in not-yet-upgraded chats | No | Being replaced |
| AES-256-GCM | Messages in post-quantum chats, history backup, call audio | Yes | In use |
| AES-128-GCM | Messages in not-yet-upgraded chats | Yes, with a smaller margin | Being replaced |
| SHA-256, SHA-384, HKDF | Hashing and key derivation | Yes | In use |
| Ed25519 | Device signatures in MLS, the recovery identity key | No | Planned: ML-DSA, see below |
| Argon2id | Password hashing on the server | Yes | In use |

**The hybrid key exchange** combines ML-KEM-768 (NIST FIPS 203) with
X25519, so a chat key stays secret as long as *either* holds: ML-KEM covers
a quantum attacker, X25519 covers a flaw in the newer ML-KEM. It is the
ciphersuite `MLS_128_MLKEM768X25519_AES256GCM_SHA384_Ed25519` from the IETF
draft [draft-ietf-mls-pq-ciphersuites](https://datatracker.ietf.org/doc/draft-ietf-mls-pq-ciphersuites/),
implemented by OpenMLS with the RustCrypto backend (`openmls_rust_crypto`).
Harmony implements none of it itself.

**AES-128 versus AES-256.** A quantum computer speeds up guessing a
symmetric key (Grover's algorithm) but at best halves its strength, and
NIST still counts AES-128 as quantum-resistant. AES-128 is therefore not
the urgent problem; X25519 is. The post-quantum suite uses AES-256 anyway,
because it costs almost nothing and leaves a wide margin, so upgraded chats
get it for free. History backups already used AES-256. Call audio now uses
AES-256 as well (LiveKit's default is AES-128).

**Signatures stay Ed25519 for now.** A signature can only be forged by
someone who has a quantum computer at that moment; recorded traffic does
not become forgeable later, so this is not a "decrypt later" risk. OpenMLS
does offer suites with ML-DSA signatures, but switching now would cost a
lot for little gain: every device would need a new signature key, which
only the recovery code can vouch for, so everyone would have to type their
code again on every device; the recovery identity key itself would still be
Ed25519; and each message would carry a 2.4 kB signature. It is a separate,
planned step (below).

### How chats move to the post-quantum suite

MLS fixes a group's ciphersuite when the group is created, so a chat cannot
switch in place. Instead:

1. Every device keeps key packages on the server for each ciphersuite it
   supports, and each key package records its suite.
2. The server records each chat's ciphersuite. When every device in a chat
   (except devices idle for more than 30 days) has a post-quantum key
   package, the chat is offered an upgrade.
3. One member's device (the creator's goes first) asks the server to move
   the chat. The server lets exactly one device do it, only to a stronger
   suite, never back to a weaker one, and only if nothing else changed the
   chat at the same moment.
4. That device starts a fresh post-quantum key group for the chat and adds
   everyone else from their post-quantum key packages, exactly as if they
   were joining. The other devices drop their old keys and join the new
   group from their invitation.

Messages already on a device stay readable there; the old key group's
messages cannot be read with the new keys, and the server could never read
either. Device signature keys stay the same, so device verification and
safety numbers carry over unchanged. A device idle for more than 30 days is
added back once it returns and uploads post-quantum key packages; it misses
what was said in between, apart from what the history backup restores.

Each device checks the ciphersuite itself: it only starts groups with the
post-quantum suite, refuses key packages whose suite does not match the
chat, and refuses to join a group in a suite it does not support. The
chat's member list and safety-number dialogs say which encryption the chat
uses.

### Versioned identity keys

The recovery identity key and device signatures are versioned. Today's
Ed25519 keys keep their original 32-byte form (so safety numbers do not
change); any other scheme is written as its 2-byte code point followed by
the key, so ML-DSA keys can be added later without breaking the keys people
have already verified. A key in a scheme a device does not understand is
never treated as verified.

### Still to do

1. **Post-quantum signatures.** The draft's
   `MLS_128_MLKEM768X25519_CHACHA20POLY1305_SHA384_MLDSA44` (hybrid key
   exchange, ML-DSA signatures) is the candidate. The plan: the recovery code
   derives an ML-DSA identity key that the old Ed25519 key signs, so
   friends' verification carries over; each device gets an ML-DSA signature
   key, vouched for the next time its owner confirms it; then the same
   upgrade mechanism moves chats to that suite once all their devices are
   ready. Best done once the draft is an RFC and the ML-DSA code in
   OpenMLS's backend has had more scrutiny.
2. **Final code points.** OpenMLS identifies the hybrid suite as `0x004E`,
   the number used by earlier drafts. The draft now asks IANA for `0x0011`,
   and is in IETF last call. Harmony is a closed system, so the number only
   has to agree between Harmony's own devices, but the OpenMLS crates are
   pinned to exact versions: an OpenMLS upgrade that changes the number or
   the algorithm would break existing chats. `crypto/tests/saved_state.rs`
   holds state and a message saved by the first post-quantum build and fails
   if an upgrade cannot read them; such an upgrade would ship as another
   move to a new suite, using the same mechanism.
3. **Recovery code length.** The recovery code is 160 random bits. Quantum
   search would at best halve that to 80 bits of work, which is still far
   out of reach, so it stays as it is.

## Not done yet

These are known gaps, in rough priority order.

1. **Unconfirmed devices are warned about, not blocked.**
2. **Group names are visible to the server.**
3. **Keys at rest are not encrypted** beyond what the browser and operating
   system provide.
4. **The web app is delivered by the server.** Someone in control of the
   server could serve altered code. A strict Content-Security-Policy limits
   injection, and the planned desktop app ships its code separately.
5. **No independent security review** has been done.
