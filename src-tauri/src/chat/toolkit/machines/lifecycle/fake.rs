//! A fake Podman for the machine tests (here, in `machines::screen` and in
//! `automation/agents/machine`): it keeps containers and volumes as the real one would, answers
//! `exec` only for a running machine, and records every call.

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

/// A Podman that remembers what it was asked to make.
pub(crate) struct Fake {
    pub(crate) reachable: bool,
    pub(crate) image_exists: bool,
    pub(crate) containers: Mutex<Vec<Container>>,
    pub(crate) volumes: Mutex<Vec<(String, String)>>,
    pub(crate) calls: Mutex<Vec<Vec<String>>>,
    /// The machine's end of each relay `pipe` started (R6.5): what the test reads is what
    /// reached the machine's VNC; what it writes is the machine's screen.
    pub(crate) vnc: Mutex<Vec<tokio::io::DuplexStream>>,
}

impl Fake {
    pub(crate) fn new() -> Self {
        Fake {
            reachable: true,
            image_exists: true,
            containers: Mutex::new(Vec::new()),
            volumes: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
            vnc: Mutex::new(Vec::new()),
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

    fn ps_json(&self) -> String {
        let rows: Vec<serde_json::Value> = self
            .containers
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.labels.iter().any(|(k, _)| k == AGENT_LABEL))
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
            _ => true,
        }
    }

    async fn output(&self, args: &[OsString]) -> Result<String, ChatError> {
        let a: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
        self.calls.lock().unwrap().push(a.clone());
        let last = a.last().cloned().unwrap_or_default();
        let mut containers = self.containers.lock().unwrap();
        match a[0].as_str() {
            "ps" => {
                drop(containers);
                Ok(self.ps_json())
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
                c.state = "exited";
                c.exit = 139;
                Ok(last)
            }
            "rm" => {
                containers.retain(|c| c.id != last && c.name != last);
                Ok(last)
            }
            "volume" => {
                let mut volumes = self.volumes.lock().unwrap();
                match a[1].as_str() {
                    "create" => {
                        if !volumes.iter().any(|(n, _)| *n == last) {
                            let label =
                                a[a.iter().position(|x| x == "--label").unwrap() + 1].clone();
                            volumes.push((last.clone(), label));
                        }
                        Ok(last)
                    }
                    "ls" => {
                        let filter = a[a.iter().position(|x| x == "--filter").unwrap() + 1].clone();
                        let label = filter.strip_prefix("label=").unwrap();
                        Ok(volumes
                            .iter()
                            .filter(|(_, l)| l == label)
                            .map(|(n, _)| format!("{n}\n"))
                            .collect())
                    }
                    "rm" => {
                        volumes.retain(|(n, _)| *n != last);
                        Ok(last)
                    }
                    _ => Err(ChatError::Internal("unknown volume command".into())),
                }
            }
            "image" => Ok(String::new()),
            // Inside a machine (R6.4): only a running one answers; the window's title for the
            // per-app rules, nothing for xdotool's actions.
            "exec" => match find(&mut containers, &a[1]) {
                Some(c) if c.state == "running" => Ok(if a.iter().any(|x| x == "getwindowname") {
                    "Search - Chromium\n".into()
                } else {
                    String::new()
                }),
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
