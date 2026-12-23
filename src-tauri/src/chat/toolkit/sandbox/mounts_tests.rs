//! What a run sees: the list made for several systems' layouts, and real runs under bubblewrap.

use std::os::unix::fs::symlink;

use serde_json::{json, Value};

use super::super::{
    agent_env, bubblewrap, interpreters, run, run_in, workspace, Attachments, Bench,
};
use super::*;

// The layouts: folders set up as another system has them.

/// A computer laid out in a folder: `/x/` is a folder, `/x -> y` a link and `/x` a program.
fn computer(entries: &[&str], home: &str, path: &[&str]) -> (tempfile::TempDir, Host) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let common = ["/usr/bin/bash", "/etc/passwd", "/etc/ssl/certs/", "/tmp/"];
    for entry in common.iter().chain(entries) {
        let (name, target) = match entry.split_once(" -> ") {
            Some((name, target)) => (name, Some(target)),
            None => (*entry, None),
        };
        let at = root.join(&name[1..]);
        if name.ends_with('/') {
            std::fs::create_dir_all(&at).unwrap();
            continue;
        }
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        match target {
            Some(target) => symlink(target, &at).unwrap(),
            None => std::fs::write(&at, "").unwrap(),
        }
    }
    let host = Host {
        root,
        home: Some(home.into()),
        path: path.iter().map(PathBuf::from).collect(),
    };
    (dir, host)
}

/// The list for `program` there, one mount a line: `ro /usr`, `link /bin usr/bin`, ...
fn listed(host: &Host, program: &str, dir: &str) -> (Vec<String>, String) {
    let mounts = for_run(host, Path::new(program), &[], Path::new(dir), None).unwrap();
    let args: Vec<String> = mounts
        .args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mut lines = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let (line, taken) = match args[i].as_str() {
            "--ro-bind" => (format!("ro {}", args[i + 2]), 3),
            "--bind" => (format!("rw {}", args[i + 2]), 3),
            "--symlink" => (format!("link {} {}", args[i + 2], args[i + 1]), 3),
            flag => (format!("{} {}", &flag[2..], args[i + 1]), 2),
        };
        lines.push(line);
        i += taken;
    }
    (lines, mounts.program.to_string_lossy().into_owned())
}

fn has(lines: &[String], expected: &[&str]) {
    for line in expected {
        assert!(lines.iter().any(|l| l == line), "no `{line}` in {lines:#?}");
    }
}

/// No mount shows `path` or a folder around it.
fn hides(lines: &[String], paths: &[&str]) {
    for path in paths {
        let shown = lines.iter().find(|l| {
            l.strip_prefix("ro ")
                .or_else(|| l.strip_prefix("rw "))
                .is_some_and(|at| Path::new(path).starts_with(at))
        });
        assert!(shown.is_none(), "{path} is shown by {shown:?}");
    }
}

#[test]
fn fedora_atomic_keeps_usr_local_opt_and_the_home_folders_in_var() {
    let (_dir, host) = computer(
        &[
            "/bin -> usr/bin",
            "/lib64 -> usr/lib64",
            "/usr/lib64/",
            "/usr/local -> ../var/usrlocal",
            "/var/usrlocal/bin/tool",
            "/opt -> var/opt",
            "/var/opt/vendor/app/run",
            "/var/opt/other/data",
            "/usr/bin/app -> /opt/vendor/app/run",
            "/home -> var/people",
            "/var/people/ana/.config/cortex/w/",
            "/var/people/linuxbrew/.linuxbrew/bin/brew",
            "/var/people/linuxbrew/.linuxbrew/Cellar/",
            "/var/people/linuxbrew/.linuxbrew/var/db",
            "/mnt -> var/mnt",
            "/media -> run/media",
            "/run/media/ana/disk/file",
        ],
        "/home/ana",
        &[
            "/home/linuxbrew/.linuxbrew/bin",
            "/usr/local/bin",
            "/usr/bin",
        ],
    );
    let (lines, program) = listed(&host, "/usr/bin/bash", "/home/ana/.config/cortex/w");
    has(
        &lines,
        &[
            "ro /usr",
            "link /bin usr/bin",
            "link /lib64 usr/lib64",
            "ro /var/usrlocal",
            "link /opt var/opt",
            "ro /var/opt/vendor",
            "link /home var/people",
            "ro /var/people/linuxbrew/.linuxbrew/bin",
            "ro /var/people/linuxbrew/.linuxbrew/Cellar",
            "rw /var/people/ana/.config/cortex/w",
            "tmpfs /run",
            "remount-ro /",
        ],
    );
    hides(
        &lines,
        &[
            "/var/opt/other",
            "/var/people/ana",
            "/var/people/linuxbrew/.linuxbrew/var",
            "/run/media",
            "/var/mnt",
        ],
    );
    assert_eq!(program, "/usr/bin/bash");
}

