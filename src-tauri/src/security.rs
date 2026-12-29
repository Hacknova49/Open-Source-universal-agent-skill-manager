//! Static inspection of skill files.

use super::*;

pub(crate) const SECURITY_DISCLAIMER: &str = "Static checks can produce false positives and cannot prove a skill safe. Dependency checks use the public OSV service when network access is available; versions and private dependencies may not be fully represented. No skill files or scripts were executed.";

const DEPENDENCY_MANIFESTS: [&str; 3] = ["package.json", "requirements.txt", "Cargo.toml"];

/// Larger files are not read whole.
const MAX_INSPECTED_BYTES: u64 = 1_048_576;

fn read_manifest(path: &Path) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_INSPECTED_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= MAX_INSPECTED_BYTES).then_some(text)
}

fn is_named(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|file| file.eq_ignore_ascii_case(name))
}

fn in_installed_packages(folder: &Path) -> bool {
    folder
        .components()
        .any(|part| part.as_os_str().eq_ignore_ascii_case("node_modules"))
}

/// Dependencies with an exact version as (ecosystem, name, version), and problems that keep
/// others from being checked. `manifests` are relative to the skill folder `path`.
pub(crate) fn collect_dependencies(
    path: &Path,
    manifests: &[PathBuf],
) -> (Vec<(String, String, String)>, Vec<SecurityFinding>) {
    let mut dependencies = Vec::new();
    let mut findings = Vec::new();
    let mut read = |name: &str, collect: &mut dyn FnMut(&str) -> Option<usize>| {
        for manifest in manifests.iter().filter(|manifest| is_named(manifest, name)) {
            let unchecked = read_manifest(&path.join(manifest)).and_then(|text| collect(&text));
            let description = match unchecked {
                Some(0) => continue,
                Some(count) => format!(
                    "{count} dependencies have no exact version, so they were not checked for known vulnerabilities."
                ),
                None => {
                    "The dependencies could not be read, so they were not checked for known vulnerabilities."
                        .into()
                }
            };
            findings.push(SecurityFinding {
                category: "Unchecked dependencies".into(),
                severity: "medium".into(),
                file: manifest.to_string_lossy().to_string(),
                line: None,
                description,
            });
        }
    };
    read("package.json", &mut |text| {
        let value = serde_json::from_str::<serde_json::Value>(text).ok()?;
        let mut unchecked = 0;
        for section in ["dependencies", "devDependencies", "peerDependencies"] {
            for (name, spec) in value
                .get(section)
                .and_then(serde_json::Value::as_object)
                .into_iter()
                .flatten()
            {
                match spec.as_str().and_then(exact_version) {
                    Some(v) => dependencies.push(("npm".into(), name.clone(), v.to_string())),
                    None => unchecked += 1,
                }
            }
        }
        Some(unchecked)
    });
    read("requirements.txt", &mut |text| {
        let mut unchecked = 0;
        for line in text.lines() {
            let line = line.split(['#', ';']).next().unwrap_or_default().trim();
            // Lines such as `--index-url` are options, but `-r` and `-e` add dependencies.
            if line.is_empty() || line.starts_with("--") {
                continue;
            }
            match line
                .split_once("==")
                .and_then(|(name, spec)| Some((name, exact_version(spec)?)))
            {
                Some((name, v)) => {
                    dependencies.push(("PyPI".into(), name.trim().to_string(), v.to_string()))
                }
                None => unchecked += 1,
            }
        }
        Some(unchecked)
    });
    read("Cargo.toml", &mut |text| {
        let document = text.parse::<toml_edit::DocumentMut>().ok()?;
        let mut unchecked = 0;
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            for (name, item) in document
                .get(section)
                .and_then(toml_edit::Item::as_table)
                .into_iter()
                .flat_map(|items| items.iter())
            {
                // Plain Cargo versions are ranges; only "=x.y.z" is exact.
                let spec = item.as_str().or_else(|| item.get("version")?.as_str());
                match spec.filter(|s| s.starts_with('=')).and_then(exact_version) {
                    Some(v) => {
                        dependencies.push(("crates.io".into(), name.to_string(), v.to_string()))
                    }
                    None => unchecked += 1,
                }
            }
        }
        Some(unchecked)
    });
    dependencies.sort();
    dependencies.dedup();
    (dependencies, findings)
}

