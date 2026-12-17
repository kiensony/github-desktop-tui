use serde::{Deserialize, Serialize};

/// An empty endpoint selects the built-in, local-only Ollama transport.
/// key_env holds the name of an environment variable, never its value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Model {
    pub id: String,
    pub endpoint: String,
    pub key_env: String,
}

impl Model {
    pub fn normalized(mut self) -> Result<Self, String> {
        self.id = self.id.trim().to_owned();
        self.endpoint = self.endpoint.trim().to_owned();
        self.key_env = self.key_env.trim().to_owned();
        if self.id.is_empty()
            || self.id.len() > 250
            || self.id.starts_with('-')
            || self.id.starts_with("sk-")
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-/:".contains(&b))
        {
            return Err("Enter a model ID without spaces or credentials.".into());
        }
        if self.endpoint.is_empty() {
            if !self.key_env.is_empty() {
                return Err("Enter an API URL to use a key. Ollama needs no key.".into());
            }
            if self.id.to_ascii_lowercase().contains("cloud") {
                return Err("Choose a local Ollama text model.".into());
            }
            return Ok(self);
        }
        if !self.key_env.is_empty()
            && (self.key_env.len() > 128
                || self.key_env.as_bytes()[0].is_ascii_digit()
                || !self
                    .key_env
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
        {
            return Err(
                "Use an environment variable name like MODEL_API_KEY. Never enter a key.".into(),
            );
        }
        const INVALID: &str = "Use an HTTPS API URL without credentials, query or fragment.";
        let raw = &self.endpoint;
        if raw.len() > 1024
            || !raw.bytes().all(|b| b.is_ascii_graphic())
            || raw.contains(['@', '?', '#', '\\'])
            || !raw
                .split_once("://")
                .is_some_and(|(_, host)| !host.starts_with('/'))
        {
            return Err(INVALID.into());
        }
        let url = url::Url::parse(raw).map_err(|_| INVALID)?;
        let local = match url.host().ok_or(INVALID)? {
            url::Host::Domain(name) => name == "localhost",
            url::Host::Ipv4(ip) => ip.is_loopback(),
            url::Host::Ipv6(ip) => ip.is_loopback(),
        };
        if url.port() == Some(0) || !matches!(url.scheme(), "https" | "http") {
            return Err(INVALID.into());
        }
        if url.scheme() == "http" && !local {
            return Err("HTTP is only allowed on loopback. Use HTTPS for remote models.".into());
        }
        let base = url.as_str().trim_end_matches('/');
        self.endpoint = if url.path() == "/" {
            format!("{base}/v1/chat/completions")
        } else if base.ends_with("/chat/completions") {
            base.to_owned()
        } else {
            format!("{base}/chat/completions")
        };
        if self.endpoint.len() > 1024 {
            return Err(INVALID.into());
        }
        Ok(self)
    }
}

#[test]
fn model_preferences_normalize_api_destinations_and_reject_credentials() {
    let parse = |id: &str, endpoint: &str, key_env: &str| {
        Model {
            id: id.into(),
            endpoint: endpoint.into(),
            key_env: key_env.into(),
        }
        .normalized()
    };
    let model = parse(
        " org/my-model:free ",
        " https://Example.invalid/api/v1/ ",
        " MODEL_API_KEY ",
    )
    .unwrap();
    assert_eq!(model.id, "org/my-model:free");
    assert_eq!(
        model.endpoint,
        "https://example.invalid/api/v1/chat/completions"
    );
    assert_eq!(model.key_env, "MODEL_API_KEY");
    assert_eq!(model.clone().normalized().unwrap(), model);
    for server in [
        "http://localhost:1234",
        "http://127.0.0.1:2345",
        "http://[::1]:9999",
    ] {
        let url = parse("my-model", server, "").unwrap().endpoint;
        assert_eq!(url, format!("{server}/v1/chat/completions"));
    }
    assert_eq!(parse("demo:4b", "", "").unwrap().endpoint, "");
    assert!(parse("demo:cloud", "", "").is_err());
    assert!(parse("demo:4b", "", "MY_KEY").is_err());
    for id in [
        "",
        "--other",
        "a b",
        "a\nb",
        "demo\u{202e}",
        "sk-hidden-key",
        &"x".repeat(251),
    ] {
        assert!(parse(id, "", "").is_err());
    }
    for dest in [
        "ftp://localhost",
        "http://elsewhere.invalid",
        "http://localhost.invalid",
        "http://127.0.0.1@elsewhere.invalid",
        "https://name:password@example.invalid",
        "https://example.invalid/v1?key=unsafe",
        "https://example.invalid/v1#key",
        "https://example.invalid/\\evil",
        "https://example.invalid/\nbody",
        "https:///path",
        "https://example.invalid:0",
    ] {
        assert!(parse("demo", dest, "").is_err(), "{dest}");
    }
    for var in [
        "MY-KEY",
        "fake api key",
        "sk-not-a-variable",
        "$API_KEY",
        "12_NAME",
        "KEY\nOTHER",
    ] {
        let err = parse("demo", "https://example.invalid", var).unwrap_err();
        assert!(!err.contains(var));
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Models {
    pub saved: Vec<Model>,
    /// Index in saved. None keeps the built-in automatic selection.
    pub preferred: Option<usize>,
}

#[test]
fn saved_model_lists_validate_defaults_and_deduplicate_by_destination_and_id() {
    let local = Model {
        id: "tiny:4b".into(),
        ..Default::default()
    };
    let chat = Model {
        endpoint: "https://example.invalid".into(),
        ..local.clone()
    };
    let mut list = Models {
        saved: vec![local.clone(), chat],
        preferred: Some(1),
    }
    .normalized()
    .unwrap();
    assert_eq!(
        list.saved[1].endpoint,
        "https://example.invalid/v1/chat/completions"
    );
    let mut duplicate = list.saved[1].clone();
    duplicate.key_env = "ANOTHER_KEY".into();
    duplicate.endpoint = "https://example.invalid/v1/".into();
    list.saved.push(duplicate);
    assert!(list.clone().normalized().is_err());
    list.saved.pop();
    list.preferred = Some(2);
    assert!(list.normalized().is_err());
    assert!(Models::default().normalized().is_ok());
}

impl Models {
    pub fn normalized(mut self) -> Result<Self, String> {
        if self.preferred.is_some_and(|i| i >= self.saved.len()) {
            return Err("The default model is missing from models.json.".into());
        }
        let mut seen = std::collections::HashSet::new();
        self.saved = self
            .saved
            .into_iter()
            .map(Model::normalized)
            .collect::<Result<_, _>>()?;
        for model in &self.saved {
            if !seen.insert((&model.id, &model.endpoint)) {
                return Err("That model is already saved for this server. Choose Edit.".into());
            }
        }
        Ok(self)
    }
}

#[test]
fn model_loading_rejects_bad_and_redirected_configs_without_echoing_them() {
    use std::fs::write;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("models.json");
    assert_eq!(Models::load(&file).unwrap(), Models::default());
    assert!(Models::load(std::path::Path::new("models.json")).is_err());
    write(
        &file,
        r#"{"saved":[{"id":"reviewer","endpoint":"http://localhost:8080"}],"preferred":0}"#,
    )
    .unwrap();
    let book = Models::load(&file).unwrap();
    assert_eq!(book.preferred, Some(0));
    assert_eq!(
        book.saved[0].endpoint,
        "http://localhost:8080/v1/chat/completions"
    );
    for input in [
        r#"{"saved":[{"id":"x","key":"sensitive"}]}"#,
        r#"{"saved":[{"id":"x","endpoint":"http://sensitive.invalid"}]}"#,
        "{sensitive",
        &"x".repeat(140000),
    ] {
        write(&file, input).unwrap();
        assert!(!Models::load(&file).unwrap_err().contains("sensitive"));
    }
    write(&file, "{}").unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    assert!(Models::load(&link).is_err());
    assert!(Models::load(dir.path()).is_err());
}

const MAX_CONFIG: u64 = 128 << 10;

impl Models {
    pub fn load(file: &std::path::Path) -> Result<Self, String> {
        use rustix::fs::OFlags;
        use std::{
            fs::OpenOptions,
            io::{ErrorKind, Read},
            os::unix::fs::OpenOptionsExt,
        };
        if !file.is_absolute() {
            return Err(
                "Set XDG_CONFIG_HOME or HOME to an absolute directory for AI preferences.".into(),
            );
        }
        const READ: &str = "Cannot read models.json. Check its type and permissions.";
        let input = match OpenOptions::new()
            .read(true)
            .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
            .open(file)
        {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err(READ.into()),
        };
        if !input.metadata().map_err(|_| READ)?.is_file() {
            return Err(READ.into());
        }
        let mut data = Vec::new();
        input
            .take(MAX_CONFIG + 1)
            .read_to_end(&mut data)
            .map_err(|_| READ)?;
        if data.len() as u64 > MAX_CONFIG {
            return Err("models.json exceeds 128 KiB.".into());
        }
        serde_json::from_slice::<Self>(&data)
            .map_err(|_| "Invalid models.json. Fix the model preferences file before saving.")?
            .normalized()
    }
}

#[test]
fn saving_models_is_private_atomic_and_refuses_invalid_or_stale_replacements() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app/models.json");
    let initial = Models::default();
    let next = Models {
        saved: vec![Model {
            id: "my/chat".into(),
            endpoint: "https://example.invalid".into(),
            key_env: "GDT_TEST_KEY".into(),
        }],
        preferred: Some(0),
    };
    let saved = next.save(&path, &initial).unwrap();
    assert_eq!(saved, Models::load(&path).unwrap());
    assert_eq!(
        saved.saved[0].endpoint,
        "https://example.invalid/v1/chat/completions"
    );
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    let bytes = fs::read(&path).unwrap();
    let error = initial.clone().save(&path, &initial).unwrap_err();
    assert!(error.contains("changed"), "{error}");
    let mut broken = saved.clone();
    broken.saved[0].endpoint = "http://example.invalid".into();
    assert!(broken.save(&path, &saved).is_err());
    let lock = fs::File::open(path.parent().unwrap()).unwrap();
    lock.try_lock().unwrap();
    assert!(initial.clone().save(&path, &saved).is_err());
    lock.unlock().unwrap();
    assert_eq!(bytes, fs::read(&path).unwrap());
    assert_eq!(initial.clone().save(&path, &saved).unwrap(), initial);
    fs::write(&path, b"bad json").unwrap();
    assert!(saved.save(&path, &initial).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"bad json");
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
}

impl Models {
    /// Lock the directory, since an atomic replacement changes the file inode.
    /// Two open instances cannot silently overwrite one another's changes.
    pub fn save(self, file: &std::path::Path, previous: &Self) -> Result<Self, String> {
        use std::{fs, io::Write, os::unix::fs::DirBuilderExt};
        const WRITE: &str = "Cannot save models.json. Check configuration directory permissions.";
        let parent = file.parent().filter(|dir| dir.is_absolute()).ok_or(WRITE)?;
        let next = self.normalized()?;
        let mut data = serde_json::to_vec_pretty(&next).map_err(|_| WRITE)?;
        data.push(b'\n');
        if data.len() as u64 > MAX_CONFIG {
            return Err("Model preferences exceed 128 KiB. Remove an unused model.".into());
        }
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(|_| WRITE)?;
        let lock = fs::File::open(parent).map_err(|_| WRITE)?;
        lock.try_lock()
            .map_err(|_| "Cannot lock preferences. Retry in a moment.")?;
        let outcome = (|| {
            if &Self::load(file)? != previous {
                return Err(
                    "Models changed in another window. Reopen Preferences and retry.".into(),
                );
            }
            let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|_| WRITE)?;
            temp.write_all(&data)
                .and_then(|_| temp.as_file().sync_all())
                .map_err(|_| WRITE)?;
            temp.persist(file).map_err(|_| WRITE)?;
            Ok(next)
        })();
        // A concurrently spawning child may briefly hold a copy of the fd.
        // Release the lock now instead of waiting for the last copy to close.
        let _ = lock.unlock();
        outcome
    }
}