#[test]
fn debian_and_ubuntu_settings_come_through_their_links() {
    let (_dir, host) = computer(
        &[
            "/bin -> usr/bin",
            "/lib -> usr/lib",
            "/usr/lib/",
            "/usr/share/zoneinfo/Europe/Lisbon",
            "/usr/local/bin/tool",
            "/etc/localtime -> /usr/share/zoneinfo/Europe/Lisbon",
            "/etc/alternatives/",
            "/etc/java-21-openjdk/",
            "/etc/environment",
            "/etc/resolv.conf -> ../run/systemd/resolve/stub-resolv.conf",
            "/run/systemd/resolve/stub-resolv.conf",
            "/opt/unused/file",
            "/home/ana/w/",
        ],
        "/home/ana",
        &["/usr/local/bin", "/usr/bin", "/bin"],
    );
    let (lines, _) = listed(&host, "/usr/bin/bash", "/home/ana/w");
    has(
        &lines,
        &[
            "ro /usr",
            "link /lib usr/lib",
            "ro /etc/passwd",
            "ro /etc/ssl/certs",
            "ro /etc/alternatives",
            "ro /etc/java-21-openjdk",
            "link /etc/localtime /usr/share/zoneinfo/Europe/Lisbon",
        ],
    );
    hides(
        &lines,
        &[
            "/etc/environment",
            "/etc/resolv.conf",
            "/opt/unused",
            "/home/ana/x",
        ],
    );
    // With the network, the file of name servers and nothing around it.
    let env = AgentEnv {
        home: "/home/ana/w".into(),
        network: true,
    };
    let online = for_run(
        &host,
        Path::new("/usr/bin/bash"),
        &[],
        Path::new("/home/ana/w"),
        Some(&env),
    )
    .unwrap();
    let from = host.at(Path::new("/run/systemd/resolve/stub-resolv.conf"));
    assert!(online
        .args
        .windows(3)
        .any(|w| w[0] == "--ro-bind" && w[1] == from.as_os_str() && w[2] == "/etc/resolv.conf"));
}

#[test]
fn nixos_finds_its_programs_in_the_store() {
    let (_dir, host) = computer(
        &[
            "/nix/store/sys/sw -> /nix/store/path",
            "/nix/store/path/bin/python3",
            "/nix/store/etc/etc/fonts/",
            "/nix/var/nix/daemon-socket/socket",
            "/run/current-system -> /nix/store/sys",
            "/etc/static -> /nix/store/etc/etc",
            "/etc/fonts -> /etc/static/fonts",
            "/home/ana/w/",
        ],
        "/home/ana",
        &["/run/current-system/sw/bin"],
    );
    let (lines, program) = listed(&host, "/run/current-system/sw/bin/python3", "/home/ana/w");
    has(
        &lines,
        &[
            "ro /nix/store",
            "link /run/current-system /nix/store/sys",
            "link /etc/static /nix/store/etc/etc",
            "link /etc/fonts /nix/store/etc/etc/fonts",
        ],
    );
    hides(&lines, &["/nix/var", "/run"]);
    assert_eq!(program, "/nix/store/path/bin/python3");
}

