//! The limits on names (design D8), and on work and disk over all commands (D16).

use super::super::super::names::MOST_NEW;
use super::*;

fn command_of(world: &World, project: &str) -> Visit {
    Visit::new(world.folder.path(), project.into(), world.folder.path())
}

async fn ask(world: &World, visit: &Visit, path: &str) -> Result<(), No> {
    let asked = asked("GET", HOST, path).unwrap();
    world.store.serve(asked, visit).await.map(|_| ())
}

#[tokio::test]
async fn past_the_most_new_names_a_person_is_asked_and_what_a_package_needs_is_free() {
    let world = World::new();
    let (next, brought) = (format!("other{MOST_NEW}"), format!("other{}", MOST_NEW + 1));
    for n in 0..MOST_NEW + 2 {
        let name = format!("other{n}");
        world.registry.announce(&name, &[("1.0.0", GOOD)]);
    }
    let needs = serde_json::json!({"name": "needs", "time": {"1.0.0": "2020-01-01T00:00:00Z"},
        "versions": {"1.0.0": {"name": "needs", "version": "1.0.0",
            "dependencies": {(brought.as_str()): "^1"}, "dist": {
                "tarball": format!("{NPM}/needs/-/needs-1.0.0.tgz"), "shasum": "0".repeat(40)}}}});
    let needs = Has::Bytes(needs.to_string().into_bytes());
    world.registry.put(&format!("{NPM}/needs"), needs);
    ask(&world, &world.visit, "/needs").await.unwrap();
    // A command of its own each: the count is the project's.
    for n in 1..MOST_NEW {
        let visit = command_of(&world, "p");
        ask(&world, &visit, &format!("/other{n}")).await.unwrap();
    }
    world.registry.asked();
    let Err(No::Ask(question)) = ask(&world, &world.visit, &format!("/{next}")).await else {
        panic!("it was let in")
    };
    let about = (question.version, question.why);
    assert_eq!(about, (None, Why::ManyNames));
    assert_eq!(world.registry.asked(), [""; 0]);
    assert!(world
        .said()
        .contains(&format!("\"{next}\" (this project asked for many")));
    // Brought by a package, asked about before, or of another project.
    ask(&world, &world.visit, &format!("/{brought}"))
        .await
        .unwrap();
    world.forget_answers();
    ask(&world, &world.visit, "/other1").await.unwrap();
    ask(&world, &command_of(&world, "q"), &format!("/{next}"))
        .await
        .unwrap();
}

/// Uses up the new names that a project may still ask about.
async fn use_up(world: &World, project: &str) {
    for n in 0..MOST_NEW + 2 {
        let path = format!("/other{n}");
        world.registry.announce(&path[1..], &[("1.0.0", GOOD)]);
        let asked = ask(world, &command_of(world, project), &path).await;
        if matches!(asked, Err(No::Ask(_))) {
            return;
        }
        asked.unwrap();
    }
    panic!("nobody was asked");
}

#[tokio::test]
async fn what_the_committed_lockfile_names_is_free() {
    let world = World::new();
    let folder = world.folder.path().join("one");
    std::fs::create_dir(&folder).unwrap();
    super::rules::commit(&folder, "1.0.0", GOOD);
    use_up(&world, "one").await;
    let visit = Visit::new(world.folder.path(), "one".into(), &folder);
    ask(&world, &visit, "/left").await.unwrap();
}

#[tokio::test]
async fn what_the_metadata_of_a_python_file_needs_is_free() {
    let world = World::new();
    let metadata = b"Name: needs\nRequires-Dist: Brought.By>=1\n";
    let path = format!(
        "/packages/ab/cd/{}/needs-1.0-py3-none-any.whl",
        "0".repeat(60)
    );
    let url = format!("https://files.pythonhosted.org{path}");
    let about = |name: &str| {
        let file = url.replace("needs", &name.replace('-', "_"));
        let text = serde_json::json!({"name": name, "versions": ["1.0"], "files": [{
            "filename": file.rsplit('/').next(), "url": file,
            "hashes": {"sha256": "0".repeat(64)}, "upload-time": "2020-01-01T00:00:00Z",
            "core-metadata": {"sha256": super::stored::sha256(metadata)},
        }]});
        let has = Has::Bytes(text.to_string().into_bytes());
        world
            .registry
            .put(&format!("https://pypi.org/simple/{name}/"), has);
    };
    about("needs");
    about("brought-by");
    world
        .registry
        .put(&format!("{url}.metadata"), Has::Bytes(metadata.to_vec()));
    let serve = |host: &'static str, path: String| {
        world
            .store
            .serve(asked("GET", host, &path).unwrap(), &world.visit)
    };
    serve("files.pythonhosted.org", format!("{path}.metadata"))
        .await
        .unwrap();
    use_up(&world, "p").await;
    serve("pypi.org", "/simple/brought-by/".into())
        .await
        .unwrap();
}

