//! The store in a profile whose files are encrypted (`other-programs-files-stay-readable`): what it
//! reads of the profile is encrypted, and what it keeps is outside it and stays as it is.

use super::super::super::{kept, newest_list};
use super::*;
use crate::chat::at_rest;
use crate::chat::egress::set_private;
use cortex_packages::list::NoList;

const LIST: &str = "chat/packages/list.gz";
const LEFT: &str = "/left/-/left-1.0.0.tgz";

#[tokio::test]
async fn the_store_works_in_an_encrypted_profile_and_a_plain_list_waits_for_the_person() {
    let name = "the_store_works_in_an_encrypted_profile_and_a_plain_list_waits_for_the_person";
    if !crate::chat::audit::isolated(name) {
        return;
    }
    let (base, registry) = (tempfile::tempdir().unwrap(), StandIn::default());
    registry.npm("left", &[("1.0.0", GOOD), ("1.1.0", BAD)]);
    registry.npm("other", &[("1.0.0", GOOD)]);
    let (config, cache) = (base.path().join("config"), base.path().join("cache"));
    std::fs::create_dir_all(&config).unwrap();
    let key = at_rest::new_key();
    at_rest::enable_with(&config, key).unwrap();
    let (list, packed) = (
        config.join(LIST),
        super::super::super::stand_in::packed(REPORTS),
    );
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    at_rest::write(&list, &packed).unwrap();
    kept::STATE.save(&config, &kept::State::default()).unwrap();
    set_private(&config, false);
    let is_sealed =
        |path: &std::path::Path| std::fs::read(path).unwrap().starts_with(at_rest::MAGIC);
    assert!(is_sealed(&list) && is_sealed(&kept::STATE.path(&config)));

    let start = || {
        let list = newest_list(&config, None).unwrap();
        Store::new(Files::new(cache.clone()), list, Box::new(registry.clone()))
    };
    let get = |store: Arc<Store>, path: &'static str| {
        let visit = Visit::new(&config, "p".into(), base.path());
        async move {
            let served = store
                .serve(asked("GET", HOST, path).unwrap(), &visit)
                .await?;
            let bytes = axum::body::to_bytes(served.body, usize::MAX).await;
            Ok::<_, No>(bytes.unwrap().to_vec())
        }
    };
    let store = start();
    assert_eq!(get(store.clone(), LEFT).await.unwrap(), GOOD);
    let reported = get(store, "/left/-/left-1.1.0.tgz").await;
    assert!(matches!(reported, Err(No::Refused(_))), "{reported:?}");

    // Another start, and turning on what is on, leave what the store keeps as it is.
    at_rest::unlock(config.clone(), Some(key));
    at_rest::enable_with(&config, key).unwrap();
    let files = walkdir::WalkDir::new(&cache).into_iter().flatten();
    let files: Vec<_> = files.filter(|f| f.file_type().is_file()).collect();
    assert_eq!(files.len(), 3);
    assert!(files.iter().all(|file| !is_sealed(file.path())));
    assert!(at_rest::status(&config).waiting.is_empty());
    set_private(&config, true);
    assert_eq!(get(start(), LEFT).await.unwrap(), GOOD);

    // A plain copy put there is not used, and the app's own list is.
    std::fs::write(&list, &packed).unwrap();
    std::fs::write(kept::STATE.path(&config), "{\"formatVersion\":1}").unwrap();
    at_rest::unlock(config.clone(), Some(key));
    let waiting = at_rest::status(&config).waiting;
    assert_eq!(waiting, [LIST, "chat/packages/state.json"]);
    assert_eq!(newest_list(&config, None).err(), Some(NoList::Damaged));
    let own = base.path().join("own.gz");
    std::fs::write(&own, &packed).unwrap();
    assert!(newest_list(&config, Some(&own)).is_ok());
    assert!(kept::STATE.save(&config, &kept::State::default()).is_err());
    at_rest::accept(&config, &waiting).unwrap();
    assert!(is_sealed(&list));

    // Without the key the switch of Private cannot be read, so nothing leaves.
    set_private(&config, false);
    let store = start();
    registry.asked();
    at_rest::unlock(config.clone(), None);
    assert_eq!(newest_list(&config, None).err(), Some(NoList::Damaged));
    assert_eq!(get(store.clone(), LEFT).await.unwrap(), GOOD);
    let no = get(store, "/other").await;
    assert!(matches!(no, Err(No::CannotAsk(_))), "{no:?}");
    assert_eq!(registry.asked(), [""; 0]);
}