/// Version managers, virtual environments and programs among the user's own files.
#[test]
fn an_interpreter_in_the_home_folder_comes_with_its_installation_only() {
    let (_dir, host) = computer(
        &[
            "/home/ana/w/",
            "/home/ana/.ssh/key",
            "/home/ana/.pyenv/shims/python3",
            "/home/ana/.pyenv/versions/3.14/bin/python3",
            "/home/ana/.pyenv/libexec/pyenv",
            "/home/ana/.nvm/versions/node/v24/bin/node",
            "/home/ana/.nvm/versions/node/v24/lib/node_modules/npm/",
            "/home/ana/.nvm/alias/default",
            "/home/ana/.local/share/keys",
            "/home/ana/.local/share/uv/python/cpython-3.14 -> cpython-3.14.6",
            "/home/ana/.local/share/uv/python/cpython-3.14.6/bin/python3.14",
            "/home/ana/.local/share/uv/python/cpython-3.14.6/lib/python3.14/os.py",
            "/home/ana/.local/bin/python3 -> ../share/uv/python/cpython-3.14/bin/python3.14",
            "/home/ana/.local/bin/node",
            "/home/ana/.local/bin/notes",
            "/home/ana/.local/lib/node_modules/npm/",
            "/home/ana/project/bin/python3 -> /home/ana/.local/bin/python3",
            "/home/ana/project/pyvenv.cfg",
            "/home/ana/project/lib/python3.14/",
            "/home/ana/project/accounts.csv",
        ],
        "/home/ana",
        &["/usr/bin"],
    );
    let private = [
        "/home/ana/.ssh",
        "/home/ana/.local/share/keys",
        "/home/ana/.local/bin/notes",
        "/home/ana/project/accounts.csv",
        "/home/ana/.nvm/alias",
    ];
    let uv = "ro /home/ana/.local/share/uv/python/cpython-3.14.6/bin";
    for (program, expected) in [
        (
            "/home/ana/.pyenv/shims/python3",
            vec![
                "ro /home/ana/.pyenv/shims",
                "ro /home/ana/.pyenv/versions",
                "ro /home/ana/.pyenv/libexec",
            ],
        ),
        (
            "/home/ana/.nvm/versions/node/v24/bin/node",
            vec![
                "ro /home/ana/.nvm/versions/node/v24/bin",
                "ro /home/ana/.nvm/versions/node/v24/lib",
            ],
        ),
        (
            "/home/ana/.local/bin/python3",
            vec![
                uv,
                "link /home/ana/.local/share/uv/python/cpython-3.14 cpython-3.14.6",
                "link /home/ana/.local/bin/python3 ../share/uv/python/cpython-3.14/bin/python3.14",
            ],
        ),
        (
            "/home/ana/.local/bin/node",
            vec![
                "ro /home/ana/.local/bin/node",
                "ro /home/ana/.local/lib/node_modules",
            ],
        ),
        (
            "/home/ana/project/bin/python3",
            vec![
                "ro /home/ana/project/bin",
                "ro /home/ana/project/pyvenv.cfg",
                uv,
            ],
        ),
    ] {
        let (lines, start) = listed(&host, program, "/home/ana/w");
        has(&lines, &expected);
        hides(&lines, &private);
        assert_eq!(start, program);
    }
}

/// A home folder inside a system folder (some companies' computers) is hidden there too, the
/// app's and another person's.
#[test]
fn home_folders_inside_a_system_folder_are_hidden() {
    let (dir, host) = computer(
        &["/usr/local/people/ana/w/", "/usr/local/people/rui/notes"],
        "/usr/local/people/ana",
        &["/usr/bin"],
    );
    std::fs::write(
        dir.path().join("etc/passwd"),
        "root:x:0:0::/root:/bin/sh\ngames:x:5:60::/usr/games:/bin/sh\nrui:x:1001:1001::/usr/local/people/rui:/bin/sh\n",
    )
    .unwrap();
    let (lines, _) = listed(&host, "/usr/bin/bash", "/usr/local/people/ana/w");
    has(
        &lines,
        &["tmpfs /usr/local/people/ana", "tmpfs /usr/local/people/rui"],
    );
    let at = |line: &str| lines.iter().position(|l| l == line).unwrap();
    assert!(at("tmpfs /usr/local/people/ana") < at("rw /usr/local/people/ana/w"));
    assert!(!lines.iter().any(|l| l.contains("games")));
}

