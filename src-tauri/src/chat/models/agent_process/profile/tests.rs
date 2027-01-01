use super::*;

#[test]
fn only_known_pairs_and_managed_loopback_are_accepted() {
    assert!(compatible("agentcli/claude-code").contains(&Choice::Local));
    assert!(!compatible("acp/claude-code").contains(&Choice::Local));
    assert!(!compatible("acp/gemini").contains(&Choice::Anthropic));
    assert!(compatible("acp/custom").is_empty());
    assert!(compatible("gemini").is_empty());
    assert!(serde_json::from_str::<Change>(
        r#"{"reference":"acp/gemini","choice":"gemini","env":{}}"#
    )
    .is_err());
    assert!(
        serde_json::from_str::<Change>(r#"{"reference":"acp/gemini","choice":"unknown"}"#).is_err()
    );
    for request in [
        r#"{"reference":"acp/gemini","choice":"gemini"}"#,
        r#"{"action":"prepare","reference":"acp/gemini","choice":"gemini","env":{}}"#,
        r#"{"action":"prepare","reference":"acp/gemini","choice":"unknown"}"#,
        r#"{"action":"confirm","selection":"00000000-0000-0000-0000-000000000000","choice":"gemini"}"#,
    ] {
        assert!(serde_json::from_str::<Change>(request).is_err());
    }
    assert_eq!(
        origin("http://127.0.0.1:8080/v1").as_deref(),
        Some("http://127.0.0.1:8080")
    );
    for url in [
        "http://127.0.0.1:0/v1",
        "http://127.0.0.1:+80/v1",
        "https://example.invalid/v1",
        "http://127.0.0.1:80@other/v1",
        "http://127.0.0.1:80/v1/other",
    ] {
        assert!(origin(url).is_none());
    }
    for value in [None, Some(""), Some(" "), Some("a\nb"), Some("a\0b")] {
        assert!(credential(value.map(str::to_owned)).is_err());
    }
}

#[test]
fn staged_task_and_parent_variables_are_removed_before_launch() {
    let mut command = Command::new("unused");
    for name in [
        "CORTEX_PORT",
        "API_KEY",
        "CLOUD_TOKEN",
        "TASK_ONLY",
        "NODE_OPTIONS",
        "CODEX_API_KEY",
    ] {
        command.env(name, "fixture");
    }
    super::super::clean_environment(&mut command);
    for (name, _) in command.as_std().get_envs() {
        let name = name.to_str().unwrap();
        assert!(
            name.eq_ignore_ascii_case("PATH")
                || super::super::OS_ENV
                    .iter()
                    .any(|allowed| name.eq_ignore_ascii_case(allowed))
        );
    }
}

#[test]
fn no_cloud_access_in_private_mode_or_for_a_custom_endpoint() {
    let mut file = providers::ProvidersFile::default();
    let vendor = "gcp.gemini";
    file.providers.entry(vendor.into()).or_default().enabled = true;
    assert!(!enabled(&file, vendor));
    file.providers.get_mut(vendor).unwrap().has_key = true;
    assert!(enabled(&file, vendor));
    file.profiles.private = true;
    assert!(!enabled(&file, vendor));
    file.profiles.private = false;
    file.providers.get_mut(vendor).unwrap().base_url = Some("https://example.invalid".into());
    assert!(!enabled(&file, vendor));
}

#[test]
fn local_chat_uses_only_the_loopback_origin_model_and_temporary_token() {
    let mut cmd = Command::new("unused");
    cmd.env("ANTHROPIC_API_KEY", "unrelated");
    super::super::clean_environment(&mut cmd);
    let base = origin("http://127.0.0.1:8123/v1").unwrap();
    let token = "temporary-fixture";
    local_environment(&mut cmd, "test-model", &base, token);
    let env = cmd
        .as_std()
        .get_envs()
        .filter_map(|(name, value)| Some((name.to_str()?, value?.to_str()?)))
        .collect::<BTreeMap<_, _>>();
    assert!(!env.contains_key("ANTHROPIC_API_KEY"));
    assert!(env["ANTHROPIC_MODEL"] == "test-model");
    assert!(env["ANTHROPIC_BASE_URL"] == "http://127.0.0.1:8123");
    assert!(env["ANTHROPIC_AUTH_TOKEN"] == token);
    assert!(cmd.as_std().get_args().next().is_none());
}

#[cfg(unix)]
mod children {
    use super::*;
    use crate::chat::agent_process::{fakes, Prompt, RunSpec};
    use crate::tools::registry::ApprovalDecision;
    use tokio::sync::watch;

    const CLI: &str = "agentcli/gemini";
    const ACP: &str = "acp/gemini";
    const SYNTHETIC: &str = "fixture-provider-value";
    const CHILD: &str = "CORTEX_AGENT_PROFILE_TEST";
    const STRUCTURED: &str = r#"
import json, os, sys
codex = 'exec' in sys.argv
key = os.environ.get('CODEX_API_KEY' if codex else 'ANTHROPIC_API_KEY')
if key != 'fixture-provider-value' or 'GEMINI_API_KEY' in os.environ or 'TASK_ONLY' in os.environ: sys.exit(12)
if any(key in arg for arg in sys.argv): sys.exit(13)
with open('structured-launches', 'a') as log:
    log.write('resume\n' if '--resume' in sys.argv else 'fresh\n')
if '--resume' in sys.argv:
    print('raw diagnostic')
    print(json.dumps({'type':'result', 'is_error':True, 'result':key}))
    sys.exit(14)
def emit(text):
    if codex: print(json.dumps({'type':'item.completed','item':{'type':'agent_message','text':text}}))
    else: print(json.dumps({'type':'assistant','message':{'content':[{'type':'text','text':text}]}}))
if 'split' in sys.argv:
    emit(key[:5]); emit(key[5:])
elif 'prefix' in sys.argv:
    emit(key[:5]); emit('safe')
elif 'session' in sys.argv:
    print(json.dumps({'type':'thread.started','thread_id':key} if codex else {'type':'system','session_id':key}))
    emit('ok')
elif 'result-only' in sys.argv:
    print(json.dumps({'type':'result','result':key}))
else: print(json.dumps({'type':'result','result':'retried'}))
"#;
    const SCRIPT: &str = r#"
import json, os, sys
def check(ok):
    if not ok: sys.exit(12)
check(os.environ.get('HOME') == os.getcwd())
check(os.environ.get('PATH') == os.getcwd())
check(not set(os.environ).intersection(['CORTEX_AGENT_PROFILE_TEST','CORTEX_ENV_DIR','PORT','OTHER_DATA','OPENAI_API_KEY','ANTHROPIC_API_KEY','NODE_OPTIONS','HTTP_PROXY','TASK_ONLY']))
key = os.environ.get('GEMINI_API_KEY')
check(key in (None, 'fixture-provider-value'))
check(not key or all(key not in arg for arg in sys.argv))
open('launched', 'a').close()
answer = 'assigned' if key else 'login'
if '--acp' not in sys.argv:
    if 'failure' in sys.argv:
        print('raw diagnostic')
        sys.stderr.write(key)
        sys.exit(13)
    if 'folders' in sys.argv:
        print(json.dumps([os.environ.get(n) for n in ('CLAUDE_CONFIG_DIR', 'CODEX_HOME', 'SSH_AUTH_SOCK', 'HTTP_PROXY')]))
        sys.exit(0)
    if 'signed-out' in sys.argv:
        sys.exit(41)
    if 'echo' in sys.argv:
        print(key)
        sys.exit(0)
    print(answer)
    sys.exit(0)
def send(obj): print(json.dumps(obj), flush=True)
for line in sys.stdin:
    m = json.loads(line)
    if m['method'] == 'initialize': result = {'agentCapabilities': {}, 'authMethods':[{'id':'other','name':'Other'}]}
    elif m['method'] == 'session/new': result = {'sessionId':'s'}
    elif m['method'] == 'session/prompt':
        prompt = m['params']['prompt'][0]['text']
        if prompt == 'auth':
            send({'id':m['id'], 'error':{'code':-32000,'message':'sign in'}})
            continue
        chunks = [key[:5], key[5:]] if prompt == 'split' else [answer]
        for chunk in chunks:
            send({'method':'session/update','params':{'update':{'sessionUpdate':'agent_message_chunk','content':{'type':'text','text':chunk}}}})
        result = {'stopReason':'end_turn'}
    send({'id':m['id'], 'result':result})
"#;

    fn prepare(
        state: &ChatState,
        dir: &Path,
        reference: &str,
        choice: Choice,
    ) -> Result<uuid::Uuid, ChatError> {
        let preview = settings(
            state,
            dir,
            Some(Change::Prepare {
                reference: reference.into(),
                choice,
            }),
        )?;
        let Reply::Preview {
            selection,
            reference: agent,
            name,
            choice: offered,
            path,
            model,
        } = preview
        else {
            panic!("expected a preview")
        };
        assert_eq!(agent, reference);
        assert_eq!(name, shown_name(reference));
        assert!(offered == choice);
        assert_eq!(
            path,
            known_program(dir, reference)
                .unwrap()
                .canonicalize()
                .unwrap()
        );
        assert!(model.is_none());
        Ok(selection)
    }

    fn select(
        state: &ChatState,
        dir: &Path,
        reference: &str,
        choice: Choice,
    ) -> Result<Reply, ChatError> {
        let change = if choice == Choice::Login {
            Change::Revoke {
                reference: reference.into(),
            }
        } else {
            Change::Confirm {
                selection: prepare(state, dir, reference, choice)?,
            }
        };
        settings(state, dir, Some(change))
    }

    async fn stale_selections(state: &ChatState, dir: &Path, program: &Path) {
        let preview = || prepare(state, dir, CLI, Choice::Gemini).unwrap();
        let confirm = |selection| settings(state, dir, Some(Change::Confirm { selection }));
        let previous = preview();
        let selection = preview();
        assert!(confirm(previous).is_err());
        settings(state, dir, Some(Change::Cancel { selection })).unwrap();
        assert!(confirm(selection).is_err());
        let selection = preview();
        drop(editing_provider(state, "gcp.gemini").await.unwrap());
        assert!(confirm(selection).is_err());
        let selection = preview();
        let original = std::fs::read(program).unwrap();
        std::fs::write(program, "changed in place").unwrap();
        assert!(confirm(selection).is_err());
        std::fs::write(program, &original).unwrap();
        assert!(confirm(selection).is_err());
        let selection = preview();
        let other = dir.join("other");
        std::fs::rename(program, &other).unwrap();
        std::os::unix::fs::symlink(&other, program).unwrap();
        assert!(confirm(selection).is_err());
        std::fs::remove_file(program).unwrap();
        std::fs::rename(other, program).unwrap();
        let selection = preview();
        confirm(selection).unwrap();
        select(state, dir, CLI, Choice::Login).unwrap();
        assert!(confirm(selection).is_err());
        assert!(lookup(state, dir, CLI, program).await.is_none());
    }

    async fn registry_override(state: &ChatState, dir: &Path, program: &Path) {
        let selection = prepare(state, dir, ACP, Choice::Gemini).unwrap();
        // Even a registry entry with the very same id, executable and arguments
        // does not inherit PATH discovery's eligibility.
        let mut registry = acp::find(dir, ACP).unwrap();
        registry.detected = false;
        registry.name = "Registry fixture".into();
        acp::save(dir, &[registry]).unwrap();
        assert!(!acp::find(dir, ACP).unwrap().detected);
        assert!(known_program(dir, ACP).is_none());
        assert!(settings(state, dir, Some(Change::Confirm { selection })).is_err());
        assert!(prepare(state, dir, ACP, Choice::Gemini).is_err());
        let Reply::Rows(rows) = settings(state, dir, None).unwrap() else {
            panic!("expected rows")
        };
        assert!(!rows.iter().any(|r| r.reference == ACP));
        assert!(lookup(state, dir, ACP, program).await.is_none());
        acp::save(dir, &[]).unwrap();
        select(state, dir, ACP, Choice::Gemini).unwrap();
        let access = lookup(state, dir, ACP, program).await.unwrap();
        let mut registry = acp::find(dir, ACP).unwrap();
        registry.detected = false;
        acp::save(dir, &[registry]).unwrap();
        assert!(resolve_with(state, dir, ACP, program, true, |_| async {
            panic!("a registry entry reached the key store")
        })
        .await
        .is_err());
        assert!(run(program, ACP, Some(&access), "ok").await.is_err());
        select(state, dir, ACP, Choice::Login).unwrap();
        acp::save(dir, &[]).unwrap();
    }

    async fn provider_starts_fresh(state: &ChatState, dir: &Path) {
        let reference = "agentcli/claude-code";
        let program = dir.join("claude");
        assert!(select(state, dir, reference, Choice::Local).is_err());
        select(state, dir, reference, Choice::Anthropic).unwrap();
        let access = resolve_with(state, dir, reference, &program, true, |vendor| async move {
            assert_eq!(vendor, "anthropic");
            Ok(Some(SYNTHETIC.into()))
        })
        .await
        .unwrap()
        .unwrap();
        let cli = agent_cli::find(reference).unwrap();
        let prompt = Prompt {
            latest: "latest".into(),
            full: "full".into(),
        };
        let spec = RunSpec {
            access: Some(&access),
            pass: &crate::chat::agent_process::fakes::open(),
            program: &program,
            cwd: dir,
            args: &[],
            prompt: &prompt,
            resume: Some("lost"),
        };
        let (_tx, rx) = watch::channel(false);
        let mut output = String::new();
        let result = agent_cli::drive(cli, spec, |s| output.push_str(&s), rx)
            .await
            .unwrap();
        assert!(result.resume == crate::chat::agent_process::Resume::Failed);
        assert_eq!(
            std::fs::read_to_string(dir.join("structured-launches")).unwrap(),
            "fresh\n"
        );
        assert!(output == "retried");
        assert!(access
            .verified_program(
                &program,
                &crate::chat::agent_process::Driver::Cli(cli),
                &[SYNTHETIC.into()]
            )
            .await
            .is_err());
    }

    async fn structured_output(state: &ChatState, dir: &Path) {
        for (reference, choice) in [
            ("agentcli/claude-code", Choice::Anthropic),
            ("agentcli/codex", Choice::Openai),
        ] {
            let cli = agent_cli::find(reference).unwrap();
            let program = dir.join(cli.program);
            select(state, dir, reference, choice).unwrap();
            let access = resolve_with(state, dir, reference, &program, true, |_| async {
                Ok(Some(SYNTHETIC.into()))
            })
            .await
            .unwrap()
            .unwrap();
            for input in ["prefix", "split", "session", "result-only"] {
                if choice == Choice::Openai && input == "result-only" {
                    continue;
                }
                let prompt = Prompt {
                    latest: input.into(),
                    full: input.into(),
                };
                let spec = RunSpec {
                    access: Some(&access),
                    pass: &crate::chat::agent_process::fakes::open(),
                    program: &program,
                    cwd: dir,
                    args: &[],
                    prompt: &prompt,
                    resume: None,
                };
                let mut output = String::new();
                let (_tx, rx) = watch::channel(false);
                let result = agent_cli::drive(cli, spec, |s| output.push_str(&s), rx).await;
                if input == "prefix" {
                    assert!(result.unwrap().session.is_none());
                    assert_eq!(output, "fixtu\n\nsafe");
                } else {
                    assert!(result.is_err());
                    assert!(!output.contains(&SYNTHETIC[..5]));
                }
            }
        }
    }

    async fn cancelled_and_replaced(state: &ChatState, dir: &Path, program: &Path) {
        select(state, dir, ACP, Choice::Gemini).unwrap();
        let access = lookup(state, dir, ACP, program).await.unwrap();
        let prompt = Prompt {
            latest: "ok".into(),
            full: "ok".into(),
        };
        let args = ["--acp".to_owned()];
        let spec = RunSpec {
            access: Some(&access),
            pass: &crate::chat::agent_process::fakes::open(),
            program,
            cwd: dir,
            args: &args,
            prompt: &prompt,
            resume: None,
        };
        let (_tx, rx) = watch::channel(true);
        assert!(acp::drive(
            spec,
            |_| panic!("cancelled"),
            |_| async { ApprovalDecision::Deny },
            |_| async { None },
            rx
        )
        .await
        .is_err());
        assert!(!dir.join("launched").exists());
        let stale = resolve_with(state, dir, ACP, program, true, |_| async {
            select(state, dir, ACP, Choice::Login).unwrap();
            select(state, dir, ACP, Choice::Gemini).unwrap();
            Ok(Some(SYNTHETIC.into()))
        })
        .await
        .unwrap()
        .unwrap();
        assert!(run(program, ACP, Some(&stale), "ok").await.is_err());
        assert!(!dir.join("launched").exists());
        select(state, dir, ACP, Choice::Login).unwrap();
    }

    async fn lookup(
        state: &ChatState,
        dir: &Path,
        reference: &str,
        program: &Path,
    ) -> Option<Access> {
        resolve_with(state, dir, reference, program, true, |vendor| async move {
            assert_eq!(vendor, "gcp.gemini");
            Ok(Some(SYNTHETIC.into()))
        })
        .await
        .unwrap()
    }

    async fn run(
        program: &Path,
        reference: &str,
        access: Option<&Access>,
        input: &str,
    ) -> Result<String, ChatError> {
        let prompt = Prompt {
            latest: input.into(),
            full: input.into(),
        };
        let args = ["--acp".to_string()];
        let spec = RunSpec {
            access,
            pass: &crate::chat::agent_process::fakes::open(),
            program,
            cwd: program.parent().unwrap(),
            prompt: &prompt,
            args: &args,
            resume: None,
        };
        let (_tx, rx) = watch::channel(false);
        let mut output = String::new();
        let result = if reference == CLI {
            agent_cli::drive(
                agent_cli::find(CLI).unwrap(),
                spec,
                |s| output.push_str(&s),
                rx,
            )
            .await
        } else {
            acp::drive(
                spec,
                |event| {
                    if let acp::Event::Text(s) = event {
                        output.push_str(&s);
                    }
                },
                |_| async { ApprovalDecision::Deny },
                |_| async { panic!("a grant cannot switch to interactive sign-in") },
                rx,
            )
            .await
        };
        assert!(!output.contains(SYNTHETIC));
        assert!(!output.contains("raw diagnostic"));
        if let Err(e) = &result {
            assert!(!e.to_string().contains(SYNTHETIC));
            // A refused key is not a missing sign-in, whatever the agent says.
            let hint = crate::chat::agent_process::signed_out_of("Gemini", e);
            assert!(access.is_none() || hint.is_none());
        }
        result.map(|_| output.trim().to_owned())
    }

    /// A grant only checked the default folders, so it never gets the person's own ones.
    async fn agent_folders(state: &ChatState, dir: &Path, program: &Path) {
        async fn folders(program: &Path, access: Option<&Access>) -> Vec<Option<String>> {
            let shown = run(program, CLI, access, "folders").await.unwrap();
            serde_json::from_str(&shown).unwrap()
        }
        // The SSH agent's socket and the proxy never pass.
        let moved = |name| Some(dir.join(name).to_string_lossy().into_owned());
        assert!(
            folders(program, None).await == [moved("my-claude"), moved("my-codex"), None, None]
        );
        select(state, dir, CLI, Choice::Gemini).unwrap();
        let access = lookup(state, dir, CLI, program).await.unwrap();
        assert!(folders(program, Some(&access)).await == [None, None, None, None]);
        select(state, dir, CLI, Choice::Login).unwrap();
    }

    // A separate parent process supplies hostile environment values without changing
    // global variables in the concurrent test runner. It sees only a synthetic home.
    #[tokio::test]
    async fn isolated_agent_provider_children() {
        if std::env::var_os(CHILD).is_none() {
            let Some(python) = fakes::python() else {
                return;
            };
            let temp = tempfile::tempdir().unwrap();
            let home = temp.path().canonicalize().unwrap();
            fakes::script(&home, "gemini", &python, SCRIPT);
            fakes::script(&home, "claude", &python, STRUCTURED);
            fakes::script(&home, "codex", &python, STRUCTURED);
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child
                .arg("isolated_agent_provider_children")
                .env_clear()
                .current_dir(&home)
                .env(CHILD, &home)
                .env("HOME", &home)
                .env(
                    "PATH",
                    std::env::join_paths([Path::new("."), &home]).unwrap(),
                );
            for name in [
                "CORTEX_ENV_DIR",
                "PORT",
                "OTHER_DATA",
                "OPENAI_API_KEY",
                "GEMINI_API_KEY",
                "ANTHROPIC_API_KEY",
                "NODE_OPTIONS",
                "HTTP_PROXY",
                "SSH_AUTH_SOCK",
                "TASK_ONLY",
            ] {
                child.env(name, "parent-fixture");
            }
            child
                .env("CLAUDE_CONFIG_DIR", home.join("my-claude"))
                .env("CODEX_HOME", home.join("my-codex"));
            let out = child.output().unwrap();
            // Report only the source position, never a child's environment or output.
            let stdout = String::from_utf8_lossy(&out.stdout);
            let line = stdout
                .split("panicked at ")
                .nth(1)
                .and_then(|at| at.split(':').nth(1))
                .and_then(|n| n.parse::<u32>().ok());
            assert!(
                out.status.success(),
                "isolated test failed at line {line:?}"
            );
            assert!(home.join("verified").is_file());
            return;
        }
        let dir = PathBuf::from(std::env::var_os(CHILD).unwrap());
        assert!(
            std::env::current_dir().unwrap() == dir
                && std::env::var_os("HOME").as_deref() == Some(dir.as_os_str())
        );
        let program = dir.join("gemini");
        assert!(std::fs::read_to_string(&program).unwrap().ends_with(SCRIPT));
        let state = ChatState::default();
        let mut file = providers::ProvidersFile::default();
        for vendor in ["gcp.gemini", "anthropic", "openai"] {
            let provider = file.providers.entry(vendor.into()).or_default();
            provider.enabled = true;
            provider.has_key = true;
        }
        providers::save(&dir, &file).unwrap();
        cancelled_and_replaced(&state, &dir, &program).await;
        agent_folders(&state, &dir, &program).await;
        stale_selections(&state, &dir, &program).await;
        registry_override(&state, &dir, &program).await;
        provider_starts_fresh(&state, &dir).await;
        // A live grant cannot be overwritten. Revoke before the next selection.
        select(&state, &dir, "agentcli/claude-code", Choice::Login).unwrap();
        structured_output(&state, &dir).await;
        assert!(select(&state, &dir, CLI, Choice::Anthropic).is_err());
        for reference in [CLI, ACP] {
            let access = lookup(&state, &dir, reference, &program).await;
            assert!(access.is_none());
            assert_eq!(run(&program, reference, None, "ok").await.unwrap(), "login");
            let rows = select(&state, &dir, reference, Choice::Gemini).unwrap();
            assert!(!serde_json::to_string(&rows).unwrap().contains(SYNTHETIC));
            assert!(
                resolve_with(&state, &dir, reference, &program, false, |_| async {
                    panic!("unattended turn reached the key store")
                })
                .await
                .is_err()
            );
            assert!(
                resolve_with(&state, &dir, reference, &program, true, |_| async {
                    Ok(None)
                })
                .await
                .is_err()
            );
            let access = lookup(&state, &dir, reference, &program).await.unwrap();
            assert_eq!(
                run(&program, reference, Some(&access), "ok").await.unwrap(),
                "assigned"
            );
            let other = if reference == CLI { ACP } else { CLI };
            assert!(lookup(&state, &dir, other, &program).await.is_none());
            assert!(run(&program, other, Some(&access), "ok").await.is_err());
            assert!(lookup(&ChatState::default(), &dir, reference, &program)
                .await
                .is_none());
            let failing = if reference == CLI { "failure" } else { "split" };
            assert!(run(&program, reference, Some(&access), failing)
                .await
                .is_err());
            if reference == CLI {
                assert!(run(&program, CLI, Some(&access), "signed-out")
                    .await
                    .is_err());
            }
            let rejected = if reference == CLI { "echo" } else { "auth" };
            assert!(run(&program, reference, Some(&access), rejected)
                .await
                .is_err());
            file.profiles.private = true;
            providers::save(&dir, &file).unwrap();
            assert!(run(&program, reference, Some(&access), "ok").await.is_err());
            file.profiles.private = false;
            providers::save(&dir, &file).unwrap();
            select(&state, &dir, reference, Choice::Login).unwrap();
            assert!(run(&program, reference, Some(&access), "ok").await.is_err());
            assert!(lookup(&state, &dir, reference, &program).await.is_none());
        }
        select(&state, &dir, ACP, Choice::Gemini).unwrap();
        let previous = lookup(&state, &dir, ACP, &program).await.unwrap();
        {
            let _editing = editing_provider(&state, "gcp.gemini").await.unwrap();
            assert!(select(&state, &dir, ACP, Choice::Gemini).is_err());
            assert!(run(&program, ACP, Some(&previous), "ok").await.is_err());
        }
        assert!(lookup(&state, &dir, ACP, &program).await.is_none());
        assert!(state
            .part::<Grants>()
            .lock()
            .unwrap()
            .active
            .contains_key("agentcli/claude-code"));
        select(&state, &dir, ACP, Choice::Gemini).unwrap();
        assert!(run(&program, ACP, Some(&previous), "ok").await.is_err());
        let access = lookup(&state, &dir, ACP, &program).await.unwrap();
        let config = dir.join(".gemini/settings.json");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(
            &config,
            r#"{"security":{"auth":{"selectedType":"oauth-personal"}}}"#,
        )
        .unwrap();
        assert!(prepare(&state, &dir, CLI, Choice::Gemini).is_err());
        assert!(run(&program, ACP, Some(&access), "ok").await.is_err());
        assert!(resolve_with(&state, &dir, ACP, &program, true, |_| async {
            panic!("conflicting login reached the key store")
        })
        .await
        .is_err());
        std::fs::remove_file(config).unwrap();
        assert!(access
            .check_json(&serde_json::json!({"params":{"toolCall":{"rawInput":SYNTHETIC}}}))
            .is_err());
        let mut custom = acp::find(&dir, ACP).unwrap();
        custom.name = "Custom".into();
        custom.args.clear();
        custom.detected = false;
        acp::save(&dir, &[custom]).unwrap();
        assert!(run(&program, ACP, Some(&access), "ok").await.is_err());
        assert!(select(&state, &dir, ACP, Choice::Gemini).is_err());
        assert!(resolve_with(&state, &dir, ACP, &program, false, |_| async {
            panic!("unexpected key lookup")
        })
        .await
        .is_err());
        acp::save(&dir, &[]).unwrap();
        let before = std::fs::read_to_string(&program).unwrap();
        std::fs::write(&program, format!("{before}\n# changed\n")).unwrap();
        assert!(run(&program, ACP, Some(&access), "ok").await.is_err());
        std::fs::write(dir.join("verified"), []).unwrap();
    }
}