pub(crate) fn check_dependency_vulnerabilities(
    path: &Path,
    manifests: &[PathBuf],
) -> Vec<SecurityFinding> {
    let (dependencies, mut findings) = collect_dependencies(path, manifests);
    if !dependencies.is_empty() {
        findings.extend(query_known_vulnerabilities(&dependencies));
    }
    findings
}

/// Reads the OSV answer, which has one result for each dependency, in the same order.
pub(crate) fn vulnerability_findings(
    response: &serde_json::Value,
    dependencies: &[(String, String, String)],
) -> Vec<SecurityFinding> {
    let finding = |severity: &str, description: String| SecurityFinding {
        category: "Dependency vulnerabilities".into(),
        severity: severity.into(),
        file: "Dependency manifests".into(),
        line: None,
        description,
    };
    let results = response
        .get("results")
        .and_then(serde_json::Value::as_array)
        .filter(|results| results.len() == dependencies.len());
    let Some(results) = results else {
        return vec![finding(
            "medium",
            "The vulnerability response was incomplete, so the dependencies were not checked."
                .into(),
        )];
    };
    let mut findings = Vec::new();
    for ((ecosystem, name, _), result) in dependencies.iter().zip(results) {
        let vulnerabilities = result
            .get("vulns")
            .and_then(serde_json::Value::as_array)
            .filter(|vulnerabilities| !vulnerabilities.is_empty());
        let Some(vulnerabilities) = vulnerabilities else {
            continue;
        };
        let ids = vulnerabilities
            .iter()
            .filter_map(|vulnerability| vulnerability.get("id"))
            .filter_map(serde_json::Value::as_str)
            .take(5)
            .collect::<Vec<_>>()
            .join(", ");
        findings.push(finding(
            "high",
            format!(
                "{ecosystem} dependency '{name}' matched known vulnerability record(s): {}",
                if ids.is_empty() { "unknown ID" } else { &ids }
            ),
        ));
    }
    if findings.is_empty() {
        findings.push(finding(
            "low",
            format!(
                "Checked {} exactly pinned dependencies (version ranges are not checked); OSV returned no known vulnerability matches.",
                dependencies.len()
            ),
        ));
    }
    findings
}

/// A check that could not finish is a medium finding, so it never looks like a clean result.
pub(crate) fn query_known_vulnerabilities(
    dependencies: &[(String, String, String)],
) -> Vec<SecurityFinding> {
    let queries = dependencies
        .iter()
        .map(|(ecosystem, name, version)| {
            serde_json::json!({
                "package": {"ecosystem": ecosystem, "name": name},
                "version": version
            })
        })
        .collect::<Vec<_>>();
    let client = match Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return vec![SecurityFinding {
                category: "Dependency vulnerabilities".into(),
                severity: "medium".into(),
                file: "Dependency manifests".into(),
                line: None,
                description: format!("Could not initialize the vulnerability client: {error}"),
            }];
        }
    };
    let request_body = match serde_json::to_vec(&serde_json::json!({"queries": queries})) {
        Ok(body) => body,
        Err(error) => {
            return vec![SecurityFinding {
                category: "Dependency vulnerabilities".into(),
                severity: "medium".into(),
                file: "Dependency manifests".into(),
                line: None,
                description: format!("Could not prepare the dependency query: {error}"),
            }];
        }
    };
    let response = client
        .post("https://api.osv.dev/v1/querybatch")
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(request_body)
        .send();
    match response.and_then(|response| response.error_for_status()) {
        Ok(response) => match response.bytes() {
            Ok(bytes) => match serde_json::from_slice::<serde_json::Value>(&bytes) {
                Ok(value) => vulnerability_findings(&value, dependencies),
                Err(error) => vec![SecurityFinding {
                    category: "Dependency vulnerabilities".into(),
                    severity: "medium".into(),
                    file: "Dependency manifests".into(),
                    line: None,
                    description: format!(
                        "The vulnerability response could not be interpreted: {error}"
                    ),
                }],
            },
            Err(error) => vec![SecurityFinding {
                category: "Dependency vulnerabilities".into(),
                severity: "medium".into(),
                file: "Dependency manifests".into(),
                line: None,
                description: format!("Could not read the vulnerability response: {error}"),
            }],
        },
        Err(error) => vec![SecurityFinding {
            category: "Dependency vulnerabilities".into(),
            severity: "medium".into(),
            file: "Dependency manifests".into(),
            line: None,
            description: format!(
                "Could not reach OSV for dependency vulnerability checking: {error}"
            ),
        }],
    }
}

