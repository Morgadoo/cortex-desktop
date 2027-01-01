//! A fake Podman for the machine tests (here, in `machines::screen` and in
//! `automation/agents/machine`): it keeps containers and volumes as the real one would, answers
//! `exec` only for a running machine, and records every call. A volume has labels and, in place
//! of files, one text that `unshare cp` copies (the restore points' tests, R6.13).

use super::*;
use std::sync::Mutex;

#[derive(Clone)]
pub(crate) struct Container {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) labels: Vec<(String, String)>,
    pub(crate) state: &'static str,
    pub(crate) exit: i64,
}

/// A volume: its labels as `key=value`, and its files as one text.
#[derive(Clone, Default)]
pub(crate) struct Volume {
    pub(crate) name: String,
    pub(crate) labels: Vec<String>,
    pub(crate) files: String,
}

/// Where the fake keeps a volume's files.
pub(crate) fn mountpoint(name: &str) -> String {
    format!("/volumes/{name}/_data")
}

/// A Podman that remembers what it was asked to make.
pub(crate) struct Fake {
    pub(crate) reachable: bool,
    pub(crate) image_exists: bool,
    /// Repository tags and their optional installation labels.
    pub(crate) images: Vec<(String, Option<String>)>,
    pub(crate) containers: Mutex<Vec<Container>>,
    pub(crate) volumes: Mutex<Vec<Volume>>,
    /// Free bytes where the volumes are, and whether the filesystem shares blocks.
    pub(crate) free: Mutex<u64>,
    pub(crate) reflink: bool,
    /// Every copy fails.
    pub(crate) copy_fails: bool,
    /// Podman's calls of these verbs fail.
    pub(crate) broken: Mutex<Vec<&'static str>>,
    pub(crate) calls: Mutex<Vec<Vec<String>>>,
    /// The titles of a machine's open windows, the one in front first ("" when none is), or none
    /// when its window manager is gone.
    pub(crate) windows: Mutex<Option<Vec<&'static str>>>,
    /// The machine's end of each relay `pipe` started (R6.5): what the test reads is what
    /// reached the machine's VNC; what it writes is the machine's screen.
    pub(crate) vnc: Mutex<Vec<tokio::io::DuplexStream>>,
}

impl Fake {
    pub(crate) fn new() -> Self {
        Fake {
            reachable: true,
            image_exists: true,
            images: Vec::new(),
            containers: Mutex::new(Vec::new()),
            volumes: Mutex::new(Vec::new()),
            free: Mutex::new(100 << 30),
            reflink: true,
            copy_fails: false,
            broken: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
            windows: Mutex::new(Some(vec!["Search - Chromium"])),
            vnc: Mutex::new(Vec::new()),
        }
    }

    /// What a command inside a running machine prints, as in the real image (31/12/2026).
    fn inside(&self, command: &str) -> Result<String, ChatError> {
        let windows = self.windows.lock().unwrap().clone();
        let failed = || ChatError::Internal("X Error of failed request".into());
        let open = windows.clone().unwrap_or_default();
        match command {
            "xdotool getactivewindow getwindowname" => {
                let front = open.first().filter(|title| !title.is_empty());
                front.map(|t| format!("{t}\n")).ok_or_else(failed)
            }
            "wmctrl -m" => windows.map(|_| "Name: Openbox\n".into()).ok_or_else(failed),
            "wmctrl -l" => {
                let line = |t: &&str| format!("0x0040000c  0 host {t}\n");
                Ok(open.iter().map(line).collect())
            }
            _ => Ok(String::new()),
        }
    }