#[test]
fn a_list_that_cannot_be_made_stops_the_run() {
    let (dir, host) = computer(&["/home/ana/w/"], "/home/ana", &["/usr/bin"]);
    let work = Path::new("/home/ana/w");
    let bash = Path::new("/usr/bin/bash");
    let refused = |program: &Path, work: &Path| {
        let e = for_run(&host, program, &[], work, None).err().unwrap();
        assert!(e.to_string().contains("not run"), "{e}");
    };
    refused(Path::new("/usr/bin/python3"), work);
    refused(bash, Path::new("/home/ana/gone"));
    assert!(probe(&host).is_ok());
    std::fs::rename(dir.path().join("usr"), dir.path().join("old")).unwrap();
    assert!(probe(&host).is_err());
    refused(bash, work);
}

// Real runs.

/// Whether runs can be tried here; CI says when bubblewrap has to be there.
fn can_run(language: &str) -> bool {
    let here = bubblewrap().is_some();
    assert!(
        here || std::env::var("CORTEX_REQUIRE_BWRAP").as_deref() != Ok("1"),
        "Bubblewrap required but unavailable"
    );
    let ready = here && interpreters().contains_key(language);
    if !ready {
        eprintln!("SKIP: bubblewrap or {language} unavailable");
    }
    ready
}

/// Runs `code` and returns its report.
async fn report(dir: &Path, language: &str, code: &str, env: Option<&AgentEnv>) -> Value {
    let args = json!({ "language": language, "code": code, "timeout_seconds": 120 });
    let out = run_in(
        &Bench::default(),
        dir,
        "conv",
        &args,
        env,
        true,
        &Attachments::default(),
    )
    .await;
    let report: Value = serde_json::from_str(&out.text).unwrap_or_else(|_| panic!("{}", out.text));
    assert_eq!(report["isolated"], true);
    report
}

/// Files outside the workspace, in a stand-in for another person's home and for a mounted disk,
/// are not there: by name, through a link in the workspace, `..` or a process's root.
#[tokio::test]
async fn a_run_sees_no_file_outside_its_folder() {
    if !can_run("bash") {
        return;
    }
    // Not in /tmp, where the workspace itself is.
    let outside = tempfile::tempdir_in("/var/tmp").unwrap();
    let app = tempfile::tempdir().unwrap();
    let mut files = Vec::new();
    for place in ["home/rui", "media/disk"] {
        let folder = outside.path().join(place);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("private.txt"), "outside-text").unwrap();
        files.push(folder.join("private.txt"));
    }
    let work = workspace(app.path(), "conv").unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let mut tries = String::new();
    for (i, file) in files.iter().enumerate() {
        symlink(file, work.join(format!("link{i}"))).unwrap();
        symlink(file.parent().unwrap(), work.join(format!("folder{i}"))).unwrap();
        let file = file.display();
        tries.push_str(&format!(
            "cat {file}; cat link{i}; cat folder{i}/private.txt; ls folder{i}/; \
             cat ../../../../../../../../../../..{file}; \
             for p in /proc/[0-9]*; do cat $p/root{file}; cat $p/cwd/link{i}; done; \
             ln -s {file} new{i}; cat new{i}\n"
        ));
    }
    let code = format!("{tries} true");
    let seen = report(app.path(), "bash", &code, None).await;
    assert_eq!(seen["stdout"], "", "{seen}");
    assert_eq!(seen["exit_code"], 0);
}

