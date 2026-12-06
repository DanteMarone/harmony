//! Saved device state and messages from earlier builds must keep working.
//!
//! The files in `fixtures/` were made by throwaway test devices (their keys
//! protect nothing). `classic-*` comes from the build before ciphersuites
//! were versioned; `pq-*` from the first post-quantum build. If an OpenMLS
//! upgrade changes how the draft post-quantum suite works, the second test
//! fails: that upgrade would break every existing post-quantum chat.
//!
//! To regenerate the post-quantum files on purpose:
//! `HARMONY_WRITE_FIXTURES=1 cargo test --test saved_state -- --ignored`

use harmony_crypto::{CLASSIC, Device, PQ_HYBRID, PREFERRED, Processed};

const CHAT: &str = "chat-1";
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn read(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/{name}")).unwrap()
}

fn check(state: &[u8], message: &[u8], suite: u16, expected: &str) {
    let bob = Device::restore(state).unwrap();
    assert_eq!(bob.identity(), "u2:d2");
    assert_eq!(bob.chat_ciphersuite(CHAT).unwrap(), suite);
    match bob.process(CHAT, message).unwrap() {
        Processed::Message { sender, content } => {
            assert_eq!(sender, "u1:d1");
            assert_eq!(content, expected.as_bytes());
        }
        Processed::MembershipChanged => panic!("expected a message"),
    }
    // The restored device can still take part, and make key packages for both suites.
    bob.encrypt(CHAT, b"still here").unwrap();
    bob.key_packages(1, false, CLASSIC).unwrap();
    bob.key_packages(1, false, PREFERRED).unwrap();
}

#[test]
fn state_saved_before_ciphersuite_versioning_still_loads() {
    check(
        &read("classic-device-state.bin"),
        &read("classic-message.bin"),
        CLASSIC,
        "saved before the post-quantum upgrade",
    );
}

#[test]
fn post_quantum_state_from_the_first_pq_build_still_loads() {
    check(
        &read("pq-device-state.bin"),
        &read("pq-message.bin"),
        PQ_HYBRID,
        "saved by the first post-quantum build",
    );
}

#[test]
#[ignore = "writes the post-quantum fixtures; run only on purpose"]
fn write_post_quantum_fixtures() {
    if std::env::var_os("HARMONY_WRITE_FIXTURES").is_none() {
        return;
    }
    let alice = Device::create("u1:d1").unwrap();
    let bob = Device::create("u2:d2").unwrap();
    alice.create_chat(CHAT, PQ_HYBRID).unwrap();
    let package = bob.key_packages(1, false, PQ_HYBRID).unwrap().remove(0);
    let commit = alice
        .change_members(CHAT, &[("u2:d2".to_owned(), package)], &[])
        .unwrap();
    alice.confirm_commit(CHAT).unwrap();
    bob.join_chat(&commit.welcome.unwrap()).unwrap();
    let message = alice
        .encrypt(CHAT, b"saved by the first post-quantum build")
        .unwrap();
    std::fs::write(
        format!("{FIXTURES}/pq-device-state.bin"),
        bob.export_state().unwrap(),
    )
    .unwrap();
    std::fs::write(format!("{FIXTURES}/pq-message.bin"), message).unwrap();
}
