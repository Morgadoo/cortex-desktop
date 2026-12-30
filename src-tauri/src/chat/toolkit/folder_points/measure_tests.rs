//! Times of the store alone, on a folder of this computer. Run by hand.

use std::collections::BTreeMap;
use std::time::Instant;

use super::objects::{Names, Objects};
use super::picture::{Limits, Taking};
use crate::chat::at_rest;
use crate::support::folder::Folder;

/// `CORTEX_MEASURE_FOLDER` is the folder, `CORTEX_MEASURE_STORE` where the copies go (an empty
/// folder on the disk to measure), `CORTEX_MEASURE_SEALED` seals them.
#[test]
#[ignore = "measures a folder of this computer"]
fn the_time_a_picture_takes() {
    let folder = std::env::var("CORTEX_MEASURE_FOLDER").unwrap();
    let store = std::path::PathBuf::from(std::env::var("CORTEX_MEASURE_STORE").unwrap());
    let folder = Folder::open(&std::path::Path::new(&folder).canonicalize().unwrap()).unwrap();
    std::fs::create_dir_all(store.join("chat")).unwrap();
    if std::env::var_os("CORTEX_MEASURE_SEALED").is_some() {
        at_rest::enable_with(&store, [7; 32]).unwrap();
    } else {
        at_rest::unlock(store.clone(), None);
    }
    let points = store.join("chat/restore-points");
    let names = Names::open(&points.join("names.key")).unwrap();
    let objects = Objects::new(points.join("f/objects"), names);
    let mut known = BTreeMap::new();
    for time in ["first", "again"] {
        let start = Instant::now();
        let taking = Taking {
            folder: &folder,
            left_out: &[],
            limits: Limits::NONE,
            known: &known,
            stopped: &|| false,
        };
        let look = taking.look(Some(&objects)).unwrap();
        let picture = taking.keep(look, &objects).unwrap();
        let taken = start.elapsed();
        rustix::fs::syncfs(std::fs::File::open(&store).unwrap()).unwrap();
        let flushed = start.elapsed();
        let record = serde_json::to_vec(&picture.states.iter().collect::<Vec<_>>()).unwrap();
        at_rest::write(points.join("record.json"), &record).unwrap();
        println!(
            "{time}: taken {taken:.2?}, flushed {flushed:.2?}, all {:.2?}; {} paths, record {} kB",
            start.elapsed(),
            picture.states.len(),
            record.len() / 1024
        );
        known = picture.states;
    }
    let start = Instant::now();
    assert!(at_rest::opens(&store, &[7; 32]));
    println!("the check at start reads it all in {:.2?}", start.elapsed());
}