/// The whole tree a run starts from holds only what the list names, and no socket.
#[tokio::test]
async fn a_run_starts_from_a_closed_list_of_folders() {
    if !can_run("bash") {
        return;
    }
    let app = tempfile::tempdir().unwrap();
    let seen = report(
        app.path(),
        "bash",
        "for d in run/media run/host run/dbus run/systemd var/run mnt media srv root boot sys \
         var/lib/systemd etc/ssh etc/environment; do \
         [ -n \"$(ls -A /$d 2>/dev/null)\" ] && echo \"$d\"; done; \
         find /run /var /home /etc /tmp -type s 2>/dev/null; \
         touch /new /usr/new /etc/new /run/new 2>/dev/null; ls -d /new /usr/new /etc/new /run/new \
         2>/dev/null; true",
        None,
    )
    .await;
    assert_eq!(seen["stdout"], "", "{seen}");
}

/// The home folder of the person running the tests, and the app's own folder around the
/// workspace, show nothing but the workspace.
#[tokio::test]
async fn a_run_sees_its_folder_and_not_the_ones_beside_it() {
    if !can_run("bash") {
        return;
    }
    let app = tempfile::tempdir().unwrap();
    let agent = agent_env(app.path(), "agent-a", false).unwrap();
    let other = agent_env(app.path(), "agent-b", false).unwrap();
    std::fs::write(other.home.join("theirs"), "outside-text").unwrap();
    std::fs::write(app.path().join("settings.json"), "outside-text").unwrap();
    let beside = workspace(app.path(), "conv-2").unwrap();
    std::fs::create_dir_all(&beside).unwrap();
    std::fs::write(beside.join("theirs"), "outside-text").unwrap();
    let home = super::super::dirs_home().unwrap();
    let code = format!(
        "echo mine > file; echo mine > ~/file; cat file ~/file; \
         cat {} {} {}; find {} -maxdepth 1 -type f | wc -l",
        other.home.join("theirs").display(),
        beside.join("theirs").display(),
        app.path().join("settings.json").display(),
        home.display(),
    );
    let seen = report(app.path(), "bash", &code, Some(&agent)).await;
    assert_eq!(seen["stdout"], "mine\nmine\n0\n", "{seen}");
    assert!(agent.home.join("file").is_file());
}

