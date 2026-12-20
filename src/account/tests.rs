use ed25519_dalek::Signer;

use super::*;

fn password(value: &str) -> Password {
    Zeroizing::new(value.as_bytes().to_vec())
}

fn backup(seed: &Seed, password: &Password) -> [u8; BACKUP_SIZE] {
    encode_backup(password, |buffer| {
        buffer.copy_from_slice(seed.as_ref());
        Ok(())
    })
    .unwrap()
}

#[test]
fn dpapi_restart_and_concurrent_creation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("account-key.v1");
    let results = std::thread::scope(|scope| {
        let first = scope.spawn(|| create(&path));
        let second = scope.spawn(|| create(&path));
        [first.join().unwrap(), second.join().unwrap()]
    });
    let expected = results
        .iter()
        .find_map(|result| result.as_ref().ok())
        .unwrap();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(*expected, address(&unlock(&path).unwrap()));
    assert!(expected
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
    assert_eq!(expected.len(), 64);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn backup_round_trip_and_negative_cases() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original");
    let restored = dir.path().join("restored");
    let file = dir.path().join("backup");
    let candidate = dir.path().join("modified");
    let public = create(&original).unwrap();
    let seed = unlock(&original).unwrap();
    let phrase = password("  café 月  ");
    let first = backup(&seed, &phrase);
    let second = backup(&seed, &phrase);
    assert_ne!(first, second);
    assert_eq!(&first[..9], BACKUP_HEADER);
    assert!(!first.windows(seed.len()).any(|part| part == seed.as_ref()));
    export(&file, &first).unwrap();
    assert!(export(&file, &second).is_err());
    assert_eq!(fs::read(&file).unwrap(), first);
    assert!(prepare_recovery(&file, &password("café 月")).is_err());
    for offset in [0, 8, 9, 25, 49, 96] {
        let mut modified = first;
        modified[offset] ^= 1;
        fs::write(&candidate, modified).unwrap();
        assert!(prepare_recovery(&candidate, &phrase).is_err());
    }
    fs::write(&candidate, &first[..96]).unwrap();
    assert!(prepare_recovery(&candidate, &phrase).is_err());
    let (preview, protected) = prepare_recovery(&file, &phrase).unwrap();
    assert_eq!(public, preview);
    assert!(!restored.exists());
    save_protected(&restored, &protected).unwrap();
    let restored_seed = unlock(&restored).unwrap();
    assert_eq!(public, address(&restored_seed));
    let message = b"CReamWallet recovery test";
    let signature = SigningKey::from_bytes(&restored_seed).sign(message);
    SigningKey::from_bytes(&seed)
        .verifying_key()
        .verify_strict(message, &signature)
        .unwrap();
    let previous = fs::read(&original).unwrap();
    assert!(save_protected(&original, &protected).is_err());
    assert_eq!(fs::read(&original).unwrap(), previous);
}