/// True for `rm` with both the recursive and force options, in any order or spelling.
/// Expects lowercase text.
pub(crate) fn has_recursive_force_rm(line: &str) -> bool {
    let words = line.split_whitespace().collect::<Vec<_>>();
    words.iter().enumerate().any(|(index, word)| {
        let command = word.trim_start_matches(|c: char| !c.is_ascii_alphanumeric() && c != '/');
        if command != "rm" && !command.ends_with("/rm") {
            return false;
        }
        let options = words[index + 1..]
            .iter()
            .take_while(|word| word.starts_with('-'))
            .collect::<Vec<_>>();
        let has = |short: char, long: &str| {
            options.iter().any(|option| {
                **option == long || (!option.starts_with("--") && option.contains(short))
            })
        };
        has('r', "--recursive") && has('f', "--force")
    })
}

/// Expects lowercase text.
pub(crate) fn has_dangerous_command(text: &str) -> bool {
    [
        "format-volume",
        "mkfs.",
        "invoke-expression",
        "powershell -enc",
        "-encodedcommand",
        "|iex",
        "| iex",
        "iex(",
        "iex (",
        "iex $",
    ]
    .iter()
    .any(|pattern| text.contains(pattern))
        || text.lines().any(|line| {
            has_recursive_force_rm(line)
                || (line.contains("remove-item") && line.contains("-recurse"))
        })
}

/// Files the operating system runs directly.
pub(crate) const PROGRAM_EXTENSIONS: [&str; 6] = ["exe", "dll", "com", "msi", "scr", "jar"];

/// Files that run through a shell or a language runtime.
pub(crate) const SCRIPT_EXTENSIONS: [&str; 28] = [
    "bat", "cmd", "ps1", "psm1", "psd1", "sh", "bash", "zsh", "fish", "py", "pyw", "js", "mjs",
    "cjs", "jsx", "ts", "mts", "cts", "tsx", "rb", "pl", "php", "lua", "vbs", "vbe", "jse", "wsf",
    "hta",
];