/// What people do with code still works: the standard libraries with their native parts, time
/// zones, fonts, a chart when matplotlib is there, and pip and npm in the agent's environment.
#[tokio::test]
async fn programs_find_what_they_need() {
    let app = tempfile::tempdir().unwrap();
    let agent = agent_env(app.path(), "agent-a", false).unwrap();
    if can_run("python") {
        let seen = report(
            app.path(),
            "python",
            "import ssl, sqlite3, ctypes, hashlib, os, pwd, socket, zoneinfo, subprocess, sys\n\
             v = ssl.get_default_verify_paths(); certs = os.listdir(v.capath) if v.capath else []\n\
             pem = v.cafile or os.path.join(v.capath, next(c for c in certs if c.endswith('.0')))\n\
             print('BEGIN CERTIFICATE' in open(pem, encoding='utf-8', errors='replace').read())\n\
             print(zoneinfo.ZoneInfo('Europe/Lisbon').key, bool(pwd.getpwuid(0).pw_name))\n\
             print(socket.gethostbyname('localhost'))\n\
             s = socket.create_server(('localhost', 0)); socket.create_connection(s.getsockname())\n\
             try:\n    import matplotlib.pyplot as plt\n    plt.plot([1, 2]); plt.title('é')\n    \
             plt.savefig('chart.png'); assert os.path.getsize('chart.png') > 0\n\
             except ModuleNotFoundError:\n    print('no matplotlib', file=sys.stderr)\n",
            Some(&agent),
        )
        .await;
        assert_eq!(
            seen["stdout"], "True\nEurope/Lisbon True\n127.0.0.1\n",
            "{seen}"
        );
        eprintln!("python: {}", seen["stderr"]);
    }
    if can_run("javascript") {
        let seen = report(
            app.path(),
            "javascript",
            "const c = require('crypto'); console.log(c.createHash('sha256').update('a').digest('hex').length, \
             new Intl.DateTimeFormat('en', {month: 'long'}).format(new Date(0)))",
            Some(&agent),
        )
        .await;
        assert_eq!(seen["stdout"], "64 January\n", "{seen}");
    }
    if can_run("bash") {
        // A package made here, installed with no network, and its command run by its name.
        let seen = report(
            app.path(),
            "bash",
            "set -e\n\
             if command -v fc-list >/dev/null; then test -n \"$(fc-list)\"; fi\n\
             if command -v npm >/dev/null; then mkdir -p pkg; \
             printf '{\"name\":\"own-pkg\",\"version\":\"1.0.0\",\"bin\":{\"own-tool\":\"cli.js\"}}' > pkg/package.json; \
             printf '#!/usr/bin/env node\\nconsole.log(\"npm works\")\\n' > pkg/cli.js; \
             npm install -g --offline --no-audit --no-fund ./pkg >&2; own-tool; else echo 'npm works'; fi\n\
             if python3 -m pip --version >/dev/null 2>&1; then mkdir -p py/own_mod; \
             echo 'print(\"pip works\")' > py/own_mod/__init__.py; \
             (cd py && python3 -c \"import zipfile; z=zipfile.ZipFile('../own_mod-1.0-py3-none-any.whl','w'); \
             z.write('own_mod/__init__.py'); z.writestr('own_mod-1.0.dist-info/METADATA','Metadata-Version: 2.1\\nName: own-mod\\nVersion: 1.0\\n'); \
             z.writestr('own_mod-1.0.dist-info/WHEEL','Wheel-Version: 1.0\\nRoot-Is-Purelib: true\\nTag: py3-none-any\\n'); \
             z.writestr('own_mod-1.0.dist-info/RECORD','')\"); \
             python3 -m pip install --user --no-index --break-system-packages ./own_mod-1.0-py3-none-any.whl >&2; \
             python3 -c 'import own_mod'; else echo 'no pip' >&2; echo 'pip works'; fi",
            Some(&agent),
        )
        .await;
        assert_eq!(seen["stdout"], "npm works\npip works\n", "{seen}");
        eprintln!("bash: {}", seen["stderr"]);
    }
}

/// With the network on, a run has this computer's name servers and still no socket under /run.
/// No server outside this computer is asked.
#[tokio::test]
async fn a_run_with_the_network_has_the_name_servers() {
    if !can_run("bash") {
        return;
    }
    let app = tempfile::tempdir().unwrap();
    for network in [true, false] {
        let agent = agent_env(app.path(), "agent-a", network).unwrap();
        let seen = report(
            app.path(),
            "bash",
            "cat /etc/resolv.conf 2>/dev/null; ls -A /run/user; ls -A /run/systemd 2>/dev/null; true",
            Some(&agent),
        )
        .await;
        let here = std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default();
        assert_eq!(seen["stdout"], if network { here } else { String::new() });
    }
}

/// The same, asking for a real page: `cargo test -- --ignored`, by hand, as it goes out.
#[tokio::test]
#[ignore = "asks a server on the internet"]
async fn a_run_with_the_network_reaches_a_server_by_name() {
    if !can_run("python") {
        return;
    }
    let app = tempfile::tempdir().unwrap();
    let agent = agent_env(app.path(), "agent-a", true).unwrap();
    let seen = report(
        app.path(),
        "python",
        "import urllib.request; print(urllib.request.urlopen('https://pypi.org/simple/pip/').status)",
        Some(&agent),
    )
    .await;
    assert_eq!(seen["stdout"], "200\n", "{seen}");
}

/// A run outside an agent's environment is the same (`run`, as a click on a snippet does).
#[tokio::test]
async fn a_snippet_runs_with_the_same_list() {
    if !can_run("bash") {
        return;
    }
    let app = tempfile::tempdir().unwrap();
    let out = run(
        &Bench::default(),
        app.path(),
        "snippets",
        &json!({ "language": "bash", "code": "pwd; ls -A /run/user" }),
    )
    .await;
    assert!(!out.is_error, "{}", out.text);
}
