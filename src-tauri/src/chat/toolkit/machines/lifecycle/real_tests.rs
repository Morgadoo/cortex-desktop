//! Two installations with one agent id, and stops that fail, on this computer's Podman: what the
//! fake Podman of the other tests cannot vouch for. The containers and volumes are made up, in
//! two installations that exist only here, and removed at the end.

use super::super::image::{install_id, Podman};
use super::*;
use std::sync::Arc;

const AGENT: &str = "made-up-agent";
/// Of this run alone, as the installations are: two runs at once do not meet.
static IMAGE: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| format!("localhost/cortex-machine-lifecycle-test:{}", *RUN));
static RUN: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| uuid::Uuid::new_v4().simple().to_string());
const OFF: MachineConfig = MachineConfig {
    network: MachineNetwork::None,
    domains: Vec::new(),
    restore: cortex_machines::snapshots::RestoreSettings::DEFAULT,
    wait_for_sites: false,
};

/// The real Podman, except that while `broken` it is asked to stop a container that is not there.
#[derive(Default)]
struct Breakable {
    broken: std::sync::atomic::AtomicBool,
}

impl Breakable {
    fn set(&self, broken: bool) {
        self.broken
            .store(broken, std::sync::atomic::Ordering::SeqCst);
    }
}

#[async_trait::async_trait]
impl Runner for Breakable {
    fn reachable(&self) -> bool {
        Podman.reachable()
    }
    async fn succeeds(&self, args: &[OsString]) -> bool {
        Podman.succeeds(args).await
    }
    async fn output(&self, args: &[OsString]) -> Result<String, ChatError> {
        let broken = self.broken.load(std::sync::atomic::Ordering::SeqCst);
        if broken && args[0] == "stop" {
            let nobody = super::args(&["stop", &format!("cortex-none-{}", *RUN)]);
            return Podman.output(&nobody).await;
        }
        Podman.output(args).await
    }
    async fn stream(
        &self,
        args: &[OsString],
        line: &mut (dyn for<'l> FnMut(&'l str) + Send),
    ) -> bool {
        Podman.stream(args, line).await
    }
}

/// One installation of the app: its own folder, so its own id.
struct Installation {
    runner: Breakable,
    machines: Machines,
    image: MachineImage,
    dir: PathBuf,
}

impl Installation {
    fn new(name: &str) -> Self {
        Installation {
            runner: Breakable::default(),
            machines: Machines::default(),
            image: MachineImage::default(),
            dir: Path::new("/made-up").join(&*RUN).join(name),
        }
    }

    fn manager(&self) -> Manager<'_> {
        Manager {
            runner: &self.runner,
            machines: &self.machines,
            image: &self.image,
            image_dir: self.dir.clone(),
            net_root: self.dir.join("net"),
            install: install_id(&self.dir),
        }
    }

    async fn run(&self) {
        let name = self.manager().owner(AGENT).container();
        podman(&["start", &name]).await;
    }

    async fn state(&self) -> MachineState {
        self.manager().status(AGENT, Some(&OFF)).await
    }

    /// Removes what this run made under the installation's names; whether nothing is left.
    async fn clean(&self) -> bool {
        let manager = self.manager();
        let owner = manager.owner(AGENT);
        let container = owner.container();
        let gone = super::args(&["rm", "--force", "--ignore", "--time", "0", &container]);
        Podman.succeeds(&gone).await;
        let home = super::args(&["volume", "rm", "--force", &owner.home()]);
        Podman.succeeds(&home).await;
        !there("container", &container).await && !there("volume", &owner.home()).await
    }
}

fn paused(one: &Installation) -> bool {
    use cortex_machines::policy::Control;
    one.machines.controls.control(AGENT) == Control::Paused
}

async fn podman(parts: &[&str]) -> String {
    Podman.output(&super::args(parts)).await.unwrap()
}

async fn there(kind: &str, name: &str) -> bool {
    Podman.succeeds(&super::args(&[kind, "exists", name])).await
}