    pub(crate) fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }

    /// The calls whose first word is `verb`.
    pub(crate) fn calls_to(&self, verb: &str) -> Vec<Vec<String>> {
        self.calls().into_iter().filter(|c| c[0] == verb).collect()
    }

    pub(crate) fn container(&self, name: &str) -> Option<Container> {
        self.containers
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.name == name)
            .cloned()
    }

    /// The files of the volume `name`, if it exists.
    pub(crate) fn files(&self, name: &str) -> Option<String> {
        let volumes = self.volumes.lock().unwrap();
        volumes
            .iter()
            .find(|v| v.name == name)
            .map(|v| v.files.clone())
    }

    /// Writes the files of the volume `name`, as the machine would.
    pub(crate) fn write(&self, name: &str, files: &str) {
        let mut volumes = self.volumes.lock().unwrap();
        let volume = volumes.iter_mut().find(|v| v.name == name);
        volume.expect("the volume exists").files = files.into();
    }

    /// `podman unshare …`: the size and free space of a volume's folder, and the copy of one
    /// volume's files into another.
    fn unshare(&self, a: &[String]) -> Result<String, ChatError> {
        let mut volumes = self.volumes.lock().unwrap();
        let at = |volumes: &[Volume], path: &str| {
            let path = path.trim_end_matches(['/', '.']);
            volumes.iter().position(|v| mountpoint(&v.name) == path)
        };
        let missing = || ChatError::Internal("no such file or directory".into());
        match a[1].as_str() {
            "du" => {
                let i = at(&volumes, &a[4]).ok_or_else(missing)?;
                Ok(format!("{}\t{}\n", volumes[i].files.len(), a[4]))
            }
            "stat" => Ok(format!("{} 4096\n", *self.free.lock().unwrap() / 4096)),
            "cp" => {
                if self.copy_fails || (a[3] == "--reflink=always" && !self.reflink) {
                    return Err(ChatError::Internal("cp: Operation not supported".into()));
                }
                let from = at(&volumes, &a[5]).ok_or_else(missing)?;
                let to = at(&volumes, &a[6]).ok_or_else(missing)?;
                volumes[to].files = volumes[from].files.clone();
                Ok(String::new())
            }
            other => Err(ChatError::Internal(format!("unexpected unshare {other}"))),
        }
    }

    /// A container someone else made, without the app's label.
    pub(crate) fn foreign(&self, name: &str) {
        self.containers.lock().unwrap().push(Container {
            id: format!("id-{name}"),
            name: name.into(),
            labels: Vec::new(),
            state: "running",
            exit: 0,
        });
    }

    fn ps_json(&self, filter: &str) -> String {
        let label = filter.strip_prefix("label=").unwrap();
        let (key, value) = label.split_once('=').unwrap();
        let rows: Vec<serde_json::Value> = self
            .containers
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.labels.iter().any(|(k, v)| k == key && v == value))
            .map(|c| {
                let labels: serde_json::Map<String, serde_json::Value> = c
                    .labels
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone().into()))
                    .collect();
                serde_json::json!({
                    "Id": c.id, "Names": [c.name], "State": c.state,
                    "ExitCode": c.exit, "Labels": labels,
                })
            })
            .collect();
        serde_json::to_string(&rows).unwrap()
    }
}

fn find<'a>(containers: &'a mut [Container], key: &str) -> Option<&'a mut Container> {
    containers.iter_mut().find(|c| c.id == key || c.name == key)
}

#[async_trait::async_trait]
impl Runner for Fake {
    fn reachable(&self) -> bool {
        self.reachable
    }

    async fn succeeds(&self, args: &[OsString]) -> bool {
        let a: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        self.calls.lock().unwrap().push(a.clone());
        match (a[0].as_str(), a[1].as_str()) {
            ("image", "exists") => self.image_exists,
            ("container", "exists") => self.container(&a[2]).is_some(),
            ("pause" | "unpause", id) => {
                let mut containers = self.containers.lock().unwrap();
                let (from, to) = if a[0] == "pause" {
                    ("running", "paused")
                } else {
                    ("paused", "running")
                };
                match find(&mut containers, id) {
                    Some(c) if c.state == from => {
                        c.state = to;
                        true
                    }
                    _ => false,
                }
            }
            ("volume", "rm") => {
                let mut volumes = self.volumes.lock().unwrap();
                volumes.retain(|v| Some(&v.name) != a.last());
                true
            }
            _ => true,
        }
    }

