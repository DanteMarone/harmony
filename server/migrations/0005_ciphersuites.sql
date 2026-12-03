-- Versioned encryption: each chat records which MLS ciphersuite its key
-- group uses, and each key package which ciphersuite it is for. This lets
-- chats move to the post-quantum suite (see docs/encryption.md). The server
-- still cannot read anything; it only matches key packages to chats.

-- 1 is the classic suite every chat used so far:
-- MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519.
ALTER TABLE chats ADD COLUMN ciphersuite INTEGER NOT NULL DEFAULT 1;
-- The device that started the chat's current key group (when it was
-- created, or last moved to a new ciphersuite). If it is interrupted before
-- saving the new group's keys, it knows to start the group again.
ALTER TABLE chats ADD COLUMN started_by_device INTEGER REFERENCES devices(id) ON DELETE SET NULL;

ALTER TABLE key_packages ADD COLUMN ciphersuite INTEGER NOT NULL DEFAULT 1;
DROP INDEX key_packages_device;
CREATE INDEX key_packages_device ON key_packages(device_id, ciphersuite, last_resort);