/// A small image that stays up until it is told to stop, and that claims to be of another
/// installation, as an image built by one does.
async fn build_image() {
    // Under the build folder, which the host's Podman sees at the same path from a toolbox.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("machine-lifecycle-test-{}", *RUN));
    std::fs::create_dir_all(&dir).unwrap();
    let recipe = "FROM registry.fedoraproject.org/fedora:44\n\
        LABEL cortex.machine.install=somebody-else\n\
        RUN cp /usr/bin/sleep /usr/local/bin/xdotool; command -v pkill || dnf -y install procps-ng\n\
        CMD [\"bash\", \"-c\", \"trap 'exit 0' TERM; while :; do sleep 0.2; done\"]\n";
    std::fs::write(dir.join("Containerfile"), recipe).unwrap();
    podman(&["build", "--tag", &IMAGE, dir.to_str().unwrap()]).await;
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A command that was given up ends in the machine too, where a killed `podman exec` leaves it.
async fn typing_ends(one: &Installation) {
    use crate::chat::machines::screen;
    let a = one.manager();
    let name = a.owner(AGENT).container();
    let typing = ["exec", &name, "xdotool", "300"];
    {
        let long = super::args(&typing);
        let run = Podman.output(&long);
        let cut = tokio::time::timeout(std::time::Duration::from_secs(3), run).await;
        assert!(cut.is_err(), "the command ended by itself: {cut:?}");
    }
    let count = ["exec", &name, "pgrep", "-c", "-x", "xdotool"];
    assert_eq!(
        podman(&count).await.trim(),
        "1",
        "Podman ended it by itself"
    );
    screen::screen_for(&a, AGENT).await.unwrap().let_go().await;
    assert!(!Podman.succeeds(&super::args(&count)).await);
    println!("a command that was given up is ended in the machine");
}

async fn follow(one: Arc<Installation>, two: Arc<Installation>) {
    build_image().await;
    let (a, b) = (one.manager(), two.manager());
    assert_ne!(a.install, b.install);

    // The same agent id in both: each makes, sees and stops only its own.
    a.make(AGENT, &OFF, &IMAGE).await.unwrap();
    assert!(b.mine(AGENT).await.unwrap().is_none());
    b.make(AGENT, &OFF, &IMAGE).await.unwrap();
    one.run().await;
    two.run().await;
    let (mine, theirs) = (a.list().await.unwrap(), b.list().await.unwrap());
    assert_eq!((mine.len(), theirs.len()), (1, 1));
    assert_ne!(mine[0].id, theirs[0].id);
    assert_eq!(a.stop(AGENT).await, MachineState::Stopped);
    assert!(!paused(&one));
    assert_eq!(one.state().await, MachineState::Stopped);
    assert_eq!(two.state().await, MachineState::Running);
    println!("two installations: only the asked one stopped");

    // A stop that Podman refuses: the machine still runs, so the agent stays paused.
    one.run().await;
    one.runner.set(true);
    let refused = a.stop(AGENT).await;
    assert!(matches!(refused, MachineState::Error { .. }), "{refused:?}");
    assert_eq!(one.state().await, MachineState::Running);
    assert!(paused(&one));
    println!("a failed stop: still running, the agent is paused: {refused:?}");
    typing_ends(&one).await;
    one.runner.set(false);
    assert_eq!(a.stop(AGENT).await, MachineState::Stopped);
    assert!(!paused(&one));

    // A frozen one, as a copy that was cut short leaves it.
    one.run().await;
    let name = a.owner(AGENT).container();
    podman(&["pause", &name]).await;
    let plain = super::args(&["stop", "--time", "10", &name]);
    println!(
        "Podman alone, on a frozen one: {:?}",
        Podman.output(&plain).await
    );
    assert_eq!(a.stop(AGENT).await, MachineState::Stopped);
    assert_eq!(one.state().await, MachineState::Stopped);

    // Deleting the agent here leaves the other installation's machine and home.
    // Frozen again: a removal ends such a one too.
    one.run().await;
    podman(&["pause", &name]).await;
    let (home, other) = (a.owner(AGENT).home(), b.owner(AGENT).home());
    assert!(there("volume", &home).await && there("volume", &other).await);
    a.destroy(AGENT).await.unwrap();
    assert!(!there("container", &name).await && !there("volume", &home).await);
    assert!(there("volume", &other).await);
    assert_eq!(two.state().await, MachineState::Running);
    println!("removed here, untouched there");

    // A volume of that name that the app did not make is nobody's home, and stays.
    podman(&["volume", "create", &home]).await;
    let refused = a.make(AGENT, &OFF, &IMAGE).await;
    assert!(refused.is_err());
    assert!(!there("container", &name).await);
    a.destroy(AGENT).await.unwrap();
    assert!(there("volume", &home).await);
    println!("somebody else's volume: {:?}", refused.unwrap_err());
}

/// Run it by hand; Fedora's image is downloaded the first time.
///
///     cargo test -p cortex --features cortex/test-utils --lib two_installations_on_real_podman -- --ignored --nocapture
#[tokio::test]
#[ignore = "makes and removes containers with Podman"]
async fn two_installations_on_real_podman() {
    let one = Arc::new(Installation::new("one"));
    let two = Arc::new(Installation::new("two"));
    // In a task of its own, which has ended here, so a failure is cleaned up after too.
    let ended = tokio::spawn(follow(one.clone(), two.clone())).await;
    let clean = [one.clean().await, two.clean().await];
    let image = Podman.succeeds(&super::args(&["rmi", &IMAGE])).await;
    ended.unwrap();
    assert_eq!(
        (clean, image),
        ([true; 2], true),
        "something is left behind"
    );
}