    async fn output(&self, args: &[OsString]) -> Result<String, ChatError> {
        let a: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        self.calls.lock().unwrap().push(a.clone());
        let last = a.last().cloned().unwrap_or_default();
        if self.broken.lock().unwrap().iter().any(|verb| a[0] == *verb) {
            return Err(ChatError::Internal("podman gave no answer".into()));
        }
        let mut containers = self.containers.lock().unwrap();
        match a[0].as_str() {
            "ps" => {
                drop(containers);
                Ok(self.ps_json(&a[3]))
            }
            "create" => {
                let flag = |name: &str| a.iter().position(|x| x == name).map(|i| a[i + 1].clone());
                let labels = a
                    .windows(2)
                    .filter(|w| w[0] == "--label")
                    .map(|w| {
                        let (k, v) = w[1].split_once('=').unwrap();
                        (k.to_string(), v.to_string())
                    })
                    .collect();
                let id = format!("id{}", containers.len() + 1);
                containers.push(Container {
                    id: id.clone(),
                    name: flag("--name").unwrap(),
                    labels,
                    state: "created",
                    exit: 0,
                });
                Ok(format!("{id}\n"))
            }
            "start" => {
                find(&mut containers, &last)
                    .ok_or(ChatError::Internal("no such container".into()))?
                    .state = "running";
                Ok(last)
            }
            "stop" => {
                let c = find(&mut containers, &last)
                    .ok_or(ChatError::Internal("no such container".into()))?;
                // Podman refuses to stop a frozen container (measured on 6.2).
                if c.state == "paused" {
                    return Err(ChatError::Internal("container state improper".into()));
                }
                c.state = "exited";
                c.exit = 139;
                Ok(last)
            }
            "rm" => {
                containers.retain(|c| c.id != last && c.name != last);
                Ok(last)
            }
            "unshare" => {
                drop(containers);
                self.unshare(&a)
            }
            "volume" => {
                let mut volumes = self.volumes.lock().unwrap();
                let flag = |name: &str| a.iter().position(|x| x == name).map(|i| a[i + 1].clone());
                match a[1].as_str() {
                    "create" => {
                        if !volumes.iter().any(|v| v.name == last) {
                            let labels = a.windows(2).filter(|w| w[0] == "--label");
                            volumes.push(Volume {
                                name: last.clone(),
                                labels: labels.map(|w| w[1].clone()).collect(),
                                files: String::new(),
                            });
                        } else if !a.iter().any(|x| x == "--ignore") {
                            return Err(ChatError::Internal("volume already exists".into()));
                        }
                        Ok(last)
                    }
                    "ls" => {
                        let filter = flag("--filter").unwrap();
                        let label = filter.strip_prefix("label=").unwrap();
                        let mine = volumes
                            .iter()
                            .filter(|v| v.labels.iter().any(|l| l == label));
                        if flag("--format").as_deref() != Some("json") {
                            return Ok(mine.map(|v| format!("{}\n", v.name)).collect());
                        }
                        let rows: Vec<serde_json::Value> = mine
                            .map(|v| {
                                let labels: serde_json::Map<String, serde_json::Value> = v
                                    .labels
                                    .iter()
                                    .filter_map(|l| l.split_once('='))
                                    .map(|(k, v)| (k.to_string(), v.into()))
                                    .collect();
                                serde_json::json!({
                                    "Name": v.name, "Mountpoint": mountpoint(&v.name),
                                    "CreatedAt": "2026-12-18T10:00:00Z", "Labels": labels,
                                })
                            })
                            .collect();
                        Ok(serde_json::to_string(&rows).unwrap())
                    }
                    "inspect" => match volumes.iter().find(|v| v.name == last) {
                        Some(v) => Ok(format!("{}\n", mountpoint(&v.name))),
                        None => Err(ChatError::Internal("no such volume".into())),
                    },
                    "rm" => {
                        let before = volumes.len();
                        volumes.retain(|v| v.name != last);
                        if volumes.len() == before && !a.iter().any(|x| x == "--force") {
                            return Err(ChatError::Internal("no such volume".into()));
                        }
                        Ok(last)
                    }
                    _ => Err(ChatError::Internal("unknown volume command".into())),
                }
            }
            "image" => {
                let owner = a.iter().find_map(|arg| arg.strip_prefix("label="));
                Ok(self
                    .images
                    .iter()
                    .filter(|(_, label)| owner.is_none() || label.as_deref() == owner)
                    .map(|(tag, _)| tag.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
            // Inside a machine (R6.4): only a running one answers; the window's title for the
            // per-app rules, nothing for xdotool's actions.
            "exec" => match find(&mut containers, &a[1]) {
                Some(c) if c.state == "running" => self.inside(&a[2..].join(" ")),
                _ => Err(ChatError::Internal("container state improper".into())),
            },
            other => Err(ChatError::Internal(format!("unexpected podman {other}"))),
        }
    }

    /// A screenshot of a running machine is a small PNG; everything else is [`output`].
    async fn bytes(&self, args: &[OsString]) -> Result<Vec<u8>, ChatError> {
        let text = self.output(args).await?;
        if !args.iter().any(|a| a == "import") {
            return Ok(text.into_bytes());
        }
        let mut png = Vec::new();
        ::image::DynamicImage::ImageRgb8(::image::RgbImage::new(1280, 800))
            .write_to(
                &mut std::io::Cursor::new(&mut png),
                ::image::ImageFormat::Png,
            )
            .map_err(ChatError::internal)?;
        Ok(png)
    }

    async fn stream(
        &self,
        args: &[OsString],
        line: &mut (dyn for<'l> FnMut(&'l str) + Send),
    ) -> bool {
        self.calls
            .lock()
            .unwrap()
            .push(args.iter().map(|a| a.to_string_lossy().into()).collect());
        line("STEP 1/1: FROM fedora");
        true
    }

    /// An exec on a running machine, with in-memory pipes in place of the process.
    async fn pipe(&self, args: &[OsString]) -> Result<image::Piped, ChatError> {
        let a: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        self.calls.lock().unwrap().push(a.clone());
        let running = self
            .containers
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.id == a[2] && c.state == "running");
        if a[0] != "exec" || !running {
            return Err(ChatError::Internal("container state improper".into()));
        }
        let (ours, theirs) = tokio::io::duplex(1 << 16);
        self.vnc.lock().unwrap().push(theirs);
        let (output, input) = tokio::io::split(ours);
        Ok(image::Piped {
            input: Box::new(input),
            output: Box::new(output),
            child: None,
        })
    }
}