#[tokio::test]
async fn after_five_names_that_do_not_exist_nothing_more_leaves() {
    let world = World::new();
    world.get("/left/-/left-1.0.0.tgz").await.unwrap();
    world.registry.asked();
    let paths: Vec<String> = (0..20).map(|n| format!("/missing{n}")).collect();
    let all = paths.iter().map(|path| ask(&world, &world.visit, path));
    let all = futures::future::join_all(all);
    let all = timeout(Duration::from_secs(20), all).await.unwrap();
    let missing = all.iter().filter(|no| **no == Err(No::NotThere)).count();
    assert_eq!((missing, world.registry.asked().len()), (5, 5));
    world.registry.npm("new", &[("1.0.0", GOOD)]);
    let no = ask(&world, &world.visit, "/new").await;
    assert_eq!(no, Err(No::CannotAsk(MISSING)));
    assert_eq!(world.registry.asked(), [""; 0]);
    let said = world.visit.said(false).join("\n");
    assert!(
        said.contains("Check the names instead of trying others"),
        "{said}"
    );
    // What is stored is served, and the next command begins again.
    world.get("/left").await.unwrap();
    ask(&world, &command_of(&world, "p"), "/new").await.unwrap();
}

/// One that a package brought waits for no place, and takes one of the five when it is missing.
#[tokio::test]
async fn a_missing_name_that_a_package_brought_is_one_of_the_five() {
    let world = World::new();
    world.store.names_of("p", |names| {
        names.bring(
            Ecosystem::Npm,
            &[("gone".to_owned(), "1".to_owned())].into(),
        );
    });
    let no = ask(&world, &world.visit, "/gone").await;
    assert_eq!(no, Err(No::NotThere));
    let paths: Vec<String> = (0..20).map(|n| format!("/missing{n}")).collect();
    let all = paths.iter().map(|path| ask(&world, &world.visit, path));
    let all = futures::future::join_all(all);
    timeout(Duration::from_secs(20), all).await.unwrap();
    assert_eq!(world.registry.asked().len(), 5);
}

#[tokio::test]
async fn one_missing_name_asked_for_again_counts_once() {
    let world = World::new();
    for _ in 0..8 {
        assert_eq!(
            ask(&world, &world.visit, "/missing").await,
            Err(No::NotThere)
        );
    }
    world.get("/left").await.unwrap();
}

#[tokio::test]
async fn a_full_store_or_disk_fetches_nothing_and_still_serves() {
    let mut world = World::new();
    world.registry.npm("more", &[("1.0.0", b"more")]);
    world.get("/left/-/left-1.0.0.tgz").await.unwrap();
    world.get("/more").await.unwrap();
    world.registry.asked();
    for disk in [false, true] {
        let store = Arc::get_mut(&mut world.store).unwrap();
        store.files.most = if disk { u64::MAX } else { GOOD.len() as u64 };
        store.least_free = if disk { u64::MAX } else { 0 };
        assert_eq!(world.get("/more/-/more-1.0.0.tgz").await, Err(FULL));
        assert_eq!(world.registry.asked(), [""; 0]);
        assert_eq!(world.get("/left/-/left-1.0.0.tgz").await.unwrap(), GOOD);
    }
    assert!(world.said().contains("the package store is full"));
    Arc::get_mut(&mut world.store).unwrap().least_free = 0;
    assert_eq!(world.get("/more/-/more-1.0.0.tgz").await.unwrap(), b"more");
}

/// How many works ran at the same time, of `each` for every command.
async fn at_once(world: &World, commands: usize, each: usize) -> usize {
    let visits: Vec<Visit> = (0..commands).map(|_| command_of(world, "p")).collect();
    let (now, most) = (Arc::<AtomicUsize>::default(), Arc::<AtomicUsize>::default());
    let works = visits.iter().flat_map(|visit| vec![visit; each]);
    let works = works.map(|visit| {
        let (now, most) = (now.clone(), most.clone());
        world.store.apart(visit, move |_| {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(40));
            now.fetch_sub(1, Ordering::SeqCst);
        })
    });
    futures::future::join_all(works).await;
    most.load(Ordering::SeqCst)
}

#[tokio::test]
async fn all_commands_together_do_four_works_at_a_time_and_one_command_two() {
    let world = World::new();
    assert_eq!(at_once(&world, 1, 8).await, 2);
    assert_eq!(at_once(&world, 6, 3).await, WORK);
}

#[tokio::test]
async fn all_commands_together_have_four_large_answers() {
    let world = World::new();
    let visits: Vec<Visit> = (0..5).map(|_| command_of(&world, "p")).collect();
    let mut rooms = Vec::new();
    for visit in &visits[..4] {
        rooms.push(world.store.room(visit).await.unwrap());
    }
    let soon = Duration::from_millis(200);
    assert!(timeout(soon, world.store.room(&visits[4])).await.is_err());
    rooms.pop();
    assert!(timeout(soon * 20, world.store.room(&visits[4]))
        .await
        .is_ok());
}

#[tokio::test]
async fn work_hears_that_nobody_waits_and_keeps_its_place_until_it_ends() {
    let world = World::new();
    let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
    let work = world.store.apart(&world.visit, move |is_left| {
        let since = std::time::Instant::now();
        while !is_left.load(Ordering::SeqCst) && since.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(5));
        }
        tell.send(is_left.load(Ordering::SeqCst)).unwrap();
        std::thread::sleep(Duration::from_millis(200));
    });
    assert!(timeout(Duration::from_millis(100), work).await.is_err());
    assert_eq!(told.recv().await, Some(true));
    assert_eq!(world.store.work.available_permits(), WORK - 1);
    let all = world.store.work.acquire_many(WORK as u32);
    assert!(timeout(Duration::from_secs(10), all).await.is_ok());
}