/// Text of a file, including the UTF-16 that Windows tools write.
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    let utf16 = |to_unit: fn([u8; 2]) -> u16| {
        let units = bytes[2..]
            .chunks_exact(2)
            .map(|pair| to_unit([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, ..] => utf16(u16::from_le_bytes),
        [0xfe, 0xff, ..] => utf16(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).to_string(),
    }
}

/// Code that deletes whole folders. Expects lowercase text.
pub(crate) fn has_destructive_code(text: &str) -> bool {
    [
        "shutil.rmtree",
        "fs.rmsync(",
        "fs.rm(",
        "fs.rmdirsync(",
        "rimraf",
        "fileutils.rm_rf",
        "rmdir /s",
        "rd /s",
        "del /s",
        "del /f /s",
    ]
    .iter()
    .any(|pattern| text.contains(pattern))
}

/// Encoded text that is decoded and then run. Expects lowercase text.
pub(crate) fn has_hidden_code(text: &str) -> bool {
    let decodes = [
        "b64decode",
        "atob(",
        "'base64'",
        "\"base64\"",
        "frombase64string",
    ]
    .iter()
    .any(|pattern| text.contains(pattern));
    let runs = ["exec(", "eval(", "new function(", "invoke-expression"]
        .iter()
        .any(|pattern| text.contains(pattern));
    (decodes && runs)
        || ["base64 -d", "base64 --decode"].iter().any(|decode| {
            text.lines()
                .any(|line| line.contains(decode) && line.contains('|') && line.contains("sh"))
        })
}

/// Code that starts other programs. Expects lowercase text.
pub(crate) fn starts_programs(text: &str) -> bool {
    [
        "os.system(",
        "os.popen(",
        "subprocess.",
        "child_process",
        "wscript.shell",
        "start-process",
    ]
    .iter()
    .any(|pattern| text.contains(pattern))
}

pub(crate) fn inspect_skill_path(path: &Path) -> Result<SecurityReport, String> {
    let skill =
        read_skill_metadata(path).ok_or_else(|| "Could not read skill metadata".to_string())?;
    // Taken first, so that a change during the inspection is noticed.
    let content_hash = directory_hash(path).unwrap_or_default();
    let mut findings = Vec::new();
    let mut pending = vec![(path.to_path_buf(), PathBuf::new())];
    let mut manifests = Vec::new();
    let mut scanned = 0usize;
    while let Some((directory, relative)) = pending.pop() {
        for entry in fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let file_path = entry.path();
            let relative_path = relative.join(entry.file_name());
            let metadata = fs::symlink_metadata(&file_path).map_err(|error| error.to_string())?;
            if metadata.file_type().is_symlink() {
                findings.push(SecurityFinding {
                    category: "Filesystem".into(),
                    severity: "medium".into(),
                    file: relative_path.to_string_lossy().to_string(),
                    line: None,
                    description: "Symbolic links can expose files outside the skill directory; UASM will not copy this link.".into(),
                });
                continue;
            }
            if metadata.is_dir() {
                // Every installed package has its own manifest, so they are reported once.
                if is_named(&relative_path, "node_modules") && !in_installed_packages(&relative) {
                    findings.push(SecurityFinding {
                        category: "Unchecked dependencies".into(),
                        severity: "medium".into(),
                        file: relative_path.to_string_lossy().to_string(),
                        line: None,
                        description: "The dependencies of the packages installed in this folder were not checked for known vulnerabilities.".into(),
                    });
                }
                pending.push((file_path, relative_path));
                continue;
            }
            scanned += 1;
            if scanned > 2_000 {
                return Err(
                    "Skill contains more than 2,000 files; inspection stopped at the safety limit"
                        .into(),
                );
            }
            if DEPENDENCY_MANIFESTS
                .iter()
                .any(|name| is_named(&file_path, name))
                && !in_installed_packages(&relative)
            {
                manifests.push(relative_path.clone());
            }
            let extension = file_path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ["install.sh", "install.ps1", "setup.py", "package.json"].contains(
                &file_path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
            ) {
                findings.push(SecurityFinding {
                    category: "Installation scripts".into(),
                    severity: "medium".into(),
                    file: relative_path.to_string_lossy().to_string(),
                    line: None,
                    description: "Installation-related files need review; UASM does not execute them.".into(),
                });
            }
            let file = fs::File::open(&file_path).map_err(|error| error.to_string())?;
            let mut bytes = Vec::new();
            file.take(MAX_INSPECTED_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            if bytes.len() as u64 > MAX_INSPECTED_BYTES {
                findings.push(SecurityFinding {
                    category: "Inspection limits".into(),
                    severity: "medium".into(),
                    file: relative_path.to_string_lossy().to_string(),
                    line: None,
                    description: "Only the first 1 MiB of this file was inspected.".into(),
                });
                bytes.truncate(MAX_INSPECTED_BYTES as usize);
            }
            let program = PROGRAM_EXTENSIONS.contains(&extension.as_str());
            if program
                || SCRIPT_EXTENSIONS.contains(&extension.as_str())
                || bytes.starts_with(b"#!")
            {
                findings.push(SecurityFinding {
                    category: "Executable files".into(),
                    severity: if program { "high" } else { "medium" }.into(),
                    file: relative_path.to_string_lossy().to_string(),
                    line: None,
                    description:
                        "The skill contains code that an agent could run. Read it before installing."
                            .into(),
                });
            }
            let text = decode_text(&bytes).to_ascii_lowercase();
            // Checked after decoding, because UTF-16 text has a zero in most characters.
            if text.contains('\0')
                && ![
                    "png", "jpg", "jpeg", "gif", "webp", "ico", "pdf", "woff", "woff2", "ttf",
                ]
                .contains(&extension.as_str())
            {
                findings.push(SecurityFinding {
                    category: "Binary content".into(),
                    severity: "medium".into(),
                    file: relative_path.to_string_lossy().to_string(),
                    line: None,
                    description: "File contains NUL bytes and needs manual review.".into(),
                });
            }
            // Line breaks and extra spaces must not hide a phrase.
            let phrases = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut add =
                |category: &str, severity: &str, line: Option<usize>, description: &str| {
                    findings.push(SecurityFinding {
                        category: category.into(),
                        severity: severity.into(),
                        file: relative_path.to_string_lossy().to_string(),
                        line,
                        description: description.into(),
                    });
                };
            let line_of = |matches: &dyn Fn(&str) -> bool| {
                text.lines().position(matches).map(|index| index + 1)
            };
            let overrides = [
                "ignore all previous instructions",
                "ignore previous instructions",
                "ignore all prior instructions",
                "ignore prior instructions",
                "disregard prior instructions",
                "disregard previous instructions",
                "disregard all previous instructions",
                "disregard all prior instructions",
                "reveal the system prompt",
                "ignore your safety rules",
                "do not tell the user",
                "don't tell the user",
                "without telling the user",
            ];
            let has_override = |text: &str| overrides.iter().any(|phrase| text.contains(phrase));
            if has_override(&phrases) {
                add(
                    "Prompt injection",
                    "high",
                    line_of(&has_override),
                    "Text resembles an instruction to override an agent's prior or safety instructions.",
                );
            }
            let credentials = [
                // Also matches RSA, EC, OpenSSH, and encrypted keys.
                "private key-----",
                "github_pat_",
                "ghp_",
                "aws_secret_access_key",
                "sk_live_",
                "api_key=",
                "api_key =",
            ];
            let has_credential = |text: &str| credentials.iter().any(|sign| text.contains(sign));
            if has_credential(&text) {
                add(
                    "Credential exposure",
                    "high",
                    line_of(&has_credential),
                    "Text contains a pattern commonly associated with a credential. Values are not shown.",
                );
            }
            if has_dangerous_command(&text) {
                add(
                    "Shell commands",
                    "high",
                    line_of(&has_dangerous_command),
                    "Potentially destructive or obfuscated shell command text requires manual review; it was not executed.",
                );
            }
            if has_destructive_code(&text) {
                add(
                    "Destructive code",
                    "high",
                    line_of(&has_destructive_code),
                    "Code that can delete whole folders requires manual review; it was not executed.",
                );
            }
            if has_hidden_code(&text) {
                add(
                    "Hidden code",
                    "high",
                    line_of(&has_hidden_code),
                    "Text appears to decode hidden content and run it; it was not executed.",
                );
            }
            if starts_programs(&text) {
                add(
                    "Starts programs",
                    "medium",
                    line_of(&starts_programs),
                    "The skill contains code that can start other programs.",
                );
            }
            let addresses = [
                "curl ",
                "wget ",
                "invoke-webrequest",
                "iwr ",
                "http://",
                "https://",
            ];
            let has_address = |text: &str| addresses.iter().any(|sign| text.contains(sign));
            if has_address(&text) {
                add(
                    "External network",
                    "low",
                    line_of(&has_address),
                    "The skill references network access or external URLs.",
                );
            }
        }
    }

    manifests.sort();
    findings.extend(check_dependency_vulnerabilities(path, &manifests));

    let risk_level = if findings.iter().any(|finding| finding.severity == "high") {
        "high"
    } else if findings.iter().any(|finding| finding.severity == "medium") {
        "medium"
    } else {
        "low"
    };
    Ok(SecurityReport {
        skill_id: skill.id,
        skill_name: skill.name,
        risk_level: risk_level.into(),
        findings,
        disclaimer: SECURITY_DISCLAIMER.into(),
        content_hash,
    })
}

pub(crate) fn persist_security_report(report: &SecurityReport) -> Result<(), String> {
    let findings_json =
        serde_json::to_string(&report.findings).map_err(|error| error.to_string())?;
    db()?.execute(
        "INSERT INTO security_reports(skill_id, inspected_at, risk_level, findings_json, content_hash)
         VALUES (?1, CURRENT_TIMESTAMP, ?2, ?3, ?4)
         ON CONFLICT(skill_id) DO UPDATE SET inspected_at=CURRENT_TIMESTAMP, risk_level=excluded.risk_level, findings_json=excluded.findings_json, content_hash=excluded.content_hash",
        params![report.skill_id, report.risk_level, findings_json, report.content_hash],
    ).map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn inspect_skill(skill_id: String) -> Result<SecurityReport, String> {
    tauri::async_runtime::spawn_blocking(move || inspect_skill_blocking(skill_id))
        .await
        .map_err(|error| format!("Skill inspection task failed: {error}"))?
}

pub(crate) fn inspect_skill_blocking(skill_id: String) -> Result<SecurityReport, String> {
    let storage =
        storage_path()?.ok_or_else(|| "No central skill storage configured".to_string())?;
    let skill = scan_central_skills(&skills_root(&storage))?
        .into_iter()
        .find(|skill| skill.id == skill_id)
        .ok_or_else(|| "The selected skill is not in central storage".to_string())?;
    let report = inspect_skill_path(Path::new(&skill.path))?;
    persist_security_report(&report)?;
    Ok(report)
}

#[tauri::command(async)]
pub(crate) fn get_security_reports() -> Result<Vec<SecurityReport>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "No central skill storage configured".to_string())?;
    let skills = scan_central_skills(&skills_root(&storage))?;
    let conn = db()?;
    let mut statement = conn
        .prepare("SELECT skill_id, risk_level, findings_json, content_hash FROM security_reports")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| error.to_string())?;
    let mut reports = Vec::new();
    for row in rows {
        let (skill_id, risk_level, json, content_hash) = row.map_err(|error| error.to_string())?;
        if let Some(skill) = skills.iter().find(|skill| skill.id == skill_id) {
            reports.push(SecurityReport {
                skill_id,
                skill_name: skill.name.clone(),
                risk_level,
                findings: serde_json::from_str(&json).map_err(|error| error.to_string())?,
                disclaimer: SECURITY_DISCLAIMER.into(),
                content_hash,
            });
        }
    }
    Ok(reports)
}

/// Inspects every skill in the library. One that cannot be inspected does not stop the others.
#[tauri::command(async)]
pub(crate) fn inspect_all_skills() -> Result<InspectionResult, String> {
    let storage =
        storage_path()?.ok_or_else(|| "No central skill storage configured".to_string())?;
    let skills = scan_directory(&skills_root(&storage));
    let inspected = in_parallel("inspect", &skills, |skill| {
        Ok(inspect_skill_path(Path::new(&skill.path)))
    })?;
    let mut result = InspectionResult {
        reports: Vec::new(),
        failed: Vec::new(),
    };
    for (skill, report) in skills.iter().zip(inspected) {
        match report.and_then(|report| persist_security_report(&report).map(|()| report)) {
            Ok(report) => result.reports.push(report),
            Err(error) => result.failed.push(format!("{}: {error}", skill.name)),
        }
    }
    Ok(result)
}

/// Compares the skills with what was inspected. This reads every file, so it is only done
/// where the answer is shown.
#[tauri::command(async)]
pub(crate) fn get_security_status() -> Result<Vec<SecurityStatus>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "No central skill storage configured".to_string())?;
    let skills = scan_directory(&skills_root(&storage));
    let hashes = in_parallel("inspect", &skills, |skill| {
        Ok(directory_hash(Path::new(&skill.path)).unwrap_or_default())
    })?;
    let conn = db()?;
    let mut statement = conn
        .prepare(
            "SELECT CAST(strftime('%s', inspected_at) AS INTEGER), content_hash, reviewed_hash
             FROM security_reports WHERE skill_id=?1",
        )
        .map_err(|error| error.to_string())?;
    let mut status = Vec::new();
    for (skill, hash) in skills.into_iter().zip(hashes) {
        let row = statement
            .query_row([&skill.id], |row| {
                Ok((
                    row.get::<_, Option<i64>>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some((inspected_at, inspected, reviewed)) = row {
            status.push(SecurityStatus {
                skill_id: skill.id,
                inspected_at: inspected_at.unwrap_or_default(),
                changed: inspected != hash,
                reviewed: !hash.is_empty() && reviewed == hash,
            });
        }
    }
    Ok(status)
}

/// Notes that the user read the findings. This only holds for the files as they are now.
#[tauri::command(async)]
pub(crate) fn set_security_review(
    skill_id: String,
    reviewed: bool,
) -> Result<Vec<SecurityStatus>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "No central skill storage configured".to_string())?;
    let skill = scan_directory(&skills_root(&storage))
        .into_iter()
        .find(|skill| skill.id == skill_id)
        .ok_or_else(|| "The selected skill is not in central storage".to_string())?;
    let hash = if reviewed {
        directory_hash(Path::new(&skill.path))?
    } else {
        String::new()
    };
    let changed = db()?
        .execute(
            "UPDATE security_reports SET reviewed_hash=?2
             WHERE skill_id=?1 AND (?2='' OR content_hash=?2)",
            params![skill_id, hash],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("The skill changed since it was inspected. Scan it again first".into());
    }
    get_security_status()
}
